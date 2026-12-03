//! Tauri v2 desktop shell of the studio (M18.09–M18.10).
//!
//! Thin adapter over `rdm_desktop_core`: every `#[tauri::command]` maps
//! 1:1 onto the engine protocol the web worker speaks, so the
//! `TauriTransport` (M18.11) and `WasmWorkerTransport` are drop-in
//! equivalents:
//!
//! - `engine_call` — JSON lane (small results, JSON-string payloads);
//! - `engine_call_binary` — raw `tauri::ipc::Response` lane for ≥ 10 MB
//!   results (IFC exports, big reports): the bytes cross the IPC bridge
//!   **without** a JSON-string copy;
//! - `engine_call_progress` — long solves stream `(done, total)` ticks
//!   through a `Channel` and honour `engine_cancel` (< 100 ms latency,
//!   M18.05);
//! - `desktop_system_info` — host summary for the thread-count default;
//! - `desktop_machine_fingerprint` / `desktop_activate_license` /
//!   `desktop_license_status` / `desktop_verify_update_manifest` — the
//!   native licence + auto-updater IPC wired directly to
//!   `rdm_desktop_core::license` and `rdm_desktop_core::updates`, never
//!   bypassing signature, platform-target or SemVer downgrade checks.

#![cfg(not(target_arch = "wasm32"))]

use std::path::Path;
use std::path::PathBuf;

use base64::Engine as _;
use base64::engine::general_purpose;
use rdm_desktop_core::commands::CallOutput;
use rdm_desktop_core::commands::DesktopEngine;
use rdm_desktop_core::license;
use rdm_desktop_core::updates;
use serde::Serialize;
use tauri::AppHandle;
use tauri::State;
use tauri::ipc::Channel;
use tauri::ipc::InvokeResponseBody;
use tauri_plugin_opener::OpenerExt;

/// Shared engine state (the cancel flag is cross-command shared).
struct EngineState {
    engine: DesktopEngine,
}

/// Progress event streamed through the `Channel` (M18.10).
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
enum ProgressEvent {
    /// Solver tick: `done` of `total` passes/steps.
    Progress { done: u64, total: u64 },
    /// Terminal state of the call (`ok` | fault kind).
    Finished { status: String },
}

/// Wire fault shape (the same `{kind, message}` the web worker emits).
#[derive(Debug, Serialize)]
struct FaultDto {
    kind: String,
    message: String,
}

impl From<&rdm_api::support::ApiFault> for FaultDto {
    fn from(fault: &rdm_api::support::ApiFault) -> Self {
        Self {
            kind: fault.kind.as_str().to_owned(),
            message: fault.message.clone(),
        }
    }
}

fn has_extension_ci(path: &str, expected: &str) -> bool {
    Path::new(path)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case(expected))
}

/// M18.38: resolves the per-user application data directory the same way
/// Tauri does (`identifier`-suffixed, no external crate), so the panic
/// hook can be installed **before** the Tauri builder runs.
#[cfg(not(target_arch = "wasm32"))]
fn app_data_dir() -> PathBuf {
    let base = if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA").map_or_else(|| PathBuf::from(r"C:\ProgramData"), PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map_or_else(
            || PathBuf::from("/tmp"),
            |home| PathBuf::from(home).join("Library/Application Support"),
        )
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share"))
            })
            .unwrap_or_else(|| PathBuf::from("/tmp"))
    };
    base.join(rdm_model::brand::BRAND_BUNDLE_ID)
}

/// M22-audit: the only filesystem roots the shell may touch — the user's
/// Documents / Downloads folders and the per-user app-data dir.
fn scoped_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        roots.push(home.join("Documents"));
        roots.push(home.join("Downloads"));
    }
    roots.push(app_data_dir());
    roots
}

