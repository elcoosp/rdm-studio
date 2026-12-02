//! Soil profile, buoyancy and EN 1997-1 partial-factor application (M16.21).
//!
//! Units: lengths in metres, weight densities in kN/m³, shear strengths in
//! kPa, angles in degrees. Ground water applies Archimedes buoyancy
//! `gamma' = gamma_sat - 9.81` below the water table; the effective
//! overburden at foundation level likewise uses `gamma` above the water
//! table and `gamma'` below it.
//!
//! Partial factors are applied the EC7 way: `tan phi'_d = tan phi'_k /
//! gamma_phi'` (never `phi'_d = phi'_k / gamma_phi'`), `c'_d = c'_k /
//! gamma_c'`, `cu_d = cu_k / gamma_cu`. Weight densities carry no partial
//! factor in the French National Annex M sets (`gamma_gamma' = 1.0`).

use crate::error::DesignError;
use serde::{Deserialize, Serialize};

/// Unit weight of water [`kN/m³`].
pub const GAMMA_WATER: f64 = 9.81;

/// One homogeneous soil layer, from the top of the profile downwards.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SoilLayer {
    /// Layer name used in reports.
    pub name: String,
    /// Layer thickness [`m`].
    pub thickness_m: f64,
    /// Bulk (moist) weight density above the water table [`kN/m³`].
    pub gamma_kn_m3: f64,
    /// Saturated weight density below the water table [`kN/m³`]; required
    /// when the water table reaches this layer.
    pub gamma_sat_kn_m3: Option<f64>,
    /// Characteristic effective angle of shearing resistance `phi'_k` [`°`].
    pub phi_prime_deg: Option<f64>,
    /// Characteristic effective cohesion `c'_k` [`kPa`].
    pub c_prime_kpa: Option<f64>,
    /// Characteristic undrained shear strength `cu_k` [`kPa`].
    pub cu_kpa: Option<f64>,
}

impl SoilLayer {
    /// Buoyant (submerged) weight density [`kN/m³`], `gamma_sat - 9.81`.
    ///
    /// # Errors
    ///
    /// [`DesignError::InvalidGeometry`] when `gamma_sat` is missing or would
    /// produce a non-positive buoyant density.
    pub fn gamma_prime(&self) -> Result<f64, DesignError> {
        let sat = self.gamma_sat_kn_m3.ok_or(DesignError::InvalidGeometry {
            reason: format!(
                "layer '{}' is below the water table but has no gamma_sat",
                self.name
            ),
        })?;
        let prime = sat - GAMMA_WATER;
        if prime <= 0.0 {
            return Err(DesignError::InvalidGeometry {
                reason: format!("layer '{}' has gamma_sat <= 9.81 kN/m3", self.name),
            });
        }
        Ok(prime)
    }

    /// Layer bottom depth measured from the top of the profile [`m`].
    #[must_use]
    pub fn bottom_from(&self, top_m: f64) -> f64 {
        top_m + self.thickness_m
    }
}

/// Layered soil profile with optional ground-water level and elasticity
/// parameters for the indicative settlement check.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SoilProfile {
    /// Layers from the top of the profile downwards.
    pub layers: Vec<SoilLayer>,
    /// Ground-water depth below the profile surface [`m`] (None = dry).
    pub ground_water_depth_m: Option<f64>,
    /// Drained elasticity modulus `Es` [`MPa`] for the indicative settlement.
    pub es_mpa: Option<f64>,
    /// Poisson's ratio of the soil (indicative settlement).
    pub nu: Option<f64>,
}

