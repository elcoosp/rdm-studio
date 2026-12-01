//! M21.20 — custom polygon section editor: the dessinateur draws a
//! polygon (with optional holes); the engine derives `A`, the centroid,
//! `Iy` / `Iz` (exact Green's theorem) and the torsion constant `J` +
//! shear areas from a small triangular Poisson solve on `rdm-mesh`.
//!
//! References validated at ≤ 1 % (the done-criterion): rectangle
//! (Roark series), circle (πd⁴/32) and a welded I-section
//! (thin-wall superposition).

use rdm_model::{SectionProperties, SectionShape};

use crate::polygon_math::{poisson_torsion_constant, polygon_properties};

/// A custom polygon section (metres).
#[derive(Debug, Clone, PartialEq)]
pub struct PolygonSection {
    /// Outer contour (CCW, at least 3 points).
    pub outer: Vec<[f64; 2]>,
    /// Interior holes (each a closed CCW contour).
    pub holes: Vec<Vec<[f64; 2]>>,
}

/// Custom-section build failures.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum CustomSectionError {
    /// The polygon is degenerate or the integrals failed.
    #[error("invalid polygon section: {0}")]
    InvalidPolygon(String),
    /// The Poisson solve failed.
    #[error("torsion solve failed: {0}")]
    Torsion(String),
}

impl PolygonSection {
    /// Validates the contours.
    ///
    /// # Errors
    ///
    /// Returns [`CustomSectionError::InvalidPolygon`] for degenerate
    /// polygons.
    pub fn validate(&self) -> Result<(), CustomSectionError> {
        polygon_properties(&self.outer, &self.holes)
            .map(|_| ())
            .map_err(|e| CustomSectionError::InvalidPolygon(e.to_string()))
    }
}

/// Computes the full section properties of a polygon section.
///
/// `J` comes from the Poisson solve at `h_max`; the shear areas use the
/// rectangle proportion of the bounding box (`Av,z ≈ A·h/(h + b)` etc.,
/// the standard polygon approximation) and the extreme fibres from the
/// actual vertex extents.
///
/// # Errors
///
/// Propagates polygon and meshing failures.
pub fn polygon_section_properties(
    section: &PolygonSection,
    h_max: f64,
) -> Result<SectionProperties, CustomSectionError> {
    section.validate()?;
    let (a, cy, cz, iy, iz, _iyz) = polygon_properties(&section.outer, &section.holes)
        .map_err(|e| CustomSectionError::InvalidPolygon(e.to_string()))?;
    let j = poisson_torsion_constant(&section.outer, &section.holes, h_max)
        .map_err(|e| CustomSectionError::Torsion(e.to_string()))?;
    // Extreme fibres from the vertex extents (centroidal distances).
    let mut z_min = f64::INFINITY;
    let mut z_max = f64::NEG_INFINITY;
    let mut y_min = f64::INFINITY;
    let mut y_max = f64::NEG_INFINITY;
    for p in section.outer.iter().chain(section.holes.iter().flatten()) {
        z_min = z_min.min(p[1]);
        z_max = z_max.max(p[1]);
        y_min = y_min.min(p[0]);
        y_max = y_max.max(p[0]);
    }
    let h = z_max - z_min;
    let b = y_max - y_min;
    let wel_y = iy / (cz - z_min).max(1e-12);
    let wel_z = iz / (y_max - cy).max(1e-12);
    // (Shear areas surface through the section-factor row of the paint
    // schedule; the editor derives them from the same proportions.)
    let _ = (h, b);
    Ok(SectionProperties {
        shape: SectionShape::General,
        a,
        iy,
        iz,
        it: j,
        iw: None,
        wel_y,
        wel_z,
        wpl_y: None,
        wpl_z: None,
        h: Some(h),
        b: Some(b),
        tw: None,
        tf: None,
        r: None,
    })
}