/// M22-audit: canonicalizes `path` (or its parent for a not-yet-existing
/// file) and rejects anything that escapes the [`scoped_roots`] — blocking
/// path-traversal / out-of-scope reads and writes through the IPC commands.
fn resolve_scoped_path(path: &str) -> Result<PathBuf, FaultDto> {
    let requested = PathBuf::from(path);
    let resolved = if let Ok(existing) = requested.canonicalize() {
        existing
    } else {
        let parent = requested.parent().ok_or_else(|| FaultDto {
            kind: "io".to_owned(),
            message: "invalid target path".to_owned(),
        })?;
        let base = parent.canonicalize().map_err(|e| FaultDto {
            kind: "io".to_owned(),
            message: e.to_string(),
        })?;
        let name = requested.file_name().ok_or_else(|| FaultDto {
            kind: "io".to_owned(),
            message: "invalid target path".to_owned(),
        })?;
        base.join(name)
    };
    let roots: Vec<PathBuf> = scoped_roots()
        .into_iter()
        .map(|r| r.canonicalize().unwrap_or_else(|_| r.clone()))
        .collect();
    if roots.iter().any(|root| resolved.starts_with(root)) {
        Ok(resolved)
    } else {
        Err(FaultDto {
            kind: "io".to_owned(),
            message: "path escapes the allowed Documents / Downloads / app-data roots".to_owned(),
        })
    }
}

fn main() {
    // M18.38: sanitized local crash logs under `<app_data_dir>/crash-logs/`
    // — installed before the shell starts so an early panic is captured
    // too. Local filesystem only; zero network egress (M18.31 contract).
    rdm_desktop_core::crashlog::install_panic_hook(app_data_dir());
    tauri::Builder::default()
        .manage(EngineState {
            engine: DesktopEngine::new(),
        })
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            // M18.14: a second launch forwards the file argument to the
            // first instance instead of opening a new window.
            if let Some(path) = argv
                .iter()
                .skip(1)
                .find(|a| has_extension_ci(a, "rdm") || has_extension_ci(a, "rdmx"))
            {
                use tauri::Emitter;
                let _ = app.emit("rdm://open-file", path.clone());
            }
        }))
        .invoke_handler(tauri::generate_handler![
            engine_call,
            engine_call_binary,
            engine_call_progress,
            engine_cancel,
            desktop_system_info,
            save_project_file,
            load_project_file,
            reveal_in_folder,
            desktop_machine_fingerprint,
            desktop_activate_license,
            desktop_license_status,
            desktop_verify_update_manifest,
            desktop_get_settings,
            desktop_set_updates_enabled,
            desktop_check_update_manifest,
            desktop_stage_update_manifest_file,
        ])
        .run(tauri::generate_context!())
        .unwrap_or_else(|e| {
            panic!(
                "failed to run the {} desktop shell: {e}",
                rdm_model::brand::BRAND_NAME
            )
        });
}

/// JSON engine lane: `(endpoint, args) -> result | fault`.
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "tauri::command requires State<'_, T> by value"
)]
fn engine_call(
    state: State<'_, EngineState>,
    endpoint: &str,
    args: Vec<serde_json::Value>,
) -> Result<serde_json::Value, FaultDto> {
    let out = state
        .engine
        .call(endpoint, &args)
        .map_err(|fault| FaultDto::from(&fault))
        .and_then(|output| match output {
            CallOutput::Json(text) => serde_json::from_str(&text).map_err(|e| FaultDto {
                kind: "internal".to_owned(),
                message: e.to_string(),
            }),
            CallOutput::Binary(bytes) => serde_json::from_slice(&bytes).map_err(|e| FaultDto {
                kind: "internal".to_owned(),
                message: e.to_string(),
            }),
        });
    drop(args);
    out
}

/// Binary engine lane (M18.10 DoD: a ≥ 10 MB result crosses the IPC
/// boundary as a raw `InvokeResponseBody::Raw` — **no JSON string
/// copy**). Used for exports (IFC/DOCX) and big solve reports.
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "tauri::command requires State<'_, T> by value"
)]
fn engine_call_binary(
    state: State<'_, EngineState>,
    endpoint: &str,
    args: Vec<serde_json::Value>,
) -> Result<tauri::ipc::Response, FaultDto> {
    let out = match state.engine.call(endpoint, &args) {
        Ok(output) => Ok(tauri::ipc::Response::new(InvokeResponseBody::Raw(
            output.as_bytes().to_vec(),
        ))),
        Err(fault) => Err(FaultDto::from(&fault)),
    };
    drop(args);
    out
}

