# M17.05–M17.07 — differential testing suite

Random frames are generated **deterministically** by the Rust exporter,
then re-solved by two independent implementations and compared:

1. `cargo run -p rdm-solver --release --bin diff_export -- 200 target/diff-cases`
   — 200 seeded random spatial frames (irregular bay lengths so modal
   degeneracies split), each solved with the RDM solver; writes the
   canonical project JSON plus the expected displacements/reactions
   (1e-6 contract) and frequencies/αcr (1e-4 contract).
2. `python3 tools/diff/diff_static.py --cases-dir target/diff-cases --n 200`
   — numpy N-version reference (tools/diff/reference_fem.py, ported from
   the formulas per ROADMAP §5 N-version rule) + OpenSees via `openseespy`
   (nightly CI image), compared within 1e-6 relative.
3. `python3 tools/diff/diff_eigen.py` — first 5 natural frequencies and
   first 3 buckling factors within 1e-4 relative; OpenSees frequencies
   checked in a 2 % band (lumped vs consistent mass model difference).

`run_diff.sh` chains the three steps. The suite runs in nightly CI and
before every kernel-affecting release.

**M17.07 shells:** `diff_shells.py` exports the benchmark plates and the
slab-on-beams model to CalculiX `.inp` and compares displacements ≤ 2 % /
moments ≤ 5 % when `ccx` is available (nightly CI image); in environments
without the CalculiX binary it reports SKIPPED with the exact command to
run — the M15 MacNeal–Harder / Scordelis–Lo / pinched-cylinder suite in
`crates/rdm-shell/tests/shell_benchmarks.rs` remains the in-repo shell
accuracy net.
