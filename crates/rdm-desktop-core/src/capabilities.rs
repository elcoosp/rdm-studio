//! Tauri capability allowlist (M18.12): the desktop shell's `capabilities/`
//! JSON files must stay inside a minimal permission set — dialogs, scoped
//! user-picked files, clipboard, window state. **No** `http`, **no**
//! `shell`, **no** global fs globs. A test enumerates every capability
//! file in the shell and fails on any plugin or permission outside this
//! allowlist, so a sneaky `shell-open` grant cannot ride a later PR.

use std::collections::BTreeSet;

use serde_json::Value;

/// Permissions the desktop shell is allowed to request (M18.12 DoD:
/// dialogs + scoped fs only; no http / shell / global fs glob).
pub const ALLOWED_PERMISSIONS: &[&str] = &[
    // Core event/path/app/window defaults.
    "core:default",
    "core:path:default",
    "core:event:default",
    "core:app:default",
    "core:window:default",
    "core:resources:default",
    "core:menu:default",
    "core:tray:default",
    "core:image:default",
    "core:webview:default",
    // Window controls (M18.16 menus/state).
    "core:window:allow-start-dragging",
    "core:window:allow-set-title",
    "core:window:allow-set-focus",
    "core:window:allow-show",
    "core:window:allow-hide",
    "core:window:allow-is-visible",
    // Native open/save dialogs (M18.14): the plugin default grants
    // open/save/message/ask/confirm — nothing else.
    "dialog:default",
    // Scoped fs access to user-selected paths only (M18.14/M18.17):
    // plugin default + the explicit file verbs, scoped by `fs:scope`
    // entries ($DOCUMENT/$DOWNLOAD/$appdata) — never a global glob.
    "fs:default",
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
    // reveal-in-folder (M18.17) — opener scoped to reveal a picked path
    // (both the shipped identifier and the plugin `allow-*` spelling).
    "opener:reveal-item-in-dir",
    "opener:allow-reveal-item-in-dir",
    "opener:default",
    // Clipboard for copy-TSV actions.
    "clipboard-manager:default",
    "clipboard-manager:allow-write-text",
    "clipboard-manager:allow-read-text",
];

/// Identifier shapes that are always allowed (scoped fs `$appdata/*` /
/// `$document/*` ACL entries carry a `fs:scope` prefix; the dialog and
/// window default sets end in `:default`).
fn permission_allowed(permission: &str) -> bool {
    ALLOWED_PERMISSIONS.contains(&permission)
        || permission == "fs:scope"
        || permission.starts_with("fs:scope:")
        || permission.starts_with("opener:scope:")
}

/// Walks every capability JSON in the `capabilities/` directory and
/// returns the (file, permission) pairs outside the allowlist.
///
/// An empty `capabilities` dir yields no violations — the shell compiles
/// a smaller surface than the allowlist, never a larger one.
///
/// # Errors
///
/// Returns the IO error when the directory exists but cannot be read.
pub fn audit_capabilities(
    capabilities_dir: &std::path::Path,
) -> std::io::Result<Vec<(String, String)>> {
    let mut violations = Vec::new();
    let entries = match std::fs::read_dir(capabilities_dir) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(violations),
        Err(err) => return Err(err),
    };
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        let is_json = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("json"));
        if !is_json {
            continue;
        }
        let text = std::fs::read_to_string(&path)?;
        let Ok(value) = serde_json::from_str::<Value>(&text) else {
            violations.push((
                path.display().to_string(),
                "<unparseable capability json>".to_owned(),
            ));
            continue;
        };
        let mut permissions = BTreeSet::new();
        collect_permissions(&value, &mut permissions);
        for permission in permissions {
            if !permission_allowed(&permission) {
                violations.push((path.display().to_string(), permission));
            }
        }
        // M22-audit: an `fs:scope` allow-list must stay inside the
        // user-picked roots ($DOCUMENT / $DOWNLOAD / $APPDATA) and never
        // carry a recursive `**` glob — otherwise a capability file could
        // grant silent read/write over the whole home directory.
        let mut bad_paths = Vec::new();
        collect_scope_path_violations(&value, &mut bad_paths);
        for bad in bad_paths {
            violations.push((path.display().to_string(), bad));
        }
    }
    Ok(violations)
}

/// The only roots an `fs:scope` allow entry may live under.
fn allowed_scope_root(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    ["$document", "$download", "$appdata"]
        .iter()
        .any(|root| lower.starts_with(root))
}

