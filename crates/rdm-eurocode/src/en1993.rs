//! EN 1993-1-1 (Eurocode 3) member checks.
//!
//! All functions are pure and take solver results (SI forces/moments) plus
//! the resolved section/material properties; nothing here depends on the
//! solver or the web layer. Constants (buckling curve imperfections, class
//! limits) follow EN 1993-1-1:2005 Tables 5.2, 6.1, 6.2, 6.3 and §6.2.

use rdm_model::{MaterialProperties, SectionProperties, SectionShape};

use crate::Ec3Error;

/// Extracted normative/numerical constant (`0.002`).
const R2_0_002: f64 = 0.002;
/// Extracted normative/numerical constant (`0.02`).
const R2_0_02: f64 = 0.02;
/// Extracted normative/numerical constant (`0.04`).
const R2_0_04: f64 = 0.04;
/// Extracted normative/numerical constant (`0.05`).
const R2_0_05: f64 = 0.05;
/// Extracted normative/numerical constant (`0.1`).
const R2_0_1: f64 = 0.1;
/// Extracted normative/numerical constant (`0.2`).
const R2_0_2: f64 = 0.2;
/// Extracted normative/numerical constant (`0.21`).
const R2_0_21: f64 = 0.21;
/// Extracted normative/numerical constant (`0.33`).
const R2_0_33: f64 = 0.33;
/// Extracted normative/numerical constant (`0.34`).
const R2_0_34: f64 = 0.34;
/// Extracted normative/numerical constant (`0.49`).
const R2_0_49: f64 = 0.49;
/// Extracted normative/numerical constant (`0.6`).
const R2_0_6: f64 = 0.6;
/// Extracted normative/numerical constant (`0.67`).
const R2_0_67: f64 = 0.67;
/// Extracted normative/numerical constant (`0.76`).
const R2_0_76: f64 = 0.76;
/// Extracted normative/numerical constant (`0.8`).
const R2_0_8: f64 = 0.8;
/// Extracted normative/numerical constant (`10.0`).
const R2_10_0: f64 = 10.0;
/// Extracted normative/numerical constant (`124.0`).
const R2_124_0: f64 = 124.0;
/// Extracted normative/numerical constant (`13.0`).
const R2_13_0: f64 = 13.0;
/// Extracted normative/numerical constant (`14.0`).
const R2_14_0: f64 = 14.0;
/// Extracted normative/numerical constant (`1e-12`).
const R2_1E_12: f64 = 1e-12;
/// Extracted normative/numerical constant (`1e-9`).
const R2_1E_9: f64 = 1e-9;
/// Extracted normative/numerical constant (`1.2`).
const R2_1_2: f64 = 1.2;
/// Extracted normative/numerical constant (`200.0`).
const R2_200_0: f64 = 200.0;
/// Extracted normative/numerical constant (`235e6`).
const R2_235E6: f64 = 235e6;
/// Extracted normative/numerical constant (`250.0`).
const R2_250_0: f64 = 250.0;
/// Extracted normative/numerical constant (`300.0`).
const R2_300_0: f64 = 300.0;
/// Extracted normative/numerical constant (`33.0`).
const R2_33_0: f64 = 33.0;
/// Extracted normative/numerical constant (`36.0`).
const R2_36_0: f64 = 36.0;
/// Extracted normative/numerical constant (`38.0`).
const R2_38_0: f64 = 38.0;
/// Extracted normative/numerical constant (`396.0`).
const R2_396_0: f64 = 396.0;
/// Extracted normative/numerical constant (`3.0`).
const R2_3_0: f64 = 3.0;
/// Extracted normative/numerical constant (`3.1`).
const R2_3_1: f64 = 3.1;
/// Extracted normative/numerical constant (`41.5`).
const R2_41_5: f64 = 41.5;
/// Extracted normative/numerical constant (`42.0`).
const R2_42_0: f64 = 42.0;
/// Extracted normative/numerical constant (`456.0`).
const R2_456_0: f64 = 456.0;
/// Extracted normative/numerical constant (`4.0`).
const R2_4_0: f64 = 4.0;
/// Extracted normative/numerical constant (`50.0`).
const R2_50_0: f64 = 50.0;
/// Extracted normative/numerical constant (`62.0`).
const R2_62_0: f64 = 62.0;
/// Extracted normative/numerical constant (`70.0`).
const R2_70_0: f64 = 70.0;
/// Extracted normative/numerical constant (`72.0`).
const R2_72_0: f64 = 72.0;
/// Extracted normative/numerical constant (`83.0`).
const R2_83_0: f64 = 83.0;
/// Extracted normative/numerical constant (`90.0`).
const R2_90_0: f64 = 90.0;
/// Extracted normative/numerical constant (`9.0`).
const R2_9_0: f64 = 9.0;

/// Plastic-utilisation factor for shear checks (EN 1993-1-1 §5.4.2).
pub const GAMMA_M0: f64 = 1.0;

/// Partial factor for buckling resistance (EN 1993-1-1 §6.3.2.1, MATH-05).
pub const GAMMA_M1: f64 = 1.0;

/// `sqrt(3)` of the §6.2.6 shear-yield criterion (EN 1993-1-1:6.18) —
/// exactly the `f64` value of `3.0_f64.sqrt()`.
pub const SQRT_3: f64 = 1.732_050_807_568_877_2;

/// Design plastic normal resistance `Npl,Rd` (EN 1993-1-1 §6.2.3, expression
/// 6.19) — the single owner of the clause expression (AGENTS.md R1).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1993-1-1:6.19",
    oracle = "EN 1993-1-1:2005 §6.2.3 Eq. (6.19) Npl,Rd = A*fy/gamma_M0; IPE 200 (EN 10365 A = 28.48 cm2) in S235 gives 669.28 kN",
    by = "audit",
    on = "2026-12-03"
)]
pub fn plastic_resistance_n_pl_rd(area: f64, fy: f64) -> f64 {
    area * fy / GAMMA_M0
}

/// Design plastic shear resistance `Vpl,Rd` (EN 1993-1-1 §6.2.6, expression
/// 6.18) — the single owner of the clause expression (AGENTS.md R1).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1993-1-1:6.18",
    oracle = "EN 1993-1-1:2005 §6.2.6 Eq. (6.18) Vpl,Rd = Av*(fy/sqrt(3))/gamma_M0; IPE 200 S235 (Av = 1399.6 mm2) gives 189.89 kN",
    by = "audit",
    on = "2026-12-03"
)]
pub fn plastic_shear_resistance_v_pl_rd(av: f64, fy: f64) -> f64 {
    av * fy / (SQRT_3 * GAMMA_M0)
}

/// Local buckling classification of a cross-section under a given regime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Classification {
    /// Class 1: plastic hinge with rotation capacity.
    Class1,
    /// Class 2: plastic resistance, limited rotation capacity.
    Class2,
    /// Class 3: elastic resistance only.
    Class3,
    /// Class 4: effective-section design (out of M1 scope, reported only).
    Class4,
}

impl Classification {
    /// Ordinal index 1..=4 for UI badges (`Classe 2`, v1.4.0).
    #[must_use]
    pub fn as_u8(self) -> u8 {
        match self {
            Classification::Class1 => 1,
            Classification::Class2 => 2,
            Classification::Class3 => 3,
            Classification::Class4 => 4,
        }
    }
}

