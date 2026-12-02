//! M17.05–M17.06 — differential-case exporter.
//!
//! Generates `--cases N` deterministic random frames (seeded LCG, so the
//! suite is reproducible), solves each with the RDM solver and writes, per
//! case:
//!
//! - `case_###.project.json` — the canonical `.rdm` project (input model),
//! - `case_###.static.json`  — our displacements + reactions,
//! - `case_###.eigen.json`   — our first 5 frequencies + first 3 αcr.
//!
//! `tools/diff/diff_static.py` / `diff_eigen.py` then re-solve every case
//! with OpenSees (`openseespy`) and a numpy N-version reference FEM and
//! compare within the §3 tolerances (1e-6 relative static, 1e-4 relative
//! eigen). Run via `tools/diff/run_diff.sh`.

use std::fs;
use std::path::Path;
use std::path::PathBuf;

use rdm_model::{
    Beam, GlobalForces, Load, LoadCase, LoadKind, MaterialProperties, Node, ProjectFile,
    SectionProperties, SectionShape, Structure, Support,
};
use rdm_solver::{buckling::buckling_analysis, modal::modal_analysis, static_sparse::solve_model};

/// Deterministic LCG (mulberry32) so the 200 frames are reproducible.
struct Rng(u64);

impl Rng {
    fn next_f64(&mut self, lo: f64, hi: f64) -> f64 {
        self.0 = self.0.wrapping_add(0x6D2B_79F5);
        let mut t = self.0;
        t = t.wrapping_mul(0x2545_F491_4F6C_DD1D);
        t ^= t >> 15;
        t = t.wrapping_mul(t | 1);
        t ^= t.wrapping_add(0x006D_2B79_F56C_DD1D);
        t ^= t >> 13;
        let unit = (t >> 11) as f64 / (1_u64 << 53) as f64;
        lo + (hi - lo) * unit
    }
    fn next_usize(&mut self, lo: usize, hi: usize) -> usize {
        let unit = self.next_f64(0.0, 1.0);
        lo + (unit * ((hi - lo) as f64)) as usize
    }
}

