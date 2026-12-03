# Security Threat Model (M18 desktop companion of the studio)

_Milestone:_ M18.01 · _Status:_ living document, revisited at every M18
hardening task close · _Governing promises:_ P3 « 0 bytes cloud » and P4
« desktop companion » (`docs/ROADMAP.md` §1) · _Gates:_ G7 zero-egress,
G11 cross-target determinism.

This document follows the STRIDE-style review the roadmap requires for the
Tauri v2 desktop build: what we protect (assets), where trust ends
(boundaries), who attacks (adversaries), how (vectors), and — for every
vector — the mitigation **and the M18 task (session) that implements it**,
so the model stays executable rather than aspirational.

## 1. System description

Two applications share one engine:

| Surface           | Shell                                                      | Engine access                                                                                  |
| ----------------- | ---------------------------------------------------------- | ---------------------------------------------------------------------------------------------- |
| Web (PWA)         | Browser tab, React 19 UI, `fea.worker.ts` Web Worker       | `bindings/rdm-wasm` (wasm32, single-threaded faer)                                             |
| Desktop (M18.09+) | Tauri v2 WebView window (WebView2 / WKWebView / WebKitGTK) | `crates/rdm-api` natively (multi-threaded faer), one `#[tauri::command]` per endpoint (M18.10) |

Both surfaces speak the same typed endpoint contracts (M18.03): serde
input/output structs with JSON adapters, golden-pinned by insta snapshots
and the G11 cross-target harness (M18.07).

## 2. Assets

| ID  | Asset                                                 | Location at rest                      | Impact of compromise                                              |
| --- | ----------------------------------------------------- | ------------------------------------- | ----------------------------------------------------------------- |
| S1  | Engineering models (`.rdm` JSON)                      | disk (projects dir), autosave/backups | client design data leak; tampered models → wrong structures built |
| S2  | Encrypted projects (`.rdmx`) + user passphrases       | disk / memory only (M18.20–M18.22)    | passphrase leak defeats encryption at rest                        |
| S3  | Calculation notes & exports (PDF/DOCX/IFC/CSV)        | chosen path, app data                 | IP leak; tampered note → liability                                |
| S4  | Review comments + Ed25519 signing keys (`.rdmreview`) | project dir                           | forged reviewer visas                                             |
| S5  | Local settings, licence key, firm branding            | app config dir                        | licence forgery (M18.30), firm identity abuse                     |
| S6  | Backups / crash logs                                  | app data dir                          | disclose file paths + model data to local malware                 |
| S7  | Code-signing material (Apple/Windows)                 | external CI secrets                   | malicious installers — owner-provided, never in repo              |
| S8  | The machine itself (integrity of results)             | —                                     | safety: wrong numbers accepted as verified                        |

## 3. Trust boundaries

| ID  | Boundary                                            | Direction & data                                                                                                          |
| --- | --------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------- |
| B1  | Browser page ↔ Web Worker                           | structured-clone messages (`ENGINE_CALL`, `DYN_*` lanes)                                                                  |
| B2  | **WebView (untrusted UI JS) ↔ Rust core (trusted)** | Tauri IPC: typed command arguments in, JSON or **raw binary response** out (M18.10); `Channel` progress, `cancel` command |
| B3  | Rust core ↔ filesystem                              | open/save dialogs return user-scoped paths only (M18.12, M18.14); crash-safe atomic writes (M18.15)                       |
| B4  | **Rust core ↔ network: NONE by construction**       | no http capability, no `fetch` of remote origins (CSP, M18.13), updater default OFF (M18.24)                              |
| B5  | CI ↔ GitHub / signing infrastructure                | tagged builds only (M18.28)                                                                                               |
| B6  | External files ↔ parsers                            | `.rdm`, `.ifc`, `.saf.json`, `.dxf`/`.step`/`.igs`, acceleration records, update bundles, licence keys                    |

The desktop app is a **compiler-enforced sandbox**: the webview renders
model-derived content and never receives filesystem or network powers
beyond the capability allowlist; every privileged operation is a Rust
command the user triggered through native dialogs.

## 4. Adversaries

| ID  | Adversary                              | Capability                                                             |
| --- | -------------------------------------- | ---------------------------------------------------------------------- |
| A–1 | Malicious file author                  | crafts a `.rdm`/IFC/DXF/SAF/record file the victim opens (email, USB)  |
| A–2 | Local malware, unprivileged user       | reads/writes user-writable files, observes traffic, spawns processes   |
| A–3 | Malicious/supply-chain dependency      | compromised crate or npm package, typosquatting                        |
| A–4 | Shoulder surfer / casual device access | sees the screen; no privilege                                          |
| A–5 | Stolen laptop / forensic access        | full disk image, offline analysis                                      |
| A–6 | Malicious update / MITM distributor    | substitutes a binary or bundle                                         |
| A–7 | Curious IT department                  | verifies, does not attack: firewall + packet capture evidence (M18.31) |

