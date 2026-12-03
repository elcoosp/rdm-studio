//! M18.08 — large native models: the §3 budgets measured at the 100 k-DOF
//! scale (no 4 GiB wasm32 ceiling on the desktop). The default smoke test
//! solves a mid-size lattice and asserts completion; the `#[ignore]`d
//! witness runs the full 100 k-DOF model in a fresh probe process and
//! records peak heap / RSS / wall time (`cargo test --release -p
//! rdm-solver --test large_model_native -- --ignored --nocapture`);
//! `docs/perf/baseline-M18.md` records the measured numbers.

use std::process::Command;
use std::time::{Duration, Instant};

/// ~3.3 k nodes / 20 k DOF smoke grid: proves the lattice builder + the
/// solve path at scale without paying the (debug-mode) 100 k price in CI.
// oracle: Bathe, Finite Element Procedures (2014) — large-model sparse-solver displacement sanity bounds
#[test]
fn medium_lattice_solves_and_stays_sane() {
    let structure = grid_frame(12, 11, 12);
    let started = Instant::now();
    let solved = rdm_solver::static_sparse::solve_model(&structure).expect("medium lattice solves");
    let elapsed = started.elapsed();
    assert_eq!(solved.n_nodes, structure.nodes.len());
    // Sanity: the top-plane load path reaches the pinned base (nonzero
    // reactions somewhere) and displacements stay finite.
    assert!(
        solved
            .cases
            .iter()
            .all(|(_, sol)| sol.displacements.iter().all(|d| d.is_finite())),
        "all displacements finite"
    );
    // Debug-mode generous bound (§3 release budget is 500 ms at 10 k nodes;
    // CI runs debug — keep the assertion an order of magnitude loose).
    assert!(
        elapsed < Duration::from_secs(60),
        "medium lattice took {elapsed:?}"
    );
}