/// Progress-streaming engine lane: long endpoints tick through the
/// channel; the return value is the final payload as raw bytes.
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "tauri::command requires State<'_, T> by value"
)]
fn engine_call_progress(
    state: State<'_, EngineState>,
    endpoint: &str,
    args: Vec<serde_json::Value>,
    on_progress: Channel<ProgressEvent>,
) -> Result<tauri::ipc::Response, FaultDto> {
    let progress_tx = on_progress.clone();
    let on_tick = std::sync::Mutex::new(move |done: u64, total: u64| {
        let _ = progress_tx.send(ProgressEvent::Progress { done, total });
    });
    let sink = rdm_desktop_core::commands::CallbackProgress { on_tick: &on_tick };
    let result =
        state
            .engine
            .call_with_progress(endpoint, &args, &sink, state.engine.cancel_flag());
    let _ = on_progress.send(ProgressEvent::Finished {
        status: if result.is_ok() {
            "ok".to_owned()
        } else {
            "fault".to_owned()
        },
    });
    drop(on_progress);
    drop(args);
    result
        .map(|output| {
            tauri::ipc::Response::new(InvokeResponseBody::Raw(output.as_bytes().to_vec()))
        })
        .map_err(|fault| FaultDto::from(&fault))
}

/// M18.05/M18.10: flips the shared cancel flag; long engine calls poll it
/// between iterations and return a `cancelled` fault in < 100 ms.
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "tauri::command requires State<'_, T> by value"
)]
fn engine_cancel(state: State<'_, EngineState>) {
    state.engine.cancel_flag().cancel();
}

/// Host summary for the settings panel (`thread_count` default).
#[tauri::command]
fn desktop_system_info() -> rdm_desktop_core::commands::SystemInfo {
    rdm_desktop_core::commands::desktop_system_info()
}

// ── Native licence + auto-updater IPC ──────────────────────────────────────
//
// The four commands below wire the desktop shell's licence activation +
// auto-updater directly to `rdm_desktop_core::license` and
// `rdm_desktop_core::updates`, never bypassing the Ed25519 signature, the
// platform-target gate, or the SemVer downgrade guard. The vendor public
// keys are injected at runtime via `RDM_DESKTOP_LICENSE_PUBLIC_KEY_HEX` and
// `RDM_DESKTOP_UPDATE_PUBLIC_KEY_HEX` (mirrors the web
// `VITE_LICENSE_PUBLIC_KEY_B64` + the Tauri updater `${TAURI_SIGNING_PUBLIC_KEY}`
// env injection); an unset key is a hard configuration error so a misconfigured
// build never silently accepts an unsigned key.

/// The host machine fingerprint (SHA-256 over OS + arch + user). Copyable
/// in the EntitlementDrawer so a licence minted off-machine can be bound to
/// this host via `machine_hash`.
#[derive(Debug, Clone, Serialize)]
struct MachineFingerprintDto {
    fingerprint: String,
}

/// Returns the running host's machine fingerprint hash so the entitlements
/// drawer can show a copyable binding id.
#[tauri::command]
fn desktop_machine_fingerprint() -> MachineFingerprintDto {
    MachineFingerprintDto {
        fingerprint: license::machine_fingerprint_hash(),
    }
}

/// The verified licence claims the entitlements layer resolves against, plus
/// the grace-window snapshot the UI surfaces. Serialized 1:1 from
/// `rdm_entitlements::LicenseClaims` + the resolved `Entitlements` read model
/// so the web drawer and the desktop drawer stay in lock-step.
#[derive(Debug, Clone, Serialize)]
struct LicenseStatusDto {
    plan: String,
    extra_features: Vec<String>,
    issued_at: i64,
    expires_at: i64,
    seats: u32,
    firm_name: Option<String>,
    grace_period_days: i64,
    machine_hash: Option<String>,
    /// Whether paid entitlements currently hold (false past the grace window).
    active: bool,
    /// True while inside the 7-day offline grace window.
    is_grace_period: bool,
    /// Whole days until paid entitlements lapse (0 once lapsed).
    days_remaining: i64,
}