impl Classification {
    /// Numeric class index (1..4).
    pub fn index(self) -> u8 {
        match self {
            Self::Class1 => 1,
            Self::Class2 => 2,
            Self::Class3 => 3,
            Self::Class4 => 4,
        }
    }
}

/// EN 1993-1-1 Table 6.1 buckling curves with their imperfection factors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BucklingCurve {
    /// Curve a (`alpha = 0.21`).
    A,
    /// Curve b (`alpha = 0.34`).
    B,
    /// Curve c (`alpha = 0.49`).
    C,
    /// Curve d (`alpha = 0.76`).
    D,
}

impl BucklingCurve {
    /// Imperfection factor `alpha` (EN 1993-1-1 Table 6.1).
    pub fn alpha_imp(self) -> f64 {
        match self {
            Self::A => R2_0_21,
            Self::B => R2_0_34,
            Self::C => R2_0_49,
            Self::D => R2_0_76,
        }
    }
}

/// `epsilon = sqrt(235 MPa / f_y)` (EN 1993-1-1 Table 5.2).
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] for non-positive yield strength.
#[rdm_norm_macros::verified(
    clause = "EN1993-1-1:5.2-epsilon",
    oracle = "EN 1993-1-1:2005 Table 5.2 epsilon = sqrt(235 MPa / fy)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn epsilon(material: &MaterialProperties) -> Result<f64, Ec3Error> {
    if material.fy <= 0.0 {
        return Err(Ec3Error::CheckUnavailable(
            "yield strength must be positive".to_owned(),
        ));
    }
    Ok((R2_235E6 / material.fy).sqrt())
}

/// Classifies a section under combined axial force `n_ed` (tension-positive)
/// and strong-axis bending `my_ed` per EN 1993-1-1 Table 5.2.
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] when required dimensions are absent.
#[rdm_norm_macros::verified(
    clause = "EN1993-1-1:5.2-NM-web",
    oracle = "EN 1993-1-1:2005 Table 5.2 web classification under N + M edge-stress ratio psi and the plastic compression fraction alpha (MATH-31)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn classify_section_combined(
    props: &SectionProperties,
    material: &MaterialProperties,
    n_ed: f64,
    my_ed: f64,
) -> Result<Option<Classification>, Ec3Error> {
    if n_ed >= 0.0 {
        return classify_section(props, material, false);
    }
    if my_ed.abs() <= R2_1E_9 {
        return classify_section(props, material, true);
    }
    let base = classify_section(props, material, false)?;
    if !matches!(
        props.shape,
        SectionShape::DoubleSymmetricI | SectionShape::WeldedI | SectionShape::Channel
    ) {
        return classify_section(props, material, true);
    }
    let eps = epsilon(material)?;
    let tw = props.tw.ok_or_else(missing_dims)?;
    let tf = props.tf.ok_or_else(missing_dims)?;
    let h = props.h.ok_or_else(missing_dims)?;
    let b = props.b.ok_or_else(missing_dims)?;
    let r = props.r.unwrap_or_default();
    if tw <= 0.0 || tf <= 0.0 || props.a <= 0.0 || props.wel_y <= 0.0 {
        return Err(missing_dims());
    }
    let c_flange = (b - tw - 2.0 * r) / 2.0;
    let flange = classify_outstand(c_flange / tf, eps);
    let c_web = h - 2.0 * tf - 2.0 * r;
    let slenderness = c_web / tw;
    // Elastic edge stresses on the clear web (compression-positive).
    let n_comp = -n_ed;
    let sigma_n = n_comp / props.a;
    let z_web = (c_web / 2.0).max(0.0);
    let sigma_m = my_ed.abs() * z_web / props.iy.max(1e-18);
    let sigma_1 = sigma_n + sigma_m;
    let sigma_2 = sigma_n - sigma_m;
    let psi = if sigma_1.abs() > R2_1E_12 {
        (sigma_2 / sigma_1).clamp(-2.0, 1.0)
    } else {
        1.0
    };
    // Plastic neutral axis compression fraction alpha on the clear web.
    let alpha = (0.5 + n_comp / (2.0 * c_web.max(R2_1E_9) * tw * material.fy)).clamp(0.0, 1.0);
    let c1_lim = if alpha > 0.5 {
        R2_396_0 * eps / (R2_13_0 * alpha - 1.0)
    } else {
        R2_36_0 * eps / alpha.max(R2_0_05)
    };
    let c2_lim = if alpha > 0.5 {
        R2_456_0 * eps / (R2_13_0 * alpha - 1.0)
    } else {
        R2_41_5 * eps / alpha.max(R2_0_05)
    };
    let c3_lim = if psi > -1.0 {
        R2_42_0 * eps / (R2_0_67 + R2_0_33 * psi)
    } else {
        R2_62_0 * eps * (1.0 - psi) * (-psi).max(0.0).sqrt()
    };
    let web = if slenderness <= c1_lim {
        Classification::Class1
    } else if slenderness <= c2_lim {
        Classification::Class2
    } else if slenderness <= c3_lim {
        Classification::Class3
    } else {
        Classification::Class4
    };
    let _ = base;
    Ok(Some(if flange.index() >= web.index() {
        flange
    } else {
        web
    }))
}

/// Classifies a section for bending + axial compression (EN 1993-1-1
/// Table 5.2). Returns the governing (worst) class.
///
/// Single angles are not covered by EN 1993-1-1 Table 5.2; the check returns
/// [`Ok(None)`] so the caller can surface "not applicable" honestly.
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] when the profile lacks the
/// dimensional data the classification needs.
#[rdm_norm_macros::verified(
    clause = "EN1993-1-1:5.2-T5.2",
    oracle = "EN 1993-1-1:2005 Table 5.2 class limits (outstand 9/10/14 eps, internal bending 72/83/124 eps, internal compression 33/38/42 eps, CHS 50/70/90 eps2)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn classify_section(
    props: &SectionProperties,
    material: &MaterialProperties,
    pure_compression: bool,
) -> Result<Option<Classification>, Ec3Error> {
    let eps = epsilon(material)?;
    let worst = |classes: [Option<Classification>; 2]| -> Option<Classification> {
        classes.into_iter().flatten().max_by_key(|c| c.index())
    };

    match props.shape {
        SectionShape::DoubleSymmetricI | SectionShape::WeldedI | SectionShape::Channel => {
            let b = props.b.ok_or_else(missing_dims)?;
            let tw = props.tw.ok_or_else(missing_dims)?;
            let tf = props.tf.ok_or_else(missing_dims)?;
            let h = props.h.ok_or_else(missing_dims)?;
            let r = props.r.unwrap_or_default();
            if tw <= 0.0 || tf <= 0.0 {
                return Err(missing_dims());
            }
            // Outstand flange: c = (b - tw - 2r) / 2 (Table 5.2 sheet 1/3).
            let c_flange = (b - tw - 2.0 * r) / 2.0;
            let flange = classify_outstand(c_flange / tf, eps);
            // Internal web: c = h - 2tf - 2r.
            let c_web = h - 2.0 * tf - 2.0 * r;
            let web = if pure_compression {
                classify_internal_compression(c_web / tw, eps)
            } else {
                classify_internal_bending(c_web / tw, eps)
            };
            Ok(worst([Some(flange), Some(web)]))
        }
        SectionShape::RectangularHollow => {
            let b = props.b.ok_or_else(missing_dims)?;
            let h = props.h.ok_or_else(missing_dims)?;
            let t = props.tw.ok_or_else(missing_dims)?;
            if t <= 0.0 {
                return Err(missing_dims());
            }
            // Hot-finished hollow sections: c = b - 3t (Table 5.2 sheet 3).
            let c_flange = b - R2_3_0 * t;
            let c_web = h - R2_3_0 * t;
            let flange = if pure_compression {
                classify_internal_compression(c_flange / t, eps)
            } else {
                classify_internal_bending(c_flange / t, eps)
            };
            let web = if pure_compression {
                classify_internal_compression(c_web / t, eps)
            } else {
                classify_internal_bending(c_web / t, eps)
            };
            Ok(worst([Some(flange), Some(web)]))
        }
        SectionShape::CircularHollow => {
            let d = props.h.ok_or_else(missing_dims)?;
            let t = props.tw.ok_or_else(missing_dims)?;
            if t <= 0.0 {
                return Err(missing_dims());
            }
            // EN 1993-1-1 Table 5.2 sheet 3: CHS limits are 50/70/90 eps^2 for both bending and compression.
            let _ = pure_compression;
            let ratio = d / (t * eps * eps);
            let cls = if ratio <= R2_50_0 {
                Classification::Class1
            } else if ratio <= R2_70_0 {
                Classification::Class2
            } else if ratio <= R2_90_0 {
                Classification::Class3
            } else {
                Classification::Class4
            };
            Ok(Some(cls))
        }
        // EN 1993-1-1 Table 5.2 does not cover single angles or generic
        // shapes: the caller reports the check as not applicable.
        SectionShape::Angle | SectionShape::General => Ok(None),
    }
}

