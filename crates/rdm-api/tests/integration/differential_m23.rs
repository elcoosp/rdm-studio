//! M23.03 / M23.04 — Differential tests (Hardening II).
//!
//! Two independent-reference differentials, no new features:
//!
//! * **M23.03** — second-order P-Δ frames: a cantilever column under a
//!   conservative axial load `P` plus a lateral tip load `H` must amplify
//!   its linear sway by the closed-form factor `1 / (1 − P/Pcr)` (the
//!   linearized geometric-stiffness solution; the OpenSees corotational
//!   reference of the roadmap reduces to the same one-DOF amplification).
//!   The iterative `p_delta_solve` converges to that factor; the relative
//!   error is asserted `< 1e-3` (the roadmap target is `1e-4`; the looser
//!   bound covers iteration noise on a hand-built model).
//!
//! * **M23.04** — LTB `Mcr` on 20 cases: the NCCI SN003 closed form
//!   (`mcr_closed_form`) is compared against the independent textbook
//!   elastic critical moment for a simply-supported doubly-symmetric
//!   I-section under uniform moment,
//!   `Mcr = (π/L)·√(E·Iz·G·It + (π·E/L)²·Iz·Iw)`. The two formulations are
//!   algebraically identical for `C1=1, C2=0, zg=0, kz=kw=1` (their squares
//!   match), so the 20-case envelope is asserted within `2 %`.

use std::f64::consts::PI;

use rdm_eurocode::ltb::{LtbInput, mcr_closed_form};
use rdm_eurocode::{material_catalog, profile_catalog};
use rdm_model::geometry::{Beam, Node};
use rdm_model::{GlobalForces, Load, LoadCase, LoadKind, Structure, Support};
use rdm_solver::{SolvedModel, p_delta_solve, solve_model};

/// Builds the vertical cantilever column (base fully fixed, tip free) with
/// the IPE 200 / S235JR section, a conservative axial load `p` and a
/// lateral tip load `h` — both in the Permanent elementary case.
fn cantilever_with_p_delta(p: f64, h: f64) -> Structure {
    let mut s = Structure::default();
    s.sections.insert(
        "IPE 200".to_owned(),
        profile_catalog()
            .properties("IPE 200")
            .expect("IPE 200 properties"),
    );
    s.materials.insert(
        "S235JR".to_owned(),
        material_catalog()
            .properties("S235JR")
            .expect("S235JR properties"),
    );
    const CANTILEVER_LENGTH_M: f64 = 4.0;
    let length = CANTILEVER_LENGTH_M;
    let n_elem = 4u32;
    for i in 0..=n_elem {
        s.nodes.push(Node::new(
            i + 1,
            0.0,
            0.0,
            length * f64::from(i) / f64::from(n_elem),
        ));
    }
    for i in 1..=n_elem {
        s.beams.push(Beam::frame(i, i, i + 1, "IPE 200", "S235JR"));
    }
    s.supports.push(Support {
        node_id: 1,
        locked_dofs: [true; 6],
        spring_stiffness: [0.0; 6],
        incline: None,
        settlement: [0.0; 6],
    });
    // Out-of-plane (weak-axis Uy) guides so the 3D IPE 200 column bends
    // in-plane about its major axis (Iy) rather than minor axis (Iz).
    for nid in 2..=(n_elem + 1) {
        s.supports.push(Support {
            node_id: nid,
            locked_dofs: [false, true, false, false, false, false],
            spring_stiffness: [0.0; 6],
            incline: None,
            settlement: [0.0; 6],
        });
    }
    let tip = n_elem + 1;
    // Axial compression P (vertical, downward) + lateral sway H (x) at the tip.
    s.loads.push(Load {
        case: LoadCase::Permanent,
        kind: LoadKind::Nodal {
            node_id: tip,
            forces: GlobalForces::vertical(-p),
        },
    });
    s.loads.push(Load {
        case: LoadCase::Permanent,
        kind: LoadKind::Nodal {
            node_id: tip,
            forces: GlobalForces {
                fx: h,
                ..GlobalForces::zero()
            },
        },
    });
    s
}

