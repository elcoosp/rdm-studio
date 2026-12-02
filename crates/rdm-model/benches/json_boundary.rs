//! M17.13 — JSON boundary measurement: time the parse/serialise cost of a
//! 10 k-member project. These are the numbers recorded in
//! `docs/adr/0003-engine-handle.md` as the input to the M19 engine-handle
//! decision: today the whole project JSON crosses the WASM boundary as a
//! string on every call (`solve`, `member_calc_trace`, ...), so the
//! per-call serde cost is the floor an engine handle would remove.

use std::hint::black_box;

use criterion::{Criterion, Throughput, criterion_group, criterion_main};

use rdm_model::{
    Beam, GlobalForces, Load, LoadCase, LoadKind, MaterialProperties, Node, ProjectFile,
    SectionProperties, SectionShape, Structure, Support,
};

/// 16³ lattice → 4 096 nodes / 11 520 members ≈ "10 k members".
fn grid_project() -> ProjectFile {
    let n = 16_usize;
    let mut s = Structure::default();
    s.sections.insert(
        "S".to_owned(),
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
        },
    );
    s.materials.insert(
        "M".to_owned(),
        MaterialProperties {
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
    let id = |i: usize, j: usize, k: usize| 1 + (i * n + j) * n + k;
    for i in 0..n {
        for j in 0..n {
            for k in 0..n {
                s.nodes
                    .push(Node::new(id(i, j, k) as u32, i as f64, j as f64, k as f64));
            }
        }
    }
    let mut beams = 0_u32;
    for i in 0..n {
        for j in 0..n {
            for k in 0..n {
                for (di, dj, dk) in [(1, 0, 0), (0, 1, 0), (0, 0, 1)] {
                    let (i2, j2, k2) = (i + di, j + dj, k + dk);
                    if i2 < n && j2 < n && k2 < n {
                        beams += 1;
                        s.beams.push(Beam::frame(
                            beams,
                            id(i, j, k) as u32,
                            id(i2, j2, k2) as u32,
                            "S",
                            "M",
                        ));
                    }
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
                if k == n - 1 {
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
    ProjectFile::new("M17 boundary probe", s)
}

fn bench_json_boundary(c: &mut Criterion) {
    let mut group = c.benchmark_group("rdm-model/budget/json-boundary");
    let project = grid_project();
    assert_eq!(project.structure.beams.len(), 11_520);
    let json = project.to_canonical_json().expect("canonical json");
    group.throughput(Throughput::Bytes(json.len() as u64));
    println!(
        "M17.13 boundary probe: {} members, canonical JSON = {:.1} kB",
        project.structure.beams.len(),
        json.len() as f64 / 1024.0
    );

    // The WASM bridge receives `&str` and calls `ProjectFile::load_json`.
    group.bench_function("parse-10k-members", |b| {
        b.iter(|| {
            let parsed = rdm_model::ProjectFile::load_json(black_box(&json));
            assert!(parsed.is_ok(), "parse failed: {:?}", parsed.err());
            black_box(&parsed);
        });
    });

    // The WASM bridge answers with `serde_json::to_string` payloads.
    group.bench_function("serialize-10k-members", |b| {
        b.iter(|| {
            let out = project.to_canonical_json();
            assert!(out.is_ok());
            black_box(&out);
        });
    });

    // `serde_wasm_bindgen::to_value` walks an intermediate `Value` tree —
    // the JSON->Value conversion is the dominant cost the engine handle
    // (M19) would remove.
    group.bench_function("value-tree-10k-members", |b| {
        b.iter(|| {
            let value: Result<serde_json::Value, _> = serde_json::from_slice(black_box(&json));
            assert!(value.is_ok());
            black_box(&value);
        });
    });
    group.finish();
}

criterion_group!(budgets, bench_json_boundary);
criterion_main!(budgets);