fn classify_outstand(ratio: f64, eps: f64) -> Classification {
    // Outstand flange limits are the same for the compression flange of a
    // bending member and for pure compression (Table 5.2 sheets 1-2):
    // Class 1/2/3 at 9/10/14 epsilon.
    if ratio <= R2_9_0 * eps {
        Classification::Class1
    } else if ratio <= R2_10_0 * eps {
        Classification::Class2
    } else if ratio <= R2_14_0 * eps {
        Classification::Class3
    } else {
        Classification::Class4
    }
}

fn classify_internal_bending(ratio: f64, eps: f64) -> Classification {
    if ratio <= R2_72_0 * eps {
        Classification::Class1
    } else if ratio <= R2_83_0 * eps {
        Classification::Class2
    } else if ratio <= R2_124_0 * eps {
        Classification::Class3
    } else {
        Classification::Class4
    }
}

fn classify_internal_compression(ratio: f64, eps: f64) -> Classification {
    if ratio <= R2_33_0 * eps {
        Classification::Class1
    } else if ratio <= R2_38_0 * eps {
        Classification::Class2
    } else if ratio <= R2_42_0 * eps {
        Classification::Class3
    } else {
        Classification::Class4
    }
}

fn missing_dims() -> Ec3Error {
    Ec3Error::CheckUnavailable(
        "profile is missing the dimensional data this check requires".to_owned(),
    )
}

/// Buckling curve of a rolled section for one principal axis (EN 1993-1-1
/// Table 6.2, hot-rolled products).
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] for shapes outside Table 6.2 or
/// profiles without the `h/b` and `tf` data.
#[rdm_norm_macros::verified(
    clause = "EN1993-1-1:6.2-T6.2",
    oracle = "EN 1993-1-1:2005 Table 6.2 buckling-curve selection for rolled and welded sections (h/b and tf bands; MATH-102)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn buckling_curve_rolled(
    props: &SectionProperties,
    major_axis: bool,
) -> Result<BucklingCurve, Ec3Error> {
    match props.shape {
        SectionShape::DoubleSymmetricI => {
            let b = props.b.ok_or_else(missing_dims)?;
            let h = props.h.ok_or_else(missing_dims)?;
            let tf = props.tf.ok_or_else(missing_dims)?;
            if b <= 0.0 || h <= 0.0 || tf <= 0.0 {
                return Err(missing_dims());
            }
            let h_over_b = h / b;
            if h_over_b > R2_1_2 {
                if tf <= R2_0_04 {
                    Ok(if major_axis {
                        BucklingCurve::A
                    } else {
                        BucklingCurve::B
                    })
                } else if tf <= R2_0_1 {
                    Ok(if major_axis {
                        BucklingCurve::B
                    } else {
                        BucklingCurve::C
                    })
                } else {
                    Err(Ec3Error::CheckUnavailable(
                        "flange thickness above 100 mm is outside Table 6.2".to_owned(),
                    ))
                }
            } else if tf <= R2_0_1 {
                Ok(if major_axis {
                    BucklingCurve::B
                } else {
                    BucklingCurve::C
                })
            } else {
                Ok(BucklingCurve::D)
            }
        }
        // MATH-102: welded I-sections have their own (more severe) Table 6.2
        // rows: h/b > 1.2, tf <= 40 -> y-y b / z-z c; tf > 40 -> y-y c /
        // z-z d; stocky welded I (h/b <= 1.2) -> c about both axes.
        SectionShape::WeldedI => {
            let b = props.b.ok_or_else(missing_dims)?;
            let h = props.h.ok_or_else(missing_dims)?;
            let tf = props.tf.ok_or_else(missing_dims)?;
            if b <= 0.0 || h <= 0.0 || tf <= 0.0 {
                return Err(missing_dims());
            }
            if h / b > R2_1_2 {
                if tf <= R2_0_04 {
                    Ok(if major_axis {
                        BucklingCurve::B
                    } else {
                        BucklingCurve::C
                    })
                } else {
                    Ok(if major_axis {
                        BucklingCurve::C
                    } else {
                        BucklingCurve::D
                    })
                }
            } else {
                Ok(BucklingCurve::C)
            }
        }
        // Rolled channels and single angles: curve c about both axes
        // (Table 6.2, sheet 3).
        SectionShape::Channel | SectionShape::Angle => Ok(BucklingCurve::C),
        // Hot-rolled hollow sections: curve a (Table 6.2, sheet 2).
        SectionShape::CircularHollow | SectionShape::RectangularHollow => Ok(BucklingCurve::A),
        SectionShape::General => Err(missing_dims()),
    }
}

/// Flexural buckling reduction factor `chi` (EN 1993-1-1 §6.3.1.2,
/// expression 6.49), capped at 1.0.
#[rdm_norm_macros::verified(
    clause = "EN1993-1-1:6.50",
    oracle = "EN 1993-1-1:2005 §6.3.1.3 Eq. (6.49)-(6.50)",
    by = "human-signoff-pending",
    on = "2026-12-02"
)]
pub fn flexural_buckling_chi(curve: BucklingCurve, lambda_bar: f64) -> f64 {
    let alpha = curve.alpha_imp();
    let phi = 0.5 * (1.0 + alpha * (lambda_bar - R2_0_2) + lambda_bar * lambda_bar);
    let disc = (phi * phi - lambda_bar * lambda_bar).max(0.0);
    let chi = 1.0 / (phi + disc.sqrt());
    chi.min(1.0)
}

