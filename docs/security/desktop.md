# Desktop security — capability model & zero-egress proof (M18.12)

**Scope:** the Tauri v2 desktop shell (`apps/desktop/src-tauri`) and the
webview it hosts. Companion documents: `docs/security/threat-model.md`
(M18.01), `docs/formats/rdmx.md` (M18.19), the privacy page (M18.31).

## Threat model recap (B-classes)

| Class | Threat | Mitigation | Session |
|-------|--------|------------|---------|
| B1 | Malicious `.rdm`/IFC/DXF payload | Rust-side strict parsing, typed validators, no eval in the webview | M18.02 |
| B2 | Compromised renderer calling privileged APIs | capability allowlist (this file), CSP without remote origins, raw IPC only for engine bytes | M18.10/M18.12 |
| B3 | Supply chain | Cargo.lock pinning, `cargo deny`, SBOM (CycloneDX), reproducibility check | M18.28/M18.29 |
| B4 | Local malware reading project files | `.rdmx` encryption at rest (Argon2id + XChaCha20-Poly1305), keys zeroized | M18.19–M18.23 |
| B5 | Shoulder surfing | idle lock blanks the canvas and zeroes remembered keys | M18.22 |
| V5/V6 | Sneaky permission grant / remote egress | automated allowlist test + egress lint over every dist asset | M18.12/M18.13/M18.37 |

## Capability allowlist (the machine-checked surface)

The shell's `capabilities/default.json` grants **only**:

- `core:*default` — window/event/path plumbing,
- `dialog:*` — native open/save/message dialogs,
- `fs:default` + the file verbs (`read-file`, `write-file`, `mkdir`,
  `rename`, `copy-file`, `remove`, `exists`) **scoped by `fs:scope`** to
  `$DOCUMENT` / `$DOWNLOAD` (user-picked paths only; never a global glob),
- `opener:reveal-item-in-dir` — reveal a saved export in the file manager,
- `clipboard-manager` — copy-TSV actions.

**Never granted:** `http`, `shell`, `updater` (updates default OFF,
M18.24), `global-shortcut`, `notification`, `localhost`, `asset-protocol`.

Enforcement is a Rust unit test, not a review rule:
`crates/rdm-desktop-core/src/capabilities.rs` walks every
`apps/desktop/src-tauri/capabilities/*.json` and fails CI on any
permission outside `ALLOWED_PERMISSIONS` (M18.12 DoD).

## CSP

```
default-src 'self'; connect-src ipc: http://ipc.localhost;
style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:;
font-src 'self' data:; script-src 'self'; object-src 'none';
frame-src 'none'; worker-src 'self'
```

`connect-src` is the Tauri IPC pair only — the webview has **no** HTTP
origin to talk to. The asset protocol is disabled
(`assetProtocol.enable: false`).

## Egress lint (build-time)

`apps/web/scripts/egress-lint.mjs <dist>` scans **every** bundled
artifact — `.js .mjs .cjs .css .html .json .svg .wasm` **plus fonts
(`.ttf .otf .woff .woff2`), icons (`.png .jpg .jpeg .webp .ico`) and
`.webmanifest .xml .txt`** — for `http(s)` URLs outside the allowlist
(`localhost`, `127.0.0.1`, and the `www.w3.org` XML-namespace identifier,
which is never fetched). The desktop release workflow runs it against the
shipped web bundle; the negative test
(`apps/web/src/lib/egressLint.test.ts`) injects hostile URLs into font,
icon and script fixtures and asserts the lint fails (M18.13/M18.37).

## Zero-egress proof (runtime)

M18.32 — `.github/workflows/desktop-release.yml` runs the full app under
`unshare -n` (no network namespace at all) with
`strace -f -e trace=connect` attached. The job fails on any `AF_INET` /
`AF_INET6` connect attempt; unix-socket IPC (Tauri's `ipc:` bridge) is the
only traffic the app can attempt. On an IT-managed network this is
reproducible locally:

```bash
unshare -n strace -f -e trace=connect -o /tmp/egress.strace rdm-studio
grep AF_INET /tmp/egress.strace   # must be empty
```

The same statements, worded for IT departments and mapped to tests, live
on the in-app privacy page (M18.31).