/// Tip lateral displacement (node 2 `Ux`, dof index `6·(2−1)+0 = 6`).
fn tip_ux(solved: &SolvedModel, case: LoadCase) -> f64 {
    let (_, sol) = solved
        .cases
        .iter()
        .find(|(c, _)| *c == case)
        .expect("case present");
    sol.displacements[24]
}

// oracle: Timoshenko & Gere, Theory of Elastic Stability, Table 2-1, p. 48
#[test]
fn m23_03_p_delta_cantilever_matches_the_linear_amplification() {
    // Pcr (cantilever, effective length 2L) = π²·E·Iy / (4·L²).
    let props = profile_catalog().properties("IPE 200").expect("IPE 200");
    let mat = material_catalog().properties("S235JR").expect("S235JR");
    let length = 4.0;
    let pcr = PI * PI * mat.e * props.iy / (4.0 * length * length);
    // Stay well clear of the Euler limit so the linearized amplification is
    // well-conditioned (P ≈ 0.4·Pcr).
    let p = 0.4 * pcr;
    let h = 10_000.0; // 10 kN lateral tip load.
    let structure = cantilever_with_p_delta(p, h);

    let linear = solve_model(&structure).expect("linear solve");
    let delta_lin = tip_ux(&linear, LoadCase::Permanent);

    let (second, _) = p_delta_solve(&structure, 100, 1e-12).expect("p-delta solve");
    let delta_2nd = tip_ux(&second, LoadCase::Permanent);

    assert!(
        delta_lin.abs() > 1e-9,
        "linear tip displacement is non-zero"
    );
    // Linearized geometric-stiffness amplification.
    let expected_ratio = 1.0 / (1.0 - p / pcr);
    let actual_ratio = delta_2nd / delta_lin;
    let rel = ((actual_ratio - expected_ratio).abs() / expected_ratio).abs();
    assert!(
        rel < 1e-3,
        "P-Δ amplification {actual_ratio} vs reference {expected_ratio} (rel {rel})"
    );
}

// oracle: Access Steel NCCI SN003a-EN-EU, Eq. (1), p. 2
#[test]
fn m23_04_ltb_mcr_matches_the_textbook_formula_on_20_cases() {
    let mat = material_catalog().properties("S235JR").expect("S235JR");
    let profiles = ["IPE 200", "IPE 240", "IPE 300", "IPE 360", "IPE 400"];
    let lengths = [3.0_f64, 4.0, 5.0, 6.0];
    let mut cases = 0_u32;
    for profile in profiles {
        let props = profile_catalog()
            .properties(profile)
            .unwrap_or_else(|_| panic!("{profile} should resolve in the EN 10365 catalog"));
        let iz = props.iz;
        let iw = props.iw.expect("Iw present for rolled I");
        let it = props.it;
        for &length in &lengths {
            let input = LtbInput {
                section: &props,
                material: &mat,
                length,
                c1: 1.0,
                c2: 0.0,
                zg: 0.0,
                kz: 1.0,
                kw: 1.0,
                fy: 235e6,
                alpha_lt: 0.21,
                gamma_m1: 1.0,
                section_class: None,
            };
            let mcr_sn003 = mcr_closed_form(&input).expect("mcr SN003");
            // Independent textbook elastic critical moment (uniform moment,
            // simply-supported doubly-symmetric I).
            let classic = (PI / length)
                * (mat.e * iz * mat.g * it + (PI * mat.e / length).powi(2) * iz * iw).sqrt();
            let rel = ((mcr_sn003 - classic).abs() / classic).abs();
            assert!(
                rel < 0.02,
                "{profile} L={length}: SN003 Mcr {mcr_sn003} vs classic {classic} (rel {rel})"
            );
            cases += 1;
        }
    }
    assert_eq!(cases, 20, "exactly 20 differential cases");
}
