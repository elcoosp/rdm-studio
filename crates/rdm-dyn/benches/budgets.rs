//! M17.01 — ROADMAP §3 time-history budget bench: 1 000 DOF × 4 000 steps
//! (budget ≤ 2 s). The nightly gate fails on a > 10 % regression.

use std::hint::black_box;

use criterion::{Criterion, Throughput, criterion_group, criterion_main};

use rdm_dyn::mass::StiffnessTriplet;
use rdm_dyn::newmark::{TimeHistoryProblem, solve_forces};

/// Tridiagonal shear-building stiffness (1 000 free DOFs).
fn problem_1000_dof() -> TimeHistoryProblem {
    let ndof = 1_000_usize;
    let k = 1.0e8_f64;
    let mut triplets = Vec::with_capacity(3 * ndof - 2);
    for i in 0..ndof {
        triplets.push(StiffnessTriplet {
            row: i,
            col: i,
            val: 2.0 * k,
        });
        if i + 1 < ndof {
            triplets.push(StiffnessTriplet {
                row: i,
                col: i + 1,
                val: -k,
            });
            triplets.push(StiffnessTriplet {
                row: i + 1,
                col: i,
                val: -k,
            });
        }
    }
    TimeHistoryProblem::builder(ndof)
        .stiffness_triplets(&triplets)
        .mass_diagonal(&vec![1.0e3; ndof])
        .steps(4_000, 0.005)
        .probe_dofs(&[0, 499, 999])
        .build()
        .expect("1 000-DOF time-history problem")
}

fn bench_time_history(c: &mut Criterion) {
    let mut group = c.benchmark_group("rdm-dyn/budget");
    group.throughput(Throughput::Elements(4_000));
    group.sample_size(10);
    group.bench_function("time-history-1000dof-4000steps", |b| {
        let problem = problem_1000_dof();
        let ndof = problem.ndof();
        // 4 000 sampled force vectors, a static lateral pattern scaled by
        // sin(t) — realistic amplitude, no ramp artefact.
        let forces: Vec<Vec<f64>> = (0..=problem.n_steps())
            .map(|step| {
                let amplitude = (0.005 * step as f64).sin() * 1.0e4;
                (0..ndof).map(|_| amplitude).collect()
            })
            .collect();
        b.iter(|| {
            let solution = solve_forces(black_box(&problem), black_box(&forces));
            // An error path is ~150 ns and would silently fake a green bench.
            assert!(
                solution.is_ok(),
                "time-history solve failed: {:?}",
                solution.err()
            );
            black_box(&solution);
        });
    });
    group.finish();
}

criterion_group!(budgets, bench_time_history);
criterion_main!(budgets);