impl SoilProfile {
    /// Validates the profile: positive thicknesses/densities and enough
    /// depth for the foundation.
    ///
    /// # Errors
    ///
    /// [`DesignError::InvalidGeometry`] on non-positive layer thickness or
    /// densities, [`DesignError::DimensionMismatch`] when the foundation
    /// depth exceeds the profile depth.
    pub fn validate(&self, foundation_depth_m: f64) -> Result<(), DesignError> {
        let mut total = 0.0;
        for layer in &self.layers {
            if !crate::f64_gt(layer.thickness_m, 0.0) {
                return Err(DesignError::InvalidGeometry {
                    reason: format!("layer '{}' has a non-positive thickness", layer.name),
                });
            }
            if !crate::f64_gt(layer.gamma_kn_m3, 0.0) {
                return Err(DesignError::InvalidGeometry {
                    reason: format!("layer '{}' has a non-positive gamma", layer.name),
                });
            }
            total = layer.bottom_from(total);
        }
        if foundation_depth_m > total + 1e-9 {
            return Err(DesignError::DimensionMismatch(format!(
                "foundation depth {foundation_depth_m} m exceeds the {total} m soil profile"
            )));
        }
        Ok(())
    }

    /// Effective (buoyant-corrected) overburden stress at `depth_m` [`kPa`]:
    /// `gamma` above the water table, `gamma' = gamma_sat - 9.81` below.
    ///
    /// # Errors
    ///
    /// [`DesignError::InvalidGeometry`] when a submerged layer lacks
    /// `gamma_sat`.
    pub fn effective_overburden(&self, depth_m: f64) -> Result<f64, DesignError> {
        let gw = self.ground_water_depth_m.unwrap_or(f64::INFINITY);
        let mut stress = 0.0;
        let mut top = 0.0;
        for layer in &self.layers {
            let bottom = layer.bottom_from(top);
            if top >= depth_m {
                break;
            }
            let cut = bottom.min(depth_m);
            let span = cut - top;
            if gw <= top {
                // Whole span submerged.
                stress += layer.gamma_prime()? * span;
            } else if gw >= cut {
                // Whole span dry.
                stress += layer.gamma_kn_m3 * span;
            } else {
                let dry = gw - top;
                stress += layer.gamma_kn_m3 * dry;
                stress += layer.gamma_prime()? * (span - dry);
            }
            top = bottom;
        }
        Ok(stress)
    }

    /// Total (unbuoyed) overburden stress at `depth_m` [`kPa`]: `gamma`
    /// above the water table, `gamma_sat` below (Annexe D D.3 surcharge `q`
    /// for the undrained check).
    ///
    /// # Errors
    ///
    /// [`DesignError::InvalidGeometry`] when a submerged layer lacks
    /// `gamma_sat`.
    pub fn total_overburden(&self, depth_m: f64) -> Result<f64, DesignError> {
        let gw = self.ground_water_depth_m.unwrap_or(f64::INFINITY);
        let mut stress = 0.0;
        let mut top = 0.0;
        for layer in &self.layers {
            let bottom = layer.bottom_from(top);
            if top >= depth_m {
                break;
            }
            let cut = bottom.min(depth_m);
            let span = cut - top;
            if gw <= top {
                let sat = layer.gamma_sat_kn_m3.ok_or(DesignError::InvalidGeometry {
                    reason: format!(
                        "layer '{}' is below the water table but has no gamma_sat",
                        layer.name
                    ),
                })?;
                stress += sat * span;
            } else if gw >= cut {
                stress += layer.gamma_kn_m3 * span;
            } else {
                let dry = gw - top;
                let sat = layer.gamma_sat_kn_m3.ok_or(DesignError::InvalidGeometry {
                    reason: format!(
                        "layer '{}' is below the water table but has no gamma_sat",
                        layer.name
                    ),
                })?;
                stress += layer.gamma_kn_m3 * dry;
                stress += sat * (span - dry);
            }
            top = bottom;
        }
        Ok(stress)
    }

