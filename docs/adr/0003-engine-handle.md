# ADR 0003 — Engine handle: keep the JSON boundary until M19, with measured numbers

- **Status:** accepted (M17.13, session 2026-11-30)
- **Deciders:** rdm-studio autonomous engineering session
- **Related:** `docs/ROADMAP.md` M19 (engine handle), `bindings/rdm-wasm/src/lib.rs`, `crates/rdm-model/benches/json_boundary.rs`

## Context

Every WASM entry point today receives the whole project as a JSON string
(`solve`, `member_calc_trace`, `build_combinations_v2_json`, ...) and
answers with another JSON string or a `serde_wasm_bindgen` value. M19
plans to introduce an **engine handle**: parse once in Rust, keep the
parsed `ProjectFile`/`SolvedModel` on the Rust side of the boundary, and
hand JS an opaque handle so repeated calls stop re-parsing. Before building
that, M17.13 requires the current per-call boundary cost to be *measured*.

## Measurement

`cargo bench -p rdm-model --bench json_boundary` (criterion, this
repository, reference hardware: 8 vCPU x86_64 cloud VM, 16 GB RAM, Rust
1.100.1, release profile — hardware also recorded in
`docs/perf/baseline-M17.md`):

| Boundary operation over a 10 k-member project (16³ lattice = 4 096 nodes / 11 520 beams, canonical JSON ≈ 3.48 MB) | Mean |
| --- | --- |
| `ProjectFile::load_json` (parse) | ≈ 13.9 ms |
| `ProjectFile::to_canonical_json` (serialise) | ≈ 13 ms |
| `serde_json::from_slice::<serde_json::Value>` (the JSON→Value walk that `serde_wasm_bindgen::to_value` performs per call) | ≈ 34 ms |

(Serialized / value-tree figures re-measured in the M17 session after the
M17.05 assembly fix; the parse figure is the stable lower bound — see
`docs/perf/baseline-M17.md` for the exact final numbers.)

Read the numbers with the call pattern in mind: the studio worker calls
`solve` once per edit, but `member_calc_trace`, `validate_model_issues`,
`build_combinations_v2_json`, `project_fingerprint` and the per-case
endpoints each re-parse the **same** project. At 10 k members a
10-call interaction pays ≈ 140 ms of pure re-parsing before any physics.

## Decision

1. **M17 keeps the string-JSON boundary.** No API churn inside the
   hardening milestone; the bridge contracts stay exactly as shipped
   (M13–M16 E2E selectors and telemetry depend on them).
2. **M19 implements the engine handle** (`RdmEngine` in Rust + opaque
   `u32`/`BigInt` handle in JS) with these measured targets:
   - parse-once amortised: `solve` after a warm handle must save the full
     13.9 ms parse on every repeated call;
   - the handle cache must invalidate on any mutation (fingerprint guard,
     reusing `project_fingerprint`'s canonical serialisation);
   - results crossing back stay JSON (report rendering is the slow path,
     not the boundary).
3. **Interim mitigations already in place** stay: the one-entry
   `cached_structure` / `cached_solved_model` parse caches in
   `bindings/rdm-wasm/src/lib.rs` (repeated calls with the *same* payload
   already skip the serde walk), which is why the measured wall-clock
   regression risk of deferring M19 is bounded to first-call-per-payload.

## Consequences

- The 10 ms-order re-parse cost is the documented, accepted floor until
  M19 lands; performance budgets in ROADMAP §3 (10 k-node static ≤ 2 s
  wasm) are not boundary-bound (the solve dominates by ≈ 100×).
- When M19 lands, `crates/rdm-model/benches/json_boundary.rs` stays as the
  before/after evidence; the bench must keep passing with the handle
  present (it measures the underlying serde cost, not the bridge).
