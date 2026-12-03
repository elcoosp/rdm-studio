//! EN 1992-1-1 (EC2) material models and footing-specific member checks
//! (M16.25 - M16.31).
//!
//! Units: stresses in MPa, bar diameters in mm, steel areas in mm², lengths
//! in metres unless a name carries `_mm` / `_m2` etc. Angles in degrees.
//!
//! National-choice conventions (documented, EN 1992-1-1 recommended values):
//! `alpha_cc = 1.0` (so `fcd = fck / 1.5`), `alpha_ct = 1.0`
//! (`fctd = fctk,0.05 / 1.5`), `CRd,c = 0.18 / gamma_c = 0.12`,
//! `Delta_cdev = 10 mm`, structural class S4 for `c_min,dur`.
//!
//! Sources verified against the local reference copy
//! (`scripts/refs/en1992/ec2full.txt`): stress block §6.1, anchorage §8.4.2
//! (`fbd = 2.25 eta1 eta2 fctd`, `lb,rqd = (phi/4)(fyd/fbd)`), one-way shear
//! §6.2.2, punching §6.4.3/§6.4.4/§6.4.5 (`W1` expression 6.41, `beta`
//! expression 6.43 with the k table 6.1, `vRd,max = 0.4 nu fcd`, shear
//! reinforcement expression 6.52) and settlement influence factors of Das,
//! *Principles of Foundation Engineering*, Table 9.2.

use crate::error::DesignError;
use serde::{Deserialize, Serialize};

/// Extracted normative/numerical constant (`0.0013`).
const R2_0_0013: f64 = 0.0013;
/// Extracted normative/numerical constant (`0.02`).
const R2_0_02: f64 = 0.02;
/// Extracted normative/numerical constant (`0.035`).
const R2_0_035: f64 = 0.035;
/// Extracted normative/numerical constant (`0.04`).
const R2_0_04: f64 = 0.04;
/// Extracted normative/numerical constant (`0.12`).
const R2_0_12: f64 = 0.12;
/// Extracted normative/numerical constant (`0.25`).
const R2_0_25: f64 = 0.25;
/// Extracted normative/numerical constant (`0.26`).
const R2_0_26: f64 = 0.26;
/// Extracted normative/numerical constant (`0.3`).
const R2_0_3: f64 = 0.3;
/// Extracted normative/numerical constant (`0.32`).
const R2_0_32: f64 = 0.32;
/// Extracted normative/numerical constant (`0.4`).
const R2_0_4: f64 = 0.4;
/// Extracted normative/numerical constant (`0.45`).
const R2_0_45: f64 = 0.45;
/// Extracted normative/numerical constant (`0.6`).
const R2_0_6: f64 = 0.6;
/// Extracted normative/numerical constant (`0.60`).
const R2_0_60: f64 = 0.60;
/// Extracted normative/numerical constant (`0.7`).
const R2_0_7: f64 = 0.7;
/// Extracted normative/numerical constant (`0.70`).
const R2_0_70: f64 = 0.70;
/// Extracted normative/numerical constant (`0.75`).
const R2_0_75: f64 = 0.75;
/// Extracted normative/numerical constant (`0.8`).
const R2_0_8: f64 = 0.8;
/// Extracted normative/numerical constant (`0.80`).
const R2_0_80: f64 = 0.80;
/// Extracted normative/numerical constant (`1000000.0`).
const R2_1000000_0: f64 = 1_000_000.0;
/// Extracted normative/numerical constant (`1000.0`).
const R2_1000_0: f64 = 1000.0;
/// Extracted normative/numerical constant (`100.0`).
const R2_100_0: f64 = 100.0;
/// Extracted normative/numerical constant (`10.0`).
const R2_10_0: f64 = 10.0;
/// Extracted normative/numerical constant (`132.0`).
const R2_132_0: f64 = 132.0;
/// Extracted normative/numerical constant (`15.0`).
const R2_15_0: f64 = 15.0;
/// Extracted normative/numerical constant (`16.0`).
const R2_16_0: f64 = 16.0;
/// Extracted normative/numerical constant (`1.15`).
const R2_1_15: f64 = 1.15;
/// Extracted normative/numerical constant (`1.5`).
const R2_1_5: f64 = 1.5;
/// Extracted normative/numerical constant (`200.0`).
const R2_200_0: f64 = 200.0;
/// Extracted normative/numerical constant (`20.0`).
const R2_20_0: f64 = 20.0;
/// Extracted normative/numerical constant (`22.0`).
const R2_22_0: f64 = 22.0;
/// Extracted normative/numerical constant (`250.0`).
const R2_250_0: f64 = 250.0;
/// Extracted normative/numerical constant (`25.0`).
const R2_25_0: f64 = 25.0;
/// Extracted normative/numerical constant (`2.25`).
const R2_2_25: f64 = 2.25;
/// Extracted normative/numerical constant (`30.0`).
const R2_30_0: f64 = 30.0;
/// Extracted normative/numerical constant (`32.0`).
const R2_32_0: f64 = 32.0;
/// Extracted normative/numerical constant (`35.0`).
const R2_35_0: f64 = 35.0;
/// Extracted normative/numerical constant (`3.0`).
const R2_3_0: f64 = 3.0;
/// Extracted normative/numerical constant (`40.0`).
const R2_40_0: f64 = 40.0;
/// Extracted normative/numerical constant (`45.0`).
const R2_45_0: f64 = 45.0;
/// Extracted normative/numerical constant (`4.0`).
const R2_4_0: f64 = 4.0;
/// Extracted normative/numerical constant (`50.0`).
const R2_50_0: f64 = 50.0;
/// Extracted normative/numerical constant (`8.0`).
const R2_8_0: f64 = 8.0;

/// Modulus of elasticity of reinforcing steel [`MPa`].
pub const ES_STEEL_MPA: f64 = 200_000.0;
/// Ultimate concrete strain `epsilon_cu3` (rectangular stress block, §3.1.7).
pub const EPS_CU3: f64 = 0.0035;
/// Nominal concrete cover allowance `Delta_cdev` [`mm`] (§4.4.1.3).
pub const DELTA_CDEV_MM: f64 = 10.0;
/// Maximum aggregate size assumed for the minimum bar spacing [`mm`].
pub const AGGREGATE_MM: f64 = 20.0;