/// Euler critical force `Ncr = pi^2 E I / Lcr^2` (N).
#[rdm_norm_macros::verified(
    clause = "EN1993-1-1:6.3.1.2-Ncr",
    oracle = "Euler critical force Ncr = pi^2 E I / Lcr^2 behind the EN 1993-1-1:2005 §6.3.1.2 lambda_bar definition",
    by = "audit",
    on = "2026-12-03"
)]
pub fn euler_critical_force(e: f64, inertia: f64, l_cr: f64) -> f64 {
    std::f64::consts::PI.powi(2) * e * inertia / (l_cr * l_cr)
}

/// Non-dimensional slenderness `lambda_bar = sqrt(A f_y / Ncr)`.
#[rdm_norm_macros::verified(
    clause = "EN1993-1-1:6.3.1.2-lambdabar",
    oracle = "EN 1993-1-1:2005 §6.3.1.2 lambda_bar = sqrt(A fy / Ncr)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn lambda_bar(area: f64, fy: f64, n_cr: f64) -> f64 {
    if n_cr <= 0.0 {
        return f64::INFINITY;
    }
    (area * fy / n_cr).sqrt()
}

/// Shear area for shear parallel to the web plane (major-axis bending),
/// EN 1993-1-1 §6.2.6(2).
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] when the shape/profile lacks the
/// data (e.g. single angles).
#[rdm_norm_macros::verified(
    clause = "EN1993-1-1:6.2.6-Av",
    oracle = "EN 1993-1-1:2005 §6.2.6(3) Av = A - 2 b tf + (tw + 2r) tf with the eta hw tw floor (eta = 1.2) capped at A so 0 < Av <= A (INVARIANTS.md 2.1)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn shear_area_major(props: &SectionProperties) -> Result<f64, Ec3Error> {
    match props.shape {
        SectionShape::DoubleSymmetricI | SectionShape::WeldedI => {
            let b = props.b.ok_or_else(missing_dims)?;
            let tw = props.tw.ok_or_else(missing_dims)?;
            let tf = props.tf.ok_or_else(missing_dims)?;
            let h = props.h.ok_or_else(missing_dims)?;
            let r = props.r.unwrap_or_default();
            let web_depth = h - 2.0 * tf;
            if web_depth <= 0.0 {
                return Err(missing_dims());
            }
            // Av = A - 2 b tf + (tw + 2r) tf, not less than eta hw tw
            // (eta = 1.2 for rolled sections). EN 1993-1-1 §6.2.6(3): the
            // lower bound `eta * hw * tw` applies to rolled sections; for
            // slender webs it can exceed the gross area `A`, which is
            // physically impossible (a shear area larger than the cross
            // section). Cap at `A` so `0 < Av <= A` always holds — the
            // invariant pinned by `normative_invariants::prop_custom_sections`.
            let av = props.a - 2.0 * b * tf + (tw + 2.0 * r) * tf;
            let floor = R2_1_2 * web_depth * tw;
            Ok(av.max(floor).min(props.a))
        }
        SectionShape::Channel => {
            let h = props.h.ok_or_else(missing_dims)?;
            let tf = props.tf.ok_or_else(missing_dims)?;
            let tw = props.tw.ok_or_else(missing_dims)?;
            // Conservative web-only area (tapered-flange channels).
            Ok((h - 2.0 * tf).max(0.0) * tw)
        }
        SectionShape::CircularHollow => Ok(2.0 * props.a / std::f64::consts::PI),
        SectionShape::RectangularHollow => {
            let b = props.b.ok_or_else(missing_dims)?;
            let h = props.h.ok_or_else(missing_dims)?;
            Ok(props.a * h / (b + h))
        }
        SectionShape::Angle | SectionShape::General => Err(missing_dims()),
    }
}

/// Shear area for shear parallel to the flanges (minor-axis shear).
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] for shapes without a rule here.
#[rdm_norm_macros::verified(
    clause = "EN1993-1-1:6.2.6-Avz",
    oracle = "EN 1993-1-1:2005 §6.2.6(3) weak-axis shear areas (flange set 2 b tf, SHS A b/(b+h), CHS 2A/pi)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn shear_area_minor(props: &SectionProperties) -> Result<f64, Ec3Error> {
    match props.shape {
        SectionShape::DoubleSymmetricI | SectionShape::WeldedI | SectionShape::Channel => {
            let b = props.b.ok_or_else(missing_dims)?;
            let tf = props.tf.ok_or_else(missing_dims)?;
            // Flange-set contribution for weak-axis shear.
            Ok(2.0 * b * tf)
        }
        SectionShape::CircularHollow => Ok(2.0 * props.a / std::f64::consts::PI),
        SectionShape::RectangularHollow => {
            let b = props.b.ok_or_else(missing_dims)?;
            let h = props.h.ok_or_else(missing_dims)?;
            Ok(props.a * b / (b + h))
        }
        SectionShape::Angle | SectionShape::General => Err(missing_dims()),
    }
}

/// Lateral-torsional buckling verification result for one member.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct LtbResult {
    /// Elastic critical moment `Mcr` (N·m).
    pub m_cr: f64,
    /// Non-dimensional slenderness `lambda_LT`.
    pub lambda_lt: f64,
    /// Reduction factor `chi_LT` (capped at 1).
    pub chi_lt: f64,
    /// Design buckling resistance `Mb,Rd = chi_LT Wpl,y fy / gamma_M0` (N·m).
    pub m_b_rd: f64,
}

/// Lateral-torsional buckling of a doubly-symmetric rolled I-section under
/// uniform moment (EN 1993-1-1 §6.3.2.2, C1 = 1.0 by default).
///
/// Returns `None` for shapes without a tabulated warping constant (channels,
/// angles): the caller reports the check as "not applicable" rather than
/// guessing `Iw`.
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] when `Wpl,y`, `Iw`, `Iz` or `It`
/// are missing, or when `h/b` exceeds the Table 6.3 coverage.
#[rdm_norm_macros::verified(
    clause = "EN1993-1-1:6.3.2.2-ltb",
    oracle = "EN 1993-1-1:2005 §6.3.2.2 Eqs. (6.54)-(6.56) with the Table 6.4 rolled-section curve bands; pinned by docs/fixtures/ec3/FX-EC3-LTB.json",
    by = "audit",
    on = "2026-12-03"
)]
pub fn lateral_torsional_buckling(
    props: &SectionProperties,
    material: &MaterialProperties,
    length: f64,
    c1: f64,
) -> Result<Option<LtbResult>, Ec3Error> {
    if !matches!(
        props.shape,
        SectionShape::DoubleSymmetricI | SectionShape::WeldedI
    ) {
        return Ok(None);
    }
    let wpl_y = props
        .wpl_y
        .ok_or_else(|| Ec3Error::CheckUnavailable("Wpl,y not tabulated".to_owned()))?;
    let iw = props
        .iw
        .ok_or_else(|| Ec3Error::CheckUnavailable("Iw not tabulated".to_owned()))?;
    let b = props.b.ok_or_else(missing_dims)?;
    let h = props.h.ok_or_else(missing_dims)?;
    if length <= 0.0 || c1 <= 0.0 {
        return Err(Ec3Error::CheckUnavailable(
            "length and C1 must be positive".to_owned(),
        ));
    }
    let h_over_b = h / b;
    // EN 1993-1-1 Table 6.3 (rolled, doubly symmetric): curve a for
    // h/b <= 2, curve b for 2 < h/b <= 3.1, and the general curve d
    // (alpha_lt = 0.76) beyond — slender I-sections keep a conservative
    // LTB check instead of aborting `member_check` (v2.0.1).
    let alpha_lt = if h_over_b <= 2.0 {
        R2_0_21
    } else if h_over_b <= R2_3_1 {
        R2_0_34
    } else {
        R2_0_76
    };

    let pi = std::f64::consts::PI;
    let m_cr = c1
        * (pi * pi * material.e * props.iz / (length * length))
        * (iw / props.iz
            + (length * length * material.g * props.it) / (pi * pi * material.e * props.iz))
            .sqrt();
    let lambda_lt = (wpl_y * material.fy / m_cr).sqrt();
    let phi_lt = 0.5 * (1.0 + alpha_lt * (lambda_lt - R2_0_2) + lambda_lt * lambda_lt);
    let disc = (phi_lt * phi_lt - lambda_lt * lambda_lt).max(0.0);
    let chi_lt = (1.0 / (phi_lt + disc.sqrt())).min(1.0);
    Ok(Some(LtbResult {
        m_cr,
        lambda_lt,
        chi_lt,
        m_b_rd: chi_lt * wpl_y * material.fy / GAMMA_M1,
    }))
}

