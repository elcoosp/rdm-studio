# rdm-wasm — WASM facade of the studio core

Worker-facing bindings (ARCHITECTURE.md §5). The main thread never touches
WASM; `apps/web/src/wasmBridge/fea.worker.ts` imports the generated package
(`apps/web/src/wasm-pkg/`, produced by `pnpm build:wasm`).

Build: `pnpm build:wasm` (== `wasm-pack build bindings/rdm-wasm --target web
--out-dir ../../apps/web/src/wasm-pkg`).

---

## Worker/crypto contract (M16.13 – M16.44 session)

### Time-history dynamics (M16.13–M16.14)

Long Newmark runs use the **chunked polling** pattern — the same
object-handle style as the existing `ModelSession` live lane:

1. Worker receives `DYN_TIME_HISTORY { token, requestJson }` and builds
   `new DynamicsJob(requestJson)` (validation happens here; faults throw).
2. Worker loops:
   - `const status = job.poll()` → advances one window (default 250 steps,
     `window_steps` overrides) and returns
     `{kind: "progress" | "done" | "fault" | "cancelled", step, total_steps, result?}`.
   - After EVERY poll: `postMessage({type: "DYN_PROGRESS", token, step: status.step, total_steps: status.total_steps})`
     so the main thread renders live progress.
   - Between polls: `await new Promise(r => setTimeout(r, 0))` — yields the
     worker event loop so a queued `CANCEL_DYN { token }` message can be
     dispatched; the handler then calls `job.cancel()` (idempotent), stops
     polling and posts `DYN_CANCELLED { token }`.
   - On `kind === "done"`: `postMessage({type: "DYN_RESULT", token, report: status.result})`.
   - On `kind === "fault"`: `postMessage({type: "DYN_FAULT", token, fault: {kind: "time_history", message: status.message}})`.
3. `job.isFinished` is `true` once a done/fault/cancelled status was
   returned; polling a finished job throws.

Request JSON (`DynTimeHistoryRequest`):

```jsonc
{
  "problem": {
    // DynProblemSpec (rdm-dyn validated)
    "ndof": 4,
    "stiffness": [{ "row": 0, "col": 0, "val": 5.0e6 }],
    "mass_diag": [1.0, 1000.0],
    "damping": { "alpha": 1.0, "beta": 0.002 }, // or null
    "newmark": { "beta": 0.25, "gamma": 0.5 }, // or omitted
    "probe_dofs": [1, 2, 3],
    "support_dofs": [0],
    "incidence": null,
    "n_steps": 4000,
    "dt": 0.005,
  },
  "excitation": { "kind": "base", "ground_accel": [/* n_steps+1 samples, m/s² */] },
  //   or {"kind": "forces", "forces": [[/* ndof */], ...]  (n_steps+1 rows, N)}
  "window_steps": 250, // optional
  "initial": { "displacement": [], "velocity": [] }, // optional, free DOFs
}
```

`DynamicsResult` (`results_version: 1`): `dt`, `n_steps`, `probe_dofs`,
`support_dofs`, `displacement_envelope` / `velocity_envelope` /
`acceleration_envelope` / `absolute_acceleration_envelope` /
`reaction_envelope` (each `{min: number[], max: number[]}` per column),
`probe_displacement` / `probe_velocity` / `probe_acceleration` /
`probe_absolute_acceleration` (row-major `(n_steps+1) × n_probes`),
`reactions` (row-major `(n_steps+1) × n_supports`, empty without supports).
Storage is `O((probes + supports) × steps)` — **no full-field history**;
the transient per-window buffer is `O(free × window_steps)`. Drift and
member-force envelopes are NOT part of v1 (rdm-dyn has no storey geometry;
they stay with the static-lens solver). Chunked restarts re-derive the
boundary acceleration from equilibrium: windowed == one-shot within fp
round-off (≤ 3e-16 m over a 4 000-step, 16-window run).

### Model hash (M16.44)

