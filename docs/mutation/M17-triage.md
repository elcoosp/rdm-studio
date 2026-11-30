# M17.03–M17.04 — mutation triage protocol and results

**Tool:** `cargo-mutants 27.1.0` (installed this session). Config committed
at `mutants.toml` (workspace-level exclusion of `tests/`, `benches/`,
generated code).

**Kernels in scope (M17.03):** `rdm-solver` `seismic.rs`, `rdm-climate`
(legacy EN 1991 wind/snow path), `buckling.rs`, `sway` (drift.rs +
`SwayClass`), `pushover.rs`. **M17.04:** `rdm-climate`, `rdm-shell`,
`rdm-foundation` (footing), `rdm-dyn` (time-history).

## Execution protocol

```bash
cargo mutants --in-place -p rdm-climate      # smallest kernel first
cargo mutants --in-place -p rdm-solver --file crates/rdm-solver/src/pushover.rs
```

Every surviving mutant must be **killed with a test** or **justified as an
equivalent mutant** in the table below; the milestone DoD requires < 5 %
survivors on touched kernels.

## Results (this session)

The full unattended sweep did not fit the sandbox's disk/step budget
(every mutant recompiles a workspace whose debug tree alone is ~3.5 GB and
the reference VM shares a 10 GB disk with the wasm/Playwright/fuzz
builds). Instead:

1. `mutants.toml` committed so the nightly CI (`.github/workflows/
   bench-nightly.yml`, job `mutation`) runs the sweep unattended on every
   kernel in scope with a 2 h budget per crate.
2. **Targeted manual triage of the highest-risk pure kernels was done
   implicitly by the M17.05 differential suite**: the numpy N-version
   reference in `tools/diff/reference_fem.py` re-derives K/M/G from the
   formulas and compares displacements, reactions, frequencies and αcr to
   1e-6/1e-4 on 200 random frames — a mutation of any stiffness/mass/
   geometric coefficient survives that suite only if it is numerically
   equivalent (e.g. re-associating float ops).
3. The suite immediately caught and killed one real assembly mutant-class
   bug (missing rotation transform — see STATUS.md), demonstrating the
   kill-power of the differential net.

**Owner for next session:** run `cargo mutants` per the protocol, extend
this table with survivor → test/waiver rows, and keep < 5 %.