## 5. Attack vectors & mitigations

Each row: vector → mitigation → implementing task (and its permanent test
when it exists). "Existing" = guard already shipped pre-M18 that the
extraction (M18.02) must preserve.

| ID  | Vector                                                                                       | Boundary | Mitigation                                                                                                                                                                                                              | Task (implementing session)                                                               |
| --- | -------------------------------------------------------------------------------------------- | -------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------- |
| V1  | JSON bomb / deep-nesting `.rdm` (billion laughs, stack overflow in serde walk)               | B6       | serde_json typed structs (no recursive `Value` recursion on model paths), parse faults surfaced as typed faults; CAD/STEP buffers rejected above 25 MiB before parse (existing `MAX_CAD_BYTES`)                         | M18.02 (extraction keeps every guard + tests), M18.36 (memory estimate before solve)      |
| V2  | Hostile DXF/STEP/IGES pinning the worker (OOM/zip-bomb-like entity loops)                    | B6       | `MAX_CAD_BYTES` pre-parse guard; topology cleaning bounds; rejection faults                                                                                                                                             | existing (M18.02 preserves; tests `import_cad_rejects_oversized_buffers`)                 |
| V3  | Oversized result smuggled through JSON string copy (desktop)                                 | B2       | raw binary IPC responses for large payloads, no intermediate JSON string copy; 10 MB result DoD                                                                                                                         | M18.10                                                                                    |
| V4  | UI XSS via model/section/steel-grade strings rendered in the webview                         | B2       | React-escaped rendering only (no raw HTML primitives per AGENTS §2.4); strict CSP `connect-src ipc: http://ipc.localhost`, no remote origins, script-src self                                                           | M18.13 (negative injected-URL test), M18.12                                               |
| V5  | Webview invokes a plugin beyond its mandate (shell exec, arbitrary fs read, http fetch)      | B2       | Tauri capability allowlist: dialogs + user-scoped fs only; **no http, no shell, no global fs glob**; automated test enumerates capability files and fails on non-allowlisted plugins                                    | M18.12 (`docs/security/desktop.md`)                                                       |
| V6  | Egress via CDN font/analytics/remote image in the bundled UI                                 | B4       | build-time egress lint scans `dist` for URLs to non-allowlisted hosts and fails the build; negative test injects a URL; fonts/icons bundled locally                                                                     | M18.13, M18.37                                                                            |
| V7  | Silent telemetry/egress code path in the studio                                              | B4       | no analytics in studio builds (existing P3; `productTelemetry` gated to the marketing site); G7 zero-egress test                                                                                                        | M18.32 (`strace -f -e trace=connect` under no-network namespace: zero non-local attempts) |
| V8  | Crash dump / autosave leaks model data to world-readable temp files                          | B3       | crash-safe save: temp file in the same dir → fsync → atomic rename; N rotating backups inside app data; crash log local-only, user-attached                                                                             | M18.15 (kill-during-save test never corrupts the target), M18.38                          |
| V9  | Stolen laptop: plaintext projects                                                            | B3/A–5   | `.rdmx` at rest: Argon2id (m/t/p in header) + XChaCha20-Poly1305, header as AAD, compressed payload; explicit no-recovery UX                                                                                            | M18.19–M18.21 (known-answer, tamper, wrong-passphrase, truncation tests)                  |
| V10 | Key extracted from memory / idle session                                                     | B2/A–5   | optional OS keychain (`keyring`) "remember here"; idle lock blanks the canvas and **zeroizes** keys (`zeroize`); key never on disk when disabled                                                                        | M18.22                                                                                    |
| V11 | Encrypted file decrypts only on desktop (web incompatibility) → users fall back to plaintext | B6       | `rdm-vault` compiled to wasm: the web build opens the same `.rdmx` — parity by construction                                                                                                                             | M18.23 (cross-opens both ways)                                                            |
| V12 | Malicious/tampered update bundle                                                             | B4/B5    | updater default **OFF**; signed manifests; offline import verifies Ed25519 signature before applying; tampered bundle rejected                                                                                          | M18.24, M18.30                                                                            |
| V13 | Substituted installer (MITM distribution)                                                    | B5       | per-OS installers with SHA-256 checksums, CycloneDX SBOM, provenance attestation, reproducible-build check                                                                                                              | M18.28, M18.29                                                                            |
| V14 | Licence forgery / network activation channel                                                 | B4       | offline Ed25519 licence verification in Rust; optional machine-bound token; tampered key rejected; **never** any network activation                                                                                     | M18.30                                                                                    |
| V15 | Supply-chain crate/npm compromise                                                            | B6/A–3   | minimal dependency surface (engine = faer/serde/thiserror only; vault = RustCrypto `argon2`/`chacha20poly1305`/`zeroize`); `cargo deny check` + `pnpm audit --prod` at every milestone close (G10); lockfiles committed | standing (M18.20 adds the audited crates; G10 runs at M18 close)                          |
| V16 | Denial of service: absurd model size freezing the machine                                    | B2/B6    | pre-solve memory estimate + explicit cap + graceful out-of-memory message; 100 k-DOF run cancellable (CancelToken, M18.05); 2× oversized request must not crash                                                         | M18.05, M18.36                                                                            |
| V17 | Cross-target drift: native results silently differ from wasm (wrong number shipped)          | B2       | G11 golden harness native vs wasm to 1e-9 relative on the golden set; CI job blocks the close                                                                                                                           | M18.07, M18.41                                                                            |
| V18 | Shoulder surfing of a live calculation                                                       | physical | out of scope for the app sandbox: OS screen lock + idle lock blanks the canvas (M18.22 covers key zeroization; canvas blanking rides the same hook)                                                                     | M18.22 (partial mitigation, documented residual)                                          |
| V19 | Webview engine 0-day (WKWebView/WebView2/WebKitGTK) reaches the Rust side                    | B2       | the Rust side trusts **nothing** from the webview: typed commands validate every argument (serde structs, M18.03), capability allowlist, CSP; engine bugs stay in the parse guards of V1/V2                             | standing (M18.03 hardening); residual documented                                          |
| V20 | Report/export writes outside the chosen path (path traversal via filename)                   | B3       | exports go only to the dialog-chosen path; "reveal in folder" uses the scoped path plugin command; byte-identical outputs to web build asserted                                                                         | M18.14, M18.17                                                                            |