`model_hash(project_json) -> string` returns the canonical SHA-256 hex —
the exact value `project_fingerprint` prints on the A4 sheet. Review
events (`apps/web/src/lib/review.ts`, M16.41/44) bind their `modelHash`
field to it and `verifyBinding(events, hash)` diffs event ids
(`{added, removed}`) when the model changed.

### Crypto (M16.37–M16.39, pure TS — no WASM)

`apps/web/src/lib/cryptoShare.ts`: `RDMC1` link container
(`#k=<key>&e=<blob>`, AES-256-GCM, deflate-raw primary / raw fallback),
`RDMS1` `.rdmshare` file container (PBKDF2-SHA-256 310k passphrase KDF —
Argon2id note inside). Format layouts and the recorded known-answer
vectors: `docs/fixtures/FX-CRYPTO-VECTORS.md`.

---

## Exported API surface (UI agent reference)

### Dynamics (`src/dynamics.rs`)

| Signature                                                                             | Notes                                                                   |
| ------------------------------------------------------------------------------------- | ----------------------------------------------------------------------- |
| `new DynamicsJob(request_json: string) -> DynamicsJob`                                | throws `JsError` on invalid request                                     |
| `DynamicsJob.poll() -> {kind, step, total_steps, result?, message?}`                  | advances one window                                                     |
| `DynamicsJob.cancel()`                                                                | idempotent; next poll → `cancelled`                                     |
| `DynamicsJob.isFinished -> boolean`                                                   | getter                                                                  |
| `dyn_solve_time_history(request_json: string) -> result`                              | one-shot blocking run                                                   |
| `dyn_import_record(text: string, format: string) -> record`                           | `format`: `"csv" \| "peer_at2" \| "esm" \| ""` (auto)                   |
| `dyn_process_record(text: string, format: string, options_json: string) -> processed` | options_json `""` = defaults (baseline order, `scale_to_pga`, spectrum) |
| `dyn_synthesize_record(spec_json: string) -> {record, acceptance}`                    | `{ground, ag_m_s2, xi, seed, ...overrides}`                             |
| `dyn_record_set_compliance(request_json: string) -> report`                           | `{name, records: [{text, format?}], ground, ag_m_s2, xi}`               |
| `model_hash(project_json: string) -> string`                                          | SHA-256 hex, M16.44                                                     |

All `record` / `processed` / `acceptance` / `report` payloads are the
serde shapes of `rdm-dyn` (`AccelerationRecord`, `ProcessedRecord`,
`AcceptanceReport`, `SpectrumComplianceReport`).

### Footings (`src/footings.rs`, M16.19–M16.20 glue)

| Signature                                                                       | Notes                                                                                                                                              |
| ------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------- |
| `design_footing(reactions_json: string, options_json: string) -> FootingDesign` | reactions rows: `{name, kind?, n_kn, vx_kn, vy_kn, my_knm, mz_knm}`; mapping N→v, Vx→hx, Vy→hy, My→mx, Mz→my; options = `FootingInput` minus loads |

### Pre-existing surface

`solve`, `modal_analysis`, `build_combinations_v2_json`, `catalog_*`,
`compute_envelopes_json`, `member_calc_trace`, `project_fingerprint`,
`import_cad/dxf/bim`, `seismic_*`, `pushover_analysis_json`,
`buckling_analysis_json`, `optimize_sections_json`,
`generate_climatic/env_loads_json`, `solve_surface_json`,
`solve_fem2d_json`, `storey_drift_json`, `influence_line_json`,
`moving_load_*`, `pattern_loads_*`, `multi_material_check_json`,
`ec3_connection_check`, `export_bim/import_bim`, `run_validation_suite`,
`validate_model_issues`, `migrate_project_json`,
`generate_parametric_structure`, `custom_section_preview`,
`compute_composite_section`, `section_stress_grid`, `beam_span_forces`,
`auto_buckling_lengths_json` — unchanged; see `src/lib.rs`.

### Zero-copy buffers

`buffers.rs` exposes `Float64View::view()` for flat `Vec<f64>` stores
(Three.js / uPlot); the dynamics result uses serde arrays (probe rows are
small enough to copy into transferable `ArrayBuffer`s in the worker).
