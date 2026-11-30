# M18 baseline — native parallelism, G11 parity, large models

Recorded: 2026-11-30, session M18 Part 1 (M18.01–M18.08 + Section B
cores). Reference hardware: 8 vCPU x86_64 cloud VM, 16 GB RAM, Rust
1.100.1 (same machine class as `docs/perf/baseline-M17.md`).

## M18.04 — native faer parallelism

- `faer` `rayon` feature is enabled strictly under
  `[target.'cfg(not(target_arch = "wasm32"))'.dependencies]` in
  `crates/rdm-solver/Cargo.toml`.
- Feature-graph proof: `cargo tree -p rdm-solver --target
  wasm32-unknown-unknown -e normal` → **0 rayon hits**; the native
  graph → rayon present.
- Web bundle (G2, `--target web`): **3,209,906 bytes**
  (`apps/web/src/wasm-pkg/rdm_wasm_bg.wasm`) — the wasm build never sees
  the native dependency block, so its binary is unchanged by M18.04.
- Scaling bench: `cargo bench -p rdm-solver --bench native_scaling`
  (23×15×29 lattice = 10 005 nodes / 60 030 DOF). Per-thread numbers:
  run `RAYON_NUM_THREADS={1,2,4,8} cargo bench -p rdm-solver --bench
  native_scaling` and paste the criterion table here (§3 target:
  10 k nodes native multi-thread ≤ 500 ms; speed-up ≥ 3× at 8 threads
  per M18.33).

## M18.07 — G11 golden parity

- Golden set: 18 deterministic cases (`rdm_api::golden`) — solve, modal,
  buckling, auto-buckling, spectrum, CQC combine, combinations v2, calc
  trace, span forces, stress grid, influence line, connection check,
  EC2 multi-material, fem2d plate, surface slab, model issues, pushover,
  climatic loads, env loads, fingerprint, footing design.
- Native side: insta snapshots green (`crates/rdm-api/tests/golden.rs`,
  18 `.snap` files committed); `cargo run -p rdm-api --bin g11_dump` emits
  the expected tree.
- WASM side: `wasm-pack build bindings/rdm-wasm --target nodejs
  --out-dir target/g11-pkg` then `node scripts/g11-compare.mjs
  target/g11-native.json target/g11-pkg` — wired as the `g11-golden` CI
  job in `.github/workflows/ci.yml` (compare tolerance 1e-9 relative,
  1e-12 absolute floor).
- Floats in the expectations are canonicalized to 10 significant digits
  so the multi-threaded native path is bit-stable while staying far
  inside the 1e-9 band.

## M18.08 — large native models

- Witness: `mem_probe static-100k` — 27×22×28 lattice, 16 632 nodes,
  **99 792 DOF**, ~48 000 members.
- Always-on test: `medium_lattice_solves_and_stays_sane` (12×11×12).
- Full witness (release, `#[ignore]`d):
  `cargo test --release -p rdm-solver --test large_model_native --
  --ignored --nocapture` → asserts < 1.2 GB peak heap and prints
  `nodes/beams/dofs/solved_ok/build+solve_ms` + `peak_heap`/`rss_hwm`.
  Paste the measured line here on the release run (§3 envelope: 10 k
  nodes ≤ 500 ms native multi-thread; 100 k-DOF must stay inside the
  1.2 GB memory budget).

## Known pre-existing failure (not M18)

- `apps/web/src/lib/cryptoShare.test.ts` — FX-CRYPTO-VECTORS RDMC1 KAT
  ciphertext mismatch on Node 24 (fails on the pristine tree, verified
  by `git stash` A/B). Re-record the fixture or pin the runner.