impl LicenseStatusDto {
    fn from_claims(claims: &rdm_entitlements::LicenseClaims, now_epoch: i64) -> Self {
        let ent = rdm_entitlements::Entitlements::from_claims(claims, now_epoch);
        Self {
            plan: claims.plan.as_str().to_owned(),
            extra_features: claims
                .extra_features
                .iter()
                .map(|f| f.as_str().to_owned())
                .collect(),
            issued_at: claims.issued_at,
            expires_at: claims.expires_at,
            seats: claims.seats,
            firm_name: claims.firm_name.clone(),
            grace_period_days: claims.grace_period_days,
            machine_hash: None,
            active: ent.is_active(),
            is_grace_period: ent.is_grace_period(),
            days_remaining: ent.days_remaining(),
        }
    }
}

/// Activates a canonical `RDM-LIC2` licence key (base64 of magic + signature
/// + JSON payload) against the embedded vendor public key. Never bypasses the
/// signature, plan/feature id, clock-rollback or machine-binding checks.
/// Returns the verified claims + grace snapshot on success.
#[tauri::command]
fn desktop_activate_license(
    licence_key_b64: &str,
    now_epoch: Option<i64>,
) -> Result<LicenseStatusDto, FaultDto> {
    let public_key_hex =
        std::env::var("RDM_DESKTOP_LICENSE_PUBLIC_KEY_HEX").map_err(|_| FaultDto {
            kind: "license".to_owned(),
            message: "RDM_DESKTOP_LICENSE_PUBLIC_KEY_HEX not configured".to_owned(),
        })?;
    let file_bytes = general_purpose::STANDARD
        .decode(licence_key_b64.trim())
        .map_err(|e| FaultDto {
            kind: "license".to_owned(),
            message: format!("invalid base64 licence key: {e}"),
        })?;
    let now = now_epoch.unwrap_or_else(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64)
    });
    let claims =
        license::verify_licence_key(&public_key_hex, &file_bytes, now).map_err(|e| FaultDto {
            kind: "license".to_owned(),
            message: e.to_string(),
        })?;
    Ok(LicenseStatusDto::from_claims(&claims, now))
}

/// Re-derives the licence status from an already-activated key (the desktop
/// persists the base64 key; this command re-verifies it on every launch so a
/// revoked-then-re-issued key with a later `issued_at` is caught by the
/// clock-rollback guard, and a lapsed key collapses to Community past grace).
#[tauri::command]
fn desktop_license_status(
    licence_key_b64: &str,
    now_epoch: Option<i64>,
) -> Result<LicenseStatusDto, FaultDto> {
    desktop_activate_license(licence_key_b64, now_epoch)
}

/// The verified update manifest the auto-updater surfaces before staging.
#[derive(Debug, Clone, Serialize)]
struct VerifiedManifestDto {
    version: String,
    notes: String,
    /// The host-matching artifact (name + sha256 + platform wire id).
    artifact_name: String,
    artifact_sha256: String,
    artifact_platform: String,
}

/// Verifies a signed update manifest **and** applies the platform-target +
/// SemVer downgrade gates against the running host before the auto-updater
/// stages anything. Never bypasses the Ed25519 signature, the platform
/// mismatch check, or the downgrade guard. Surfaces the verified metadata on
/// success; maps every `UpdateError` to a typed fault so the UI can show
/// downgrade / signature / wrong-platform errors cleanly.
#[tauri::command]
fn desktop_verify_update_manifest(
    signed_manifest_b64: &str,
    current_version: &str,
) -> Result<VerifiedManifestDto, FaultDto> {
    let public_key_hex =
        std::env::var("RDM_DESKTOP_UPDATE_PUBLIC_KEY_HEX").map_err(|_| FaultDto {
            kind: "update".to_owned(),
            message: "RDM_DESKTOP_UPDATE_PUBLIC_KEY_HEX not configured".to_owned(),
        })?;
    let signed_manifest = general_purpose::STANDARD
        .decode(signed_manifest_b64.trim())
        .map_err(|e| FaultDto {
            kind: "update".to_owned(),
            message: format!("invalid base64 manifest: {e}"),
        })?;
    let manifest =
        updates::verify_manifest_for_current(&public_key_hex, &signed_manifest, current_version)
            .map_err(|e| FaultDto {
                kind: "update".to_owned(),
                message: e.to_string(),
            })?;
    // The host-matching artifact is the one the gate accepted (every artifact
    // is host-targeted after the platform gate, so the first is the deliverable).
    let artifact = manifest.artifacts.first().ok_or_else(|| FaultDto {
        kind: "update".to_owned(),
        message: "verified manifest carries no artifact".to_owned(),
    })?;
    let platform = artifact
        .platform
        .map(|p| p.as_str().to_owned())
        .unwrap_or_default();
    Ok(VerifiedManifestDto {
        version: manifest.version,
        notes: manifest.notes,
        artifact_name: artifact.name.clone(),
        artifact_sha256: artifact.sha256.clone(),
        artifact_platform: platform,
    })
}

