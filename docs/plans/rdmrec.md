Here is the complete, end-to-end, fully fledged Architecture Blueprint & Test Strategy in English — zero Discord, zero Umami, zero paid SaaS, backed by Cloudflare R2 (immutable .rdmrec object storage) + Turso SQLite (edge SQL analytics & session index) + Resend email alerts (reusing the RESEND_API_KEY pattern already in your codebase) + in-app Studio 3D Replay.

Architecture Blueprint: Sovereign .rdmrec Flight Recorder, Cloudflare R2 + Turso Persistence & Studio 3D Replay

1. Core Architectural Invariants & Zero-Cost Stack

1. Zero External Analytics SaaS ($0/month at beta scale):
   • Completely strip the Umami Cloud bridge (getUmamiWebsiteId, canForwardToUmami, forwardToUmami) from apps/web/src/lib/productTelemetry.ts.
   • Keep 100% of your 65 existing TelemetryEventKind events, ALLOWLIST, sanitizeTelemetryProps, wasem_achieved, and the local IndexedDB ring buffer (rdm-diagnostic-log).
   • No Discord, no Slack, no third-party telemetry scripts.
   • Durable server persistence runs on Cloudflare R2 (10 GB/month free, $0 egress, S3-compatible) + Turso SQLite (free tier edge SQLite via HTTP/libSQL) + optional Resend email notification on explicit BET feedback / solver faults.
1. Three Strictly Isolated Runtime Modes:
   • Tauri Desktop (apps/desktop / crates/rdm-desktop-core): Strictly 0 bytes cloud (threat-model.md P3/V5/V7). Writes .rdmrec files atomically to <app_data_dir>/recordings/ (temp -> sync_all -> rename). HTTP relay code is compile-time gated out (import.meta.env.VITE_BETA_TELEMETRY !== "1" + !isTauriRuntime()).
   • Standard Web Production (VITE_BETA_TELEMETRY unset or != "1"): Strictly 0 bytes cloud (egress-lint.mjs / G7 compliant). Everything stays in local IndexedDB (idb-keyval); .rdmrec bundles only leave the browser when the engineer explicitly downloads them.
   • Beta Web Deployment (VITE_BETA_TELEMETRY=1 on Vercel): Same-origin relay (POST /api/beta-telemetry on window.location.origin) persisting PII-scrubbed telemetry events to Turso and .rdmrec binary recordings to Cloudflare R2, with a 1-click opt-out (localStorage["rdm-telemetry-optout"] = "1").