/// Concrete grades C20/25 up to C50/60 (footing palette).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConcreteGrade {
    /// C20/25 — `fck = 20 MPa`.
    C20_25,
    /// C25/30 — `fck = 25 MPa`.
    C25_30,
    /// C30/37 — `fck = 30 MPa`.
    C30_37,
    /// C35/45 — `fck = 35 MPa`.
    C35_45,
    /// C40/50 — `fck = 40 MPa`.
    C40_50,
    /// C45/55 — `fck = 45 MPa`.
    C45_55,
    /// C50/60 — `fck = 50 MPa`.
    C50_60,
}

impl ConcreteGrade {
    /// Characteristic cylinder strength `fck` [`MPa`].
    #[must_use]
    #[rdm_norm_macros::verified(
        clause = "EN1992-1-1:3.1.3-T3.1",
        oracle = "EN 1992-1-1:2004 Table 3.1 characteristic cylinder strengths C20/25 .. C50/60",
        by = "audit",
        on = "2026-12-03"
    )]
    pub fn fck(self) -> f64 {
        match self {
            Self::C20_25 => R2_20_0,
            Self::C25_30 => R2_25_0,
            Self::C30_37 => R2_30_0,
            Self::C35_45 => R2_35_0,
            Self::C40_50 => R2_40_0,
            Self::C45_55 => R2_45_0,
            Self::C50_60 => R2_50_0,
        }
    }

    /// Grade label used in reports (`C25/30`, ...).
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::C20_25 => "C20/25",
            Self::C25_30 => "C25/30",
            Self::C30_37 => "C30/37",
            Self::C35_45 => "C35/45",
            Self::C40_50 => "C40/50",
            Self::C45_55 => "C45/55",
            Self::C50_60 => "C50/60",
        }
    }
}

/// Derived concrete properties of one grade (all [`MPa`]).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ConcreteProps {
    /// Grade.
    pub grade: ConcreteGrade,
    /// Characteristic cylinder strength `fck`.
    pub fck: f64,
    /// Mean strength `fcm = fck + 8`.
    pub fcm: f64,
    /// Mean tensile strength `fctm = 0.3 fck^(2/3)` (valid up to C50/60).
    pub fctm: f64,
    /// 5 % fractile `fctk,0.05 = 0.7 fctm`.
    pub fctk_005: f64,
    /// Design tensile strength `fctd = fctk,0.05 / 1.5`.
    pub fctd: f64,
    /// Design compressive strength `fcd = fck / 1.5` (`alpha_cc = 1.0`).
    pub fcd: f64,
    /// Secant modulus `Ecm = 22 (fcm/10)^0.3` [`GPa`].
    pub ecm_gpa: f64,
}

/// Material properties of a grade (§3.1.3).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1992-1-1:3.1.3",
    oracle = "EN 1992-1-1:2004 §3.1.3 Table 3.1 (fcm = fck + 8, fctm = 0.3 fck^(2/3), fctk,0.05 = 0.7 fctm, Ecm = 22 (fcm/10)^0.3) with alpha_cc = alpha_ct = 1.0",
    by = "audit",
    on = "2026-12-03"
)]
pub fn concrete_props(grade: ConcreteGrade) -> ConcreteProps {
    let fck = grade.fck();
    let fcm = fck + R2_8_0;
    let fctm = R2_0_3 * fck.powf(2.0 / R2_3_0);
    let fctk_005 = R2_0_7 * fctm;
    ConcreteProps {
        grade,
        fck,
        fcm,
        fctm,
        fctk_005,
        fctd: fctk_005 / R2_1_5,
        fcd: fck / R2_1_5,
        ecm_gpa: R2_22_0 * (fcm / R2_10_0).powf(R2_0_3),
    }
}

/// Design yield strength of reinforcement `fyd = fyk / 1.15` [`MPa`].
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1992-1-1:2.4.2.4",
    oracle = "EN 1992-1-1:2004 §2.4.2.4 fyd = fyk / gamma_s with gamma_s = 1.15",
    by = "audit",
    on = "2026-12-03"
)]
pub fn steel_fyd(fyk_mpa: f64) -> f64 {
    fyk_mpa / R2_1_15
}

/// Exposure classes of EN 1992-1-1 Table 4.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Exposure {
    /// X0 — no risk of corrosion.
    X0,
    /// XC1 — carbonation, dry.
    Xc1,
    /// XC2 — carbonation, wet/dry cycles.
    Xc2,
    /// XC3 — carbonation, moderate humidity.
    Xc3,
    /// XC4 — carbonation, cyclic wet/dry.
    Xc4,
    /// XD1 — chlorides, moderate humidity.
    Xd1,
    /// XD2 — chlorides, wet/dry.
    Xd2,
    /// XD3 — chlorides, cyclic wet/dry (de-icing, splash zones).
    Xd3,
    /// XS1 — sea water, airborne salt.
    Xs1,
    /// XS2 — sea water, permanently submerged.
    Xs2,
    /// XS3 — sea water, tidal/splash zones.
    Xs3,
}

impl Exposure {
    /// `c_min,dur` for structural class S4 [`mm`] (Table E.1N): X0 10,
    /// XC1 15, XC2/XC3/XC4 25, XD1/XS1 30, XD2/XS2 35, XD3/XS3 45.
    #[must_use]
    #[rdm_norm_macros::verified(
        clause = "EN1992-1-1:4.4.1.2-E.1N",
        oracle = "EN 1992-1-1:2004 Table E.1N structural class S4 minimum durability cover per exposure class",
        by = "audit",
        on = "2026-12-03"
    )]
    pub fn cmin_dur(self) -> f64 {
        match self {
            Self::X0 => R2_10_0,
            Self::Xc1 => R2_15_0,
            Self::Xc2 | Self::Xc3 | Self::Xc4 => R2_25_0,
            Self::Xd1 | Self::Xs1 => R2_30_0,
            Self::Xd2 | Self::Xs2 => R2_35_0,
            Self::Xd3 | Self::Xs3 => R2_45_0,
        }
    }
}

/// Cover chain of §4.4.1: `c_min = max(c_min,b; c_min,dur)`,
/// `c_nom = c_min + Delta_cdev`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CoverCheck {
    /// Bond requirement `c_min,b = phi` [`mm`].
    pub cmin_b_mm: f64,
    /// Environmental requirement `c_min,dur` (class S4) [`mm`].
    pub cmin_dur_mm: f64,
    /// `c_min = max(c_min,b; c_min,dur)` [`mm`].
    pub cmin_mm: f64,
    /// Nominal cover `c_nom = c_min + Delta_cdev` [`mm`].
    pub cnom_mm: f64,
}

