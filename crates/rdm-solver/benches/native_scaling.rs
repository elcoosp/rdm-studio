//! M18.04 — native parallelism scaling bench: the §3 "10 k-node static
//! (native, multi-thread) ≤ 500 ms" budget measured on the faer rayon
//! pool. Run it at different thread counts to record the scaling table
//! (`docs/perf/baseline-M18.md`):
//!
//! ```bash
//! cargo bench -p rdm-solver --bench native_scaling -- --quick
//! RAYON_NUM_THREADS=1 cargo bench -p rdm-solver --bench native_scaling -- --quick
//! RAYON_NUM_THREADS=2 cargo bench -p rdm-solver --bench native_scaling -- --quick
//! RAYON_NUM_THREADS=4 ... # etc.
//! ```
//!
//! The wasm32 build never sees this bench's parallelism (the rayon
//! feature lives strictly under the `cfg(not(target_arch = "wasm32"))`
//! dependency block), so the bridge binary stays unchanged (M18.04 DoD).

use std::hint::black_box;

use criterion::{Criterion, Throughput, criterion_group, criterion_main};

use rdm_model::{Beam, GlobalForces, Load, LoadCase, LoadKind, Node, Structure, Support};
use rdm_solver::static_sparse::solve_model;

/// 23×15×29 lattice = 10 005 nodes / 60 030 DOF — the §3 "10 000 nodes"
/// native static witness (budget ≤ 500 ms multi-thread).
fn grid_frame_10k() -> Structure {
    let (nx, ny, nz) = (23_usize, 15_usize, 29_usize);
    let mut s = Structure::default();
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
                s.nodes.push(Node::new(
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
                    s.beams.push(Beam::frame(
                        beams,
                        id(i, j, k) as u32,
                        id(i + 1, j, k) as u32,
                        "S",
                        "M",
                    ));
                }
                if j + 1 < ny {
                    beams += 1;
                    s.beams.push(Beam::frame(
                        beams,
                        id(i, j, k) as u32,
                        id(i, j + 1, k) as u32,
                        "S",
                        "M",
                    ));
                }
                if k + 1 < nz {
                    beams += 1;
                    s.beams.push(Beam::frame(
                        beams,
                        id(i, j, k) as u32,
                        id(i, j, k + 1) as u32,
                        "S",
                        "M",
                    ));
                }
                if k == 0 {
                    s.supports.push(Support {
                        node_id: id(i, j, k) as u32,
                        locked_dofs: [true; 6],
                        spring_stiffness: [0.0; 6],
                        incline: None,
                        settlement: [0.0; 6],
                    });
                }
                if k == nz - 1 {
                    s.loads.push(Load {
                        case: LoadCase::Permanent,
                        kind: LoadKind::Nodal {
                            node_id: id(i, j, k) as u32,
                            forces: GlobalForces {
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

fn bench_native_scaling(c: &mut Criterion) {
    let structure = grid_frame_10k();
    let dof = 6 * structure.nodes.len();
    let mut group = c.benchmark_group("native_scaling");
    group.throughput(Throughput::Elements(dof as u64));
    group.bench_function("static_10k_nodes_multithread", |b| {
        b.iter(|| {
            let solved = solve_model(black_box(&structure)).expect("solve");
            black_box(solved.n_nodes);
        });
    });
    group.finish();
}

criterion_group!(benches, bench_native_scaling);
criterion_main!(benches);