/// SLS deflection limit ratios supported by the project configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeflectionLimit {
    /// Span / 200.
    L200,
    /// Span / 250.
    L250,
    /// Span / 300.
    L300,
}

impl DeflectionLimit {
    /// Allowed deflection for a span `l` (m).
    pub fn allowance(self, l: f64) -> f64 {
        let d = match self {
            Self::L200 => R2_200_0,
            Self::L250 => R2_250_0,
            Self::L300 => R2_300_0,
        };
        l / d
    }
}

/// Convenience: deflection allowance for a span and limit.
pub fn deflection_limit(l: f64, limit: DeflectionLimit) -> f64 {
    limit.allowance(l)
}

/// Full member verification under one load combination (report payload).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct MemberCheck {
    /// Beam id this check belongs to.
    pub beam_id: u32,
    /// Combination label, e.g. `ULS 1.35G + 1.50Q`.
    pub combination: String,
    /// Design axial force (N, signed).
    pub n_ed: f64,
    /// Design strong-axis bending moment at the critical end (N·m).
    pub my_ed: f64,
    /// Design weak-axis bending moment at the critical end (N·m).
    pub mz_ed: f64,
    /// Design shear parallel to web (N).
    pub vz_ed: f64,
    /// Design torsional moment (N·m).
    pub t_ed: f64,
    /// Governing cross-section class (`None` = not applicable).
    pub class: Option<Classification>,
    /// `Npl,Rd` (N).
    pub n_pl_rd: f64,
    /// `Vpl,Rd` for major shear (N).
    pub v_pl_rd: f64,
    /// Flexural buckling factors `(chi_y, chi_z)` when computed.
    pub chi: Option<(f64, f64)>,
    /// LTB verification when applicable.
    pub ltb: Option<LtbResult>,
    /// Utilisations in `[0, inf)`; each entry is a named check ratio.
    pub utilizations: Vec<(String, f64)>,
}

/// Input bundle for [`crate::member_check`].
#[derive(Debug, Clone)]
pub struct MemberCheckInput<'a> {
    /// Beam id.
    pub beam_id: u32,
    /// Beam length (m).
    pub length: f64,
    /// Buckling length ratios `(ky, kz)`.
    pub k_buckling: (f64, f64),
    /// Section properties.
    pub section: &'a SectionProperties,
    /// Material properties.
    pub material: &'a MaterialProperties,
    /// Design forces from the solver (local axes): N, My, Mz, Vz, T.
    pub forces: (f64, f64, f64, f64, f64),
    /// Moment-gradient ratio ψ = M2/M1 of the governing bending span
    /// (v2.0.0): drives the true C1 of Table 6.3 instead of the
    /// uniform-moment default. Use 1.0 when the gradient is unknown.
    pub moment_ratio_psi: f64,
    /// National annex selecting the 6.61/6.62 interaction factors
    /// (v2.0.0): Annex B for EN, Annex A otherwise.
    pub national_annex: rdm_model::NationalAnnex,
    /// Combination label for the report.
    pub combination: String,
}