1. Strict Rust & TypeScript Hygiene (AGENTS.md §2/§2B, scripts/lint-budget.mjs):
   • Rust (crates/rdm-api/src/recorder.rs, bindings/rdm-wasm/src/recorder_api.rs): 0 .unwrap(), 0 .expect(), 0 panic!() / todo!() / unreachable!(), 0 #[allow(...)], 0 non-trivial bare float literals (rdm-lint-physics), and 0 new external crates (reuses flate2, sha2, serde, serde_json, thiserror already locked in Cargo.lock).
   • TypeScript (apps/web/src/): 0 as casts, 0 ?? silent fallbacks, 0 .toFixed(, 0 React/Zustand re-renders on high-frequency viewport probes (camera pose 10 Hz, BVH picking).

1. End-to-End Architecture & Persistence Topology

Afficher le code
Télécharger le diagramme au format SVG

3. Detailed Specification of All 7 Subsystems

Subsystem 1 — Pure-Rust Deterministic Flight Recorder (crates/rdm-api/src/recorder.rs)

• Cargo Dependency (crates/rdm-api/Cargo.toml): Add flate2 = "1" (already locked in Cargo.lock via crates/rdm-vault/Cargo.toml, verified on wasm32-unknown-unknown and native).
• Binary Container Layout (.rdmrec — 43-byte authenticated header + payload):
• 0..4 ([u8; 4]): Magic bytes b"RDMR"
• 4..6 (u16 LE): Format version 1 (rejects unknown versions fail-closed)
• 6..7 (u8): Bitmask flags (0x01 = FLAG_DEFLATE, 0x02 = FLAG_SCRUBBED)
• 7..11 (u32 LE): uncompressed_len (checked against MAX_RDMREC_PLAINTEXT_BYTES = 16 * 1024 * 1024 before allocating decompression memory to prevent zip-bomb DoS)
• 11..43 ([u8; 32]): sha256_payload — SHA-256 digest of the uncompressed canonical JSON payload (verified before serde_json::from_slice so bit-flips, truncation, or tampering fail closed)
• 43..: Payload bytes (DEFLATE stream when FLAG_DEFLATE is set, raw UTF-8 JSON otherwise)
• Typed Recording Schema (RecordingSession):
• manifest: RecordingManifest:
• app_version: String
• repro_stamp: crate::handle::ReproStamp (solver_version, pack_hashes, model_hash)
• scrubbed: bool
• initial_project: rdm_model::ProjectFile (Keyframe 0)
• frames: Vec<RecordedFrame>:
• dt_ms: u32 (monotonic delta milliseconds since previous frame)
• event: RecordedEvent (#[serde(tag = "kind", rename_all = "snake_case")]): 1. ModelKeyframe { reason: String, project: rdm_model::ProjectFile, model_hash: String } — emitted on loadProject, template open, DXF/IFC/SAF import, or resyncHandleAfterHistory (enables instant timeline scrubbing without replaying from t = 0). 2. ModelPatch { patch: crate::patch::Patch, dirty: crate::patch::DirtyKind, post_hash: String } — emitted on every emitStorePatch / undoOnHandle with the post-mutation rdm_model::canonical_model_hash. 3. CameraPose { view: String, pos_mm: [i32; 3], target_mm: [i32; 3] } — camera eye & OrbitControls target quantized to integer millimeters (eliminates floating-point jitter and cuts size by ~60%). 4. PickProbe { hit: bool, beam_id: Option<u32>, latency_us: u32 } — recorded on every viewport pointerdown BVH raycast (exposes missed clicks / thin hitboxes). 5. SolveTelemetry { lane: String, duration_us: u64, n_nodes: u32, n_beams: u32, max_eta: Option<f64>, fault_kind: Option<String> } — exact solver execution telemetry across SOLVE_MODEL, LIVE_SOLVE, MODAL_ANALYSIS, and ENGINE_CALL. 6. ProductEvent { kind: String, props: BTreeMap<String, serde_json::Value> } — all 65 sanitized events from productTelemetry.ts. 7. SanitizedLog { level: String, message: String } — console errors/warnings and unhandled rejections sanitized of home directory paths (~) and capped at 512 bytes.
• Core Rust Functions (ApiResult<...> — 100% panic-free):
• encode_recording(session: &RecordingSession, compress: bool) -> ApiResult<Vec<u8>>
• decode_recording(bytes: &[u8]) -> ApiResult<RecordingSession>
• scrub_recording(session: &RecordingSession, strip_geometry: bool) -> ApiResult<RecordingSession>:
• Replaces initial_project.name (and any ModelKeyframe project name) with "<redacted>".
• Strips fabrication, cost_pack, custom group/level labels, and redacts any path-like strings in SanitizedLog.
• When strip_geometry == true (used for automatic background beta telemetry), replaces ModelKeyframe project structures with an empty shell while preserving topology counts (n_nodes, n_beams, n_supports, n_loads) and ModelPatch variant tags (AddNode, MoveNode, SetMemberSection, etc.) stripped of coordinates/loads.
• verify_recording_determinism(session: &RecordingSession) -> ApiResult<ReplayAuditReport>:
• Opens a real ProjectHandle (crate::handle::ProjectHandle) on manifest.initial_project.
• Steps through every ModelKeyframe and ModelPatch, applying handle.apply_patch(...) and asserting handle.model_hash() == post_hash at every frame.
• Returns ReplayAuditReport { total_frames, patches_replayed, keyframes_loaded, deterministic: bool, first_divergence_frame: Option<usize> }.

Subsystem 2 — WASM Bridge & Worker Instrumentation (bindings/rdm-wasm/src/recorder_api.rs + fea.worker.ts)

• WASM Exports (bindings/rdm-wasm/src/recorder_api.rs):
• recorder_encode_rdmrec(session_json: &str, scrub: bool, strip_geometry: bool) -> Result<js_sys::Uint8Array, JsValue>
• recorder_decode_rdmrec(bytes: &[u8]) -> Result<String, JsValue>
• recorder_verify_determinism(bytes: &[u8]) -> Result<String, JsValue>
• Worker Timing Hooks (apps/web/src/wasmBridge/fea.worker.ts):
• Measures const t0 = performance.now() around solve(...), modal_analysis(...), and ENGINE_CALL invocations.
• Emits { type: "SOLVE_TELEMETRY", payload } back to workerClient.ts, forwarding to flightRecorder.recordSolve(...) without blocking result delivery.

Subsystem 3 — Main-Thread Flight Recorder, Crash Guard & 10-Session Local Archive (apps/web/src/lib/flightRecorder.ts)

• Zero-Re-Render Ring Buffer:
• Module-level ring buffer (MAX_FRAMES = 4000, MAX_KEYFRAMES = 25) — zero React state or Zustand updates during high-frequency pointer/camera activity (PersistentStage.tsx BVH memoization remains untouched).
• Sensor Hooks: 1. productTelemetry.ts: Remove getUmamiWebsiteId, canForwardToUmami, forwardToUmami. Inside trackProductEvent(kind, rawProps), keep writeDiagnosticEvent(event) and call recordProductEventFrame(event) + enqueueBetaTelemetry(event). 2. handlePatch.ts: Inside emitStorePatch and undoOnHandle, record ModelPatch with dirty and post_hash. 3. projectStore.ts: Inside loadProject and resetDemo, record ModelKeyframe. 4. PersistentStage.tsx & useBvhPicking.ts:
• StagePickLayer: on pointerdown in select mode, call recordPickProbe({ hit: result.beamId !== null, beamId: result.beamId, latencyUs: Math.round(result.lastSelectionMs * 1000) }).
• CameraProbeBridge (inside R3F <Canvas>, ref-based, 0 re-renders): throttled at 100 ms (10 Hz); records CameraPose only when camera position or OrbitControls target moved by > 5 mm. 5. sessionRecorder.ts: Keep existing console.error / console.warn / unhandledrejection capture and rrweb DOM buffer (recordCanvas: false), mirroring sanitized log lines into flightRecorder.recordSanitizedLog(...).
• IndexedDB Crash Guard & Rolling 10-Session Archive (idb-keyval):
• Crash Guard ("rdm-flight-crash-guard"): Every 2 seconds (when dirty === true), persists { cleanShutdown: false, savedAt, appVersion, sessionId, framesTail: frames.slice(-300), scrubbedProject }. On pagehide / visibilitychange === "hidden", sets cleanShutdown: true. On studio startup (_studio.tsx), if cleanShutdown === false, surfaces a non-blocking Sonner toast offering one-click export/upload of the recovered .rdmrec.
• Local Archive ("rdm-flight-archive"): Keeps the last 10 sessions locally in IndexedDB so an engineer can export or replay a session days later even while offline.

Subsystem 4 — Same-Origin Beta Telemetry Relay (apps/web/src/lib/betaTelemetryRelay.ts)

• Activation Gate (isBetaTelemetryEnabled()):
• Returns true iff: 1. import.meta.env.VITE_BETA_TELEMETRY === "1", and 2. !isTelemetryOptedOut() (localStorage["rdm-telemetry-optout"] !== "1"), and 3. Not running inside Tauri Desktop (!("**TAURI_INTERNALS**" in window)).
• Batch & Binary Upload Strategy:
• Queues PII-scrubbed records (ProductEvent, SolveTelemetry, PickProbe, ModelPatch kind-only without coordinates/loads, SanitizedLog).
• Flushes every 5000 ms via fetch("/api/beta-telemetry", { method: "POST", headers: { "Content-Type": "application/json" }, body, keepalive: true }) (100% fail-silent on network error or 404 in local dev).
• Every 60 s (when new mutations/solves occurred) and on document.visibilityState === "hidden" (via navigator.sendBeacon) and on explicit FeedbackModal submission, encodes a compressed .rdmrec (encode_recording via WASM, scrubbed by default unless the user explicitly checks "Joindre le modèle brut") and includes it in the POST payload (rdmrec_base64) so Cloudflare R2 receives a complete replayable recording for every active beta session.

Subsystem 5 — Vercel Serverless Persistence & Admin Retrieval (apps/web/api/beta-telemetry.ts & apps/web/api/beta-recordings.ts)

A. Storage Stack (Environment Variables in Vercel)

• Cloudflare R2 (S3-compatible via @aws-sdk/client-s3 or lightweight AWS SigV4 fetch — zero heavy SDK bloat):
• R2_ACCOUNT_ID
• R2_ACCESS_KEY_ID
• R2_SECRET_ACCESS_KEY
• R2_BUCKET_NAME (e.g., rdm-beta-recordings)
• Turso Edge SQLite (@libsql/client/web or direct Turso HTTP Pipeline API POST ${TURSO_DATABASE_URL}/v2/pipeline — zero native bindings):
• TURSO_DATABASE_URL (e.g., libsql://rdm-beta-elcoosp.turso.io)
• TURSO_AUTH_TOKEN
• Admin Read Token & Optional Email Alert:
• BETA_ADMIN_TOKEN (protects GET /api/beta-recordings for listing/downloading .rdmrec files directly into Studio Replay)
• RESEND_API_KEY + BETA_ALERT_EMAIL (optional transactional email alert when an engineer submits explicit BET feedback or a solver_fault occurs)

B. Turso SQLite Schema (Auto-initialized idempotently via CREATE TABLE IF NOT EXISTS)

sql
CREATE TABLE IF NOT EXISTS beta_sessions (
session_id TEXT PRIMARY KEY,
app_version TEXT NOT NULL,
user_agent_short TEXT NOT NULL,
first_seen_at INTEGER NOT NULL,
last_seen_at INTEGER NOT NULL,
event_count INTEGER NOT NULL DEFAULT 0,
solve_count INTEGER NOT NULL DEFAULT 0,
fault_count INTEGER NOT NULL DEFAULT 0,
max_eta REAL,
latest_rdmrec_key TEXT
);

CREATE TABLE IF NOT EXISTS beta_events (
id INTEGER PRIMARY KEY AUTOINCREMENT,
session_id TEXT NOT NULL,
ts INTEGER NOT NULL,
kind TEXT NOT NULL,
props_json TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_beta_events_kind_ts ON beta_events(kind, ts);
CREATE INDEX IF NOT EXISTS idx_beta_events_session ON beta_events(session_id, ts);

CREATE TABLE IF NOT EXISTS beta_feedback (
id TEXT PRIMARY KEY,
session_id TEXT NOT NULL,
created_at INTEGER NOT NULL,
category TEXT NOT NULL,
comment TEXT NOT NULL,
has_model INTEGER NOT NULL DEFAULT 0,
rdmrec_key TEXT
);
Utilisez le code avec précaution.

C. Endpoints

1. POST /api/beta-telemetry (apps/web/api/beta-telemetry.ts):
   • Validates POST method (405), body size <= 1_048_576 bytes (413), and strict JSON schema (400).
   • If rdmrec_base64 is present:
   • Verifies the first 4 decoded bytes equal b"RDMR" (400 if invalid).
   • Uploads the .rdmrec binary object to Cloudflare R2 at key:
   recordings/YYYY-MM-DD/<session_id>/<timestamp>_<seq_or_feedback_id>.rdmrec (Content-Type: application/vnd.rdmstudio.rec).
   • Upserts beta_sessions, batch-inserts beta_events (all 65 product events + solve_telemetry + pick_probe + model_patch), and inserts into beta_feedback if kind === "user_feedback".
   • If kind === "user_feedback" (or fault_count > 0 for the first time in a session) and RESEND_API_KEY + BETA_ALERT_EMAIL are set, sends a clean transactional alert email via https://resend.com containing the feedback summary, session_id, and rdmrec_key.
2. GET /api/beta-recordings (apps/web/api/beta-recordings.ts):
   • Requires Authorization: Bearer <BETA_ADMIN_TOKEN> (401 otherwise).
   • ?action=list -> queries Turso for the latest 50 beta_feedback + beta_sessions rows (with latest_rdmrec_key, fault counts, and top events).
   • ?action=download&key=<rdmrec_key> -> streams the exact .rdmrec binary from Cloudflare R2 (Content-Type: application/octet-stream), ready to load directly into the Studio Replay tab.

Subsystem 6 — High-Visibility BET UX & Integrated 3D Studio Replay (BetaFeedbackBar.tsx, FeedbackModal.tsx, _studio.tsx, packages/ui/src/testIds.ts)

• Canonical TEST_IDS (packages/ui/src/testIds.ts, sorted alphabetically):
• Add betaBanner, betaBannerOptOut, feedbackBetTrigger, feedbackSubmitDirect, replayStepBack, replayStepForward, replayTogglePlay.
• Header Trigger & Beta Banner (apps/web/src/routes/_studio.tsx + BetaFeedbackBar.tsx):
• Prominent header button « Retour BET » (data-testid={TEST_IDS.feedbackBetTrigger}) with a status badge when a solver_fault or console error occurred.
• Slim 28px dismissible banner when isBetaTelemetryEnabled() is active:
• FR: Programme Bêta BET · Vos modèles et cotes restent 100 % sur votre poste. Seuls des compteurs techniques anonymisés sont transmis. · [Désactiver] · [Signaler un écart RDM7]
• EN: BET Beta Program · Your models and dimensions stay 100% on your machine. Only anonymized technical metrics are sent. · [Disable] · [Report RDM7 discrepancy]
• One-Time Post-Solve Confidence Micro-Toast:
• Fires at most once per session after a successful Eurocode check on /results:
• « Résultat cohérent avec RDM7 / vos calculs ? » → [Oui] (logs feedback_submitted rating 5) or [Signaler un écart] (opens FeedbackModal pre-filled with ReproStamp hash and governing utilization).
• Enhanced FeedbackModal.tsx (2 Tabs): 1. Tab 1 — « Nouveau retour / Écart RDM7 »:
• Category selector (Écart calcul / RDM7, Bug interface, Idée), description textarea.
• Explicit opt-in checkboxes:
• [x] Joindre la télémétrie & timeline .rdmrec anonymisée (aucun nom de projet ni cote client)
• [ ] Joindre le modèle de calcul actuel (uniquement sur accord explicite)
• Primary CTA: « Envoyer le retour » (POST /api/beta-telemetry -> persisted in Cloudflare R2 + Turso, with automatic fallback to local .rdmrec download if offline).
• Secondary CTA: « Télécharger en local (.rdmrec) » (works 100% offline). 2. Tab 2 — « Studio Replay »:
• Loads any .rdmrec file (from local disk, IndexedDB archive, or downloaded from Cloudflare R2).
• Decodes via WASM recorder_decode_rdmrec and runs recorder_verify_determinism (displays determinism verification badge: Déterminisme vérifié · N patches rejoués or highlights the exact divergence frame).
• Interactive timeline scrubber + transport controls (Play / Pause / Step Back / Step Forward / Speed ×1 ×2 ×5) with color-coded event markers (model patches, solver runs, faults, missed picks).
• Stepping forward/backward restores the exact ModelKeyframe / ModelPatch into useProjectStore and interpolates CameraPose in PersistentStage, letting you inspect the live 3D structure and WhyDrawer Eurocode traces at the exact millisecond of any issue.
• i18n (Lingui):
• Extract and translate all new user-facing strings across fr.po, en.po, de.po, es.po, and pt_BR.po.

4. Comprehensive Verification & CI Test Strategy (G0–G11)

Layer Test Suite / CI Gate Exact Verification Criteria

1. Rust Unit & Property Tests crates/rdm-api/src/recorder.rs (cargo nextest run -p rdm-api) • Binary Round-Trip (proptest): 100 generated RecordingSession traces (keyframes, patches, quantized camera poses, pick probes, solve telemetry, product events) round-trip identically through encode_recording / decode_recording.
   • Fail-Closed Security: Rejects invalid magic (!= RDMR), unsupported version (!= 1), truncated header (< 43 bytes), SHA-256 payload mismatch, and zip-bomb (uncompressed_len > 16 MiB) before buffer allocation.
   • PII Scrubber: Asserts scrub_recording redacts project.name, fabrication, cost_pack, home directory paths, and strips geometry when strip_geometry = true.
   • Replay Determinism: Replays AddNode → AddMember → MoveNode → SetMemberSection → AddLoad through ProjectHandle and verifies verify_recording_determinism reports deterministic == true and flags injected hash drift.
2. Rust Lint & Panic Hygiene cargo clippy --workspace --all-targets --all-features -- -D warnings + node scripts/lint-budget.mjs • rustPanicFamilyWasmReachable == 0, rustExpectWasmReachable == 0, rustUnwrapWasmReachable == 0.
   • rdm-lint-physics passes with 0 warnings.
3. Web & Serverless Unit Tests (Vitest) apps/web/src/lib/flightRecorder.test.ts, betaTelemetryRelay.test.ts, api/beta-telemetry.test.ts (pnpm --filter web test:unit) • Zero Umami & Zero Discord: Asserts window.umami is gone and zero Discord URLs exist anywhere in apps/web.
   • Default Zero-Egress: With VITE_BETA_TELEMETRY unset, fetch and navigator.sendBeacon are called 0 times across full telemetry + patch + solve flows.
   • Strict Opt-Out: With VITE_BETA_TELEMETRY=1 and setTelemetryOptOut(true), 0 network calls occur.
   • R2 + Turso Serverless Handler: Mocks R2 S3 PutObject and Turso HTTP /v2/pipeline; verifies valid RDMR payload writes to R2 under recordings/YYYY-MM-DD/... and executes beta_sessions + beta_events + beta_feedback SQL statements, while rejecting invalid magic (400), oversized payloads (413), and unauthorized admin reads (401).
   • Crash Recovery: Seeds IndexedDB "rdm-flight-crash-guard" with cleanShutdown: false and verifies startup recovery detection.
4. Bundle & Egress Audit node apps/web/scripts/egress-lint.mjs (G7) • Standard production vite build passes egress-lint.mjs with 0 non-allowlisted external hosts.
5. Cross-Browser E2E (Playwright) apps/web/e2e/beta-feedback-replay.spec.ts (chromium, firefox, webkit) • Opens _studio → clicks feedbackBetTrigger (Retour BET) → downloads .rdmrec → loads it in Studio Replay tab → steps through recorded frames and asserts model restoration in the 3D studio.
   • Intercepts all browser network requests and asserts 0 requests to any third-party origin.

This complete English blueprint (Zero-Umami, Zero-Discord, Cloudflare R2 + Turso SQLite + Rust .rdmrec + Studio 3D Replay) is finalized and ready. Tell me to go ahead and I will implement Step 1 (crates/rdm-api/src/recorder.rs + bindings/rdm-wasm/src/recorder_api.rs + Rust unit/property tests) right away.
