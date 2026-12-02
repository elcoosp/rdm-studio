//! M21.33 — the always-visible equilibrium banner's engine: ΣF applied
//! vs ΣR reactions per elementary case, with the relative residual
//! threshold of the done-criterion (error state when the residual
//! exceeds `1e-6`).
//!
//! ΣF applied reuses the solver's own load assembly
//! ([`crate::loads::assemble_case_vector`]) so the banner's totals are
//! exact by construction (the same code path that built the stiffness
//! system's right-hand side).

use rdm_model::{LoadCase, Structure};

use crate::loads::{BeamElementData, LoadVectorError, assemble_case_vector};

/// One equilibrium check of one elementary case.
#[derive(Debug, Clone, PartialEq)]
pub struct EquilibriumReport {
    /// Case code (`G`, `Q`, …).
    pub case_code: String,
    /// ΣF applied (N), global XYZ.
    pub sum_applied: [f64; 3],
    /// ΣR reactions (N), global XYZ.
    pub sum_reactions: [f64; 3],
    /// Relative residual `|ΣF + ΣR| / scale` with
    /// `scale = max(|ΣF|, |ΣR|, 1 N)`.
    pub residual_relative: f64,
    /// `true` when `residual_relative ≤ 1e-6`.
    pub ok: bool,
}

/// Relative residual threshold of the banner (M21.33 done-criterion).
pub const EQUILIBRIUM_TOLERANCE: f64 = 1e-6;

/// Checks ΣF applied vs ΣR for one elementary case.
///
/// `reactions` is the solver's flat `[6n]` reaction vector (N / N·m) of
/// the same case; ΣR sums its translational components over every node.
///
/// # Errors
///
/// Propagates load-assembly failures (unknown member references).
pub fn equilibrium_check(
    structure: &Structure,
    elements: &[BeamElementData],
    case: LoadCase,
    reactions: &[f64],
) -> Result<EquilibriumReport, LoadVectorError> {
    let rhs = assemble_case_vector(structure, elements, case)?;
    let ndof = rhs.len();
    if reactions.len() != ndof {
        return Err(LoadVectorError::UnknownBeam(ndof as u32));
    }
    let mut sum_applied = [0.0_f64; 3];
    let mut sum_reactions = [0.0_f64; 3];
    for node in 0..structure.nodes.len() {
        let base = 6 * node;
        for (component, slot) in sum_applied.iter_mut().enumerate() {
            *slot += rhs[base + component];
        }
        for (component, slot) in sum_reactions.iter_mut().enumerate() {
            *slot += reactions[base + component];
        }
    }
    let residual = [
        sum_applied[0] + sum_reactions[0],
        sum_applied[1] + sum_reactions[1],
        sum_applied[2] + sum_reactions[2],
    ];
    let norm = |v: &[f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let scale = norm(&sum_applied).max(norm(&sum_reactions)).max(1.0);
    let residual_relative = norm(&residual) / scale;
    Ok(EquilibriumReport {
        case_code: case.code().to_owned(),
        sum_applied,
        sum_reactions,
        residual_relative,
        ok: residual_relative <= EQUILIBRIUM_TOLERANCE,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loads::build_elements;
    use approx::assert_abs_diff_eq;
    use rdm_model::{
        Beam, GlobalForces, Load, LoadKind, MaterialProperties, Node, SectionProperties,
        SectionShape, Support,
    };

    fn cantilever_with_tip_load() -> Structure {
        let mut s = Structure::default();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 4.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s.sections.insert(
            "IPE 200".to_owned(),
            SectionProperties {
                shape: SectionShape::DoubleSymmetricI,
                a: 2.848e-3,
                iy: 1.943e-5,
                iz: 1.424e-6,
                it: 6.846e-8,
                iw: Some(1.2746e-8),
                wel_y: 1.943e-4,
                wel_z: 2.847e-5,
                wpl_y: Some(2.206e-4),
                wpl_z: Some(4.461e-5),
                h: Some(0.2),
                b: Some(0.1),
                tw: Some(0.0056),
                tf: Some(0.0085),
                r: Some(0.012),
            },
        );
        s.materials.insert(
            "S235JR".to_owned(),
            MaterialProperties {
                e: 210e9,
                g: 81e9,
                nu: 0.3,
                rho: 7850.0,
                fy: 235e6,
                fu: 360e6,
                alpha_t: 1.2e-5,
            },
        );
        s.supports.push(Support {
            node_id: 1,
            locked_dofs: [true; 6],
            spring_stiffness: [0.0; 6],
            incline: None,
            settlement: [0.0; 6],
        });
        s.loads.push(Load {
            case: LoadCase::Permanent,
            kind: LoadKind::Nodal {
                node_id: 2,
                forces: GlobalForces::vertical(-10_000.0),
            },
        });
        s
    }

    #[test]
    fn sum_applied_matches_the_load_and_self_weight() {
        let s = cantilever_with_tip_load();
        let elements = build_elements(&s).expect("elements");
        let report =
            equilibrium_check(&s, &elements, LoadCase::Permanent, &[0.0; 12]).expect("check");
        // Tip load −10 kN plus self-weight ρ·A·L·g downward.
        let self_weight = 7850.0 * 2.848e-3 * 4.0 * 9.80665;
        assert_abs_diff_eq!(
            report.sum_applied[2],
            -10_000.0 - self_weight,
            epsilon = 1e-6
        );
        assert_abs_diff_eq!(report.sum_applied[0], 0.0, epsilon = 1e-12);
    }

    #[test]
    fn exact_reactions_close_the_equilibrium_to_1e6() {
        let s = cantilever_with_tip_load();
        let elements = build_elements(&s).expect("elements");
        // Clamped cantilever: the support carries the tip load plus the
        // self-weight (analytic reactions, sign = forces on structure).
        let self_weight = 7850.0 * 2.848e-3 * 4.0 * 9.80665;
        let mut reactions = vec![0.0_f64; 12];
        reactions[2] = 10_000.0 + self_weight;
        let report =
            equilibrium_check(&s, &elements, LoadCase::Permanent, &reactions).expect("check");
        assert!(report.ok, "residual {}", report.residual_relative);
        assert_abs_diff_eq!(report.residual_relative, 0.0, epsilon = 1e-9);
        assert_abs_diff_eq!(
            report.sum_reactions[2],
            10_000.0 + self_weight,
            epsilon = 1e-6
        );
    }

    #[test]
    fn corrupted_reactions_trip_the_error_state() {
        let s = cantilever_with_tip_load();
        let elements = build_elements(&s).expect("elements");
        let mut reactions = vec![0.0_f64; 12];
        reactions[2] = 5_000.0; // half the required reaction
        let report =
            equilibrium_check(&s, &elements, LoadCase::Permanent, &reactions).expect("check");
        assert!(!report.ok);
        assert!(report.residual_relative > 0.3);
    }
}