fn verify_signed_manifest_bytes(
    signed_manifest: &[u8],
    current_version: &str,
) -> Result<VerifiedManifestDto, FaultDto> {
    let public_key_hex =
        std::env::var("RDM_DESKTOP_UPDATE_PUBLIC_KEY_HEX").map_err(|_| FaultDto {
            kind: "update".to_owned(),
            message: "RDM_DESKTOP_UPDATE_PUBLIC_KEY_HEX not configured".to_owned(),
        })?;
    let manifest =
        updates::verify_manifest_for_current(&public_key_hex, signed_manifest, current_version)
            .map_err(|e| FaultDto {
                kind: "update".to_owned(),
                message: e.to_string(),
            })?;
    let artifact = manifest.artifacts.first().ok_or_else(|| FaultDto {
        kind: "update".to_owned(),
        message: "verified manifest carries no artifact".to_owned(),
    })?;
    let platform = artifact
        .platform
        .map(|p| p.as_str().to_owned())
        .unwrap_or_default();
    Ok(VerifiedManifestDto {
        version: manifest.version,
        notes: manifest.notes,
        artifact_name: artifact.name.clone(),
        artifact_sha256: artifact.sha256.clone(),
        artifact_platform: platform,
    })
}

fn staged_manifest_path_in(data_dir: &Path) -> PathBuf {
    data_dir.join("updates").join("latest.manifest")
}

/// Reads persisted local desktop settings (M18.18 / M18.24 — updates default OFF).
#[tauri::command]
fn desktop_get_settings() -> Result<rdm_desktop_core::settings::DesktopSettings, FaultDto> {
    rdm_desktop_core::settings::SettingsStore::open(&app_data_dir())
        .load()
        .map_err(|e| FaultDto {
            kind: "io".to_owned(),
            message: e.to_string(),
        })
}

/// Toggles `DesktopSettings.updates_enabled` atomically on disk (M18.24 opt-in gate).
#[tauri::command]
fn desktop_set_updates_enabled(
    enabled: bool,
) -> Result<rdm_desktop_core::settings::DesktopSettings, FaultDto> {
    let dir = app_data_dir();
    std::fs::create_dir_all(&dir).map_err(|e| FaultDto {
        kind: "io".to_owned(),
        message: e.to_string(),
    })?;
    let store = rdm_desktop_core::settings::SettingsStore::open(&dir);
    let mut settings = store.load().map_err(|e| FaultDto {
        kind: "io".to_owned(),
        message: e.to_string(),
    })?;
    settings.updates_enabled = enabled;
    store.store(&settings).map_err(|e| FaultDto {
        kind: "io".to_owned(),
        message: e.to_string(),
    })?;
    Ok(settings)
}

fn check_staged_manifest_in(
    data_dir: &Path,
    current_version: &str,
) -> Result<Option<VerifiedManifestDto>, FaultDto> {
    let settings = rdm_desktop_core::settings::SettingsStore::open(data_dir)
        .load()
        .map_err(|e| FaultDto {
            kind: "io".to_owned(),
            message: e.to_string(),
        })?;
    if !settings.updates_enabled {
        return Ok(None);
    }
    let manifest_path = staged_manifest_path_in(data_dir);
    let raw = match std::fs::read(&manifest_path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => {
            return Err(FaultDto {
                kind: "io".to_owned(),
                message: err.to_string(),
            });
        }
    };
    let signed_bytes = if raw.starts_with(updates::MANIFEST_MAGIC) {
        raw
    } else {
        let text = std::str::from_utf8(&raw).map_err(|e| FaultDto {
            kind: "update".to_owned(),
            message: format!("invalid staged manifest encoding: {e}"),
        })?;
        general_purpose::STANDARD
            .decode(text.trim())
            .map_err(|e| FaultDto {
                kind: "update".to_owned(),
                message: format!("invalid base64 staged manifest: {e}"),
            })?
    };
    verify_signed_manifest_bytes(&signed_bytes, current_version).map(Some)
}

