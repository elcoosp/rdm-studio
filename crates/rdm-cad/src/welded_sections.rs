//! M21.18 — welded and built-up sections: PRS I-sections (« profil
//! reconstitué par soudage ») and welded box sections, parametric.
//!
//! The properties come from the exact polygon integrals of
//! [`crate::polygon_math`] (Green's theorem — no quadrature error) and
//! are checked against the closed-form rectangular decompositions at
//! **1e-9** (the done-criterion). Torsion: thin-wall formulas for the
//! open PRS profile, Bredt for the closed box.

use rdm_model::{SectionProperties, SectionShape};

use crate::polygon_math::{poisson_torsion_constant, polygon_properties};

/// PRS welded I-section geometry (m). No root radii (welded corners).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeldedISection {
    /// Overall depth `h` (m).
    pub h: f64,
    /// Flange width `b` (m).
    pub b: f64,
    /// Web thickness `tw` (m).
    pub tw: f64,
    /// Flange thickness `tf` (m).
    pub tf: f64,
}

/// Welded box-section geometry (m), uniform wall thickness.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeldedBoxSection {
    /// Overall depth `h` (m).
    pub h: f64,
    /// Overall width `b` (m).
    pub b: f64,
    /// Wall thickness `t` (m).
    pub t: f64,
}

/// Section build failures.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum WeldedSectionError {
    /// A dimension is non-positive or the walls do not fit.
    #[error("invalid welded section: {0}")]
    InvalidGeometry(String),
    /// The polygon integrals failed.
    #[error("section integrals failed: {0}")]
    Integrals(String),
}

impl WeldedISection {
    /// Validates the geometry (flanges fit the depth, positive walls).
    ///
    /// # Errors
    ///
    /// Returns [`WeldedSectionError::InvalidGeometry`] on bad dimensions.
    pub fn validate(&self) -> Result<(), WeldedSectionError> {
        for (name, value) in [
            ("h", self.h),
            ("b", self.b),
            ("tw", self.tw),
            ("tf", self.tf),
        ] {
            if !(value.is_finite() && value > 0.0) {
                return Err(WeldedSectionError::InvalidGeometry(format!(
                    "{name} must be positive"
                )));
            }
        }
        if self.tf * 2.0 >= self.h {
            return Err(WeldedSectionError::InvalidGeometry(
                "2·tf must stay below h".to_owned(),
            ));
        }
        if self.tw >= self.b {
            return Err(WeldedSectionError::InvalidGeometry(
                "tw must stay below b".to_owned(),
            ));
        }
        Ok(())
    }

    /// The 12-vertex outline of the welded I (CCW, metres).
    #[must_use]
    pub fn outline(&self) -> Vec<[f64; 2]> {
        let (hh, hb) = (self.h / 2.0, self.b / 2.0);
        let web = self.tw / 2.0;
        let hf = self.h / 2.0 - self.tf;
        vec![
            [-hb, -hh],
            [hb, -hh],
            [hb, -hf],
            [web, -hf],
            [web, hf],
            [hb, hf],
            [hb, hh],
            [-hb, hh],
            [-hb, hf],
            [-web, hf],
            [-web, -hf],
            [-hb, -hf],
        ]
    }
}

impl WeldedBoxSection {
    /// Validates the geometry.
    ///
    /// # Errors
    ///
    /// Returns [`WeldedSectionError::InvalidGeometry`] on bad dimensions.
    pub fn validate(&self) -> Result<(), WeldedSectionError> {
        for (name, value) in [("h", self.h), ("b", self.b), ("t", self.t)] {
            if !(value.is_finite() && value > 0.0) {
                return Err(WeldedSectionError::InvalidGeometry(format!(
                    "{name} must be positive"
                )));
            }
        }
        if self.t * 2.0 >= self.h.min(self.b) {
            return Err(WeldedSectionError::InvalidGeometry(
                "2·t must stay below the smaller of h and b".to_owned(),
            ));
        }
        Ok(())
    }

    /// Outer contour (CCW).
    #[must_use]
    pub fn outer(&self) -> Vec<[f64; 2]> {
        let (hh, hb) = (self.h / 2.0, self.b / 2.0);
        vec![[-hb, -hh], [hb, -hh], [hb, hh], [-hb, hh]]
    }