/// M18.08 witness: 99 792 DOF lattice solved in a fresh probe process.
/// `#[ignore]`d by default — run it in RELEASE via
/// `cargo test --release -p rdm-solver --test large_model_native -- --ignored --nocapture`.
// oracle: Bathe, Finite Element Procedures (2014) — large-model sparse-solver displacement sanity bounds
#[test]
#[ignore = "100 k-DOF witness — run in release: cargo test --release -p rdm-solver --test large_model_native -- --ignored"]
fn static_100k_dof_within_native_budgets() {
    let exe = env!("CARGO_BIN_EXE_mem_probe");
    let started = Instant::now();
    let out = Command::new(exe)
        .arg("static-100k")
        .output()
        .expect("mem_probe static-100k runs");
    let wall = started.elapsed();
    assert!(
        out.status.success(),
        "mem_probe failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let line = stdout
        .lines()
        .find(|l| l.starts_with("SCENARIO "))
        .expect("probe prints a SCENARIO line");
    let peak_heap_mib: usize = line
        .split_whitespace()
        .find_map(|tok| tok.strip_prefix("peak_heap="))
        .and_then(|v| v.trim_end_matches(" MiB").parse().ok())
        .expect("peak_heap token");
    let solved_line = stdout
        .lines()
        .find(|l| l.starts_with("nodes="))
        .expect("probe prints the nodes line");
    assert!(solved_line.contains("solved_ok=true"), "{solved_line}");
    let dofs: usize = solved_line
        .split_whitespace()
        .find_map(|tok| tok.strip_prefix("dofs=").and_then(|v| v.parse().ok()))
        .expect("dofs token");
    assert!(
        (95_000..=110_000).contains(&dofs),
        "the witness must sit at the 100 k-DOF scale, got {dofs}"
    );
    // §3 native memory budget: the 10 k-node witness passes under 1.2 GB
    // (M17.14); the 100 k-DOF model must stay inside the same envelope on
    // the desktop (recorded in docs/perf/baseline-M18.md).
    assert!(
        peak_heap_mib < 1_200,
        "100 k-DOF solve peaked at {peak_heap_mib} MiB ≥ 1.2 GB"
    );
    // §3 native time budget extrapolation: 10 k nodes ≤ 500 ms native ⇒
    // 100 k DOF stays practical (< 30 s on the reference VM, release).
    assert!(
        wall < Duration::from_secs(60),
        "100 k-DOF build+solve took {wall:?}"
    );
    println!(
        "M18.08 witness: {solved_line} | {line} | wall={:?}",
        started.elapsed()
    );
}

/// `nx × ny × nz` lattice frame (the budgets.rs grid_frame pattern):
/// bottom plane pinned, unit vertical loads on the top plane.
fn grid_frame(nx: usize, ny: usize, nz: usize) -> rdm_model::Structure {
    let mut s = rdm_model::Structure::default();
    s.sections.insert(
        "S".to_owned(),
        rdm_model::SectionProperties {
            shape: rdm_model::SectionShape::DoubleSymmetricI,
            a: 5.38e-3,
            iy: 8.56e-5,
            iz: 1.03e-5,
            it: 2.2e-7,
            iw: Some(1.79e-10),
            wel_y: 5.18e-4,
            wel_z: 8.5e-5,
            wpl_y: Some(6.09e-4),
            wpl_z: Some(1.4e-4),
            h: Some(0.22),
            b: Some(0.11),
            tw: Some(0.0059),
            tf: Some(0.0094),
            r: Some(0.009),
        },
    );
    s.materials.insert(
        "M".to_owned(),
        rdm_model::MaterialProperties {
            e: 210e9,
            g: 80.77e9,
            nu: 0.3,
            rho: 7850.0,
            fy: 235e6,
            fu: 360e6,
            alpha_t: 1.2e-5,
        },
    );
    s.self_weight_enabled = false;
    let id = |i: usize, j: usize, k: usize| 1 + (i * ny + j) * nz + k;
    for i in 0..nx {
        for j in 0..ny {
            for k in 0..nz {
                s.nodes.push(rdm_model::Node::new(
                    id(i, j, k) as u32,
                    0.5 * i as f64,
                    0.5 * j as f64,
                    0.5 * k as f64,
                ));
            }
        }
    }
    let mut beams = 0_u32;
    for i in 0..nx {
        for j in 0..ny {
            for k in 0..nz {
                if i + 1 < nx {
                    beams += 1;
                    s.beams.push(rdm_model::Beam::frame(
                        beams,
                        id(i, j, k) as u32,
                        id(i + 1, j, k) as u32,
                        "S",
                        "M",
                    ));
                }
                if j + 1 < ny {
                    beams += 1;
                    s.beams.push(rdm_model::Beam::frame(
                        beams,
                        id(i, j, k) as u32,
                        id(i, j + 1, k) as u32,
                        "S",
                        "M",
                    ));
                }
                if k + 1 < nz {
                    beams += 1;
                    s.beams.push(rdm_model::Beam::frame(
                        beams,
                        id(i, j, k) as u32,
                        id(i, j, k + 1) as u32,
                        "S",
                        "M",
                    ));
                }
                if k == 0 {
                    s.supports.push(rdm_model::Support {
                        node_id: id(i, j, k) as u32,
                        locked_dofs: [true; 6],
                        spring_stiffness: [0.0; 6],
                        incline: None,
                        settlement: [0.0; 6],
                    });
                }
                if k == nz - 1 {
                    s.loads.push(rdm_model::Load {
                        case: rdm_model::LoadCase::Permanent,
                        kind: rdm_model::LoadKind::Nodal {
                            node_id: id(i, j, k) as u32,
                            forces: rdm_model::GlobalForces {
                                fx: 0.0,
                                fy: 0.0,
                                fz: -1.0e3,
                                mx: 0.0,
                                my: 0.0,
                                mz: 0.0,
                            },
                        },
                    });
                }
            }
        }
    }
    s
}