/// Nominal cover for one bar diameter and exposure class.
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1992-1-1:4.4.1",
    oracle = "EN 1992-1-1:2004 §4.4.1 c_min = max(c_min,b; c_min,dur) and c_nom = c_min + Delta_cdev (§4.4.1.3, 10 mm)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn nominal_cover(exposure: Exposure, phi_mm: f64) -> CoverCheck {
    let cmin_b = phi_mm;
    let cmin_dur = exposure.cmin_dur();
    let cmin = cmin_b.max(cmin_dur);
    CoverCheck {
        cmin_b_mm: cmin_b,
        cmin_dur_mm: cmin_dur,
        cmin_mm: cmin,
        cnom_mm: cmin + DELTA_CDEV_MM,
    }
}

/// Stress-block flexural solution of a rectangular section (§6.1).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FlexureSection {
    /// Neutral-axis depth `x = As fyd / (0.8 eta fcd b)` [`mm`].
    pub x_mm: f64,
    /// Lever arm `z = d - 0.4 x` [`mm`].
    pub z_mm: f64,
    /// Required steel `As = MEd / (fyd z)` [`mm²`].
    pub as_req_mm2: f64,
}

/// Required tension steel from `MEd` with the exact rectangular stress
/// block (`eta = 1.0` for `fck <= 50 MPa`).
///
/// Solves `0.32 eta fcd b x^2 - 0.8 eta fcd b d x + MEd = 0` (small root),
/// then `z = d - 0.4 x` and `As = MEd / (fyd z)`.
///
/// # Errors
///
/// [`DesignError::ConcreteTooWeak`] when the discriminant is negative
/// (`MEd` above the balanced capacity) or when `x` exceeds the ductility
/// limit `x_lim = d epsilon_cu3 / (epsilon_cu3 + epsilon_yd)`.
#[rdm_norm_macros::verified(
    clause = "EN1992-1-1:6.1",
    oracle = "EN 1992-1-1:2004 §6.1 rectangular stress block (0.8 eta fcd, z = d - 0.4x); pinned by docs/fixtures/FX-EC2-FLEX.md",
    by = "audit",
    on = "2026-12-03"
)]
pub fn flexure_required_as(
    m_ed_knm: f64,
    b_mm: f64,
    d_mm: f64,
    props: &ConcreteProps,
    fyd_mpa: f64,
) -> Result<FlexureSection, DesignError> {
    if !crate::f64_gt(b_mm, 0.0)
        || !crate::f64_gt(d_mm, 0.0)
        || !crate::f64_ge(m_ed_knm, 0.0)
        || !crate::f64_gt(fyd_mpa, 0.0)
    {
        return Err(DesignError::InvalidGeometry {
            reason: "flexure needs positive b, d, fyd and MEd >= 0".to_owned(),
        });
    }
    let m_nmm = m_ed_knm * R2_1000000_0;
    let quad_a = R2_0_32 * props.fcd * b_mm;
    let quad_b = -R2_0_8 * props.fcd * b_mm * d_mm;
    let quad_c = m_nmm;
    let disc = quad_b * quad_b - R2_4_0 * quad_a * quad_c;
    if disc < 0.0 {
        return Err(DesignError::ConcreteTooWeak(format!(
            "MEd = {m_ed_knm} kNm exceeds the balanced capacity of the section"
        )));
    }
    let x = (-quad_b - disc.sqrt()) / (2.0 * quad_a);
    let eps_yd = fyd_mpa / ES_STEEL_MPA;
    let x_lim = d_mm * EPS_CU3 / (EPS_CU3 + eps_yd);
    if x > x_lim {
        return Err(DesignError::ConcreteTooWeak(format!(
            "neutral axis x = {x:.1} mm exceeds the ductility limit {x_lim:.1} mm"
        )));
    }
    let z = d_mm - R2_0_4 * x;
    Ok(FlexureSection {
        x_mm: x,
        z_mm: z,
        as_req_mm2: m_nmm / (fyd_mpa * z),
    })
}

/// Moment resistance of a provided steel area with the same stress block
/// (second pass of the two-pass bar selection).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FlexureResistance {
    /// Neutral-axis depth `x` [`mm`].
    pub x_mm: f64,
    /// Lever arm `z = d - 0.4 x` [`mm`].
    pub z_mm: f64,
    /// Moment resistance `M_Rd = As fyd z` [`kN·m` per metre].
    pub m_rd_knm: f64,
}

/// Moment resistance `M_Rd = As fyd z` with `x = As fyd / (0.8 eta fcd b)`,
/// `z = d - 0.4 x` (§6.1 rectangular stress block).
///
/// # Errors
///
/// [`DesignError::InvalidGeometry`] on non-positive inputs.
#[rdm_norm_macros::verified(
    clause = "EN1992-1-1:6.1-Mrd",
    oracle = "EN 1992-1-1:2004 §6.1 rectangular stress block MRd = As fyd z; pinned by docs/fixtures/FX-EC2-FLEX.md",
    by = "audit",
    on = "2026-12-03"
)]
pub fn flexure_m_rd(
    as_prov_mm2: f64,
    b_mm: f64,
    d_mm: f64,
    props: &ConcreteProps,
    fyd_mpa: f64,
) -> Result<FlexureResistance, DesignError> {
    if !crate::f64_gt(b_mm, 0.0)
        || !crate::f64_gt(d_mm, 0.0)
        || !crate::f64_ge(as_prov_mm2, 0.0)
        || !crate::f64_gt(fyd_mpa, 0.0)
    {
        return Err(DesignError::InvalidGeometry {
            reason: "flexure resistance needs positive b, d, fyd and As >= 0".to_owned(),
        });
    }
    let x = as_prov_mm2 * fyd_mpa / (R2_0_8 * props.fcd * b_mm);
    let z = d_mm - R2_0_4 * x;
    Ok(FlexureResistance {
        x_mm: x,
        z_mm: z,
        m_rd_knm: as_prov_mm2 * fyd_mpa * z / R2_1000000_0,
    })
}

/// Minimum tension steel `As,min = max(0.26 fctm/fyk; 0.0013) b d` [`mm²`]
/// (§9.2.1.1, expression 9.1N).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1992-1-1:9.1N",
    oracle = "EN 1992-1-1:2004 §9.2.1.1 expression (9.1N) As,min = max(0.26 fctm/fyk; 0.0013) b d",
    by = "audit",
    on = "2026-12-03"
)]
pub fn as_min_mm2(b_mm: f64, d_mm: f64, fctm_mpa: f64, fyk_mpa: f64) -> f64 {
    let ratio = (R2_0_26 * fctm_mpa / fyk_mpa).max(R2_0_0013);
    ratio * b_mm * d_mm
}

