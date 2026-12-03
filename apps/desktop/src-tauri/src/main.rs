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
//! - `desktop_system_info` — host summary for the thread-count default.

#![cfg(not(target_arch = "wasm32"))]

use std::path::Path;
use std::path::PathBuf;

use rdm_desktop_core::commands::CallOutput;
use rdm_desktop_core::commands::DesktopEngine;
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
}