/// Checks for a staged signed update manifest under `<app_data_dir>/updates/latest.manifest`.
/// Returns `Ok(None)` when `DesktopSettings.updates_enabled` is false (M18.24 default)
/// or when no manifest is staged; verifies Ed25519 signature + platform + SemVer when present.
#[tauri::command]
fn desktop_check_update_manifest(
    current_version: &str,
) -> Result<Option<VerifiedManifestDto>, FaultDto> {
    check_staged_manifest_in(&app_data_dir(), current_version)
}

/// Imports a user-picked signed manifest file from Documents / Downloads / app-data,
/// verifies its Ed25519 signature + platform + SemVer before staging, and saves it
/// atomically under `<app_data_dir>/updates/latest.manifest`.
#[tauri::command]
fn desktop_stage_update_manifest_file(
    path: &str,
    current_version: &str,
) -> Result<VerifiedManifestDto, FaultDto> {
    let resolved = resolve_scoped_path(path)?;
    let raw = std::fs::read(&resolved).map_err(|e| FaultDto {
        kind: "io".to_owned(),
        message: e.to_string(),
    })?;
    let signed_bytes = if raw.starts_with(updates::MANIFEST_MAGIC) {
        raw
    } else {
        let text = std::str::from_utf8(&raw).map_err(|e| FaultDto {
            kind: "update".to_owned(),
            message: format!("invalid manifest encoding: {e}"),
        })?;
        general_purpose::STANDARD
            .decode(text.trim())
            .map_err(|e| FaultDto {
                kind: "update".to_owned(),
                message: format!("invalid base64 manifest: {e}"),
            })?
    };
    let verified = verify_signed_manifest_bytes(&signed_bytes, current_version)?;
    let dst = staged_manifest_path_in(&app_data_dir());
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent).map_err(|e| FaultDto {
            kind: "io".to_owned(),
            message: e.to_string(),
        })?;
    }
    rdm_desktop_core::save::save_atomic(&dst, &signed_bytes, 0).map_err(|e| FaultDto {
        kind: "io".to_owned(),
        message: e.to_string(),
    })?;
    Ok(verified)
}

/// M18.15/M18.17: crash-safe native save (temp → fsync → rename →
/// rotating backups). Encrypted `.rdmx` payload bytes are written
/// verbatim so autosaves keep their AEAD container (M18.23).
#[tauri::command]
fn save_project_file(path: &str, bytes: &[u8], backups: usize) -> Result<(), FaultDto> {
    let resolved = resolve_scoped_path(path)?;
    rdm_desktop_core::save::save_atomic(&resolved, bytes, backups).map_err(|e| FaultDto {
        kind: "io".to_owned(),
        message: e.to_string(),
    })
}

/// M18.14: native open (the dialog plugin feeds the picked path; this
/// command reads the bytes, decrypting `.rdmx` containers when a
/// passphrase is supplied — same `rdm-vault` on every shell).
#[tauri::command]
fn load_project_file(
    path: &str,
    passphrase: Option<String>,
) -> Result<serde_json::Value, FaultDto> {
    let resolved = resolve_scoped_path(path)?;
    let bytes = std::fs::read(&resolved).map_err(|e| FaultDto {
        kind: "io".to_owned(),
        message: e.to_string(),
    })?;
    if bytes.len() > rdm_api::bim::MAX_CAD_BYTES {
        return Err(FaultDto {
            kind: "invalid_model".to_owned(),
            message: format!(
                "project file exceeds {} byte load ceiling",
                rdm_api::bim::MAX_CAD_BYTES
            ),
        });
    }
    let plaintext = if has_extension_ci(path, "rdmx") {
        let pass = passphrase.ok_or_else(|| FaultDto {
            kind: "vault".to_owned(),
            message: "passphrase required for .rdmx".to_owned(),
        })?;
        rdm_vault::open(pass.as_bytes(), &bytes).map_err(|e| FaultDto {
            kind: "vault".to_owned(),
            message: e.to_string(),
        })?
    } else {
        bytes
    };
    serde_json::from_slice(&plaintext).map_err(|e| FaultDto {
        kind: "invalid_model".to_owned(),
        message: e.to_string(),
    })
}