    /// Buoyant-corrected weight density of the ground just below the
    /// foundation base [`kN/m³`] (the `gamma'` of the Annex D `0.5 gamma' B'
    /// N_gamma` term).
    ///
    /// `b_prime_m` is the effective base width `B'`: EN 1997-1 Annex D.4
    /// extends the failure zone ~`B'` below the base, so a water table within
    /// `B'` of the base buoys the `gamma` term (MATH-103).
    ///
    /// # Errors
    ///
    /// [`DesignError::InvalidGeometry`] when the base sits at (or beyond)
    /// the profile bottom.
    pub fn gamma_below_base(
        &self,
        base_depth_m: f64,
        b_prime_m: f64,
    ) -> Result<f64, DesignError> {
        let gw = self.ground_water_depth_m.unwrap_or(f64::INFINITY);
        let mut top = 0.0;
        for layer in &self.layers {
            let bottom = layer.bottom_from(top);
            // MATH-104: the founding stratum is the layer strictly BELOW the
            // base (a base on an interface belongs to the lower layer).
            if base_depth_m < bottom - 1e-9 {
                // MATH-103: the failure zone extends ~B' below the base.
                if gw <= base_depth_m + b_prime_m {
                    return layer.gamma_prime();
                }
                return Ok(layer.gamma_kn_m3);
            }
            top = bottom;
        }
        Err(DesignError::InvalidGeometry {
            reason: "foundation base sits below the soil profile".to_owned(),
        })
    }

    /// The layer hosting (or topped by) the foundation base.
    ///
    /// # Errors
    ///
    /// [`DesignError::InvalidGeometry`] when the base is beyond the profile.
    pub fn founding_layer(&self, base_depth_m: f64) -> Result<&SoilLayer, DesignError> {
        let mut top = 0.0;
        for layer in &self.layers {
            let bottom = layer.bottom_from(top);
            // MATH-104: strictly below the base.
            if base_depth_m < bottom - 1e-9 {
                return Ok(layer);
            }
            top = bottom;
        }
        Err(DesignError::InvalidGeometry {
            reason: "foundation base sits below the soil profile".to_owned(),
        })
    }
}

/// EN 1997-1 M-set partial factors applied to `tan phi'`, `c'` and `cu`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SoilFactors {
    /// Partial factor on `tan phi'` (`gamma_phi'`).
    pub gamma_phi: f64,
    /// Partial factor on `c'` (`gamma_c'`).
    pub gamma_cprime: f64,
    /// Partial factor on `cu` (`gamma_cu`).
    pub gamma_cu: f64,
}

impl SoilFactors {
    /// Set M1 — all material factors equal 1.0 (combination C1).
    #[must_use]
    pub fn m1() -> Self {
        Self {
            gamma_phi: 1.0,
            gamma_cprime: 1.0,
            gamma_cu: 1.0,
        }
    }

    /// Set M2 — French NA values 1.25 / 1.25 / 1.4 (combination C2).
    #[must_use]
    pub fn m2() -> Self {
        Self {
            gamma_phi: 1.25,
            gamma_cprime: 1.25,
            gamma_cu: 1.4,
        }
    }

    /// Design design-strength triple of one layer.
    ///
    /// # Errors
    ///
    /// [`DesignError::InvalidGeometry`] on non-finite or negative strengths.
    pub fn apply(&self, layer: &SoilLayer) -> Result<DesignSoil, DesignError> {
        let tan_phi_d = layer
            .phi_prime_deg
            .map(|phi| {
                if !crate::f64_ge(phi, 0.0) {
                    return Err(DesignError::InvalidGeometry {
                        reason: format!("layer '{}' has a negative phi'", layer.name),
                    });
                }
                Ok(phi.to_radians().tan() / self.gamma_phi)
            })
            .transpose()?;
        let c_prime_d = layer
            .c_prime_kpa
            .map(|c| {
                if !crate::f64_ge(c, 0.0) {
                    return Err(DesignError::InvalidGeometry {
                        reason: format!("layer '{}' has a negative c'", layer.name),
                    });
                }
                Ok(c / self.gamma_cprime)
            })
            .transpose()?;
        let cu_d = layer
            .cu_kpa
            .map(|cu| {
                if !crate::f64_gt(cu, 0.0) {
                    return Err(DesignError::InvalidGeometry {
                        reason: format!("layer '{}' must have cu > 0", layer.name),
                    });
                }
                Ok(cu / self.gamma_cu)
            })
            .transpose()?;
        Ok(DesignSoil {
            tan_phi_d,
            c_prime_d_kpa: c_prime_d,
            cu_d_kpa: cu_d,
        })
    }
}