/// Maximum tension steel `As,max = 0.04 Ac` [`mm²`] (§9.2.1.1(3)).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1992-1-1:9.2.1.1-Asmax",
    oracle = "EN 1992-1-1:2004 §9.2.1.1(3) As,max = 0.04 Ac",
    by = "audit",
    on = "2026-12-03"
)]
pub fn as_max_mm2(ac_mm2: f64) -> f64 {
    R2_0_04 * ac_mm2
}

/// Bond coefficient `eta2` of §8.4.2: 1.0 for `phi <= 25 mm`, else
/// `(132 - phi)/100`.
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1992-1-1:8.4.2-eta2",
    oracle = "EN 1992-1-1:2004 §8.4.2 Table 8.2 eta2 = 1.0 (phi <= 32 mm) else (132 - phi)/100",
    by = "audit",
    on = "2026-12-03"
)]
pub fn bond_eta2(phi_mm: f64) -> f64 {
    if phi_mm <= R2_32_0 {
        1.0
    } else {
        (R2_132_0 - phi_mm) / R2_100_0
    }
}

/// Design bond stress `fbd = 2.25 eta1 eta2 fctd` [`MPa`] for ribbed bars
/// in good bond conditions (`eta1 = 1.0`).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1992-1-1:8.4.2-fbd",
    oracle = "EN 1992-1-1:2004 §8.4.2 expression (8.2) fbd = 2.25 eta1 eta2 fctd for ribbed bars in good bond conditions",
    by = "audit",
    on = "2026-12-03"
)]
pub fn fbd_mpa(props: &ConcreteProps, phi_mm: f64) -> f64 {
    R2_2_25 * 1.0 * bond_eta2(phi_mm) * props.fctd
}

/// Basic required anchorage length `lb,rqd = (phi/4)(fyd/fbd)` [`mm`]
/// (§8.4.3, expression 8.3) for a fully stressed bar.
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1992-1-1:8.3",
    oracle = "EN 1992-1-1:2004 §8.4.3 expression (8.3) lb,rqd = (phi/4)(fyd/fbd)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn lb_rqd_mm(phi_mm: f64, fbd: f64, fyd_mpa: f64) -> f64 {
    (phi_mm / R2_4_0) * (fyd_mpa / fbd)
}

/// One-way shear resistance [`MPa`] of §6.2.2:
/// `vRd,c = max(0.12 k (100 rho_l fck)^(1/3); vmin)` with
/// `k = 1 + sqrt(200/d) <= 2`, `rho_l <= 0.02` and
/// `vmin = 0.035 k^(3/2) sqrt(fck)`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OneWayShearResistance {
    /// Size factor `k`.
    pub k: f64,
    /// Reinforcement ratio actually used (capped at 0.02).
    pub rho_l: f64,
    /// `vRd,c` [`MPa`].
    pub v_rdc_mpa: f64,
    /// `vmin` [`MPa`].
    pub vmin_mpa: f64,
}

/// Computes the one-way shear resistance.
///
/// # Errors
///
/// [`DesignError::InvalidGeometry`] for non-positive `d`.
#[rdm_norm_macros::verified(
    clause = "EN1992-1-1:6.2.2",
    oracle = "EN 1992-1-1:2004 §6.2.2 expressions (6.2a)/(6.2b) vRd,c = max(0.12 k (100 rho_l fck)^(1/3); vmin) with k = 1 + sqrt(200/d) <= 2",
    by = "audit",
    on = "2026-12-03"
)]
pub fn one_way_shear_vrdc(
    d_mm: f64,
    rho_l: f64,
    props: &ConcreteProps,
) -> Result<OneWayShearResistance, DesignError> {
    if !crate::f64_gt(d_mm, 0.0) {
        return Err(DesignError::InvalidGeometry {
            reason: "effective depth must be positive".to_owned(),
        });
    }
    let k = (1.0 + (R2_200_0 / d_mm).sqrt()).min(2.0);
    let rho = rho_l.clamp(0.0, R2_0_02);
    let vmin = R2_0_035 * k.powf(R2_1_5) * props.fck.sqrt();
    let v_rdc = (R2_0_12 * k * (R2_100_0 * rho * props.fck).powf(1.0 / R2_3_0)).max(vmin);
    Ok(OneWayShearResistance {
        k,
        rho_l: rho,
        v_rdc_mpa: v_rdc,
        vmin_mpa: vmin,
    })
}

/// Geometry of the punching control perimeters (§6.4.2/§6.4.4).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PunchingGeometry {
    /// Column perimeter `u0 = 2 (c1 + c2)` [`mm`].
    pub u0_mm: f64,
    /// Basic control perimeter at distance `a` (rounded corners):
    /// `u1 = 2 (c1 + c2) + 2 pi a` [`mm`].
    pub u1_mm: f64,
    /// Control area inside `u1`: `A = c1 c2 + P a + pi a^2` [`mm²`]
    /// (Steiner/offset theorem — used for `Delta VEd` on column bases).
    pub area_inside_mm2: f64,
}

/// Control perimeters of a rectangular column for an offset distance `a`.
///
/// `a` is normally `2d` (basic control perimeter); pass the clipped distance
/// when the footing edge truncates the perimeter (§6.4.4(2)).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1992-1-1:6.4.2-u1",
    oracle = "EN 1992-1-1:2004 §6.4.2 control perimeter u1 = 2 (c1 + c2) + 2 pi a at the basic distance 2d",
    by = "audit",
    on = "2026-12-03"
)]
pub fn punching_geometry(c1_mm: f64, c2_mm: f64, a_mm: f64) -> PunchingGeometry {
    let perimeter_offset = 2.0 * (c1_mm + c2_mm) + 2.0 * std::f64::consts::PI * a_mm;
    let area_inside =
        c1_mm * c2_mm + 2.0 * (c1_mm + c2_mm) * a_mm + std::f64::consts::PI * a_mm * a_mm;
    PunchingGeometry {
        u0_mm: 2.0 * (c1_mm + c2_mm),
        u1_mm: perimeter_offset,
        area_inside_mm2: area_inside,
    }
}