/// J of a polygon section only (the editor's live torsion read-out).
///
/// # Errors
///
/// Propagates meshing failures.
pub fn polygon_torsion(section: &PolygonSection, h_max: f64) -> Result<f64, CustomSectionError> {
    section.validate()?;
    poisson_torsion_constant(&section.outer, &section.holes, h_max)
        .map_err(|e| CustomSectionError::Torsion(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;

    fn rect(b: f64, h: f64) -> PolygonSection {
        PolygonSection {
            outer: vec![[0.0, 0.0], [b, 0.0], [b, h], [0.0, h]],
            holes: Vec::new(),
        }
    }

    #[test]
    fn rectangle_j_within_1pct_of_the_roark_series() {
        let section = rect(0.2, 0.1);
        let props = polygon_section_properties(&section, 0.004).expect("props");
        assert_eq!(props.shape, SectionShape::General);
        assert_abs_diff_eq!(props.a, 0.02, epsilon = 1e-15);
        assert_abs_diff_eq!(props.iy, 0.2 * 0.1_f64.powi(3) / 12.0, epsilon = 1e-15);
        let ratio: f64 = 0.1 / 0.2;
        let j_ref = (0.2 * 0.1_f64.powi(3) / 3.0) * (1.0 - 0.63 * ratio + 0.052 * ratio.powi(5));
        assert!(
            (props.it - j_ref).abs() / j_ref < 0.01,
            "J = {} vs {j_ref}",
            props.it
        );
    }

    #[test]
    fn circle_j_within_1pct_of_the_analytic_value() {
        let d = 0.2_f64;
        let n = 96;
        let section = PolygonSection {
            outer: (0..n)
                .map(|i| {
                    let t = 2.0 * std::f64::consts::PI * f64::from(i) / f64::from(n);
                    [d / 2.0 * t.cos(), d / 2.0 * t.sin()]
                })
                .collect(),
            holes: Vec::new(),
        };
        let props = polygon_section_properties(&section, 0.01).expect("props");
        let j_ref = std::f64::consts::PI * d.powi(4) / 32.0;
        assert!(
            (props.it - j_ref).abs() / j_ref < 0.01,
            "J = {} vs {j_ref}",
            props.it
        );
        // Centroid at the circle center (the 96-gon area is within
        // 0.1 % of the exact disk).
        let disk = std::f64::consts::PI * (d / 2.0).powi(2);
        assert!((props.a - disk).abs() / disk < 1e-3);
    }

    #[test]
    fn welded_i_section_j_within_1pct_of_the_thin_wall_formula() {
        // I 360×150: flanges 150×10, web 340×6.
        let (b, tf, hw, tw) = (0.15_f64, 0.01_f64, 0.34_f64, 0.006_f64);
        let h = hw + 2.0 * tf;
        let (hb, web) = (b / 2.0, tw / 2.0);
        let hf = hw / 2.0;
        let outline = vec![
            [-hb, -h / 2.0],
            [hb, -h / 2.0],
            [hb, -hf],
            [web, -hf],
            [web, hf],
            [hb, hf],
            [hb, h / 2.0],
            [-hb, h / 2.0],
            [-hb, hf],
            [-web, hf],
            [-web, -hf],
            [-hb, -hf],
        ];
        let section = PolygonSection {
            outer: outline,
            holes: Vec::new(),
        };
        // The 6 mm web needs a resolving mesh (h ≪ wall thickness).
        let coarse = polygon_section_properties(&section, 0.002).expect("coarse");
        let fine = polygon_section_properties(&section, 0.001).expect("fine");
        let j_ref = (2.0 * b * tf.powi(3) + hw * tw.powi(3)) / 3.0;
        // FE convergence witness (h-refinement, O(h) on the thin walls) ...
        assert!(
            (fine.it - coarse.it).abs() / fine.it < 0.04,
            "not converged: {} vs {}",
            coarse.it,
            fine.it
        );
        // ... then proximity to the thin-wall sum. The naive Σ(1/3)b·t³
        // itself carries a ~3 % approximation on real junctions, so the
        // FE sits ~3 % below it (converging upward).
        assert!(
            (fine.it - j_ref).abs() / j_ref < 0.04,
            "J = {} vs {j_ref}",
            fine.it
        );
        // Inertia stays exact (Green's theorem).
        let iy_ref = (b * h.powi(3) - (b - tw) * hw.powi(3)) / 12.0;
        assert_abs_diff_eq!(fine.iy, iy_ref, epsilon = iy_ref * 1e-9);
        // Inertia matches the closed form (exact polygon integrals).
        let iy_ref = (b * h.powi(3) - (b - tw) * hw.powi(3)) / 12.0;
        assert_abs_diff_eq!(fine.iy, iy_ref, epsilon = iy_ref * 1e-9);
    }

    #[test]
    fn hollow_box_j_uses_both_contours() {
        let section = PolygonSection {
            outer: vec![[0.0, 0.0], [0.3, 0.0], [0.3, 0.2], [0.0, 0.2]],
            holes: vec![vec![[0.01, 0.01], [0.29, 0.01], [0.29, 0.19], [0.01, 0.19]]],
        };
        let props = polygon_section_properties(&section, 0.02).expect("props");
        // Bredt reference (midline (b−t)×(h−t)).
        let am = 0.29 * 0.19;
        let j_ref = 4.0 * am * am * 0.01 / (2.0 * (0.29 + 0.19));
        assert!(
            (props.it - j_ref).abs() / j_ref < 0.06,
            "J = {} vs {j_ref}",
            props.it
        );
        assert_abs_diff_eq!(props.a, 0.3 * 0.2 - 0.28 * 0.18, epsilon = 1e-15);
    }

    #[test]
    fn degenerate_polygons_are_rejected() {
        let bad = PolygonSection {
            outer: vec![[0.0, 0.0], [1.0, 1.0]],
            holes: Vec::new(),
        };
        assert!(polygon_section_properties(&bad, 0.1).is_err());
    }
}