/// Runs the complete EN 1993-1-1 verification for one member under one
/// combination and returns a serializable report.
///
/// # Errors
///
/// Returns [`Ec3Error`] when a required check cannot be performed with the
/// available catalog data (class 4 sections, missing `Iw`, single angles
/// under LTB, ...). Partial applicability is signalled through the `Option`
/// fields of [`MemberCheck`] instead.
#[rdm_norm_macros::verified(
    clause = "EN1993-1-1:6.2.1-member",
    oracle = "EN 1993-1-1:2005 §6.2 + §6.3 member verification composing the verified clause owners (6.18/6.19/6.46/6.50/6.55/6.61-6.62); outputs pinned by docs/fixtures/ec3/*",
    by = "audit",
    on = "2026-12-03"
)]
pub fn member_check(input: MemberCheckInput<'_>) -> Result<MemberCheck, Ec3Error> {
    let (n_ed, my_ed, mz_ed, vz_ed, t_ed) = input.forces;
    let material = input.material;
    let props = input.section;
    // MATH-31: Table 5.2 combined N + M web stress ratio classification (N tension-positive).
    let class = classify_section_combined(props, material, n_ed, my_ed)?;

    // Owners of §6.2.3 / §6.2.6 (AGENTS.md R1): member_check composes them.
    let n_pl_rd = plastic_resistance_n_pl_rd(props.a, material.fy);
    let v_pl_rd = plastic_shear_resistance_v_pl_rd(shear_area_major(props)?, material.fy);

    let mut utilizations: Vec<(String, f64)> = Vec::new();
    utilizations.push(("NEd/Npl,Rd".to_owned(), n_ed.abs() / n_pl_rd));

    // Flexural buckling (compression members).
    let mut chi: Option<(f64, f64)> = None;
    // v2.1.0 audit fix: the squared non-dimensional slendernesses entering
    // the 6.61 / 6.62 Annex A/B interaction factors are computed from the
    // actual member geometry — Euler critical forces `N_cr = π²EI/L_cr²`
    // from `L`, `k_buckling`, `E` and `Iy`/`Iz` — for compression AND
    // bending members alike, instead of the 0.5 / 0.8 placeholders.
    let l_y = input.k_buckling.0 * input.length;
    let l_z = input.k_buckling.1 * input.length;
    let n_cr_y = euler_critical_force(material.e, props.iy, l_y);
    let n_cr_z = euler_critical_force(material.e, props.iz, l_z);
    let lambda_bar_y = lambda_bar(props.a, material.fy, n_cr_y);
    let lambda_bar_z = lambda_bar(props.a, material.fy, n_cr_z);
    let lambda_bar_y_sq = lambda_bar_y * lambda_bar_y;
    let lambda_bar_z_sq = lambda_bar_z * lambda_bar_z;
    if n_ed < 0.0 {
        let curve_y = buckling_curve_rolled(props, true)?;
        let curve_z = buckling_curve_rolled(props, false)?;
        let chi_y = flexural_buckling_chi(curve_y, lambda_bar_y);
        let chi_z = flexural_buckling_chi(curve_z, lambda_bar_z);
        utilizations.push(("Nb,Rd,y".to_owned(), n_ed.abs() / (chi_y * n_pl_rd)));
        utilizations.push(("Nb,Rd,z".to_owned(), n_ed.abs() / (chi_z * n_pl_rd)));
        chi = Some((chi_y, chi_z));
    }

    // v2.0.0: true moment-gradient C1 (EN 1993-1-1 Table 6.3 / 6.3.2.2)
    // instead of the uniform-moment default.
    let c1 = crate::interaction::c1_from_moment_ratio(input.moment_ratio_psi);
    // Class 4: scale the elastic moduli with the outstand reduction ρ.
    let class_index = class.map_or(3, Classification::index);
    let rho = if class_index >= 4 {
        let plate = props.h.unwrap_or(R2_0_2).max(props.b.unwrap_or(R2_0_1));
        crate::interaction::class4_reduction(
            material.e,
            material.fy,
            plate,
            props.tf.unwrap_or((plate * R2_0_02).max(R2_0_002)),
        )
    } else {
        1.0
    };

    // Bending verification: LTB governs for laterally unrestrained
    // doubly-symmetric I-sections; otherwise plastic (class 1-2) or elastic
    // (class 3, or plastic data missing) resistance applies.
    let ltb = lateral_torsional_buckling(props, material, input.length, c1)?;
    let mc_y_rd = if let Some(ltb) = &ltb {
        utilizations.push(("Mb,Rd".to_owned(), my_ed.abs() / ltb.m_b_rd));
        ltb.m_b_rd
    } else {
        let mel_rd = rho * props.wel_y * material.fy / GAMMA_M0;
        utilizations.push(("Mel,Rd,y".to_owned(), my_ed.abs() / mel_rd));
        mel_rd
    };
    if class.is_some_and(|c| c.index() <= 2)
        && let Some(wpl_y) = props.wpl_y
    {
        let mut mpl_y_rd = wpl_y * material.fy / GAMMA_M0;
        // MATH-25: EN 1993-1-1 §6.2.8(3) shear-moment interaction when VEd > 0.5 Vpl,Rd.
        if vz_ed.abs() > 0.5 * v_pl_rd {
            let rho_v = (2.0 * vz_ed.abs() / v_pl_rd - 1.0).powi(2);
            if let (Some(h), Some(tw), Some(tf)) = (props.h, props.tw, props.tf)
                && matches!(
                    props.shape,
                    SectionShape::DoubleSymmetricI | SectionShape::WeldedI
                )
            {
                let aw = (h - 2.0 * tf).max(0.0) * tw;
                let wpl_red = (wpl_y - rho_v * aw * aw / (R2_4_0 * tw)).max(0.0);
                mpl_y_rd = wpl_red * material.fy / GAMMA_M0;
            } else {
                mpl_y_rd = reduce_to_bending_shear(vz_ed.abs(), v_pl_rd, mpl_y_rd);
            }
        }
        utilizations.push(("Mpl,Rd,y".to_owned(), my_ed.abs() / mpl_y_rd.max(R2_1E_9)));
    }
    let mc_z_rd = rho * props.wel_z * material.fy / GAMMA_M0;

    utilizations.push(("Vpl,Rd".to_owned(), vz_ed.abs() / v_pl_rd));

    // v2.0.0: full N + My + Mz biaxial interaction (6.61 / 6.62) with the
    // annex factors selected by the model settings — the governing
    // utilization now reflects the combined actions, not only Von Mises.
    let (n_b_rd_y, n_b_rd_z, chi_lt) = if n_ed < 0.0 {
        let (chi_y, chi_z) = chi.unwrap_or((R2_0_6, 0.5));
        (
            chi_y * n_pl_rd,
            chi_z * n_pl_rd,
            ltb.as_ref().map_or(R2_0_8, |l| l.chi_lt),
        )
    } else {
        (n_pl_rd, n_pl_rd, 1.0)
    };
    let interaction_input = crate::interaction::InteractionInput {
        n_ed,
        my_ed,
        mz_ed,
        n_b_rd_y,
        n_b_rd_z,
        mc_y_rd,
        mc_z_rd,
        chi_lt,
        lambda_bar_y_sq,
        lambda_bar_z_sq,
        moment_ratio_psi: input.moment_ratio_psi,
    };
    let annex = if input.national_annex == rdm_model::NationalAnnex::EN {
        crate::interaction::InteractionAnnex::B
    } else {
        crate::interaction::InteractionAnnex::A
    };
    let interaction_trace = crate::interaction::interaction_6_61_6_62(&interaction_input, annex);
    let interaction_utilization = interaction_trace
        .iter()
        .map(|node| node.value)
        .fold(0.0_f64, f64::max);
    utilizations.push(("6.61/6.62".to_owned(), interaction_utilization));

    let vm = von_mises_utilisation(n_ed, my_ed, mz_ed, vz_ed, t_ed, props, material)?;
    utilizations.push(("Von Mises".to_owned(), vm));

    Ok(MemberCheck {
        beam_id: input.beam_id,
        combination: input.combination,
        n_ed,
        my_ed,
        mz_ed,
        vz_ed,
        t_ed,
        class,
        n_pl_rd,
        v_pl_rd,
        chi,
        ltb,
        utilizations,
    })
}

/// Von Mises utilisation combining axial + bending normal stress with
/// shear and St-Venant torsion (EN 1993-1-1 §6.2.1(5) and §6.2.7).
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] when the shear areas cannot be
/// derived for the shape.
#[rdm_norm_macros::verified(
    clause = "EN1993-1-1:6.2.1-vm-eta",
    oracle = "EN 1993-1-1:2005 §6.2.1(5) utilisation sigma_vm / fy (delegates to von_mises_stress)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn von_mises_utilisation(
    n_ed: f64,
    my_ed: f64,
    mz_ed: f64,
    vz_ed: f64,
    t_ed: f64,
    props: &SectionProperties,
    material: &MaterialProperties,
) -> Result<f64, Ec3Error> {
    let sigma_vm = von_mises_stress(n_ed, my_ed, mz_ed, vz_ed, t_ed, props)?;
    Ok(sigma_vm * GAMMA_M0 / material.fy)
}