/// One random spatial frame: `bx × by` bays × `storeys`, random geometry,
/// section scale, material and loads; fully restrained base plane with a
/// locked `Rz` on one base (the torsion invariant). 3-D frames keep every
/// mode well-conditioned (no out-of-plane mechanism).
fn random_frame(rng: &mut Rng) -> Structure {
    let bx = rng.next_usize(1, 3);
    let by = rng.next_usize(1, 3);
    let storeys = rng.next_usize(1, 4);
    // Distinct bay lengths in X and Y break the double-mode degeneracy
    // (X-sway vs Y-sway) that stalls inverse iteration on exact ties.
    let bay_x = rng.next_f64(2.0, 6.0);
    let bay_y = rng.next_f64(2.0, 6.0);
    let storey_h = rng.next_f64(2.5, 4.0);
    let mut s = Structure::default();
    s.sections.insert(
        "S".to_owned(),
        SectionProperties {
            shape: SectionShape::DoubleSymmetricI,
            a: 5.38e-3,
            iy: 8.56e-5 * rng.next_f64(0.5, 2.0),
            iz: 1.03e-5 * rng.next_f64(0.5, 2.0),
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
            e: 210e9 * rng.next_f64(0.9, 1.1),
            g: 80.77e9,
            nu: 0.3,
            rho: 7850.0,
            fy: 235e6,
            fu: 360e6,
            alpha_t: 1.2e-5,
        },
    );
    s.self_weight_enabled = false;
    let id = |i: usize, j: usize, k: usize| 1 + (i * (by + 1) + j) * (storeys + 1) + k;
    for i in 0..=bx {
        for j in 0..=by {
            for k in 0..=storeys {
                s.nodes.push(Node::new(
                    id(i, j, k) as u32,
                    bay_x * i as f64,
                    bay_y * j as f64,
                    storey_h * k as f64,
                ));
            }
        }
    }
    let mut beams = 0_u32;
    for i in 0..=bx {
        for j in 0..=by {
            for k in 0..=storeys {
                if i < bx {
                    beams += 1;
                    s.beams.push(Beam::frame(
                        beams,
                        id(i, j, k) as u32,
                        id(i + 1, j, k) as u32,
                        "S",
                        "M",
                    ));
                }
                if j < by {
                    beams += 1;
                    s.beams.push(Beam::frame(
                        beams,
                        id(i, j, k) as u32,
                        id(i, j + 1, k) as u32,
                        "S",
                        "M",
                    ));
                }
                if k < storeys {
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
            }
        }
    }
    for k in 1..=storeys {
        for i in 0..=bx {
            for j in 0..=by {
                s.loads.push(Load {
                    case: LoadCase::Permanent,
                    kind: LoadKind::Nodal {
                        node_id: id(i, j, k) as u32,
                        forces: GlobalForces {
                            fx: rng.next_f64(2.0e3, 2.0e4),
                            fy: 0.0,
                            fz: -rng.next_f64(1.0e4, 6.0e4),
                            mx: 0.0,
                            my: 0.0,
                            mz: 0.0,
                        },
                    },
                });
            }
        }
    }
    s
}

fn write(out: &Path, name: &str, payload: &str) {
    let path = out.join(name);
    // R5-ratified: CLI tool — a failed case-file write is a fatal dev-tool error; panic is the conventional CLI exit.
    fs::write(&path, payload).unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // R5-ratified: CLI default — absent numeric arg means 200 generated cases.
    let n_cases: usize = args.get(1).and_then(|v| v.parse().ok()).unwrap_or(200);
    let out = PathBuf::from(args.get(2).map_or("target/diff-cases", String::as_str));
    // R5-ratified: CLI tool — fatal dev-tool error on mkdir failure.
    fs::create_dir_all(&out).unwrap_or_else(|e| panic!("mkdir {}: {e}", out.display()));

    let mut rng = Rng(0x5EED_2026_1129);
    let mut ok = 0_usize;
    for case in 0..n_cases {
        let structure = random_frame(&mut rng);
        let project = ProjectFile::new(format!("diff-{case:03}"), structure.clone());
        let solved = match solve_model(&structure) {
            Ok(solved) => solved,
            Err(err) => panic!("case {case:03} static failed: {err}"),
        };
        let modal = match modal_analysis(&structure, 5) {
            Ok(m) => m,
            Err(err) => panic!("case {case:03} modal failed: {err}"),
        };
        let buckling = match buckling_analysis(&structure, 3) {
            Ok(b) => b,
            Err(err) => panic!("case {case:03} buckling failed: {err}"),
        };

        let static_payload = format!(
            "{{\"displacements\": [{}], \"reactions\": [{}]}}\n",
            solved.cases.first().map_or_else(String::new, |(_, c)| {
                c.displacements
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            }),
            solved.cases.first().map_or_else(String::new, |(_, c)| {
                c.reactions
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            }),
        );
        let freqs: Vec<String> = modal
            .modes
            .iter()
            .take(5)
            .map(|m| m.frequency_hz.to_string())
            .collect();
        let alphas: Vec<String> = buckling
            .modes
            .iter()
            .take(3)
            .map(|m| m.lambda_cr.to_string())
            .collect();
        let eigen_payload = format!(
            "{{\"frequencies_hz\": [{}], \"alpha_cr\": [{}]}}\n",
            freqs.join(", "),
            alphas.join(", ")
        );

        let project_json = String::from_utf8(
            project
                // R5-ratified: CLI tool — canonical JSON of a well-formed project cannot fail; panic is the dev-tool exit.
                .to_canonical_json()
                .unwrap_or_else(|e| panic!("canonical json: {e}")),
        )
        // R5-ratified: CLI tool — the canonical JSON is ASCII-safe UTF-8; panic is the dev-tool exit.
        .unwrap_or_else(|e| panic!("utf8: {e}"));
        write(&out, &format!("case_{case:03}.project.json"), &project_json);
        write(
            &out,
            &format!("case_{case:03}.static.json"),
            &static_payload,
        );
        write(&out, &format!("case_{case:03}.eigen.json"), &eigen_payload);
        ok += 1;
    }
    println!(
        "exported {ok}/{n_cases} differential cases to {}",
        out.display()
    );
}