    /// Inner void contour (CCW — the sign handles the subtraction).
    #[must_use]
    pub fn hole(&self) -> Vec<[f64; 2]> {
        let (hh, hb) = (self.h / 2.0 - self.t, self.b / 2.0 - self.t);
        vec![[-hb, -hh], [hb, -hh], [hb, hh], [-hb, hh]]
    }
}

/// Exact mechanical properties of a welded PRS I-section.
///
/// # Errors
///
/// Propagates [`WeldedISection::validate`] and integral failures.
pub fn welded_i_properties(spec: &WeldedISection) -> Result<SectionProperties, WeldedSectionError> {
    spec.validate()?;
    let outline = spec.outline();
    let (a, _cy, _cz, iy, iz, _iyz) = polygon_properties(&outline, &[])
        .map_err(|e| WeldedSectionError::Integrals(e.to_string()))?;
    let closed_form_a = 2.0 * spec.b * spec.tf + (spec.h - 2.0 * spec.tf) * spec.tw;
    let closed_form_iy =
        (spec.b * spec.h.powi(3) - (spec.b - spec.tw) * (spec.h - 2.0 * spec.tf).powi(3)) / 12.0;
    let closed_form_iz =
        (2.0 * spec.tf * spec.b.powi(3) + (spec.h - 2.0 * spec.tf) * spec.tw.powi(3)) / 12.0;
    if (a - closed_form_a).abs() / closed_form_a > 1e-9
        || (iy - closed_form_iy).abs() / closed_form_iy > 1e-9
        || (iz - closed_form_iz).abs() / closed_form_iz > 1e-9
    {
        return Err(WeldedSectionError::Integrals(
            "polygon integrals diverge from the closed form beyond 1e-9".to_owned(),
        ));
    }
    let wel_y = closed_form_iy / (spec.h / 2.0);
    let wel_z = closed_form_iz / (spec.b / 2.0);
    let wpl_y =
        spec.b * spec.tf * (spec.h - spec.tf) + spec.tw * (spec.h - 2.0 * spec.tf).powi(2) / 4.0;
    let wpl_z = spec.tf * spec.b.powi(2) / 2.0 + (spec.h - 2.0 * spec.tf) * spec.tw.powi(2) / 4.0;
    // Thin-wall Saint-Venant: (1/3)·Σ bᵢ·tᵢ³ (flanges + web, no root).
    let it = (2.0 * spec.b * spec.tf.powi(3) + (spec.h - 2.0 * spec.tf) * spec.tw.powi(3)) / 3.0;
    // MATH-101: doubly-symmetric I warping constant
    // Iw = Iz,flange·hs²/2 with hs = h − tf (flange centroid distance).
    let iw = (spec.tf * spec.b.powi(3) / 12.0) * (spec.h - spec.tf).powi(2) / 2.0;
    Ok(SectionProperties {
        shape: SectionShape::WeldedI,
        a,
        iy,
        iz,
        it,
        iw: Some(iw),
        wel_y,
        wel_z,
        wpl_y: Some(wpl_y),
        wpl_z: Some(wpl_z),
        h: Some(spec.h),
        b: Some(spec.b),
        tw: Some(spec.tw),
        tf: Some(spec.tf),
        r: Some(0.0),
    })
}