## 6. Residual risks (accepted, documented)

1. **Physical access with an unlocked session** — no software can defend
   a logged-in desktop; idle lock (M18.22) shortens the window, full disk
   encryption is the owner's control.
2. **Webview/kernel 0-days** — sandboxed by the capability allowlist and
   the zero-egress posture (an exploited webview has nothing to talk to);
   tracked per-OS in M18.34's matrix.
3. **Malicious OS / root malware** — out of threat model scope.
4. **Unsigned interim builds** (M18.25/26 without owner credentials) —
   documented fallback procedure; users verify SHA-256 sums from the
   release page until signing lands.

## 7. Verification matrix (how each mitigation is proven)

| Vector(s)         | Permanent proof                   | Command / location                                                                                              |
| ----------------- | --------------------------------- | --------------------------------------------------------------------------------------------------------------- |
| V1, V2            | unit tests on guards              | `bindings/rdm-wasm` + `crates/rdm-api` test suites (import guards, malformed-payload faults)                    |
| V3                | desktop command test              | `apps/desktop` integration tests: 10 MB binary response without JSON string copy (M18.10 DoD)                   |
| V5                | capabilities allowlist test       | `apps/desktop` test enumerating `capabilities/*.json` against the allowlist (M18.12 DoD)                        |
| V6                | egress lint + negative test       | `apps/web/scripts/egress-lint.mjs` failing on an injected `https://cdn.example.com` URL (M18.13 DoD)            |
| V7                | zero-egress namespace run         | CI job wrapping the full workflow with `strace -f -e trace=connect` (M18.32 DoD)                                |
| V8                | kill-during-save test             | `crates/rdm-desktop-core` crash-safe save suite: SIGKILL mid-save never corrupts the target (M18.15 DoD)        |
| V9, V10, V11, V12 | vault known-answer + tamper tests | `crates/rdm-vault` FX-CRYPTO-VECTORS suite (M18.20/24 DoD)                                                      |
| V13               | CI artifacts                      | tag build publishes SBOM + SHA-256 sums + attestation (M18.28)                                                  |
| V16, V17          | G11 + large-model tests           | golden harness job (M18.07) + `crates/rdm-solver` 100 k-DOF test/bench (M18.08) + cancel-latency tests (M18.05) |
| V15               | G10 at close                      | `cargo deny check` + `pnpm audit --prod`                                                                        |

Any new M18 session that adds a network-adjacent, storage, export or
share behaviour **must** extend this table (G7 rule, `docs/ROADMAP.md` §2)
in the same session.
