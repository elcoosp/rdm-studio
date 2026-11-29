//! Element kernel benches (M15.04): stiffness construction per element and
//! a full-model assembly loop. The kernels allocate nothing on the heap in
//! these loops (fixed-size stack arrays only) — the bench documents the
//! hot-path budget rather than chasing a before/after ratio, since the
//! extraction itself is the move from heap-backed `Vec`/`SMatrix` paths to
//! fixed arrays.

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};

use rdm_shell::{ElasticMaterial, ElementKernel, MembraneQ4Kernel, Mitc4Kernel, ShellModel};

const STEEL: ElasticMaterial = ElasticMaterial {
    e: 210.0e9,
    nu: 0.3,
    rho: 7850.0,
};

fn bench_kernels(c: &mut Criterion) {
    let mut group = c.benchmark_group("rdm-shell/elements");
    group.throughput(criterion::Throughput::Elements(1));

    let coords_quad = [[0.0, 0.0], [1.0, 0.0], [1.05, 1.1], [-0.05, 1.0]];

    group.bench_function("mitc4-stiffness-24dof", |b| {
        let kernel = Mitc4Kernel::new(coords_quad, STEEL, 0.02).expect("mitc4 kernel");
        b.iter(|| {
            let mut k_e = [[0.0_f64; 12]; 12];
            kernel.stiffness(&mut k_e);
            black_box(k_e);
        });
    });

    group.bench_function("membrane-q4-stiffness-12dof", |b| {
        let kernel = MembraneQ4Kernel::new(coords_quad, STEEL, 0.02).expect("membrane kernel");
        b.iter(|| {
            let mut k_e = [[0.0_f64; 12]; 12];
            kernel.stiffness(&mut k_e);
            black_box(k_e);
        });
    });

    group.finish();
}

fn bench_model_assembly(c: &mut Criterion) {
    let mut group = c.benchmark_group("rdm-shell/model");
    // 20×20 quad grid = 400 elements / 441 nodes / 2646 DOF.
    let n = 20_usize;
    let mut nodes = Vec::with_capacity((n + 1) * (n + 1));
    for row in 0..=n {
        for col in 0..=n {
            nodes.push([col as f64, row as f64, 0.0]);
        }
    }
    let node_id = |row: usize, col: usize| row * (n + 1) + col;
    group.throughput(criterion::Throughput::Elements((n * n) as u64));
    group.bench_function("assemble-20x20-shell", |b| {
        b.iter(|| {
            let mut model = ShellModel::new(nodes.clone());
            for row in 0..n {
                for col in 0..n {
                    let quad = [
                        node_id(row, col),
                        node_id(row, col + 1),
                        node_id(row + 1, col + 1),
                        node_id(row + 1, col),
                    ];
                    model
                        .add_quad24(quad, STEEL, 0.02, [1.0, 0.0, 0.0])
                        .expect("quad adds");
                    model.set_pressure(model.elements.len() - 1, 1.0e4);
                }
            }
            black_box(model.elements.len());
        });
    });
    group.finish();
}

criterion_group!(benches, bench_kernels, bench_model_assembly);
criterion_main!(benches);