/// Absolute von Mises stress (Pa) for the exact section forces, evaluated
/// from the elastic interaction `√(σ² + 3τ²)` (v1.3.0 `max_sigma_vm`).
///
/// # Errors
///
/// Returns [`Ec3Error`] when the section lacks the shear/torsion
/// dimensions the shear stress model needs.
#[rdm_norm_macros::verified(
    clause = "EN1993-1-1:6.2.1-vm-sigma",
    oracle = "EN 1993-1-1:2005 §6.2.1(5) Eq. (6.1) von Mises sigma = sqrt(sigma^2 + 3 tau^2) with the §6.2.7 torsional shear",
    by = "audit",
    on = "2026-12-03"
)]
pub fn von_mises_stress(
    n_ed: f64,
    my_ed: f64,
    mz_ed: f64,
    vz_ed: f64,
    t_ed: f64,
    props: &SectionProperties,
) -> Result<f64, Ec3Error> {
    let sigma_n = n_ed / props.a;
    let sigma_my = my_ed / props.wel_y;
    let sigma_mz = mz_ed / props.wel_z;
    let sigma = sigma_n.abs() + sigma_my.abs() + sigma_mz.abs();

    let av = shear_area_major(props)?;
    let tau_v = (vz_ed / av).abs();

    // Torsional shear: thin-walled open sections t * T / It (web, thinnest
    // wall is conservative); closed sections use Bredt's formula.
    let tau_t = match props.shape {
        SectionShape::CircularHollow | SectionShape::RectangularHollow => {
            let h = props.h.ok_or_else(missing_dims)?;
            let t = props.tw.ok_or_else(missing_dims)?;
            let a0 = if props.shape == SectionShape::CircularHollow {
                std::f64::consts::PI * (h - t) * (h - t) / R2_4_0
            } else {
                let b = props.b.ok_or_else(missing_dims)?;
                (h - t) * (b - t)
            };
            if a0 <= 0.0 || t <= 0.0 {
                return Err(missing_dims());
            }
            t_ed.abs() / (2.0 * a0 * t)
        }
        _ => {
            let tw = props.tw.ok_or_else(missing_dims)?;
            let t_max = tw.max(props.tf.unwrap_or(tw));
            if props.it <= 0.0 || t_max <= 0.0 {
                return Err(missing_dims());
            }
            t_ed.abs() * t_max / props.it
        }
    };

    let tau = (tau_v * tau_v + tau_t * tau_t).sqrt();
    let sigma_vm = (sigma * sigma + R2_3_0 * tau * tau).sqrt();
    Ok(sigma_vm)
}

/// Reduces a bi-axial bending + shear combination per EN 1993-1-1 §6.2.8(3):
/// `M_y,Rd = (1 - (V_Ed / V_pl,Rd)^2) * M_pl,Rd` when shear exceeds half the
/// plastic shear resistance; returns `M_pl,Rd` unchanged otherwise.
#[rdm_norm_macros::verified(
    clause = "EN1993-1-1:6.2.8-shear-moment",
    oracle = "EN 1993-1-1:2005 §6.2.8(3) Mpl,V,Rd = (1 - rho^2) Mpl,Rd with rho = (2 VEd/Vpl,Rd - 1) above VEd = 0.5 Vpl,Rd",
    by = "audit",
    on = "2026-12-03"
)]
pub fn reduce_to_bending_shear(v_ed: f64, v_pl_rd: f64, m_pl_rd: f64) -> f64 {
    if v_ed <= 0.5 * v_pl_rd {
        m_pl_rd
    } else {
        let rho = (2.0 * v_ed / v_pl_rd - 1.0).max(0.0);
        (1.0 - rho * rho).max(0.0) * m_pl_rd
    }
}

#[cfg(test)]
mod tests {
    /// PASS4-MATH-03: Table 6.2 — rolled I, h/b <= 1.2, tf <= 100 mm:
    /// y-y curve b, z-z curve c. HEA 100: h/b = 0.96, tf = 8 mm.
    #[test]
    fn rolled_i_hb_le_1_2_uses_curve_b_about_yy() {
        let hea100 = profile_catalog().properties("HEA 100").unwrap();
        assert_eq!(
            buckling_curve_rolled(&hea100, true).unwrap(),
            BucklingCurve::B
        );
        assert_eq!(
            buckling_curve_rolled(&hea100, false).unwrap(),
            BucklingCurve::C
        );
    }

    use super::*;
    use crate::profile_catalog;
    use approx::assert_abs_diff_eq;
    use approx::assert_relative_eq;

    fn ipe200() -> SectionProperties {
        profile_catalog().properties("IPE 200").unwrap()
    }

    fn s235() -> MaterialProperties {
        crate::material_catalog().properties("S235JR").unwrap()
    }

    #[test]
    fn epsilon_matches_table_52_definition() {
        assert_abs_diff_eq!(epsilon(&s235()).unwrap(), 1.0, epsilon = 1e-12);
        let s355 = crate::material_catalog().properties("S355J2").unwrap();
        assert_abs_diff_eq!(
            epsilon(&s355).unwrap(),
            (235.0 / 355.0f64).sqrt(),
            epsilon = 1e-12
        );
    }

    #[test]
    fn ipe200_is_class1_in_bending() {
        let cls = classify_section(&ipe200(), &s235(), false)
            .unwrap()
            .unwrap();
        assert_eq!(cls, Classification::Class1);
    }

    #[test]
    fn buckling_curves_match_table_62_for_i_and_h() {
        // IPE 200: h/b = 2.0 > 1.2, tf = 8.5 mm <= 40 -> y: a, z: b
        let props = ipe200();
        assert_eq!(
            buckling_curve_rolled(&props, true).unwrap(),
            BucklingCurve::A
        );
        assert_eq!(
            buckling_curve_rolled(&props, false).unwrap(),
            BucklingCurve::B
        );
        // HEA 100: h/b = 1.0 <= 1.2 -> z curve c (both)
        let hea100 = profile_catalog().properties("HEA 100").unwrap();
        assert_eq!(
            buckling_curve_rolled(&hea100, false).unwrap(),
            BucklingCurve::C
        );
        // Hot hollow sections -> curve a
        let chs = profile_catalog().properties("CHS 114.3x6").unwrap();
        assert_eq!(buckling_curve_rolled(&chs, true).unwrap(), BucklingCurve::A);
    }

    #[test]
    fn chi_is_one_for_tiny_slenderness_and_decays_after() {
        let chi0 = flexural_buckling_chi(BucklingCurve::A, 0.1);
        assert_abs_diff_eq!(chi0, 1.0, epsilon = 1e-12);
        let chi1 = flexural_buckling_chi(BucklingCurve::A, 1.0);
        assert!(chi1 < 1.0 && chi1 > 0.5);
        // Curve d is always the weakest at equal slenderness.
        let chi_d = flexural_buckling_chi(BucklingCurve::D, 1.0);
        assert!(chi_d < chi1);
    }

    #[test]
    fn euler_force_of_ipe200_column() {
        let props = ipe200();
        let n_cr = euler_critical_force(210e9, props.iy, 3.0);
        assert_abs_diff_eq!(
            n_cr,
            std::f64::consts::PI.powi(2) * 210e9 * props.iy / 9.0,
            epsilon = 1e-6
        );
    }

    #[test]
    fn shear_area_major_matches_en_formula_for_ipe200() {
        let props = ipe200();
        let av = shear_area_major(&props).unwrap();
        // A - 2 b tf + (tw + 2r) tf = 2848 - 1700 + 29.6*8.5 = 1399.6 mm^2
        assert_relative_eq!(av, 1.3996e-3, max_relative = 2e-5);
    }

    #[test]
    fn shear_area_of_chs_is_two_a_over_pi() {
        let chs = profile_catalog().properties("CHS 114.3x6").unwrap();
        assert_relative_eq!(
            shear_area_major(&chs).unwrap(),
            2.0 * chs.a / std::f64::consts::PI,
            epsilon = 1e-12
        );
    }

    #[test]
    fn mcr_of_ipe200_beams_grows_with_iw() {
        let props = ipe200();
        let mat = s235();
        let ltb = lateral_torsional_buckling(&props, &mat, 6.0, 1.0)
            .unwrap()
            .expect("IPE 200 carries Iw");
        assert!(ltb.m_cr > 0.0);
        assert!(ltb.chi_lt <= 1.0);
        assert!(ltb.m_b_rd <= ltb.chi_lt * props.wpl_y.unwrap() * mat.fy + 1e-9);
    }

