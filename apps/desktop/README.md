# Desktop shell (M18) — the studio's Tauri app

**Status: DRAFT scaffold (M18.09).** The Tauri v2 shell compiles and runs
on machines with the per-OS webview SDK; this sandbox has no
`webkit2gtk-4.1`, so the crate is intentionally **not** a workspace
member yet (it would break `cargo clippy/test --workspace`). To activate:

1. On a machine with webkit2gtk-4.1 (Linux) / Xcode (macOS) / WebView2
   (Windows): move `apps/desktop/src-tauri` into `[workspace.members]`
   (root `Cargo.toml`).
2. `cargo check -p rdm-desktop` and replace the draft `main.rs` with the
   real builder: one `#[tauri::command]` per `rdm-api` endpoint (M18.10),
   raw binary IPC for large results, `Channel` progress, `cancel`
   command.
3. Runtime detection in the web app picks `TauriTransport` over
   `WasmWorkerTransport` (M18.11, seam already in
   `apps/web/src/wasmBridge/engineTransport.ts`).

What IS already green in this tree (unit-tested, no webview needed):

- `crates/rdm-desktop-core`: crash-safe atomic save + rotating backups
  (M18.15 core, kill-during-save test) and the local settings store
  (M18.18 core, updates default OFF).
- The M18.12 capability allowlist test (`crates/rdm-desktop-core/tests/
  capabilities_allowlist.rs`) enumerates `capabilities/*.json` and fails
  on any plugin off the allowlist — the draft `default.json` above is the
  fixture it validates.
- The M18.13 egress lint (`apps/web/scripts/egress-lint.mjs` + negative
  unit test) over the built `dist`.

Per the threat model (`docs/security/threat-model.md`), the webview never
receives http/shell/global-fs powers: dialogs + user-scoped fs only.