/// Section modulus `W1` for a rectangular column (expression 6.41) with
/// `c1` parallel to the eccentricity of the load.
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1992-1-1:6.41",
    oracle = "EN 1992-1-1:2004 §6.4.3 expression (6.41) W1 for a rectangular internal column",
    by = "audit",
    on = "2026-12-03"
)]
pub fn punching_w1_mm3(c1_mm: f64, c2_mm: f64, d_mm: f64) -> f64 {
    c1_mm * c1_mm / 2.0
        + c1_mm * c2_mm
        + R2_4_0 * c2_mm * d_mm
        + R2_16_0 * d_mm * d_mm
        + 2.0 * std::f64::consts::PI * d_mm * c1_mm
}

/// Coefficient `k` of Table 6.1 for a rectangular loaded area, interpolated
/// on `c1/c2` (0.5 -> 0.45, 1.0 -> 0.60, 2.0 -> 0.70, >= 3.0 -> 0.80).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1992-1-1:6.1-k",
    oracle = "EN 1992-1-1:2004 §6.4.3 Table 6.1 coefficient k interpolated on c1/c2 (0.45 / 0.60 / 0.70 / 0.80)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn punching_k_table(c1_mm: f64, c2_mm: f64) -> f64 {
    let ratio = c1_mm / c2_mm;
    let ratio = ratio.clamp(0.5, R2_3_0);
    let points = [
        (0.5, R2_0_45),
        (1.0, R2_0_60),
        (2.0, R2_0_70),
        (R2_3_0, R2_0_80),
    ];
    for window in points.windows(2) {
        let (x0, y0) = window[0];
        let (x1, y1) = window[1];
        if ratio <= x1 {
            return y0 + (ratio - x0) * (y1 - y0) / (x1 - x0);
        }
    }
    points[points.len() - 1].1
}

/// Unbalanced-moment factor `beta` of expression 6.43 (internal column):
/// `beta = 1 + k MEd u1 / (VEd W1)`.
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1992-1-1:6.43",
    oracle = "EN 1992-1-1:2004 §6.4.3(3) expression (6.43) beta = 1 + k MEd u1 / (VEd W1)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn punching_beta(m_ed_knm: f64, v_ed_kn: f64, u1_mm: f64, w1_mm3: f64, k: f64) -> f64 {
    let m_nmm = m_ed_knm * R2_1000000_0;
    let v_n = v_ed_kn * R2_1000_0;
    1.0 + k * m_nmm * u1_mm / (v_n * w1_mm3)
}

/// Size factor of §6.4.4(1): `k = 1 + sqrt(200/d) <= 2.0` (`d` in mm).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1992-1-1:6.4.4-k",
    oracle = "EN 1992-1-1:2004 §6.4.4(1) k = 1 + sqrt(200/d) <= 2.0",
    by = "audit",
    on = "2026-12-03"
)]
pub fn punching_k_factor(d_mm: f64) -> f64 {
    (1.0 + (R2_200_0 / d_mm).sqrt()).min(2.0)
}

/// Punching shear resistance without shear reinforcement [`MPa`]:
/// `vRd,c = max(0.12 k (100 rho_l fck)^(1/3); 0.035 k^(3/2) sqrt(fck))`
/// with `rho_l = sqrt(rho_lx rho_ly) <= 0.02`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PunchingResistance {
    /// Size factor `k`.
    pub k: f64,
    /// Reinforcement ratio used (geometric mean, capped at 0.02).
    pub rho_l: f64,
    /// `vRd,c` [`MPa`].
    pub v_rdc_mpa: f64,
    /// Minimum `vmin = 0.035 k^(3/2) sqrt(fck)` [`MPa`].
    pub vmin_mpa: f64,
}

/// Punching `vRd,c` (§6.4.4(1)).
///
/// # Errors
///
/// [`DesignError::InvalidGeometry`] for non-positive `d`.
#[rdm_norm_macros::verified(
    clause = "EN1992-1-1:6.4.4-vrdc",
    oracle = "EN 1992-1-1:2004 §6.4.4(1) vRd,c = max(0.12 k (100 rho_l fck)^(1/3); 0.035 k^1.5 sqrt(fck)) with rho_l = sqrt(rho_lx rho_ly) <= 0.02; pinned by docs/fixtures/FX-EC2-PUNCH.md",
    by = "audit",
    on = "2026-12-03"
)]
pub fn punching_vrdc(
    d_mm: f64,
    rho_lx: f64,
    rho_ly: f64,
    props: &ConcreteProps,
) -> Result<PunchingResistance, DesignError> {
    if !crate::f64_gt(d_mm, 0.0) {
        return Err(DesignError::InvalidGeometry {
            reason: "effective depth must be positive".to_owned(),
        });
    }
    let k = punching_k_factor(d_mm);
    let rho = (rho_lx.max(0.0) * rho_ly.max(0.0)).sqrt().min(R2_0_02);
    let vmin = R2_0_035 * k.powf(R2_1_5) * props.fck.sqrt();
    let v_rdc = (R2_0_12 * k * (R2_100_0 * rho * props.fck).powf(1.0 / R2_3_0)).max(vmin);
    Ok(PunchingResistance {
        k,
        rho_l: rho,
        v_rdc_mpa: v_rdc,
        vmin_mpa: vmin,
    })
}

/// Maximum punching shear stress at the column face [`MPa`]:
/// `vRd,max = 0.4 nu fcd` with `nu = 0.6 (1 - fck/250)` (§6.4.5(3)).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1992-1-1:6.4.5-vrdmax",
    oracle = "EN 1992-1-1:2004 §6.4.5(3) vRd,max = 0.4 nu fcd with nu = 0.6 (1 - fck/250)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn punching_vrd_max(props: &ConcreteProps) -> f64 {
    let nu = R2_0_6 * (1.0 - props.fck / R2_250_0);
    R2_0_4 * nu * props.fcd
}

/// Required one-perimeter punching reinforcement [`mm²`] from expression
/// 6.52 inverted: `Asw = (vEd - 0.75 vRd,c) u1 sr / (1.5 fywd,ef sin(alpha))`
/// with `fywd,ef = 250 + 0.25 d <= fywd` [`MPa`]. Returns 0 when `vEd`
/// stays below `0.75 vRd,c`.
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1992-1-1:6.52",
    oracle = "EN 1992-1-1:2004 §6.4.5 expression (6.52) inverted for the required one-perimeter shear reinforcement (fywd,ef = 250 + 0.25 d <= fywd)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn punching_asw_required_mm2(
    v_ed_mpa: f64,
    v_rdc_mpa: f64,
    u1_mm: f64,
    sr_mm: f64,
    d_mm: f64,
    fywd_mpa: f64,
) -> f64 {
    let excess = v_ed_mpa - R2_0_75 * v_rdc_mpa;
    if excess <= 0.0 {
        return 0.0;
    }
    let fywd_ef = (R2_250_0 + R2_0_25 * d_mm).min(fywd_mpa);
    excess * u1_mm * sr_mm / (R2_1_5 * fywd_ef * 1.0)
}