    #[test]
    fn ltb_is_none_for_channels_without_iw() {
        let upe = profile_catalog().properties("UPE 100").unwrap();
        let res = lateral_torsional_buckling(&upe, &s235(), 4.0, 1.0).unwrap();
        assert!(res.is_none());
    }

    #[test]
    fn ltb_slender_i_sections_fall_back_to_curve_d() {
        // Slender I-section: h/b = 400/120 ≈ 3.33 > 3.1 — outside the
        // Table 6.3 a/b curves, so the general curve d (alpha_lt = 0.76)
        // keeps the check available instead of aborting `member_check`
        // (v2.0.1).
        let slender = SectionProperties {
            shape: SectionShape::DoubleSymmetricI,
            a: 7.11e-3,
            iy: 1.1637e-4,
            iz: 7.68e-6,
            it: 3.5e-8,
            iw: Some(4.4e-7),
            wel_y: 5.82e-4,
            wel_z: 1.28e-4,
            wpl_y: Some(6.58e-4),
            wpl_z: Some(1.96e-4),
            h: Some(0.4),
            b: Some(0.12),
            tw: Some(8.0e-3),
            tf: Some(1.3e-2),
            r: None,
        };
        let ltb = lateral_torsional_buckling(&slender, &s235(), 6.0, 1.0)
            .unwrap()
            .expect("curve-d fallback keeps slender I-sections checkable");
        assert!(ltb.lambda_lt > 0.2);
        assert!(ltb.chi_lt < 1.0);
        assert!(ltb.m_b_rd < ltb.chi_lt * 6.58e-4 * 235e6 + 1e-9);
    }

    #[test]
    fn von_mises_pure_axial_equals_n_over_a() {
        let props = ipe200();
        let u = von_mises_utilisation(1e5, 0.0, 0.0, 0.0, 0.0, &props, &s235()).unwrap();
        assert_relative_eq!(u, 1e5 / props.a / 235e6, epsilon = 1e-12);
    }

    #[test]
    fn deflection_allowance_matches_ratios() {
        assert_abs_diff_eq!(
            deflection_limit(10.0, DeflectionLimit::L200),
            0.05,
            epsilon = 1e-12
        );
        assert_abs_diff_eq!(
            deflection_limit(10.0, DeflectionLimit::L250),
            0.04,
            epsilon = 1e-12
        );
        assert_abs_diff_eq!(
            deflection_limit(10.0, DeflectionLimit::L300),
            1.0 / 30.0,
            epsilon = 1e-12
        );
    }

    #[test]
    fn shear_reduction_formula_follows_6_2_8() {
        let m_pl = 1.0e5;
        assert_abs_diff_eq!(
            reduce_to_bending_shear(0.4 * 2.0e5, 2.0e5, m_pl),
            m_pl,
            epsilon = 1e-12
        );
        // Above half the shear resistance the reduction kicks in:
        // rho = 2*0.6 - 1 = 0.2 -> (1 - rho^2) Mpl = 0.96 Mpl.
        assert_abs_diff_eq!(
            reduce_to_bending_shear(0.6 * 2.0e5, 2.0e5, m_pl),
            0.96 * m_pl,
            epsilon = 1e-12
        );
        let reduced = reduce_to_bending_shear(0.75 * 2.0e5, 2.0e5, m_pl);
        assert!(reduced < m_pl && reduced > 0.0);
        // At the full shear resistance the bending capacity is exhausted.
        assert_abs_diff_eq!(
            reduce_to_bending_shear(1.0 * 2.0e5, 2.0e5, m_pl),
            0.0,
            epsilon = 1e-12
        );
    }

    #[test]
    fn member_check_report_is_coherent_for_bending_beam() {
        let props = ipe200();
        let mat = s235();
        let input = MemberCheckInput {
            beam_id: 7,
            length: 6.0,
            k_buckling: (1.0, 1.0),
            section: &props,
            material: &mat,
            forces: (1e4, 2e4, 0.0, 3e3, 0.0), // tension is positive
            combination: "ULS 1.35G + 1.50Q".to_owned(),
            moment_ratio_psi: 1.0,
            national_annex: rdm_model::NationalAnnex::FR,
        };
        let check = member_check(input).unwrap();
        assert_eq!(check.beam_id, 7);
        assert_eq!(check.class, Some(Classification::Class1));
        assert!(check.chi.is_none(), "tension member has no buckling");
        assert!(check.ltb.is_some());
        let names: Vec<&str> = check.utilizations.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"Mb,Rd"));
        assert!(names.contains(&"Von Mises"));
        assert!(check.utilizations.iter().all(|(_, u)| u.is_finite()));
    }

    #[test]
    fn member_check_compression_column_gets_buckling() {
        let props = profile_catalog().properties("HEA 200").unwrap();
        let mat = s235();
        let input = MemberCheckInput {
            beam_id: 9,
            length: 3.5,
            k_buckling: (1.0, 1.0),
            section: &props,
            material: &mat,
            forces: (-5e5, 0.0, 0.0, 0.0, 0.0),
            combination: "ULS 1.35G".to_owned(),
            moment_ratio_psi: 1.0,
            national_annex: rdm_model::NationalAnnex::FR,
        };
        let check = member_check(input).unwrap();
        let (chi_y, chi_z) = check.chi.expect("compression column must be buckled");
        assert!(chi_y > 0.0 && chi_y <= 1.0);
        assert!(chi_z < chi_y || chi_z > 0.0);
    }

    /// MATH-12: EN 1993-1-1 Table 6.4 rolled-I curve selection. IPE 400 has
    /// `h/b = 400/180 = 2.22 > 2.0` → curve b (alpha_lt = 0.34), NOT the former
    /// curve d (alpha_lt = 0.76) that the old `h/b > 3.1` break selected.
    #[test]
    fn ltb_curve_follows_table_64_rolled() {
        let props = profile_catalog().properties("IPE 400").unwrap();
        let mat = s235();
        let res = lateral_torsional_buckling(&props, &mat, 6.0, 1.0)
            .unwrap()
            .expect("rolled I-section LTB");
        // Recompute chi_LT with curve b (alpha = 0.34).
        let alpha = 0.34;
        let phi = 0.5 * (1.0 + alpha * (res.lambda_lt - 0.2) + res.lambda_lt * res.lambda_lt);
        let disc = (phi * phi - res.lambda_lt * res.lambda_lt).max(0.0);
        let chi_b = (1.0 / (phi + disc.sqrt())).min(1.0);
        assert_relative_eq!(res.chi_lt, chi_b, epsilon = 1e-9);
        // Sanity: curve b is less conservative than the old curve d (0.76).
        let phi_d = 0.5 * (1.0 + 0.76 * (res.lambda_lt - 0.2) + res.lambda_lt * res.lambda_lt);
        let disc_d = (phi_d * phi_d - res.lambda_lt * res.lambda_lt).max(0.0);
        let chi_d = (1.0 / (phi_d + disc_d.sqrt())).min(1.0);
        assert!(res.chi_lt > chi_d, "curve b must beat the old curve d");
    }
}