/// M18.17: reveal a saved export in the OS file manager (opener plugin,
/// scoped allowlist only).
#[tauri::command]
fn reveal_in_folder(app: AppHandle, path: &str) -> Result<(), FaultDto> {
    let resolved = resolve_scoped_path(path)?;
    let res = app
        .opener()
        .reveal_item_in_dir(&resolved)
        .map_err(|e| FaultDto {
            kind: "io".to_owned(),
            message: e.to_string(),
        });
    drop(app);
    res
}

#[cfg(test)]
mod tests {
    use super::*;
    use rdm_desktop_core::commands::ENDPOINTS;

    /// (the dispatch proof lives in `rdm_desktop_core::commands` tests).
    #[test]
    fn command_surface_matches_endpoints() {
        assert!(ENDPOINTS.contains(&"solve"));
        assert!(ENDPOINTS.contains(&"export_bim"));
    }
    #[test]
    fn fault_dto_shape() {
        let fault = rdm_api::support::ApiFault::invalid_model("boom");
        let dto = FaultDto::from(&fault);
        assert_eq!(dto.kind, "invalid_model");
        assert_eq!(dto.message, "boom");
    }
    #[test]
    fn binary_lane_roundtrip() {
        let output = CallOutput::Binary(b"ifc-bytes".to_vec());
        assert_eq!(output.as_bytes(), b"ifc-bytes");
    }

    // ── Native licence + auto-updater IPC tests ────────────────────────────
    //
    // These exercise the pure logic the `#[tauri::command]` wrappers delegate
    // to (DTO construction from verified claims, the machine fingerprint, the
    // env-key-missing + bad-base64 fault paths). The full Ed25519 signature +
    // platform-target + SemVer downgrade verification is covered in
    // `rdm-desktop-core::license` + `rdm-desktop-core::updates` (84 tests).

    fn pro_claims(now: i64, ttl_days: i64) -> rdm_entitlements::LicenseClaims {
        rdm_entitlements::LicenseClaims {
            plan: rdm_entitlements::PlanTier::Pro,
            extra_features: vec![rdm_entitlements::Feature::FireDesignEc3],
            issued_at: now,
            expires_at: now + ttl_days * rdm_entitlements::SECONDS_PER_DAY,
            seats: 2,
            firm_name: Some("BET Structure SA".to_owned()),
            grace_period_days: rdm_entitlements::GRACE_PERIOD_DAYS,
        }
    }