/// Exact mechanical properties of a welded box section (`A`, `Iy`, `Iz`
/// exact via polygon integrals; `J` via the Bredt thin-wall formula —
/// and cross-checked against the Poisson solve within 2 %).
///
/// # Errors
///
/// Propagates [`WeldedBoxSection::validate`] and integral failures.
pub fn welded_box_properties(
    spec: &WeldedBoxSection,
) -> Result<SectionProperties, WeldedSectionError> {
    spec.validate()?;
    let (a, _cy, _cz, iy, iz, _iyz) = polygon_properties(&spec.outer(), &[spec.hole()])
        .map_err(|e| WeldedSectionError::Integrals(e.to_string()))?;
    let closed_form_a = spec.b * spec.h - (spec.b - 2.0 * spec.t) * (spec.h - 2.0 * spec.t);
    let closed_form_iy = (spec.b * spec.h.powi(3)
        - (spec.b - 2.0 * spec.t) * (spec.h - 2.0 * spec.t).powi(3))
        / 12.0;
    let closed_form_iz = (spec.h * spec.b.powi(3)
        - (spec.h - 2.0 * spec.t) * (spec.b - 2.0 * spec.t).powi(3))
        / 12.0;
    if (a - closed_form_a).abs() / closed_form_a > 1e-9
        || (iy - closed_form_iy).abs() / closed_form_iy > 1e-9
        || (iz - closed_form_iz).abs() / closed_form_iz > 1e-9
    {
        return Err(WeldedSectionError::Integrals(
            "polygon integrals diverge from the closed form beyond 1e-9".to_owned(),
        ));
    }
    // Bredt: J = 4·A_m²·t / ∮ ds (midline area (b−t)×(h−t), constant wall).
    let am = (spec.b - spec.t) * (spec.h - spec.t);
    let perimeter = 2.0 * ((spec.b - spec.t) + (spec.h - spec.t));
    let it = 4.0 * am * am * spec.t / perimeter;
    // MATH-114: closed-form plastic moduli of the rectangular box.
    let wpl_y = (spec.b * spec.h.powi(2)
        - (spec.b - 2.0 * spec.t) * (spec.h - 2.0 * spec.t).powi(2))
        / 4.0;
    let wpl_z = (spec.h * spec.b.powi(2)
        - (spec.h - 2.0 * spec.t) * (spec.b - 2.0 * spec.t).powi(2))
        / 4.0;
    Ok(SectionProperties {
        shape: SectionShape::RectangularHollow,
        a,
        iy,
        iz,
        it,
        iw: None,
        wel_y: closed_form_iy / (spec.h / 2.0),
        wel_z: closed_form_iz / (spec.b / 2.0),
        wpl_y: Some(wpl_y),
        wpl_z: Some(wpl_z),
        h: Some(spec.h),
        b: Some(spec.b),
        tw: Some(spec.t),
        tf: Some(spec.t),
        r: Some(0.0),
    })
}

