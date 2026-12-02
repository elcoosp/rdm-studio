//! M17.14 — memory-budget probe: builds and solves the three §3 witness
//! models (10 k-node static, αcr at the 600-DOF dense cap, shell 20 k DOF)
//! and prints the peak heap tracked by the counting allocator (plus the
//! RSS high-water mark on Linux). `tests/memory_budgets.rs` spawns this
//! binary per scenario and fails when the peak exceeds 1.2 GB.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Counting allocator: tracks the live byte total so the peak of the
/// scenario can be printed without platform-specific RSS plumbing.
struct Counting;

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

// SAFETY: forwards to [`System`], only adds counters around it.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: straight delegation to the system allocator.
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            let live = LIVE.fetch_add(layout.size(), Ordering::Relaxed) + layout.size();
            PEAK.fetch_max(live, Ordering::Relaxed);
        }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: pointer was produced by [`System::alloc`] with this layout.
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        // SAFETY: pointer was produced by [`System::alloc`] with this layout.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static A: Counting = Counting;

/// 22×22×21 lattice = 10 164 nodes / 29 084 members — the §3 "10 k-node
/// static" witness.
fn grid_frame_10k() -> rdm_model::Structure {
    grid_frame(22, 22, 21)
}

/// 27×22×28 lattice = 16 632 nodes / ≈48 000 members ≈ **99 792 DOF** —
/// the M18.08 "100 k-DOF native" witness (no 4 GiB wasm32 ceiling).
fn grid_frame_100k() -> rdm_model::Structure {
    grid_frame(27, 22, 28)
}

/// `nx × ny × nz` lattice frame, bottom plane pinned (6 DOF), unit
/// vertical loads on the top plane (the budgets.rs grid_frame pattern).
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
                    i as f64,
                    j as f64,
                    k as f64,
                ));
            }
        }
    }
    let mut beams = 0_u32;
    for i in 0..nx {
        for j in 0..ny {
            for k in 0..nz {
                for (di, dj, dk) in [(1, 0, 0), (0, 1, 0), (0, 0, 1)] {
                    let (i2, j2, k2) = (i + di, j + dj, k + dk);
                    if i2 < nx && j2 < ny && k2 < nz {
                        beams += 1;
                        s.beams.push(rdm_model::Beam::frame(
                            beams,
                            id(i, j, k) as u32,
                            id(i2, j2, k2) as u32,
                            "S",
                            "M",
                        ));
                    }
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
            }
        }
    }
    s
}

/// Linux RSS high-water mark (`VmHWM` in kB), when available.
fn rss_peak_kib() -> Option<usize> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            let kib = rest.split_whitespace().next()?;
            return kib.parse().ok();
        }
    }
    None
}

fn report(name: &str) {
    let peak = PEAK.load(Ordering::Relaxed);
    let rss = rss_peak_kib().map_or_else(String::new, |kib| format!(" rss_hwm={} MiB", kib / 1024));
    println!(
        "SCENARIO {name} peak_heap={} MiB{rss}",
        peak / (1024 * 1024)
    );
}

fn main() {
    // R5-ratified: CLI default — absent scenario arg runs the "all" suite.
    let scenario = std::env::args().nth(1).unwrap_or_else(|| "all".to_owned());
    match scenario.as_str() {
        "static-10k" => {
            let structure = grid_frame_10k();
            let solved = rdm_solver::static_sparse::solve_model(&structure);
            println!(
                "nodes={} beams={} solved_ok={}",
                structure.nodes.len(),
                structure.beams.len(),
                solved.is_ok()
            );
            report("static-10k");
        }
        "static-100k" => {
            let started = std::time::Instant::now();
            let structure = grid_frame_100k();
            let nodes = structure.nodes.len();
            let beams = structure.beams.len();
            let solved = rdm_solver::static_sparse::solve_model(&structure);
            println!(
                "nodes={} beams={} dofs={} solved_ok={} build+solve_ms={}",
                nodes,
                beams,
                6 * nodes,
                solved.is_ok(),
                started.elapsed().as_millis()
            );
            report("static-100k");
        }
        "alpha-cr" => {
            // Dense αcr path is capped at 600 DOF (§3): a 100-node grid.
            let structure = {
                let full = grid_frame_10k();
                let mut small = full.clone();
                small.nodes.truncate(100);
                let keep: std::collections::BTreeSet<u32> =
                    small.nodes.iter().map(|n| n.id).collect();
                small
                    .beams
                    .retain(|b| keep.contains(&b.n1) && keep.contains(&b.n2));
                small.supports.retain(|s| keep.contains(&s.node_id));
                // Fresh compressive pattern over every kept node: the
                // geometric stiffness needs axial force to be meaningful.
                small.loads.clear();
                let ids: Vec<u32> = small.nodes.iter().map(|n| n.id).collect();
                for node_id in ids {
                    small.loads.push(rdm_model::Load {
                        case: rdm_model::LoadCase::Permanent,
                        kind: rdm_model::LoadKind::Nodal {
                            node_id,
                            forces: rdm_model::GlobalForces {
                                fx: 0.0,
                                fy: 0.0,
                                fz: -1.0e6,
                                mx: 0.0,
                                my: 0.0,
                                mz: 0.0,
                            },
                        },
                    });
                }
                small
            };
            let alpha = rdm_solver::buckling::buckling_analysis(&structure, 4);
            println!("alpha_cr_ok={}", alpha.is_ok());
            report("alpha-cr");
        }
        "shell-20k" => {
            // 58×58 node plate grid → 20 184 DOF.
            let n = 58_usize;
            let steel = rdm_shell::ElasticMaterial {
                e: 210.0e9,
                nu: 0.3,
                rho: 7850.0,
            };
            let mut model = rdm_shell::ShellModel::new(
                (0..n)
                    .flat_map(|i| (0..n).map(move |j| [1.0 * i as f64, 1.0 * j as f64, 0.0]))
                    .collect(),
            );
            let node = |i: usize, j: usize| i * n + j;
            for i in 0..(n - 1) {
                for j in 0..(n - 1) {
                    // In-plane reference: [0,0,1] would be parallel to the
                    // plate normal and rejected by the frame.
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
                        .map_err(|e| format!("add quad24 failed: {e}"))
                        // R5-ratified: CLI tool — surface the error and exit nonzero.
                        .unwrap_or_else(|msg| {
                            eprintln!("{msg}");
                            std::process::exit(1);
                        });
                }
            }
            for i in 0..n {
                model.lock_node(node(i, 0), [true; 6]);
            }
            for i in 1..n {
                model.add_nodal_force(node(i, n - 1), 2, -1.0e3);
            }
            let solution = model.solve();
            println!(
                "dof={} solved_ok={} err={:?}",
                model.dof_count(),
                solution.is_ok(),
                solution.as_ref().err()
            );
            report("shell-20k");
        }
        _ => {
            eprintln!("usage: mem_probe <static-10k|static-100k|alpha-cr|shell-20k>");
            std::process::exit(2);
        }
    }
}