/// Walks every `fs:scope` object's `allow[].path` and returns the entries
/// that use a recursive `**` glob or escape the allowed roots.
fn collect_scope_path_violations(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            let is_scope = map.get("identifier").and_then(Value::as_str) == Some("fs:scope");
            if is_scope && let Some(Value::Array(allow)) = map.get("allow") {
                for entry in allow {
                    if let Some(p) = entry.get("path").and_then(Value::as_str)
                        && (p.contains("**") || !allowed_scope_root(p))
                    {
                        out.push(p.to_owned());
                    }
                }
            }
            for nested in map.values() {
                collect_scope_path_violations(nested, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_scope_path_violations(item, out);
            }
        }
        _ => {}
    }
}

/// Recursively collects every permission-looking string
/// (`permissions` arrays, inline `{identifier}` objects, nested entries).
fn collect_permissions(value: &Value, out: &mut BTreeSet<String>) {
    match value {
        Value::String(s) => {
            if is_permission_shaped(s) {
                out.insert(s.clone());
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_permissions(item, out);
            }
        }
        Value::Object(map) => {
            for (key, nested) in map {
                if matches!(
                    key.as_str(),
                    "identifier" | "permissions" | "local" | "remote" | "windows"
                ) {
                    collect_permissions(nested, out);
                }
            }
        }
        _ => {}
    }
}

/// A permission is `plugin:permission-name` (or `plugin:scope:...`).
fn is_permission_shaped(s: &str) -> bool {
    let Some((prefix, rest)) = s.split_once(':') else {
        return false;
    };
    matches!(
        prefix,
        "fs" | "dialog"
            | "shell"
            | "http"
            | "opener"
            | "clipboard-manager"
            | "window"
            | "core"
            | "updater"
            | "os"
            | "process"
            | "notification"
            | "global-shortcut"
            | "log"
            | "barcode"
            | "biometric"
            | "nfc"
            | "localhost"
            | "deep-link"
            | "device"
    ) && rest
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':' | '$' | '*' | '{' | '}'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("rdm-capabilities-{tag}-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    fn default_capability_json() -> String {
        r#"{
          "identifier": "rdm-default",
          "description": "Minimal __BRAND_NAME__ shell permissions",
          "windows": ["main"],
          "permissions": [
            "core:default",
            "dialog:default",
            "fs:allow-read-file",
            "fs:allow-write-file",
            "fs:allow-exists",
            {"identifier": "fs:scope", "allow": [{"path": "$appdata/*"}, {"path": "$document/*"}]},
            "opener:allow-reveal-item-in-dir",
            "clipboard-manager:allow-write-text"
          ]
        }"#
        .replace("__BRAND_NAME__", rdm_model::brand::BRAND_NAME)
    }

    /// M18.12 DoD: the shipped capability set is fully inside the
    /// allowlist.
    #[test]
    fn shipped_capabilities_pass_audit() {
        let dir = temp_dir("pass");
        fs::write(dir.join("default.json"), default_capability_json()).expect("write");
        let violations = audit_capabilities(&dir).expect("audit");
        assert!(violations.is_empty(), "violations: {violations:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    /// A `shell:allow-open` or `http:default` grant fails the audit —
    /// the exact negative test the milestone asks for.
    #[test]
    fn plugin_outside_allowlist_fails() {
        let dir = temp_dir("fail");
        fs::write(
            dir.join("danger.json"),
            r#"{"identifier": "danger", "permissions": ["shell:allow-open", "http:default"]}"#,
        )
        .expect("write");
        let violations = audit_capabilities(&dir).expect("audit");
        let names: Vec<&str> = violations.iter().map(|(_, p)| p.as_str()).collect();
        assert!(names.contains(&"shell:allow-open"), "{names:?}");
        assert!(names.contains(&"http:default"), "{names:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_directory_audits_clean() {
        let dir = temp_dir("missing").join("does-not-exist");
        let violations = audit_capabilities(&dir).expect("missing dir is fine");
        assert!(violations.is_empty(), "no violations in a missing dir");
    }

    /// M18.12 DoD: the **shipped** shell capability files (the real
    /// `apps/desktop/src-tauri/capabilities/*.json`) are enumerated and
    /// must be fully inside the allowlist — a later PR granting
    /// `shell:allow-open` fails this test.
    #[test]
    fn shipped_tauri_capabilities_pass_audit() {
        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let shipped = manifest
            .join("../../apps/desktop/src-tauri/capabilities")
            .canonicalize()
            .expect("shipped capabilities dir exists");
        let violations = audit_capabilities(&shipped).expect("audit");
        assert!(
            violations.is_empty(),
            "off-allowlist permissions in the shipped shell: {violations:?}"
        );
    }
}