/// Design (factored) shear-strength values of one layer.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DesignSoil {
    /// Design tangent `tan phi'_d = tan phi'_k / gamma_phi'` (None when the
    /// layer is purely undrained).
    pub tan_phi_d: Option<f64>,
    /// Design effective cohesion `c'_d` [`kPa`].
    pub c_prime_d_kpa: Option<f64>,
    /// Design undrained shear strength `cu_d` [`kPa`].
    pub cu_d_kpa: Option<f64>,
}

impl DesignSoil {
    /// Design angle `phi'_d` [`°`] derived from `tan phi'_d` (atan, never a
    /// division of angles).
    #[must_use]
    pub fn phi_prime_d_deg(&self) -> Option<f64> {
        self.tan_phi_d.map(f64::atan).map(f64::to_degrees)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;

    /// Hand-computed two-layer profile with the water table inside layer 1:
    /// `q'(2.0) = 18x1.0 + (19-9.81)x0.2 + (20-9.81)x0.8 = 27.99 kPa`.
    #[test]
    fn two_layer_buoyant_overburden_is_hand_value() {
        let profile = SoilProfile {
            layers: vec![
                SoilLayer {
                    name: "remblai".to_owned(),
                    thickness_m: 1.2,
                    gamma_kn_m3: 18.0,
                    gamma_sat_kn_m3: Some(19.0),
                    phi_prime_deg: Some(25.0),
                    c_prime_kpa: Some(1.0),
                    cu_kpa: None,
                },
                SoilLayer {
                    name: "argile".to_owned(),
                    thickness_m: 2.0,
                    gamma_kn_m3: 17.0,
                    gamma_sat_kn_m3: Some(20.0),
                    phi_prime_deg: Some(22.0),
                    c_prime_kpa: Some(5.0),
                    cu_kpa: Some(80.0),
                },
            ],
            ground_water_depth_m: Some(1.0),
            es_mpa: Some(20.0),
            nu: Some(0.3),
        };
        let q = profile.effective_overburden(2.0).expect("valid profile");
        assert_abs_diff_eq!(q, 27.99, epsilon = 1e-9);
        // Buoyancy of layer 2: gamma' = 20 - 9.81 = 10.19 kN/m3.
        assert_abs_diff_eq!(
            profile.layers[1].gamma_prime().expect("sat"),
            10.19,
            epsilon = 1e-12
        );
        // Ground below a dry base keeps the bulk density (b_prime = 0 here so
        // the failure-zone buoyancy of MATH-103 is not triggered).
        assert_abs_diff_eq!(
            profile.gamma_below_base(0.5, 0.0).expect("in layer 1"),
            18.0,
            epsilon = 1e-12
        );
        assert_abs_diff_eq!(
            profile.gamma_below_base(2.0, 0.0).expect("in layer 2"),
            10.19,
            epsilon = 1e-12
        );
    }

    // MATH-103: a water table within B' below the base buoys the gamma term.
    #[test]
    fn water_table_within_b_prime_buoys_the_gamma_term() {
        let p = SoilProfile {
            layers: vec![SoilLayer {
                name: "s".to_owned(),
                thickness_m: 6.0,
                gamma_kn_m3: 18.0,
                gamma_sat_kn_m3: Some(20.0),
                phi_prime_deg: Some(25.0),
                c_prime_kpa: None,
                cu_kpa: None,
            }],
            ground_water_depth_m: Some(2.1),
            es_mpa: None,
            nu: None,
        };
        let g = p.gamma_below_base(2.0, 2.5).expect("layer");
        assert!((g - 10.19).abs() < 1e-12, "gamma = {g}");
    }

    // MATH-104: a base on an interface is founded in the layer below.
    #[test]
    fn founding_layer_at_an_interface_is_the_layer_below() {
        let p = SoilProfile {
            layers: vec![
                SoilLayer {
                    name: "a".to_owned(),
                    thickness_m: 1.2,
                    gamma_kn_m3: 18.0,
                    gamma_sat_kn_m3: Some(20.0),
                    phi_prime_deg: Some(30.0),
                    c_prime_kpa: None,
                    cu_kpa: None,
                },
                SoilLayer {
                    name: "b".to_owned(),
                    thickness_m: 3.0,
                    gamma_kn_m3: 15.0,
                    gamma_sat_kn_m3: Some(16.0),
                    phi_prime_deg: Some(20.0),
                    c_prime_kpa: None,
                    cu_kpa: None,
                },
            ],
            ground_water_depth_m: Some(1.0),
            es_mpa: None,
            nu: None,
        };
        assert_eq!(p.founding_layer(1.2).expect("layer").name, "b");
        assert!((p.gamma_below_base(1.2, 2.0).expect("g") - 6.19).abs() < 1e-12);
    }

    /// M1 leaves strengths untouched; M2 factors `tan phi'` (not `phi'`),
    /// `c'` and `cu`.
    #[test]
    fn partial_factors_follow_tan_phi_rule() {
        let layer = SoilLayer {
            name: "sable".to_owned(),
            thickness_m: 3.0,
            gamma_kn_m3: 18.0,
            gamma_sat_kn_m3: Some(20.0),
            phi_prime_deg: Some(25.0),
            c_prime_kpa: Some(10.0),
            cu_kpa: Some(80.0),
        };
        let m1 = SoilFactors::m1().apply(&layer).expect("valid");
        assert_abs_diff_eq!(
            m1.tan_phi_d.expect("phi"),
            25f64.to_radians().tan(),
            epsilon = 1e-15
        );
        assert_abs_diff_eq!(m1.c_prime_d_kpa.expect("c'"), 10.0, epsilon = 1e-15);
        assert_abs_diff_eq!(m1.cu_d_kpa.expect("cu"), 80.0, epsilon = 1e-15);

        let m2 = SoilFactors::m2().apply(&layer).expect("valid");
        let tan_phi_d = m2.tan_phi_d.expect("phi");
        assert_abs_diff_eq!(tan_phi_d, 25f64.to_radians().tan() / 1.25, epsilon = 1e-15);
        assert_abs_diff_eq!(tan_phi_d, 0.373_046_126_523_998_9, epsilon = 1e-15);
        assert_abs_diff_eq!(m2.c_prime_d_kpa.expect("c'"), 8.0, epsilon = 1e-15);
        assert_abs_diff_eq!(m2.cu_d_kpa.expect("cu"), 80.0 / 1.4, epsilon = 1e-15);
        // phi'_d = atan(tan phi'_k / 1.25) ~ 20.46 deg (never 25/1.25 = 20).
        let phi_d = m2.phi_prime_d_deg().expect("phi");
        assert!(phi_d > 20.4 && phi_d < 20.5);
    }

    /// A submerged layer without `gamma_sat` is a typed error, and the
    /// profile validator refuses depths beyond the profile.
    #[test]
    fn missing_saturation_and_shallow_profile_error() {
        let bad = SoilProfile {
            layers: vec![SoilLayer {
                name: "limon".to_owned(),
                thickness_m: 2.0,
                gamma_kn_m3: 18.0,
                gamma_sat_kn_m3: None,
                phi_prime_deg: Some(25.0),
                c_prime_kpa: None,
                cu_kpa: None,
            }],
            ground_water_depth_m: Some(0.0),
            es_mpa: None,
            nu: None,
        };
        assert!(matches!(
            bad.effective_overburden(1.0),
            Err(DesignError::InvalidGeometry { .. })
        ));
        assert!(matches!(
            bad.validate(3.0),
            Err(DesignError::DimensionMismatch(_))
        ));
    }
}
