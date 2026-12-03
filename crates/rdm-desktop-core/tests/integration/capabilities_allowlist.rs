//! M18.12 DoD — capability allowlist test: enumerates every
//! `apps/desktop/src-tauri/capabilities/*.json` and fails when a plugin
//! permission is not on the strict allowlist (threat model V5: no http,
//! no shell, no global fs glob — the webview only ever gets dialogs and
//! user-scoped filesystem scopes).

use std::fs;
use std::path::PathBuf;

/// The allowlist of `tauri.conf.json` security-relevant permissions
/// (M18.12). Plugins off this list are a threat-model violation.
const ALLOWED_PREFIXES: [&str; 34] = [
    // Core (windows/events/app/webview plumbing — no side-effect APIs).
    "core:default",
    "core:window:default",
    "core:window:allow-start-dragging",
    "core:window:allow-set-title",
    "core:event:default",
    "core:app:default",
    "core:webview:default",
    "core:image:default",
    "core:menu:default",
    "core:path:default",
    "core:resources:default",
    "core:tray:default",
    // Native dialogs (open/save).
    "dialog:default",
    "dialog:allow-open",
    "dialog:allow-save",
    "dialog:allow-message",
    "dialog:allow-ask",
    "dialog:allow-confirm",
    // Scoped filesystem: the scope object in the capability file pins the
    // allowed paths to user-selected locations.
    "fs:default",
    // The scope OBJECT ("identifier": "fs:scope" + allow paths) — the
    // glob test below pins its contents to user-scoped directories.
    "fs:scope",
    "fs:allow-read-text-file",
    "fs:allow-write-text-file",
    "fs:allow-read-file",
    "fs:allow-write-file",
    "fs:allow-mkdir",
    "fs:allow-rename",
    "fs:allow-copy-file",
    "fs:allow-remove",
    "fs:allow-exists",
    "fs:allow-read-dir",
    "fs:allow-read-meta",
    // Reveal exported files in the OS file manager (M18.17).
    "opener:allow-reveal-item-in-dir",
    "opener:default",
    // Window state restore (M18.16) — local only.
    "window-state:default",
];

/// Permissions that must NEVER appear (explicit deny-list doubles as
/// documentation of the threat-model vectors).
const FORBIDDEN_PREFIXES: [&str; 8] = [
    "http:",
    "shell:",
    "global-",
    "fs:allow-global",
    "updater",
    "os:allow-exec",
    "process:allow-exit",
    "clipboard-manager:allow-write-image",
];

fn capabilities_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop/src-tauri/capabilities")
}

// oracle: Tauri capability allowlist invariant — threat model V5 (internal contract, no external fixture)
#[test]
fn capability_files_carry_only_allowlisted_permissions() {
    let dir = capabilities_dir();
    let entries = fs::read_dir(&dir)
        .expect("capabilities directory exists (draft scaffold ships default.json)");
    let mut checked = 0_usize;
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let raw = fs::read_to_string(&path).expect("capability file readable");
        let value: serde_json::Value = serde_json::from_str(&raw)
            .unwrap_or_else(|e| panic!("{} is not valid JSON: {e}", path.display()));
        let permissions = value
            .get("permissions")
            .and_then(|p| p.as_array())
            .expect("permissions array")
            .to_owned();
        assert!(
            !permissions.is_empty(),
            "{} grants nothing — an empty capability file hides the real set",
            path.display()
        );
        for permission in &permissions {
            let text = match permission {
                serde_json::Value::String(s) => s.clone(),
                serde_json::Value::Object(scope) => scope
                    .get("identifier")
                    .and_then(|i| i.as_str())
                    .unwrap_or_default()
                    .to_owned(),
                other => panic!("unexpected permission shape: {other}"),
            };
            for forbidden in FORBIDDEN_PREFIXES {
                assert!(
                    !text.starts_with(forbidden),
                    "{} grants {text} — forbidden by the threat model (docs/security/threat-model.md V5)",
                    path.display()
                );
            }
            let allowed = ALLOWED_PREFIXES
                .iter()
                .any(|prefix| text == *prefix || text.starts_with(&format!("{prefix}:")));
            assert!(
                allowed,
                "{} grants {text} — not on the M18.12 allowlist",
                path.display()
            );
        }
        checked += 1;
    }
    assert!(
        checked >= 1,
        "at least one capability file must exist (apps/desktop/src-tauri/capabilities/)"
    );
}

/// The fs scope must stay user-scoped: no `$HOME/**` glob, no absolute
/// filesystem roots (threat model V5 "no global fs glob").
// oracle: Tauri capability allowlist invariant — threat model V5 (internal contract, no external fixture)
#[test]
fn fs_scope_never_globs_the_home_directory() {
    let dir = capabilities_dir();
    for entry in fs::read_dir(&dir)
        .expect("capabilities dir")
        .filter_map(Result::ok)
    {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let raw = fs::read_to_string(&path).expect("readable");
        for forbidden in ["$HOME/**", "$HOME/*", "\"/\"", "C:/", "C:\\\\"] {
            assert!(
                !raw.contains(forbidden),
                "{} contains the global fs scope {forbidden}",
                path.display()
            );
        }
    }
}
