//! St-Venant torsion check with combined actions (M22.07). Closed sections
//! (CHS/RHS) are checked exactly with Bredt's formula; open sections use
//! the St-Venant shear stress `tau_t = T t / It` and carry an explicit
//! flag: the warping torsion is NOT modelled, which the report states.
//!
//! Extends the §6.2.7 combined-stress logic of [`crate::en1993`].

use rdm_model::SectionShape;

use serde::Serialize;

use crate::Ec3Error;

/// Torsion verification of one member section.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TorsionReport {
    /// Applied torsional moment `TEd` (N·m).
    pub t_ed: f64,
    /// Torsional shear stress (Pa).
    pub tau_t: f64,
    /// Von Mises stress including axial + bending + shear (Pa).
    pub sigma_vm: f64,
    /// Utilization against `fy/gamma_M0`.
    pub utilization: f64,
    /// True for closed sections (Bredt), false for open sections.
    pub closed_section: bool,
    /// Explicit warning that warping torsion is not modelled (open sections).
    pub warping_not_modelled: bool,
}

/// Torsional shear stress of a section under `TEd` (EN 1993-1-1 §6.2.7):
/// closed sections follow Bredt `tau = T/(2 A0 t)`, open sections the
/// thin-walled `tau = T tw/It`.
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] when the section lacks the
/// thickness data the model needs.
pub fn torsional_shear_stress(
    t_ed: f64,
    props: &rdm_model::SectionProperties,
) -> Result<f64, Ec3Error> {
    match props.shape {
        SectionShape::CircularHollow | SectionShape::RectangularHollow => {
            let h = props.h.ok_or_else(missing_dims)?;
            let t = props.tw.ok_or_else(missing_dims)?;
            let a0 = if matches!(props.shape, SectionShape::CircularHollow) {
                std::f64::consts::PI * (h - t) * (h - t) / 4.0
            } else {
                let b = props.b.ok_or_else(missing_dims)?;
                (h - t) * (b - t)
            };
            if a0 <= 0.0 || t <= 0.0 {
                return Err(missing_dims());
            }
            Ok(t_ed.abs() / (2.0 * a0 * t))
        }
        _ => {
            let tw = props.tw.ok_or_else(missing_dims)?;
            let t_max = if let Some(tf) = props.tf {
                tw.max(tf)
            } else {
                tw
            };
            if props.it <= 0.0 || t_max <= 0.0 {
                return Err(missing_dims());
            }
            Ok(t_ed.abs() * t_max / props.it)
        }
    }
}

/// Runs the combined torsion check; closed sections are exact, open
/// sections carry the warping flag.
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] when the shear areas or section
/// moduli cannot be derived.
pub fn torsion_check(
    n_ed: f64,
    my_ed: f64,
    mz_ed: f64,
    vz_ed: f64,
    t_ed: f64,
    props: &rdm_model::SectionProperties,
    fy: f64,
) -> Result<TorsionReport, Ec3Error> {
    let tau_t = torsional_shear_stress(t_ed, props)?;
    let sigma = crate::en1993::von_mises_stress(n_ed, my_ed, mz_ed, vz_ed, t_ed, props)?;
    let closed = matches!(
        props.shape,
        SectionShape::CircularHollow | SectionShape::RectangularHollow
    );
    Ok(TorsionReport {
        t_ed,
        tau_t,
        sigma_vm: sigma,
        utilization: sigma / fy,
        closed_section: closed,
        warping_not_modelled: !closed,
    })
}

fn missing_dims() -> Ec3Error {
    Ec3Error::CheckUnavailable(
        "the section lacks the dimensional data the torsion model needs".to_owned(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::{assert_abs_diff_eq, assert_relative_eq};

    fn catalog(name: &str) -> rdm_model::SectionProperties {
        crate::profile_catalog().properties(name).expect(name)
    }

    #[test]
    fn closed_sections_are_exact() {
        // CHS: Bredt tau = T/(2 A0 t) with A0 = pi (d-t)^2/4.
        let chs = catalog("CHS 114.3x6");
        let t = 1e3; // N·m
        let d = chs.h.expect("d");
        let tw = chs.tw.expect("t");
        let a0 = std::f64::consts::PI * (d - tw) * (d - tw) / 4.0;
        let report = torsion_check(0.0, 0.0, 0.0, 0.0, t, &chs, 235e6).expect("torsion");
        assert!(report.closed_section);
        assert!(!report.warping_not_modelled);
        assert_relative_eq!(report.tau_t, t / (2.0 * a0 * tw), epsilon = 1e-12);
        // RHS: A0 = (h-t)(b-t).
        let rhs = catalog("RHS 120x60x5");
        let h = rhs.h.expect("h");
        let b = rhs.b.expect("b");
        let a0_rhs = (h - rhs.tw.expect("t")) * (b - rhs.tw.expect("t2"));
        let rep2 = torsion_check(0.0, 0.0, 0.0, 0.0, 1e3, &rhs, 235e6).expect("torsion");
        assert!(rep2.closed_section);
        assert_relative_eq!(
            rep2.tau_t,
            1e3 / (2.0 * a0_rhs * rhs.tw.expect("t3")),
            max_relative = 2e-6
        );
    }

    #[test]
    fn open_sections_carry_the_warping_flag() {
        let ipe = catalog("IPE 200");
        let report = torsion_check(0.0, 0.0, 0.0, 0.0, 1e3, &ipe, 235e6).expect("torsion");
        assert!(!report.closed_section);
        assert!(report.warping_not_modelled);
        // St-Venant tau = T tw / It.
        assert_relative_eq!(
            report.tau_t,
            1e3 * ipe.tw.expect("tw").max(ipe.tf.unwrap_or(0.0)) / ipe.it,
            epsilon = 1e-12
        );
        // The utilization mixes bending and torsion.
        let with_bending = torsion_check(0.0, 1e4, 0.0, 0.0, 1e3, &ipe, 235e6).expect("torsion");
        assert!(with_bending.utilization > report.utilization);
    }

    #[test]
    fn utilization_is_finite_and_positive() {
        let ipe = catalog("IPE 200");
        let report = torsion_check(1e4, 1e4, 1e3, 1e3, 500.0, &ipe, 235e6).expect("torsion");
        assert!(report.utilization.is_finite() && report.utilization > 0.0);
        assert_abs_diff_eq!(report.t_ed, 500.0, epsilon = 1e-12);
    }
}
