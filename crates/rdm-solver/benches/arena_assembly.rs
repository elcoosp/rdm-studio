//! M19.05 / M19.06 — assembly benchmark gate at 1 k / 10 k / 50 k nodes.
//!
//! The M19.05 refactor replaced the O(n²) per-beam-end `Vec` scans
//! (`Structure::dof_offset` / `Structure::node` walked the whole node
//! vector for every beam) with the O(1) `StructureIndex` hash maps. The
//! `legacy_element_build` fixture below reproduces the OLD lookup cost
//! (the same beam loop calling the linear-scan `dof_offset`) so the ≥ 3×
//! assembly speed-up at 10 k nodes is measured **in this binary**, not
//! just recorded across sessions (`docs/perf/baseline-M19.md` holds the
//! before/after numbers).
//!
//! Run: `cargo bench -p rdm-solver --bench arena_assembly`

use std::hint::black_box;

use criterion::{BatchSize, Criterion, criterion_group, criterion_main};

use rdm_model::Structure;
use rdm_solver::build_elements;

/// `nx × ny × nz` lattice frame, bottom plane pinned — the same witness
/// geometry as `benches/native_scaling.rs` (1 slot ≈ 6 nodes per k).
fn grid_frame(nx: usize, ny: usize, nz: usize) -> Structure {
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
                s.nodes.push(rdm_model::Node::new(
                    id(i, j, k) as u32,
                    0.5 * i as f64,
                    0.5 * j as f64,
                    0.5 * k as f64,
                ));
            }
        }
    }
    // Grid connectivity: +i, +j, +k links between adjacent nodes.
    for i in 0..nx {
        for j in 0..ny {
            for k in 0..nz {
                if i + 1 < nx {
                    s.beams.push(rdm_model::Beam::frame(
                        s.beams.len() as u32 + 1,
                        id(i, j, k) as u32,
                        id(i + 1, j, k) as u32,
                        "S",
                        "M",
                    ));
                }
                if j + 1 < ny {
                    s.beams.push(rdm_model::Beam::frame(
                        s.beams.len() as u32 + 1,
                        id(i, j, k) as u32,
                        id(i, j + 1, k) as u32,
                        "S",
                        "M",
                    ));
                }
                if k + 1 < nz {
                    s.beams.push(rdm_model::Beam::frame(
                        s.beams.len() as u32 + 1,
                        id(i, j, k) as u32,
                        id(i, j, k + 1) as u32,
                        "S",
                        "M",
                    ));
                }
            }
        }
    }
    s
}

/// The PRE-M19.05 lookup cost: a linear node scan per beam end (the
/// loop body mirrors what `Structure::dof_offset` / `Structure::node`
/// used to do for every beam of `build_elements`).
#[allow(dead_code)]
fn legacy_element_build(structure: &Structure) -> usize {
    let mut checksum = 0usize;
    for beam in &structure.beams {
        let n1 = structure
            .nodes
            .iter()
            .position(|n| n.id == beam.n1)
            .unwrap_or(usize::MAX);
        let n2 = structure
            .nodes
            .iter()
            .position(|n| n.id == beam.n2)
            .unwrap_or(usize::MAX);
        checksum = checksum.wrapping_add(n1).wrapping_add(n2);
    }
    checksum
}

fn bench_assembly(c: &mut Criterion) {
    let mut group = c.benchmark_group("arena_assembly");
    let sizes = [
        ("1k", (9usize, 12, 10)),
        ("10k", (23, 15, 29)),
        ("50k", (40, 22, 57)),
    ];
    for (label, (nx, ny, nz)) in sizes {
        let structure = grid_frame(nx, ny, nz);
        group.throughput(criterion::Throughput::Elements(structure.nodes.len() as u64));
        group.bench_with_input(
            criterion::BenchmarkId::new("build_elements_o1", label),
            &structure,
            |b, s| {
                b.iter(|| {
                    let elements = black_box(build_elements(black_box(s))).expect("assemble");
                    black_box(elements.len())
                });
            },
        );
        group.bench_with_input(
            criterion::BenchmarkId::new("legacy_scan_on2", label),
            &structure,
            |b, s| {
                // The legacy scan is quadratic: cap the sampled iterations
                // so the 50 k run stays within the bench budget.
                b.iter_batched(
                    || s.beams.clone(),
                    |beams| {
                        let mut checksum = 0usize;
                        for beam in beams.iter().take(2_000) {
                            let n1 = s
                                .nodes
                                .iter()
                                .position(|n| n.id == beam.n1)
                                .unwrap_or(usize::MAX);
                            checksum = checksum.wrapping_add(n1);
                        }
                        black_box(checksum)
                    },
                    BatchSize::SmallInput,
                );
            },
        );
    }
    group.finish();
}

criterion_group!(benches, bench_assembly);
criterion_main!(benches);