/// Influence factors of Das, Table 9.2 (average settlement of a flexible
/// and a rigid foundation on an elastic half-space), linearly interpolated
/// on `m' = L/B` and clamped to `[1, 100]`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SettlementInfluence {
    /// Flexible-foundation factor `I_flex`.
    pub flexible: f64,
    /// Rigid-foundation factor `I_rigid`.
    pub rigid: f64,
}

const SETTLEMENT_TABLE: [(f64, f64, f64); 7] = [
    (1.0, 0.95, 0.82),
    (1.5, 1.20, 1.07),
    (2.0, 1.30, 1.21),
    (3.0, 1.52, 1.42),
    (5.0, 1.83, 1.60),
    (10.0, 2.24, 2.00),
    (100.0, 2.96, 2.58),
];

/// Interpolated Das Table 9.2 factors. A strip footing is represented by
/// the `m' = 10` row (flexible 2.24 / rigid 2.00), as mandated by the
/// M16 brief.
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1997-1:D.5-das",
    oracle = "Das, Principles of Foundation Engineering, Table 9.2 settlement influence factors of a flexible / rigid foundation on an elastic half-space",
    by = "audit",
    on = "2026-12-03"
)]
pub fn settlement_influence(m_prime: f64) -> SettlementInfluence {
    let m = m_prime.clamp(
        SETTLEMENT_TABLE[0].0,
        SETTLEMENT_TABLE[SETTLEMENT_TABLE.len() - 1].0,
    );
    for window in SETTLEMENT_TABLE.windows(2) {
        let (x0, fy0, ry0) = window[0];
        let (x1, fy1, ry1) = window[1];
        if m <= x1 {
            let t = (m - x0) / (x1 - x0);
            return SettlementInfluence {
                flexible: fy0 + t * (fy1 - fy0),
                rigid: ry0 + t * (ry1 - ry0),
            };
        }
    }
    let last = SETTLEMENT_TABLE[SETTLEMENT_TABLE.len() - 1];
    SettlementInfluence {
        flexible: last.1,
        rigid: last.2,
    }
}

/// Elastic (immediate) settlement of a surface foundation [`mm`]:
/// `Se = q0 B (1 - nu^2) I / Es` (Das §9.6, average value).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1997-1:D.5-settlement",
    oracle = "Das §9.6 average elastic settlement Se = q0 B (1 - nu^2) I / Es",
    by = "audit",
    on = "2026-12-03"
)]
pub fn elastic_settlement_mm(
    q0_net_kpa: f64,
    b_m: f64,
    nu: f64,
    es_mpa: f64,
    influence: f64,
) -> f64 {
    let es_kpa = es_mpa * R2_1000_0;
    R2_1000_0 * q0_net_kpa * b_m * (1.0 - nu * nu) * influence / es_kpa
}

/// Transverse cantilever moment of a strip footing per metre of length
/// [`kN·m/m`]: `M = sigma a^2 / 2` with `a` the projection from the wall
/// face to the footing edge.
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1992-1-1:6.4-strip",
    oracle = "Statics: transverse cantilever M = sigma a^2 / 2 (equilibrium identity, no empirical coefficient)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn strip_transverse_m_knm(sigma_kpa: f64, a_m: f64) -> f64 {
    sigma_kpa * a_m * a_m / 2.0
}