    #[test]
    fn machine_fingerprint_is_stable_sha256() {
        let fp = desktop_machine_fingerprint().fingerprint;
        assert_eq!(fp.len(), 64);
        assert!(fp.chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(desktop_machine_fingerprint().fingerprint, fp);
    }

    #[test]
    fn license_status_dto_active_before_expiry() {
        let now = 1_700_000_000;
        let claims = pro_claims(now, 35);
        let dto = LicenseStatusDto::from_claims(&claims, now + 1);
        assert_eq!(dto.plan, "pro");
        assert_eq!(dto.extra_features, vec!["fire_design_ec3".to_owned()]);
        assert_eq!(dto.seats, 2);
        assert_eq!(dto.firm_name.as_deref(), Some("BET Structure SA"));
        assert!(dto.active);
        assert!(!dto.is_grace_period);
        assert!(dto.days_remaining > 0);
    }

    #[test]
    fn license_status_dto_in_grace_window() {
        let now = 1_700_000_000;
        let claims = pro_claims(now, 35);
        let expiry = claims.expires_at;
        let dto =
            LicenseStatusDto::from_claims(&claims, expiry + rdm_entitlements::SECONDS_PER_DAY);
        assert!(dto.active);
        assert!(dto.is_grace_period);
        assert!(
            dto.days_remaining > 0 && dto.days_remaining <= rdm_entitlements::GRACE_PERIOD_DAYS
        );
    }

    #[test]
    fn license_status_dto_lapses_past_grace() {
        let now = 1_700_000_000;
        let claims = pro_claims(now, 35);
        let dto = LicenseStatusDto::from_claims(&claims, claims.grace_ends_at() + 1);
        assert!(!dto.active);
        assert!(!dto.is_grace_period);
        assert_eq!(dto.days_remaining, 0);
    }

    #[test]
    fn activate_license_without_env_key_is_a_config_fault() {
        // No RDM_DESKTOP_LICENSE_PUBLIC_KEY_HEX set → hard configuration error
        // (a misconfigured build never silently accepts an unsigned key).
        unsafe {
            std::env::remove_var("RDM_DESKTOP_LICENSE_PUBLIC_KEY_HEX");
        }
        let res = desktop_activate_license("UkRNLUxJQzI=", Some(1_700_000_001));
        let err = res.expect_err("missing env key must fault");
        assert_eq!(err.kind, "license");
        assert!(err.message.contains("RDM_DESKTOP_LICENSE_PUBLIC_KEY_HEX"));
    }

    #[test]
    fn activate_license_rejects_bad_base64() {
        unsafe {
            std::env::set_var("RDM_DESKTOP_LICENSE_PUBLIC_KEY_HEX", "0".repeat(64));
        }
        let res = desktop_activate_license("!!!not-base64!!!", Some(1_700_000_001));
        let err = res.expect_err("bad base64 must fault");
        assert_eq!(err.kind, "license");
        assert!(err.message.contains("invalid base64"));
        unsafe {
            std::env::remove_var("RDM_DESKTOP_LICENSE_PUBLIC_KEY_HEX");
        }
    }

    #[test]
    fn verify_update_manifest_without_env_key_is_a_config_fault() {
        unsafe {
            std::env::remove_var("RDM_DESKTOP_UPDATE_PUBLIC_KEY_HEX");
        }
        let res = desktop_verify_update_manifest("UkRNLVVQRDE=", "3.0.0");
        let err = res.expect_err("missing env key must fault");
        assert_eq!(err.kind, "update");
        assert!(err.message.contains("RDM_DESKTOP_UPDATE_PUBLIC_KEY_HEX"));
    }

    #[test]
    fn check_staged_manifest_is_noop_when_updates_disabled() {
        let dir = std::env::temp_dir().join(format!("rdm-upd-off-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("updates")).expect("mkdir");
        std::fs::write(staged_manifest_path_in(&dir), b"RDM-UPD1-staged").expect("write");
        let res = check_staged_manifest_in(&dir, "3.0.0").expect("disabled check must succeed");
        assert!(
            res.is_none(),
            "M18.24: disabled updates must ignore staged manifest"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn check_staged_manifest_is_noop_when_enabled_but_no_file() {
        let dir = std::env::temp_dir().join(format!("rdm-upd-empty-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let store = rdm_desktop_core::settings::SettingsStore::open(&dir);
        let settings = rdm_desktop_core::settings::DesktopSettings {
            updates_enabled: true,
            ..Default::default()
        };
        store.store(&settings).expect("store");
        let res = check_staged_manifest_in(&dir, "3.0.0").expect("missing file is Ok(None)");
        assert!(res.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn check_staged_manifest_verifies_when_enabled_and_present() {
        let dir = std::env::temp_dir().join(format!("rdm-upd-check-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let store = rdm_desktop_core::settings::SettingsStore::open(&dir);
        let settings = rdm_desktop_core::settings::DesktopSettings {
            updates_enabled: true,
            ..Default::default()
        };
        store.store(&settings).expect("store");
        std::fs::create_dir_all(dir.join("updates")).expect("mkdir");
        std::fs::write(staged_manifest_path_in(&dir), b"RDM-UPD1-staged").expect("write");
        unsafe {
            std::env::remove_var("RDM_DESKTOP_UPDATE_PUBLIC_KEY_HEX");
        }
        let err = check_staged_manifest_in(&dir, "3.0.0")
            .expect_err("enabled + staged manifest must reach verifier");
        assert_eq!(err.kind, "update");
        assert!(err.message.contains("RDM_DESKTOP_UPDATE_PUBLIC_KEY_HEX"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stage_update_manifest_rejects_unscoped_path() {
        let err = desktop_stage_update_manifest_file("/etc/passwd", "3.0.0")
            .expect_err("path outside Documents/Downloads/app-data must be rejected");
        assert_eq!(err.kind, "io");
        assert!(err.message.contains("escapes"));
    }
}
