# ADR 0004 — Tauri v2 desktop companion: the same engine natively, zero egress by construction

- **Status:** accepted (M18.01, session 2026-11-30)
- **Deciders:** rdm-studio autonomous engineering session
- **Related:** `docs/ROADMAP.md` §1 P3/P4 + §2 G7/G11, `docs/security/threat-model.md`, `docs/adr/0003-engine-handle.md`, `docs/roadmap/M18.md`, `bindings/rdm-wasm/src/lib.rs`, `apps/web/src/wasmBridge/workerClient.ts`

## Context

The product promises **P3 (confidentialité stricte — 0 bytes cloud)** and
**P4 (desktop companion)** constrain the architecture together. Today the
whole engine crosses one bridge: `bindings/rdm-wasm` receives project JSON
strings and answers with `serde_wasm_bindgen` values from the Web Worker.
That bridge is bound by the wasm32 memory ceiling (4 GiB, i.e. models far
below the 100 k-DOF target of M18.08) and by faer compiled without
parallelism (`default-features = false` — `rayon`/`spindle` have no wasm32
backend, AGENTS.md §2.4). The web UI, the worker protocol
(`apps/web/src/wasmBridge/fea.worker.ts` + `workerClient.ts`) and the
`ENGINE_CALL` generic lane are stable and locked by E2E selectors and
telemetry contracts (M13–M16).

A desktop build must reuse *the same* Rust engine and *the same* UI, add
multi-threaded numerics and encrypted files at rest, and **prove** the
absence of network egress (G7, M18.32) rather than promise it.

## Decision

1. **One engine crate, two thin shells.** Every pure-Rust endpoint moves
   out of `bindings/rdm-wasm/src/lib.rs` into `crates/rdm-api`, one module
   per domain (M18.02). The wasm crate keeps only `#[wasm_bindgen]`
   wrappers (M18.02: `lib.rs` < 600 lines); the Tauri shell registers one
   `#[tauri::command]` per `rdm-api` endpoint (M18.10). Typed serde
   input/output structs per endpoint with JSON adapters kept for wasm are
   the stable contract (M18.03); golden JSON snapshots (insta) pin the
   wire format so the web build cannot drift when the desktop shell lands.
2. **Parallelism is compile-time scoped to native.** `faer` gains its
   `rayon` feature strictly under
   `[target.'cfg(not(target_arch = "wasm32"))'.dependencies]` in
   `crates/rdm-solver/Cargo.toml` (M18.04). The wasm32 build never sees
   the feature: size and behaviour are verified unchanged before/after.
3. **Long solvers become cooperative.** `ProgressSink` and `CancelToken`
   traits (M18.05) are polled by pushover, modal, buckling and per-case
   static loops with < 100 ms cancel latency tests — they feed both the
   web `DYN_PROGRESS`-style progress and the desktop `Channel`/`cancel`
   command (M18.10).
4. **The UI talks to an engine abstraction, not to a worker.**
   `EngineTransport` (TS interface, M18.06) is implemented by
   `WasmWorkerTransport` (web) and `TauriTransport` (desktop, M18.11,
   runtime-detected with wasm fallback). Every engine call site goes
   through the transport; unit tests use an in-memory mock.
5. **Cross-target truth is a gate, not a hope.** The G11 golden harness
   (M18.07) solves a fixed golden set natively and in wasm (Node) and
   compares to 1e-9 relative; a CI job fails the milestone close if they
   drift. Native budgets of ROADMAP §3 are enforced by tests and benches
   (M18.08: 100 k-DOF static).
6. **The desktop shell denies itself capabilities by default.** Tauri v2
   with `frontendDist = apps/web/dist`: capability files carry the minimal
   allowlist (dialogs, user-scoped fs, **no http, no shell, no global fs
   glob**), a test enumerates the capability files and fails on any plugin
   off the allowlist (M18.12); a strict CSP (`connect-src ipc:
   http://ipc.localhost`, no remote origins) and a build-time egress lint
   over `dist` with a negative injected-URL test (M18.13, extended to
   bundled fonts in M18.37).
7. **Files are written crash-safe; secrets never idle in memory.** Saves
   go to temp → fsync → atomic rename with N rotating backups in app data
   and a recovery dialog (M18.15); project encryption at rest (`.rdmx`,
   Argon2id + XChaCha20-Poly1305, header as AAD) arrives with
   `crates/rdm-vault` (M18.19–M18.23).
8. **Distribution is air-gap-first.** Updates default **OFF** and are only
   signed-manifest driven; offline "import update bundle" verifies the
   signature for air-gapped sites (M18.24); installers for the three OSes
   ship with SBOM + SHA-256 sums (M18.25–M18.28); the desktop zero-egress
   proof runs the full workflow under a no-network namespace counting
   `connect` syscalls (M18.32).

## Consequences

- The web app is unaffected by construction: it consumes the same
  `rdm-api` endpoints through the same JSON adapters, and the G11 job plus
  the insta golden parity tests fail loudly on drift.
- Desktop rendering inherits per-OS webview differences (WebView2,
  WKWebView, WebKitGTK); M18.34 measures and mitigates them, and the
  WebGL graceful fallback of AGENTS.md §2.4 stays mandatory.
- Owner-provided signing material (Apple Developer ID + notarization,
  Windows certificate) remains external; without it M18.25/26 deliver
  unsigned artifacts and a documented signing procedure (M18 header,
  Fixtures needed).
- The version bump to `2.11.0` happens only at M18.42 close; every
  intermediate session keeps the workspace at `2.7.0` and leaves the tree
  dirty for the `ship.toml` packaging flow (AGENTS.md §5–§6).

## Threat-model linkage

Each desktop risk above has a row in `docs/security/threat-model.md`
(assets, webview ↔ Rust trust boundary, attack vectors) with its
mitigation mapped to the implementing M18 task — M18.01 ships that
document together with this ADR.