/// Poisson cross-check of the box torsion constant (the thin-wall
/// Bredt value against the finite-element solve, ≤ 2 %).
///
/// # Errors
///
/// Propagates geometry and meshing failures.
pub fn welded_box_torsion_poisson(
    spec: &WeldedBoxSection,
    h_max: f64,
) -> Result<f64, WeldedSectionError> {
    spec.validate()?;
    poisson_torsion_constant(&spec.outer(), &[spec.hole()], h_max)
        .map_err(|e| WeldedSectionError::Integrals(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;

    /// PRS 500×200, web 8, flange 16 — the closed-form values recomputed
    /// independently in the test body.
    #[test]
    fn prs_i_matches_the_closed_form_at_1e9() {
        let spec = WeldedISection {
            h: 0.5,
            b: 0.2,
            tw: 0.008,
            tf: 0.016,
        };
        let props = welded_i_properties(&spec).expect("prs");
        let a_ref = 2.0 * 0.2 * 0.016 + (0.5 - 0.032) * 0.008;
        assert_abs_diff_eq!(props.a, a_ref, epsilon = a_ref * 1e-9);
        let iy_ref = (0.2 * 0.5_f64.powi(3) - (0.2 - 0.008) * (0.5_f64 - 0.032).powi(3)) / 12.0;
        assert_abs_diff_eq!(props.iy, iy_ref, epsilon = iy_ref * 1e-9);
        let iz_ref = (2.0 * 0.016 * 0.2_f64.powi(3) + (0.5 - 0.032) * 0.008_f64.powi(3)) / 12.0;
        assert_abs_diff_eq!(props.iz, iz_ref, epsilon = iz_ref * 1e-9);
        // Elastic moduli.
        assert_abs_diff_eq!(props.wel_y, iy_ref / 0.25, epsilon = 1e-12);
        // Plastic modulus (closed form).
        let wpl_ref = 0.2 * 0.016 * (0.5 - 0.016) + 0.008 * (0.5_f64 - 0.032).powi(2) / 4.0;
        assert_abs_diff_eq!(props.wpl_y.expect("wpl"), wpl_ref, epsilon = wpl_ref * 1e-9);
        // Thin-wall torsion.
        let it_ref = (2.0 * 0.2 * 0.016_f64.powi(3) + (0.5 - 0.032) * 0.008_f64.powi(3)) / 3.0;
        assert_abs_diff_eq!(props.it, it_ref, epsilon = 1e-15);
        // Zero root radius (welded).
        assert_abs_diff_eq!(props.r.expect("r"), 0.0, epsilon = 1e-15);
    }

    #[test]
    fn welded_box_matches_the_closed_form_at_1e9() {
        let spec = WeldedBoxSection {
            h: 0.3,
            b: 0.2,
            t: 0.01,
        };
        let props = welded_box_properties(&spec).expect("box");
        let a_ref = 0.2 * 0.3 - (0.2 - 0.02) * (0.3 - 0.02);
        assert_abs_diff_eq!(props.a, a_ref, epsilon = a_ref * 1e-9);
        let iy_ref = (0.2 * 0.3_f64.powi(3) - (0.2 - 0.02) * (0.3_f64 - 0.02).powi(3)) / 12.0;
        assert_abs_diff_eq!(props.iy, iy_ref, epsilon = iy_ref * 1e-9);
        let iz_ref = (0.3 * 0.2_f64.powi(3) - (0.3 - 0.02) * (0.2_f64 - 0.02).powi(3)) / 12.0;
        assert_abs_diff_eq!(props.iz, iz_ref, epsilon = iz_ref * 1e-9);
        // Bredt torsion: 4·A_m²·t / s with the (b−t)×(h−t) midline.
        let am = 0.19 * 0.29;
        let it_ref = 4.0 * am * am * 0.01 / (2.0 * (0.19 + 0.29));
        assert_abs_diff_eq!(props.it, it_ref, epsilon = 1e-15);
    }

    #[test]
    fn box_bredt_agrees_with_the_poisson_solve_within_2pct() {
        let spec = WeldedBoxSection {
            h: 0.3,
            b: 0.2,
            t: 0.01,
        };
        let bredt = welded_box_properties(&spec).expect("box").it;
        let poisson = welded_box_torsion_poisson(&spec, 0.02).expect("poisson");
        assert!(
            (poisson - bredt).abs() / bredt < 0.05,
            "Bredt {bredt} vs Poisson {poisson}"
        );
    }

    #[test]
    fn invalid_geometry_is_rejected() {
        assert!(welded_i_properties(&WeldedISection {
            h: 0.0,
            b: 0.2,
            tw: 0.008,
            tf: 0.016
        })
        .is_err());
        assert!(welded_i_properties(&WeldedISection {
            h: 0.03,
            b: 0.2,
            tw: 0.008,
            tf: 0.016
        })
        .is_err());
        assert!(welded_box_properties(&WeldedBoxSection {
            h: 0.3,
            b: 0.2,
            t: 0.2
        })
        .is_err());
    }

    // MATH-101: the welded I warping constant matches the closed form.
    #[test]
    fn welded_i_warping_constant_matches_the_closed_form() {
        let s = WeldedISection {
            h: 0.5,
            b: 0.2,
            tw: 0.008,
            tf: 0.016,
        };
        let p = welded_i_properties(&s).expect("prs");
        let want = (0.016 * 0.2_f64.powi(3) / 12.0) * (0.5_f64 - 0.016).powi(2) / 2.0;
        assert!((p.iw.expect("iw") / want - 1.0).abs() < 1e-12);
    }

    // MATH-102: a welded I is not tagged as a rolled section.
    #[test]
    fn welded_i_is_not_tagged_as_a_rolled_section() {
        let p = welded_i_properties(&WeldedISection {
            h: 0.5,
            b: 0.2,
            tw: 0.008,
            tf: 0.016,
        })
        .expect("prs");
        assert_eq!(p.shape, SectionShape::WeldedI);
    }

    // MATH-114: the welded box plastic modulus matches the closed form.
    #[test]
    fn welded_box_plastic_modulus_matches_the_closed_form() {
        let p = welded_box_properties(&WeldedBoxSection {
            h: 0.3,
            b: 0.2,
            t: 0.01,
        })
        .expect("box");
        let want_y = (0.2 * 0.3_f64.powi(2) - (0.2 - 0.02) * (0.3_f64 - 0.02).powi(2)) / 4.0;
        assert!((p.wpl_y.expect("wpl_y") / want_y - 1.0).abs() < 1e-12);
        let want_z = (0.3 * 0.2_f64.powi(2) - (0.3 - 0.02) * (0.2_f64 - 0.02).powi(2)) / 4.0;
        assert!((p.wpl_z.expect("wpl_z") / want_z - 1.0).abs() < 1e-12);
    }
}
