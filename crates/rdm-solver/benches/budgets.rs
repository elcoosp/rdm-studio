//! M17.01 — ROADMAP §3 budget benches (native paths), one benchmark per
//! budgeted quantity. `docs/perf/baseline-M17.md` records the measured
//! numbers from these benches; the nightly gate (`.github/workflows/
//! bench-nightly.yml`) fails when a budget regresses by more than 10 %.

use std::hint::black_box;

use criterion::{Criterion, Throughput, criterion_group, criterion_main};

use rdm_model::{
    Beam, GlobalForces, Load, LoadCase, LoadKind, MaterialProperties, Node, SectionProperties,
    SectionShape, Structure, Support,
};
use rdm_shell::{ElasticMaterial, ShellModel};
use rdm_solver::{
    buckling::buckling_analysis, pushover::pushover_analysis, static_sparse::solve_model,
};

fn steel() -> MaterialProperties {
    MaterialProperties {
        e: 210e9,
        g: 80.77e9,
        nu: 0.3,
        rho: 7850.0,
        fy: 235e6,
        fu: 360e6,
        alpha_t: 1.2e-5,
    }
}

fn ipn_section() -> SectionProperties {
    SectionProperties {
        shape: SectionShape::DoubleSymmetricI,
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
    }
}

/// 3-D grid frame: `nx × ny × nz` nodes on a regular lattice, beams along
/// every axis, the bottom plane pinned (6 DOF) and unit nodal loads on the
/// top plane. Returns `(structure, node_count)`.
fn grid_frame(nx: usize, ny: usize, nz: usize, spacing: f64) -> Structure {
    let mut s = Structure::default();
    s.sections.insert("S".to_owned(), ipn_section());
    s.materials.insert("M".to_owned(), steel());
    s.self_weight_enabled = false;

    let id = |i: usize, j: usize, k: usize| 1 + (i * ny + j) * nz + k;
    for i in 0..nx {
        for j in 0..ny {
            for k in 0..nz {
                s.nodes.push(Node::new(
                    id(i, j, k) as u32,
                    spacing * i as f64,
                    spacing * j as f64,
                    spacing * k as f64,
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

fn bench_static(c: &mut Criterion) {
    let mut group = c.benchmark_group("rdm-solver/budget/static");
    // 1000 nodes → 6000 DOF: the §3 ≤ 150 ms / ≤ 40 ms row.
    group.bench_function("static-1000-nodes-native", |b| {
        let structure = grid_frame(10, 10, 10, 1.0);
        assert_eq!(structure.nodes.len(), 1000);
        b.iter(|| {
            let solved = solve_model(black_box(&structure));
            assert!(solved.is_ok(), "static solve failed: {:?}", solved.err());
            black_box(&solved);
        });
    });
    // 100 nodes → 600 DOF for the small-model sanity row.
    group.bench_function("static-100-nodes-native", |b| {
        let structure = grid_frame(5, 5, 4, 1.0);
        assert_eq!(structure.nodes.len(), 100);
        b.iter(|| {
            let solved = solve_model(black_box(&structure));
            assert!(solved.is_ok(), "static solve failed: {:?}", solved.err());
            black_box(&solved);
        });
    });
    // 10 000 nodes → 60 000 DOF: the §3 ≤ 2 s / ≤ 500 ms multi-thread row.
    group.sample_size(10);
    group.bench_function("static-10000-nodes-native", |b| {
        let structure = grid_frame(22, 22, 21, 1.0);
        assert_eq!(structure.nodes.len(), 10_164);
        b.iter(|| {
            let solved = solve_model(black_box(&structure));
            assert!(solved.is_ok(), "static solve failed: {:?}", solved.err());
            black_box(&solved);
        });
    });
    group.finish();
}

fn bench_buckling(c: &mut Criterion) {
    let mut group = c.benchmark_group("rdm-solver/budget/buckling");
    // αcr, 4 modes — dense eigen path capped at 600 DOF (100 nodes).
    group.bench_function("alpha-cr-600-dof", |b| {
        let mut structure = grid_frame(5, 5, 4, 1.0);
        // Amplify the top loads so the geometric stiffness is meaningful.
        for load in &mut structure.loads {
            if let LoadKind::Nodal { forces, .. } = &mut load.kind {
                forces.fz *= 1.0e3;
            }
        }
        b.iter(|| {
            let report = buckling_analysis(black_box(&structure), 4);
            assert!(report.is_ok(), "buckling failed: {:?}", report.err());
            black_box(&report);
        });
    });
    group.finish();
}

/// Ten-bay, ten-storey portal: 121 nodes, 220 members, lateral pattern
/// loads on every floor. The plastic walk reaches ~129 hinge events before
/// the re-solve hits the sway mechanism (honest collapse, not an early
/// break), which is the sequence the §3 pushover budget row exercises.
fn portal_100_members() -> Structure {
    let mut s = Structure::default();
    s.sections.insert("S".to_owned(), ipn_section());
    s.materials.insert("M".to_owned(), steel());
    s.self_weight_enabled = false;
    let stories = 10_usize;
    let bays = 10_usize;
    let id = |storey: usize, col: usize| 1 + storey * (bays + 1) + col;
    for storey in 0..=stories {
        for col in 0..=bays {
            s.nodes.push(Node::new(
                id(storey, col) as u32,
                5.0 * col as f64,
                0.0,
                3.0 * storey as f64,
            ));
        }
    }
    let mut beams = 0_u32;
    for storey in 0..=stories {
        for col in 0..=bays {
            if storey < stories {
                beams += 1;
                s.beams.push(Beam::frame(
                    beams,
                    id(storey, col) as u32,
                    id(storey + 1, col) as u32,
                    "S",
                    "M",
                ));
            }
            if col < bays && storey > 0 {
                beams += 1;
                s.beams.push(Beam::frame(
                    beams,
                    id(storey, col) as u32,
                    id(storey, col + 1) as u32,
                    "S",
                    "M",
                ));
            }
        }
    }
    for storey in 1..=stories {
        for col in 0..=bays {
            s.loads.push(Load {
                case: LoadCase::Permanent,
                kind: LoadKind::Nodal {
                    node_id: id(storey, col) as u32,
                    forces: GlobalForces {
                        fx: 2.0e4,
                        fy: 0.0,
                        fz: -5.0e4,
                        mx: 0.0,
                        my: 0.0,
                        mz: 0.0,
                    },
                },
            });
        }
    }
    for col in 0..=bays {
        s.supports.push(Support {
            node_id: id(0, col) as u32,
            locked_dofs: [true; 6],
            spring_stiffness: [0.0; 6],
            incline: None,
            settlement: [0.0; 6],
        });
    }
    s
}

fn bench_pushover(c: &mut Criterion) {
    let mut group = c.benchmark_group("rdm-solver/budget/pushover");
    // 100 members / 200 hinge events ≤ 1 s.
    group.sample_size(10);
    group.bench_function("pushover-100-members-200-hinges", |b| {
        let structure = portal_100_members();
        let params = rdm_solver::pushover::PushoverParams {
            // Loads are sized so every event forms at lambda < lambda_max:
            // the bench really walks 200 hinge events, not the early break.
            lambda_max: 2.5,
            monitored_node_id: None,
            max_hinges: 200,
        };
        b.iter(|| {
            let report = pushover_analysis(black_box(&structure), black_box(&params));
            assert!(report.is_ok(), "pushover failed: {:?}", report.err());
            black_box(&report);
        });
    });
    group.finish();
}

fn bench_shell_20k(c: &mut Criterion) {
    let mut group = c.benchmark_group("rdm-shell/budget");
    group.throughput(Throughput::Elements(20_184));
    group.sample_size(10);
    // 58 × 58 node plate grid → 20 184 DOF (§3 shell row ≤ 400 ms native).
    let n = 58_usize;
    let steel = ElasticMaterial {
        e: 210.0e9,
        nu: 0.3,
        rho: 7850.0,
    };
    group.bench_function("shell-20k-dof-native", |b| {
        b.iter_batched(
            || {
                let mut model = ShellModel::new(
                    (0..n)
                        .flat_map(|i| (0..n).map(move |j| [1.0 * i as f64, 1.0 * j as f64, 0.0]))
                        .collect(),
                );
                let node = |i: usize, j: usize| i * n + j;
                for i in 0..(n - 1) {
                    for j in 0..(n - 1) {
                        // In-plane reference: [0,0,1] would be parallel to
                        // the plate normal and rejected by the frame.
                        model
                            .add_quad24(
                                [
                                    node(i, j),
                                    node(i + 1, j),
                                    node(i + 1, j + 1),
                                    node(i, j + 1),
                                ],
                                steel,
                                0.02,
                                [1.0, 0.0, 0.0],
                            )
                            .expect("add quad24");
                    }
                }
                for i in 0..n {
                    model.lock_node(node(i, 0), [true; 6]);
                    model.add_nodal_force(node(i, n - 1), 2, -1.0e3);
                }
                model
            },
            |model| {
                let solution = model.solve();
                assert!(solution.is_ok(), "shell solve failed: {:?}", solution.err());
                black_box(&solution);
            },
            criterion::BatchSize::PerIteration,
        );
    });
    group.finish();
}

criterion_group!(
    budgets,
    bench_static,
    bench_buckling,
    bench_pushover,
    bench_shell_20k
);
criterion_main!(budgets);