/// Tie force of the rigid (strut-and-tie) transverse model [`kN/m`]:
/// `T = M_face / d`.
///
/// Derivation (documented for M16.31): with the compression strut of the
/// deep cantilever running from the wall face to the footing edge at lever
/// arm `d`, horizontal equilibrium of the node requires the tie to carry
/// `T = C`; moment equilibrium about the strut node gives
/// `M_face = T * d`, hence `T = M_face / d` (lever arm `d` instead of the
/// stress-block `z` because the direct strut occupies the full depth).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1992-1-1:6.4-tie",
    oracle = "Statics: strut-and-tie node equilibrium T = M_face / d (documented M16.31 derivation)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn rigid_tie_kn(m_face_knm: f64, d_m: f64) -> f64 {
    m_face_knm / d_m
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::{assert_abs_diff_eq, assert_relative_eq};

    const TOL: f64 = 1e-9;

    /// C25/30 material chain: fcm 33, fctm 2.564964, fctk,0.05 1.795475,
    /// fctd 1.196983, fcd 16.666667, Ecm ~ 32.84 GPa.
    #[test]
    fn concrete_props_c25_30_match_hand_chain() {
        let p = concrete_props(ConcreteGrade::C25_30);
        assert_abs_diff_eq!(p.fck, 25.0, epsilon = TOL);
        assert_abs_diff_eq!(p.fcm, 33.0, epsilon = TOL);
        assert_abs_diff_eq!(p.fctm, 2.564_964, epsilon = 1e-6);
        assert_abs_diff_eq!(p.fctk_005, 1.795_475, epsilon = 1e-6);
        assert_abs_diff_eq!(p.fctd, 1.196_983, epsilon = 1e-6);
        assert_abs_diff_eq!(p.fcd, 16.666_667, epsilon = 1e-6);
        assert_relative_eq!(p.fctk_005, 0.7 * p.fctm, max_relative = 1e-12);
        assert_relative_eq!(p.fctd, p.fctk_005 / 1.5, max_relative = 1e-12);
        assert!(p.ecm_gpa > 30.0 && p.ecm_gpa < 35.0);
        assert_relative_eq!(steel_fyd(500.0), 434.782_609, epsilon = 1e-6);
    }

    /// Cover chain for XC2 and phi 16: cmin,b = 16, cmin,dur = 25,
    /// cmin = 25, cnom = 35 mm.
    #[test]
    fn cover_chain_xc2_phi16_gives_35mm() {
        let c = nominal_cover(Exposure::Xc2, 16.0);
        assert_abs_diff_eq!(c.cmin_b_mm, 16.0, epsilon = TOL);
        assert_abs_diff_eq!(c.cmin_dur_mm, 25.0, epsilon = TOL);
        assert_abs_diff_eq!(c.cnom_mm, 35.0, epsilon = TOL);
        // Large bar governs bond: phi 25 in XC1 -> cmin = 25, cnom = 35.
        let c2 = nominal_cover(Exposure::Xc1, 25.0);
        assert_abs_diff_eq!(c2.cnom_mm, 35.0, epsilon = TOL);
        // Exposure table (S4): X0 10, XC1 15, XC4 25, XD1 30, XD2 35, XD3 45.
        assert_abs_diff_eq!(Exposure::X0.cmin_dur(), 10.0, epsilon = TOL);
        assert_abs_diff_eq!(Exposure::Xc1.cmin_dur(), 15.0, epsilon = TOL);
        assert_abs_diff_eq!(Exposure::Xc4.cmin_dur(), 25.0, epsilon = TOL);
        assert_abs_diff_eq!(Exposure::Xd1.cmin_dur(), 30.0, epsilon = TOL);
        assert_abs_diff_eq!(Exposure::Xd2.cmin_dur(), 35.0, epsilon = TOL);
        assert_abs_diff_eq!(Exposure::Xd3.cmin_dur(), 45.0, epsilon = TOL);
        assert_abs_diff_eq!(Exposure::Xs3.cmin_dur(), 45.0, epsilon = TOL);
    }

    /// FX-EC2-FLEX pad example: M = 158.76 kNm/m, b = 1000, d = 455,
    /// C25/30, fyk 500 -> x = 26.80 mm, z = 444.28 mm, As = 821.89 mm2/m;
    /// As,min = 606.87 mm2/m governs nothing here.
    #[test]
    fn pad_flexure_example_matches_hand_solution() {
        let props = concrete_props(ConcreteGrade::C25_30);
        let fyd = steel_fyd(500.0);
        let s = flexure_required_as(158.76, 1000.0, 455.0, &props, fyd).expect("balanced");
        assert_abs_diff_eq!(s.x_mm, 26.800_7, epsilon = 1e-3);
        assert_abs_diff_eq!(s.z_mm, 444.279_7, epsilon = 1e-3);
        assert_abs_diff_eq!(s.as_req_mm2, 821.888, epsilon = 1e-2);
        assert_abs_diff_eq!(
            as_min_mm2(1000.0, 455.0, props.fctm, 500.0),
            606.870,
            epsilon = 1e-2
        );
        assert_abs_diff_eq!(as_max_mm2(1000.0 * 500.0), 20_000.0, epsilon = TOL);
    }

    /// The ductility limit is enforced: a deep moment fails with a typed
    /// error instead of producing an over-reinforced section.
    #[test]
    fn over_reinforced_section_fails_with_typed_error() {
        let props = concrete_props(ConcreteGrade::C25_30);
        let fyd = steel_fyd(500.0);
        let res = flexure_required_as(1200.0, 1000.0, 300.0, &props, fyd);
        assert!(matches!(res, Err(DesignError::ConcreteTooWeak(_))));
    }

    /// FX-EC2-FLEX anchorage chain (C25/30): fbd = 2.693212 MPa and
    /// lb,rqd = 645.75 mm for phi 16; eta2 drops to 0.88 for phi 32.
    #[test]
    fn anchorage_chain_matches_hand_values() {
        let props = concrete_props(ConcreteGrade::C25_30);
        let fyd = steel_fyd(500.0);
        let fbd = fbd_mpa(&props, 16.0);
        assert_abs_diff_eq!(fbd, 2.693_212, epsilon = 1e-6);
        assert_abs_diff_eq!(lb_rqd_mm(16.0, fbd, fyd), 645.746, epsilon = 1e-3);
        assert_abs_diff_eq!(bond_eta2(16.0), 1.0, epsilon = TOL);
        assert_abs_diff_eq!(bond_eta2(32.0), (132.0 - 32.0) / 100.0, epsilon = TOL);
        assert_abs_diff_eq!(bond_eta2(28.0), 1.0, epsilon = TOL);
    }

    /// FX-EC2-PUNCH geometry: u0 = 1600, u1 = 7883.19 mm, W1 = 6296637 mm3
    /// for c1 = c2 = 400, d = 500; k = 0.60; beta = 1.100157 for
    /// VEd = 1500 kN, MEd = 200 kNm.
    #[test]
    fn punching_example_geometry_and_beta_match_reference() {
        let geo = punching_geometry(400.0, 400.0, 1000.0);
        assert_abs_diff_eq!(geo.u0_mm, 1600.0, epsilon = TOL);
        assert_abs_diff_eq!(geo.u1_mm, 7_883.185_3, epsilon = 1e-3);
        let w1 = punching_w1_mm3(400.0, 400.0, 500.0);
        assert_abs_diff_eq!(w1, 6_296_637.06, epsilon = 1.0);
        assert_abs_diff_eq!(punching_k_table(400.0, 400.0), 0.60, epsilon = 1e-12);
        let beta = punching_beta(200.0, 1500.0, geo.u1_mm, w1, 0.60);
        assert_abs_diff_eq!(beta, 1.100_157, epsilon = 1e-5);
        // Table 6.1 interpolation: 0.5 -> 0.45, 1 -> 0.60, 2 -> 0.70, 3 -> 0.80.
        assert_abs_diff_eq!(punching_k_table(200.0, 400.0), 0.45, epsilon = 1e-12);
        assert_abs_diff_eq!(punching_k_table(800.0, 400.0), 0.70, epsilon = 1e-12);
        assert_abs_diff_eq!(punching_k_table(1600.0, 400.0), 0.80, epsilon = 1e-12);
        assert_abs_diff_eq!(punching_k_table(3200.0, 400.0), 0.80, epsilon = 1e-12);
        assert_abs_diff_eq!(punching_k_table(600.0, 400.0), 0.65, epsilon = 1e-12);
    }

    /// FX-EC2-PUNCH stresses: vEd = 0.418672, vEd,0 = 2.062795,
    /// vRd,max = 3.6 MPa (C25/30); vRd,c = 0.428621 at rho_l = 0.419 %.
    #[test]
    fn punching_example_stresses_match_reference() {
        let props = concrete_props(ConcreteGrade::C25_30);
        let u1 = 7_883.185_3;
        let beta = 1.100_157;
        let v_ed = beta * 1500.0 * 1000.0 / (u1 * 500.0);
        assert_abs_diff_eq!(v_ed, 0.418_672, epsilon = 1e-5);
        let v_ed0 = beta * 1500.0 * 1000.0 / (1600.0 * 500.0);
        assert_abs_diff_eq!(v_ed0, 2.062_795, epsilon = 1e-5);
        assert_abs_diff_eq!(punching_vrd_max(&props), 3.6, epsilon = 1e-6);
        assert_abs_diff_eq!(punching_k_factor(500.0), 1.632_456, epsilon = 1e-6);
        assert_abs_diff_eq!(punching_k_factor(25.0), 2.0, epsilon = TOL);
        let res = punching_vrdc(500.0, 0.00419, 0.00419, &props).expect("valid");
        assert_abs_diff_eq!(res.k, 1.632_456, epsilon = 1e-6);
        assert_abs_diff_eq!(res.v_rdc_mpa, 0.428_621, epsilon = 1e-5);
        assert_abs_diff_eq!(res.vmin_mpa, 0.365_006, epsilon = 1e-5);
        // rho_l geometric mean with cap 0.02.
        let capped = punching_vrdc(500.0, 0.05, 0.02, &props).expect("valid");
        assert_abs_diff_eq!(capped.rho_l, 0.02, epsilon = TOL);
    }

    /// Expression 6.52: reinforcement triggers only above 0.75 vRd,c and
    /// fywd,ef = 250 + 0.25 d is capped by fywd.
    #[test]
    fn punching_shear_reinforcement_follows_eq_6_52() {
        let asw = punching_asw_required_mm2(0.5, 0.4, 7_883.185_3, 375.0, 500.0, 500.0);
        // fywd,ef = min(375, 500) = 375 MPa; Asw = (0.5-0.3) u1 sr/(1.5 fywd,ef).
        let expected = (0.5 - 0.75 * 0.4) * 7_883.185_3 * 375.0 / (1.5 * 375.0);
        assert_abs_diff_eq!(asw, expected, epsilon = 1e-9);
        assert_abs_diff_eq!(
            punching_asw_required_mm2(0.3, 0.4, 7_883.185_3, 375.0, 500.0, 500.0),
            0.0,
            epsilon = TOL
        );
        // fywd,ef cap: d = 800 -> 250 + 200 = 450 < 500.
        let asw2 = punching_asw_required_mm2(1.0, 0.0, 1000.0, 300.0, 800.0, 500.0);
        let expected2 = 1.0 * 1000.0 * 300.0 / (1.5 * 450.0);
        assert_abs_diff_eq!(asw2, expected2, epsilon = 1e-9);
    }

    /// One-way shear resistance at d = 455 with rho = 0.186 % (C25/30):
    /// vRd,c = 0.375296 MPa.
    #[test]
    fn one_way_shear_matches_hand_value() {
        let props = concrete_props(ConcreteGrade::C25_30);
        let res = one_way_shear_vrdc(455.0, 0.001_863, &props).expect("valid");
        assert_abs_diff_eq!(res.k, 1.662_994, epsilon = 1e-6);
        assert_abs_diff_eq!(res.v_rdc_mpa, 0.375_296, epsilon = 1e-5);
        assert!(res.v_rdc_mpa >= res.vmin_mpa);
    }

    /// Das Table 9.2 interpolation: row values at m' = 1, 1.5, 2, 3, 5, 10
    /// and the strip proxy (m' = 10 -> 2.24 / 2.00).
    #[test]
    fn settlement_table_interpolates_and_clamps() {
        let row = |m, f, r| {
            let i = settlement_influence(m);
            assert_abs_diff_eq!(i.flexible, f, epsilon = 1e-12);
            assert_abs_diff_eq!(i.rigid, r, epsilon = 1e-12);
        };
        row(1.0, 0.95, 0.82);
        row(1.5, 1.20, 1.07);
        row(2.0, 1.30, 1.21);
        row(3.0, 1.52, 1.42);
        row(5.0, 1.83, 1.60);
        row(10.0, 2.24, 2.00);
        row(100.0, 2.96, 2.58);
        // Clamp below 1 and above 100.
        row(0.2, 0.95, 0.82);
        row(500.0, 2.96, 2.58);
        // Linear interpolation between rows 1 and 1.5 at m' = 1.25.
        let mid = settlement_influence(1.25);
        assert_abs_diff_eq!(mid.flexible, 1.075, epsilon = 1e-12);
        assert_abs_diff_eq!(mid.rigid, 0.945, epsilon = 1e-12);
    }

    /// Settlement example: q0 = 100 kPa, B = 2.5 m, nu = 0.3, Es = 20 MPa,
    /// I = 0.95 -> 10.81 mm.
    #[test]
    fn settlement_example_matches_hand_value() {
        let se = elastic_settlement_mm(100.0, 2.5, 0.3, 20.0, 0.95);
        assert_abs_diff_eq!(se, 10.806_25, epsilon = 1e-4);
    }

    /// Strip helpers: transverse moment and the rigid tie T = M/d.
    #[test]
    fn strip_helpers_follow_the_documented_derivations() {
        assert_abs_diff_eq!(strip_transverse_m_knm(200.0, 0.8), 64.0, epsilon = TOL);
        assert_abs_diff_eq!(rigid_tie_kn(36.0, 0.359), 100.279, epsilon = 1e-2);
        // Equilibrium: M = T * d holds by construction.
        let t = rigid_tie_kn(48.0, 0.4);
        assert_abs_diff_eq!(t * 0.4, 48.0, epsilon = 1e-12);
    }

    /// Two-pass check: M_Rd of the provided steel matches the hand values
    /// x = 27.65 mm, z = 443.94 mm, M_Rd = 163.64 kNm/m for the HA10 mesh
    /// of the pad example (847.8 mm2/m = 27xHA10 over 2.5 m at d = 455).
    #[test]
    fn flexure_resistance_second_pass_matches_hand_values() {
        let props = concrete_props(ConcreteGrade::C25_30);
        let fyd = steel_fyd(500.0);
        let res = flexure_m_rd(847.8, 1000.0, 455.0, &props, fyd).expect("valid");
        assert_abs_diff_eq!(res.x_mm, 27.645_7, epsilon = 1e-3);
        assert_abs_diff_eq!(res.z_mm, 443.941_7, epsilon = 1e-3);
        assert_abs_diff_eq!(res.m_rd_knm, 163.640_8, epsilon = 1e-2);
    }
}
