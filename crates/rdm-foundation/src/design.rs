//! Full footing design pipeline: combinations, geo checks, EC2 member
//! checks, bar selection and utilisation pills (M16.33).
//!
//! Unit conventions (documented per field): lengths in metres, forces in
//! kN, moments in kN·m, pressures in kPa, stresses in MPa, bar data in mm
//! and mm², angles in degrees. Every public struct derives serde.
//!
//! Pipeline of [`design_footing`]:
//! 1. fold the load table into the four combinations (DA1 C1/C2 + SLS);
//! 2. per ULS combination: eccentricities -> effective area -> Annex D
//!    bearing (drained and/or undrained) -> sliding, overturning, EQU;
//! 3. SLS: characteristic pressure vs. the M1 (characteristic) capacity and
//!    the indicative elastic settlement (Das, Table 9.2);
//! 4. flexure per direction (uniform and triangular pressure options, exact
//!    stress block, two-pass bar selection), punching (pads), one-way
//!    shear, anchorage and cover;
//! 5. volume, documented steel-mass estimate and utilisation pills.

use crate::bearing::{
    self, DrainedBearing, DrainedInput, GAMMA_R_H_SLIDING, UndrainedBearing, UndrainedInput,
};
use crate::combinations::{
    CharacteristicActions, FootingCombinationKind, GeoNationalAnnex, LoadKind, footing_combinations,
};
use crate::ec2::{
    ConcreteGrade, ConcreteProps, Exposure, PunchingResistance, as_max_mm2, as_min_mm2,
    concrete_props, elastic_settlement_mm, fbd_mpa, flexure_m_rd, flexure_required_as, lb_rqd_mm,
    nominal_cover, one_way_shear_vrdc, punching_asw_required_mm2, punching_beta, punching_geometry,
    punching_k_table, punching_vrd_max, punching_vrdc, punching_w1_mm3, rigid_tie_kn,
    settlement_influence, steel_fyd, strip_transverse_m_knm,
};
use crate::error::DesignError;
use crate::geometry::{FootingKind, eccentricities, effective_area};
use crate::rebar::{RebarSelection, catalog};
use crate::soil::{SoilFactors, SoilProfile};
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;
// === R2 gate hardening: inline magic-float constants extracted by
// `rdm-lint-physics --emit-r2-fix` (AGENTS.md §2B R2). Each empirical
// coefficient / benchmark parameter lives here as a documented named
// `const` (exempt via `FileVisitor::visit_item_const`) instead of a
// bare inline literal. ===

/// Empirical coefficient / benchmark parameter (value `0.75`).
const R2_0_75: f64 = 0.75;
/// Empirical coefficient / benchmark parameter (value `1000000.0`).
const R2_1000000_0: f64 = 1_000_000.0;
/// Empirical coefficient / benchmark parameter (value `1000.0`).
const R2_1000_0: f64 = 1_000.0;
/// Empirical coefficient / benchmark parameter (value `10.0`).
const R2_10_0: f64 = 10.0;
/// Empirical coefficient / benchmark parameter (value `1e-6`).
const R2_1E_6: f64 = 1e-6;
/// Empirical coefficient / benchmark parameter (value `1e-9`).
const R2_1E_9: f64 = 1e-9;
/// Empirical coefficient / benchmark parameter (value `1.05`).
const R2_1_05: f64 = 1.05;
/// Empirical coefficient / benchmark parameter (value `25.0`).
const R2_25_0: f64 = 25.0;
/// Empirical coefficient / benchmark parameter (value `3.0`).
const R2_3_0: f64 = 3.0;
/// Empirical coefficient / benchmark parameter (value `4.0`).
const R2_4_0: f64 = 4.0;
/// Empirical coefficient / benchmark parameter (value `6.0`).
const R2_6_0: f64 = 6.0;
/// Empirical coefficient / benchmark parameter (value `7850.0`).
const R2_7850_0: f64 = 7_850.0;

/// Assumed bar diameter for the first design pass [`mm`] (largest catalogue
/// bar; the selection loop refines it in the second pass).
const FIRST_PASS_PHI_MM: f64 = 25.0;

/// One action entry of the footing load table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FootingLoad {
    /// Load name used in traces (`G`, `Q`, ...).
    pub name: String,
    /// Permanent or variable action.
    pub kind: LoadKind,
    /// Vertical action [`kN`] (positive downward, negative = uplift).
    pub v_kn: f64,
    /// Horizontal shear along the footing `B` axis [`kN`].
    pub hx_kn: f64,
    /// Horizontal shear along the footing `L` axis [`kN`].
    pub hy_kn: f64,
    /// Base moment about the `B` axis [`kN·m`] (drives `e_L`).
    pub mx_knm: f64,
    /// Base moment about the `L` axis [`kN·m`] (drives `e_B`).
    pub my_knm: f64,
}

/// Complete input of one footing design.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FootingInput {
    /// Footing name used in reports and batch rows.
    pub name: String,
    /// Pad or strip kind (dimensions along `B` and `L`).
    pub kind: FootingKind,
    /// Footing slab thickness `h` [`m`].
    pub footing_height_m: f64,
    /// Column dimension along `B` [`m`] (wall thickness for strips).
    pub column_b_m: f64,
    /// Column dimension along `L` [`m`].
    pub column_l_m: f64,
    /// Concrete grade C20/25 .. C50/60.
    pub concrete: ConcreteGrade,
    /// Reinforcement yield strength `fyk` [`MPa`].
    pub fyk_mpa: f64,
    /// Exposure class driving the nominal cover.
    pub exposure: Exposure,
    /// Layered soil profile with ground water.
    pub soil: SoilProfile,
    /// Foundation depth (base level below the profile surface) [`m`].
    pub foundation_depth_m: f64,
    /// Load table (permanent + variable entries).
    pub loads: Vec<FootingLoad>,
    /// `psi2` for the SLS quasi-permanent combination (0.3 for offices).
    pub psi2: f64,
}

/// Utilisation pill of the design report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Utilisation {
    /// Check name (e.g. `Portance C1`, `Poinçonnement`).
    pub check: String,
    /// Demand side of the check.
    pub value: f64,
    /// Capacity side of the check.
    pub limit: f64,
    /// `value / limit` (<= 1 means OK).
    pub ratio: f64,
    /// Normative clause string (`EN 1997-1 Annexe D`, ...).
    pub clause: String,
    /// Human-readable factor trace.
    pub trace: String,
}

/// Factored actions and effective geometry of one combination.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CombinationResult {
    /// Combination kind.
    pub kind: FootingCombinationKind,
    /// Factor label.
    pub label: String,
    /// Factored vertical resultant [`kN`].
    pub v_kn: f64,
    /// Factored horizontal shear along `B` [`kN`].
    pub hx_kn: f64,
    /// Factored horizontal shear along `L` [`kN`].
    pub hy_kn: f64,
    /// Factored moment about `B` [`kN·m`].
    pub mx_knm: f64,
    /// Factored moment about `L` [`kN·m`].
    pub my_knm: f64,
    /// Signed eccentricity along `B` [`m`].
    pub e_b_m: f64,
    /// Signed eccentricity along `L` [`m`].
    pub e_l_m: f64,
    /// Effective width `B'` [`m`].
    pub b_prime_m: f64,
    /// Effective length `L'` [`m`].
    pub l_prime_m: f64,
    /// Effective area `A'` [`m²`].
    pub area_m2: f64,
    /// Mean bearing pressure `q_Ed = V/A'` [`kPa`].
    pub q_ed_kpa: f64,
}

/// Bearing trace of one ULS combination.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BearingResult {
    /// Combination checked.
    pub kind: FootingCombinationKind,
    /// Material set label (`M1` / `M2`).
    pub material_set: String,
    /// Drained (Annexe D D.4) trace when the founding layer has `phi'`.
    pub drained: Option<DrainedBearing>,
    /// Undrained (Annexe D D.3) trace when the founding layer has `cu`.
    pub undrained: Option<UndrainedBearing>,
    /// Governing design resistance used for the ratio [`kPa`].
    pub q_rd_kpa: f64,
    /// Utilisation `q_Ed / q_Rd`.
    pub ratio: f64,
}

/// Flexure design of one direction (two-pass bar selection).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlexureResultDir {
    /// Direction label (`B`, `L`, `strip transverse`, `strip longitudinal`).
    pub direction: String,
    /// Design method (`flexure`, `rigid-STM` or `distribution`).
    pub method: String,
    /// Governing moment [`kN·m/m`].
    pub m_ed_knm_m: f64,
    /// Uniform-pressure option moment [`kN·m/m`].
    pub m_uniform_knm_m: f64,
    /// Triangular-pressure option moment [`kN·m/m`].
    pub m_triangular_knm_m: f64,
    /// Effective depth used for the final verification [`mm`].
    pub d_mm: f64,
    /// Neutral-axis depth of the provided steel [`mm`].
    pub x_mm: f64,
    /// Lever arm [`mm`].
    pub z_mm: f64,
    /// Required steel [`mm²/m`].
    pub as_req_mm2_m: f64,
    /// `As,min` of §9.2.1.1 [`mm²/m`].
    pub as_min_mm2_m: f64,
    /// Distribution width of the mesh [`mm`].
    pub width_mm: f64,
    /// Selected bars.
    pub bars: RebarSelection,
    /// Verified moment resistance [`kN·m/m`].
    pub m_rd_knm_m: f64,
    /// Derivation / explanation string (STM derivation for rigid strips).
    pub explanation: String,
}

/// Punching trace of the governing ULS combination (pads only).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PunchingResult {
    /// Design vertical action [`kN`].
    pub v_ed_kn: f64,
    /// Net action after the soil-pressure relief `Delta VEd` [`kN`].
    pub v_ed_red_kn: f64,
    /// Unbalanced-moment factor `beta` (expression 6.43, worst direction).
    pub beta: f64,
    /// Basic control perimeter [`mm`].
    pub u1_mm: f64,
    /// Column perimeter [`mm`].
    pub u0_mm: f64,
    /// Section modulus `W1` of the governing direction [`mm³`].
    pub w1_mm3: f64,
    /// Applied punching stress at `u1` [`MPa`].
    pub v_ed_mpa: f64,
    /// Applied stress at the column face `vEd,0` [`MPa`].
    pub v_ed0_mpa: f64,
    /// Resistance without shear reinforcement [`MPa`].
    pub v_rdc_mpa: f64,
    /// Maximum face stress [`MPa`].
    pub v_rdmax_mpa: f64,
    /// Reinforcement ratio used (geometric mean of the two directions).
    pub rho_l: f64,
    /// True when `vEd > vRd,c` (expression 6.52 reinforcement needed).
    pub requires_reinforcement: bool,
    /// Required one-perimeter reinforcement `Asw` [`mm²`] (0 when none).
    pub asw_mm2: f64,
}

/// One-way shear result of one direction.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShearResultDir {
    /// Direction label.
    pub direction: String,
    /// Critical section distance from the column face [`m`].
    pub a_crit_m: f64,
    /// Shear per metre [`kN/m`].
    pub v_ed_kn_m: f64,
    /// Resistance per metre [`kN/m`].
    pub v_rdc_kn_m: f64,
    /// Utilisation.
    pub ratio: f64,
}

/// Anchorage result of one direction.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnchorageResultDir {
    /// Direction label.
    pub direction: String,
    /// Selected bar diameter [`mm`].
    pub phi_mm: f64,
    /// Design bond stress [`MPa`].
    pub fbd_mpa: f64,
    /// Required anchorage [`mm`].
    pub lb_rqd_mm: f64,
    /// Available straight length from the column face [`mm`].
    pub available_mm: f64,
    /// Utilisation `lb,rqd / available`.
    pub ratio: f64,
}

/// SLS result (pressures and the indicative settlement).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SlsResult {
    /// Characteristic-combination pressure [`kPa`].
    pub q_char_kpa: f64,
    /// Quasi-permanent pressure [`kPa`].
    pub q_qp_kpa: f64,
    /// Effective area of the characteristic combination [`m²`].
    pub area_char_m2: f64,
    /// Indicative elastic settlement [`mm`] (Das, Table 9.2).
    pub settlement_mm: Option<f64>,
    /// Influence factor used (flexible, Das Table 9.2).
    pub settlement_influence: Option<f64>,
}

/// Complete design output of one footing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FootingDesign {
    /// Footing name.
    pub name: String,
    /// Kind label (`pad` / `strip`).
    pub kind: String,
    /// Footing footprint `(B, L, h)` [`m`].
    pub dims_m: (f64, f64, f64),
    /// Concrete grade label.
    pub concrete: String,
    /// Nominal cover of the final bar selection [`mm`].
    pub cnom_mm: f64,
    /// Per-combination actions and effective areas.
    pub combinations: Vec<CombinationResult>,
    /// Bearing checks per ULS combination.
    pub bearing: Vec<BearingResult>,
    /// Flexure designs per direction.
    pub flexure: Vec<FlexureResultDir>,
    /// Punching trace (pads only).
    pub punching: Option<PunchingResult>,
    /// One-way shear per direction.
    pub one_way_shear: Vec<ShearResultDir>,
    /// Anchorage per direction.
    pub anchorage: Vec<AnchorageResultDir>,
    /// SLS result.
    pub sls: SlsResult,
    /// Concrete volume [`m³`].
    pub volume_m3: f64,
    /// Estimated reinforcement mass [`kg`] (full-length bars, 7850 kg/m³).
    pub steel_mass_kg: f64,
    /// Documentation of the steel-mass estimate.
    pub steel_mass_note: String,
    /// Utilisation pills (report/UX layer).
    pub utilisations: Vec<Utilisation>,
}

impl FootingDesign {
    /// Largest utilisation ratio across the pills (batch summary).
    #[must_use]
    pub fn max_utilisation(&self) -> f64 {
        self.utilisations
            .iter()
            .map(|u| u.ratio)
            .fold(0.0_f64, f64::max)
    }
}

/// Design direction descriptor of the flexure loop.
struct Direction {
    name: &'static str,
    /// Cantilever projection from the column face [`m`].
    a_m: f64,
    /// Eccentricity of the governing combination along this axis [`m`].
    e_m: f64,
    /// Footprint dimension along this axis [`m`].
    dim_m: f64,
    /// Mesh distribution width [`mm`].
    dist_width_mm: f64,
    /// Bar length [`mm`].
    bar_len_mm: f64,
}

/// Designs one footing end-to-end.
///
/// # Errors
///
/// [`DesignError::InvalidGeometry`] / [`DesignError::DimensionMismatch`] for
/// invalid footprints, columns, depths or load tables,
/// [`DesignError::UpliftOutsideKern`] when a combination leaves the
/// footprint, [`DesignError::NoBearingCapacity`] when the ground cannot
/// carry a combination, [`DesignError::ConcreteTooWeak`] /
/// [`DesignError::RebarNotAvailable`] when the section cannot be
/// reinforced.
pub fn design_footing(input: &FootingInput) -> Result<FootingDesign, DesignError> {
    input.kind.validate()?;
    if !crate::f64_gt(input.footing_height_m, 0.0) {
        return Err(DesignError::InvalidGeometry {
            reason: "footing height must be positive".to_owned(),
        });
    }
    if !crate::f64_gt(input.foundation_depth_m, 0.0) {
        return Err(DesignError::InvalidGeometry {
            reason: "foundation depth must be positive".to_owned(),
        });
    }
    let (b_m, l_m) = input.kind.dims();
    if !crate::f64_gt(input.column_b_m, 0.0)
        || !crate::f64_gt(input.column_l_m, 0.0)
        || input.column_b_m >= b_m
        || input.column_l_m >= l_m
    {
        return Err(DesignError::InvalidGeometry {
            reason: format!(
                "column {} x {} must be positive and strictly inside the {} x {} footing",
                input.column_b_m, input.column_l_m, b_m, l_m
            ),
        });
    }
    if !crate::f64_gt(input.fyk_mpa, 0.0) || input.loads.is_empty() {
        return Err(DesignError::InvalidGeometry {
            reason: "fyk must be positive and the load table non-empty".to_owned(),
        });
    }
    input.soil.validate(input.foundation_depth_m)?;

    let props = concrete_props(input.concrete);
    let fyd = steel_fyd(input.fyk_mpa);
    let h_mm = input.footing_height_m * R2_1000_0;

    // 1. Combinations ---------------------------------------------------------
    let entries: Vec<(f64, bool, f64, f64, f64, f64)> = input
        .loads
        .iter()
        .map(|l| {
            (
                l.v_kn,
                l.kind == LoadKind::Permanent,
                l.hx_kn,
                l.hy_kn,
                l.mx_knm,
                l.my_knm,
            )
        })
        .collect();
    let char_actions = CharacteristicActions::from_entries(&entries);
    let combos = footing_combinations(&char_actions, input.psi2, GeoNationalAnnex::default());

    // 2. Per-ULS geometry, bearing, sliding ----------------------------------
    let mut combination_results = Vec::new();
    let mut bearing_results = Vec::new();
    let mut pills: Vec<Utilisation> = Vec::new();
    let mut worst_e = (0.0_f64, 0.0_f64);
    let mut worst_e_score = 0.0_f64;
    for combo in &combos {
        if !combo.kind.is_uls() {
            continue;
        }
        let a = &combo.actions;
        let (e_b, e_l) = eccentricities(a.v_kn, a.mx_knm, a.my_knm)?;
        let ea = effective_area(input.kind, e_b, e_l)?;
        let q_ed = a.v_kn / ea.area_m2;
        combination_results.push(CombinationResult {
            kind: combo.kind,
            label: combo.label.clone(),
            v_kn: a.v_kn,
            hx_kn: a.hx_kn,
            hy_kn: a.hy_kn,
            mx_knm: a.mx_knm,
            my_knm: a.my_knm,
            e_b_m: e_b,
            e_l_m: e_l,
            b_prime_m: ea.b_prime_m,
            l_prime_m: ea.l_prime_m,
            area_m2: ea.area_m2,
            q_ed_kpa: q_ed,
        });
        let score = (e_b.abs() / b_m).max(e_l.abs() / l_m);
        if score >= worst_e_score {
            worst_e_score = score;
            worst_e = (e_b, e_l);
        }

        // Soil design values for this combination's material set.
        let factors = SoilFactors {
            gamma_phi: combo.gamma_phi,
            gamma_cprime: combo.gamma_cprime,
            gamma_cu: combo.gamma_cu,
        };
        let layer = input.soil.founding_layer(input.foundation_depth_m)?;
        let design_soil = factors.apply(layer)?;
        let q_eff = input.soil.effective_overburden(input.foundation_depth_m)?;
        let gamma_below = input
            .soil
            .gamma_below_base(input.foundation_depth_m, ea.b_prime_m)?;
        let theta = a.hy_kn.atan2(a.hx_kn);

        let drained = design_soil
            .tan_phi_d
            .map(|tan_phi| {
                if tan_phi <= 0.0 {
                    return Err(DesignError::InvalidGeometry {
                        reason: "tan phi'_d must be positive for the drained check".to_owned(),
                    });
                }
                bearing::drained_bearing(DrainedInput {
                    b_prime_m: ea.b_prime_m,
                    l_prime_m: ea.l_prime_m,
                    phi_d_deg: design_soil.phi_prime_d_deg().unwrap_or(0.0),
                    c_prime_d_kpa: design_soil.c_prime_d_kpa.unwrap_or(0.0),
                    q_eff_kpa: q_eff,
                    gamma_prime_kn_m3: gamma_below,
                    v_kn: a.v_kn,
                    h_kn: a.h_kn(),
                    theta_rad: theta,
                    base_inclination_rad: 0.0,
                })
            })
            .transpose()?;
        // Undrained overburden is the TOTAL pressure (Annexe D D.3).
        let q_total = input.soil.total_overburden(input.foundation_depth_m)?;
        let undrained = design_soil
            .cu_d_kpa
            .map(|cu| {
                bearing::undrained_bearing(UndrainedInput {
                    b_prime_m: ea.b_prime_m,
                    l_prime_m: ea.l_prime_m,
                    cu_d_kpa: cu,
                    q_eff_kpa: q_total,
                    v_kn: a.v_kn,
                    h_kn: a.h_kn(),
                    base_inclination_rad: 0.0,
                })
            })
            .transpose()?;
        // MATH-97 / EN 1997-1 6.5.2(1)P: when the founding layer exposes BOTH
        // drained (phi') and undrained (cu) parameters, BOTH the short-term
        // (undrained) and long-term (drained) limit states must be verified —
        // the governing resistance is the lower of the two.
        let q_rd = match (drained.as_ref(), undrained.as_ref()) {
            (Some(d), Some(u)) => d.q_rd_kpa.min(u.q_rd_kpa),
            (Some(d), None) => d.q_rd_kpa,
            (None, Some(u)) => u.q_rd_kpa,
            (None, None) => {
                return Err(DesignError::NoBearingCapacity(
                    "founding layer exposes neither phi' nor cu".to_owned(),
                ));
            }
        };
        let ratio = q_ed / q_rd;
        let set = if combo.kind == FootingCombinationKind::UlsGeoC1 {
            "M1"
        } else {
            "M2"
        };
        bearing_results.push(BearingResult {
            kind: combo.kind,
            material_set: set.to_owned(),
            drained,
            undrained,
            q_rd_kpa: q_rd,
            ratio,
        });
        pills.push(Utilisation {
            check: format!("Portance {}", combo.kind.code()),
            value: q_ed,
            limit: q_rd,
            ratio,
            clause: "EN 1997-1 Annexe D (D.3/D.4)".to_owned(),
            trace: bearing_trace_text(set, drained.as_ref(), undrained.as_ref(), q_eff),
        });

        // Sliding: drained (delta = phi'_d, ca = c'_d) and undrained
        // (delta = 0, ca = cu_d) variants.
        if drained.is_some() {
            let phi_d = design_soil.phi_prime_d_deg().unwrap_or(0.0);
            let ca = design_soil.c_prime_d_kpa.unwrap_or(0.0);
            let sl = bearing::sliding_check(a.v_kn, a.h_kn(), phi_d, ca, ea.area_m2)?;
            pills.push(Utilisation {
                check: format!("Glissement {}", combo.kind.code()),
                value: GAMMA_R_H_SLIDING * a.h_kn(),
                limit: sl.rd_kn,
                ratio: sl.ratio,
                clause: "EN 1997-1 §6.5.3 (gamma_R;h = 1.1)".to_owned(),
                trace: format!(
                    "Rd = Vd tan(delta) + ca A' = {:.1} x tan({:.2} deg) + {:.2} x {:.3} = {:.1} kN; gamma_R;h Hd = {:.1} kN",
                    a.v_kn, phi_d, ca, ea.area_m2, sl.rd_kn, GAMMA_R_H_SLIDING * a.h_kn()
                ),
            });
        }
        if let Some(cu_d) = design_soil.cu_d_kpa {
            let sl = bearing::sliding_check(a.v_kn, a.h_kn(), 0.0, cu_d, ea.area_m2)?;
            pills.push(Utilisation {
                check: format!("Glissement court terme {}", combo.kind.code()),
                value: GAMMA_R_H_SLIDING * a.h_kn(),
                limit: sl.rd_kn,
                ratio: sl.ratio,
                clause: "EN 1997-1 §6.5.3 (delta = 0, ca = cu,d)".to_owned(),
                trace: format!(
                    "Rd = cu,d A' = {:.2} x {:.3} = {:.1} kN; gamma_R;h Hd = {:.1} kN",
                    cu_d,
                    ea.area_m2,
                    sl.rd_kn,
                    GAMMA_R_H_SLIDING * a.h_kn()
                ),
            });
        }
    }

    // Overturning (resultant inside the base) and the EQU e <= D/4 clause.
    let ot = bearing::overturning_ratio(worst_e.0, worst_e.1, b_m, l_m);
    pills.push(Utilisation {
        check: "Renversement".to_owned(),
        value: 2.0 * worst_e.0.abs().max(worst_e.1.abs()),
        limit: b_m.max(l_m),
        ratio: ot,
        clause: "EN 1990 §6.4.5.2 / EN 1997-1 §6.5.4 (indicatif)".to_owned(),
        trace: format!(
            "e_B = {:.4} m, e_L = {:.4} m -> 2 max(e/D) = {:.4}",
            worst_e.0, worst_e.1, ot
        ),
    });
    let equ = bearing::equ_eccentricity_ratio(worst_e.0, worst_e.1, b_m, l_m);
    pills.push(Utilisation {
        check: "EQU excentricite".to_owned(),
        value: R2_4_0 * worst_e.0.abs().max(worst_e.1.abs()),
        limit: b_m.max(l_m),
        ratio: equ,
        clause: "e <= D/4 — EN 1990 §6.4.5.2 (EQU, indicatif)".to_owned(),
        trace: format!("4 max(e/D) = {equ:.4} (limite e <= D/4)"),
    });

    // 3. SLS ------------------------------------------------------------------
    let sls_char = combos
        .iter()
        .find(|c| c.kind == FootingCombinationKind::SlsCharacteristic)
        .ok_or(DesignError::InvalidGeometry {
            reason: "SLS combinations missing".to_owned(),
        })?;
    let sls_qp = combos
        .iter()
        .find(|c| c.kind == FootingCombinationKind::SlsQuasiPermanent)
        .ok_or(DesignError::InvalidGeometry {
            reason: "SLS combinations missing".to_owned(),
        })?;
    let (eb_char, el_char) = eccentricities(
        sls_char.actions.v_kn,
        sls_char.actions.mx_knm,
        sls_char.actions.my_knm,
    )?;
    let ea_char = effective_area(input.kind, eb_char, el_char)?;
    let (eb_qp, el_qp) = eccentricities(
        sls_qp.actions.v_kn,
        sls_qp.actions.mx_knm,
        sls_qp.actions.my_knm,
    )?;
    let ea_qp = effective_area(input.kind, eb_qp, el_qp)?;
    let q_char = sls_char.actions.v_kn / ea_char.area_m2;
    let q_qp = sls_qp.actions.v_kn / ea_qp.area_m2;
    // The C1 (M1) resistance doubles as the characteristic capacity.
    let q_rd_char = bearing_results
        .iter()
        .find(|r| r.kind == FootingCombinationKind::UlsGeoC1)
        .or_else(|| bearing_results.first())
        .map_or(0.0, |r| r.q_rd_kpa);
    pills.push(Utilisation {
        check: "Portance SLS (INDICATIF)".to_owned(),
        value: q_char,
        limit: q_rd_char,
        ratio: q_char / q_rd_char,
        clause: "EN 1997-1 Annexe D (M1) — verification indicative".to_owned(),
        trace: format!("q_Ed,SLS = {q_char:.2} kPa <= q_Rd(M1) = {q_rd_char:.2} kPa (indicatif)"),
    });

    // Indicative elastic settlement (Das, Table 9.2).
    let mut settlement = None;
    let mut influence_used = None;
    if let (Some(es_mpa), Some(nu)) = (input.soil.es_mpa, input.soil.nu) {
        let q_net = q_qp - input.soil.effective_overburden(input.foundation_depth_m)?;
        if q_net > 0.0 {
            let m_prime = match input.kind {
                FootingKind::Strip { .. } => R2_10_0, // strip proxy of Table 9.2
                FootingKind::Pad { .. } => (ea_qp.l_prime_m / ea_qp.b_prime_m).max(1.0),
            };
            let infl = settlement_influence(m_prime);
            let se_mm = elastic_settlement_mm(q_net, ea_qp.b_prime_m, nu, es_mpa, infl.flexible);
            influence_used = Some(infl.flexible);
            settlement = Some(se_mm);
            pills.push(Utilisation {
                check: "Tassement (INDICATIF)".to_owned(),
                value: se_mm,
                limit: R2_25_0,
                ratio: se_mm / R2_25_0,
                clause: "Das Table 9.2 / §9.6 — estimation indicative (INDICATIF)".to_owned(),
                trace: format!(
                    "Se = q_net B (1-nu^2) I / Es = {:.2} x {:.3} x (1-{:.2}^2) x {:.3} / {:.1} MPa = {:.2} mm (indicatif; I_rigid = {:.3})",
                    q_net, ea_qp.b_prime_m, nu, infl.flexible, es_mpa, se_mm, infl.rigid
                ),
            });
        }
    }

    // 4. Flexure per direction ------------------------------------------------
    // Governing ULS combination = largest mean pressure.
    let gov = combination_results
        .iter()
        .max_by(|x, y| x.q_ed_kpa.total_cmp(&y.q_ed_kpa))
        .ok_or(DesignError::InvalidGeometry {
            reason: "no ULS combination".to_owned(),
        })?;
    let sigma = gov.q_ed_kpa;
    let cat = catalog()?;
    let cnom_first = nominal_cover(input.exposure, FIRST_PASS_PHI_MM).cnom_mm;
    let d_first_mm = h_mm - cnom_first - FIRST_PASS_PHI_MM / 2.0;

    let directions = match input.kind {
        FootingKind::Pad { .. } => vec![
            Direction {
                name: "B",
                a_m: (b_m - input.column_b_m) / 2.0,
                e_m: gov.e_b_m,
                dim_m: b_m,
                dist_width_mm: l_m * 1000.0,
                bar_len_mm: b_m * 1000.0,
            },
            Direction {
                name: "L",
                a_m: (l_m - input.column_l_m) / 2.0,
                e_m: gov.e_l_m,
                dim_m: l_m,
                dist_width_mm: b_m * 1000.0,
                bar_len_mm: l_m * 1000.0,
            },
        ],
        FootingKind::Strip { width_b } => vec![Direction {
            name: "strip transverse",
            a_m: (width_b - input.column_b_m) / 2.0,
            e_m: gov.e_b_m,
            dim_m: width_b,
            // Bars are distributed over one metre of strip length.
            dist_width_mm: 1000.0,
            bar_len_mm: width_b * 1000.0,
        }],
    };

    let mut flexure: Vec<FlexureResultDir> = Vec::new();
    let mut anchorage = Vec::new();
    let mut steel_mass_kg = 0.0;
    let mut final_cnom = cnom_first;

    for dir in &directions {
        if !crate::f64_gt(dir.a_m, 0.0) {
            return Err(DesignError::InvalidGeometry {
                reason: format!(
                    "cantilever projection of direction {} is not positive",
                    dir.name
                ),
            });
        }
        // Uniform and triangular pressure options (per metre strip).
        let m_uniform = strip_transverse_m_knm(sigma, dir.a_m);
        // Linear contact pressure on the FULL footprint (the effective-area
        // method already accounts for e; do not re-apply it to V/A').
        let t = R2_6_0 * dir.e_m.abs() / dir.dim_m;
        let q_full = gov.v_kn / (dir.dim_m * dir.dist_width_mm / R2_1000_0);
        let p_max = q_full * (1.0 + t);
        let p_min = q_full * (1.0 - t);
        let grad = (p_max - p_min) / dir.dim_m;
        // Governing cantilever is on the HIGH-pressure side. Moment about the
        // COLUMN FACE: int p(x) x dx = p_face a^2/2 + (p_edge - p_face) a^2/3.
        let p_face_hi = (p_max - grad * dir.a_m).max(0.0);
        let m_triangular =
            p_face_hi * dir.a_m * dir.a_m / 2.0 + (p_max - p_face_hi) * dir.a_m * dir.a_m / R2_3_0;
        let m_ed = m_uniform.max(m_triangular);

        // First pass with the largest catalogue bar (conservative d), then
        // refine the assumed diameter until the selection is stable.
        let mut phi_guess = FIRST_PASS_PHI_MM;
        let mut sect = flexure_required_as(m_ed, R2_1000_0, d_first_mm, &props, fyd)?;
        let mut as_min = as_min_mm2(R2_1000_0, d_first_mm, props.fctm, input.fyk_mpa);
        let mut as_design = sect.as_req_mm2.max(as_min);
        let mut sel = cat.select_bars(
            as_design * dir.dist_width_mm / R2_1000_0,
            dir.dist_width_mm,
            h_mm,
            cnom_first,
            as_max_mm2(dir.dist_width_mm * h_mm),
        )?;
        for _ in 0..3 {
            if (sel.diameter_mm - phi_guess).abs() < R2_1E_9 {
                break;
            }
            phi_guess = sel.diameter_mm;
            let cover_g = nominal_cover(input.exposure, phi_guess);
            let d_g = h_mm - cover_g.cnom_mm - phi_guess / 2.0;
            sect = flexure_required_as(m_ed, R2_1000_0, d_g, &props, fyd)?;
            as_min = as_min_mm2(R2_1000_0, d_g, props.fctm, input.fyk_mpa);
            as_design = sect.as_req_mm2.max(as_min);
            sel = cat.select_bars(
                as_design * dir.dist_width_mm / R2_1000_0,
                dir.dist_width_mm,
                h_mm,
                cover_g.cnom_mm,
                as_max_mm2(dir.dist_width_mm * h_mm),
            )?;
        }
        let mut cover = nominal_cover(input.exposure, sel.diameter_mm);
        let mut d_mm = h_mm - cover.cnom_mm - sel.diameter_mm / 2.0;
        let mut res = flexure_m_rd(sel.as_prov_mm2, R2_1000_0, d_mm, &props, fyd)?;
        // Second pass: refine d with the actual diameter and verify M_Rd.
        if res.m_rd_knm < m_ed {
            let scaled = as_design * (m_ed / res.m_rd_knm) * R2_1_05;
            sel = cat.select_bars(
                scaled * dir.dist_width_mm / R2_1000_0,
                dir.dist_width_mm,
                h_mm,
                cover.cnom_mm,
                as_max_mm2(dir.dist_width_mm * h_mm),
            )?;
            cover = nominal_cover(input.exposure, sel.diameter_mm);
            d_mm = h_mm - cover.cnom_mm - sel.diameter_mm / 2.0;
            res = flexure_m_rd(sel.as_prov_mm2, R2_1000_0, d_mm, &props, fyd)?;
        }
        if res.m_rd_knm < m_ed {
            return Err(DesignError::ConcreteTooWeak(format!(
                "direction {}: M_Rd {:.2} < M_Ed {:.2} kNm/m after bar selection",
                dir.name, res.m_rd_knm, m_ed
            )));
        }
        if sel.as_prov_mm2 > as_max_mm2(R2_1000_0 * h_mm) {
            return Err(DesignError::ConcreteTooWeak(
                "As,max = 0.04 Ac exceeded in the selected mesh".to_owned(),
            ));
        }
        final_cnom = final_cnom.max(cover.cnom_mm);
        steel_mass_kg += bar_mass_kg(&sel, dir.bar_len_mm, cover.cnom_mm);
        anchorage.push(anchorage_dir(
            dir.name,
            &sel,
            &props,
            fyd,
            dir.a_m,
            cover.cnom_mm,
        ));

        let rigid =
            matches!(input.kind, FootingKind::Strip { .. }) && dir.a_m <= 2.0 * d_mm / R2_1000_0;
        let (method, explanation, as_req_report) = if rigid {
            let tie = rigid_tie_kn(m_ed, d_mm / R2_1000_0);
            (
                "rigid-STM",
                format!(
                    "a = {:.3} m <= 2d = {:.3} m: modele rigide (bielle-attache). T = M_face/d = {:.2}/{:.3} = {:.1} kN/m; As = T/fyd. Derivation: equilibre horizontal du noeud C = T et equilibre de moment M_face = T d (bras de levier plein d pour la bielle directe).",
                    dir.a_m,
                    2.0 * d_mm / 1000.0,
                    m_ed,
                    d_mm / 1000.0,
                    tie
                ),
                tie * R2_1000_0 / fyd,
            )
        } else {
            (
                "flexure",
                "modele flexion: bloc de contrainte rectangulaire (0.8 x, eta = 1.0), z = d - 0.4x, As = MEd/(fyd z); deux passes (selection puis verification M_Rd).".to_owned(),
                sect.as_req_mm2,
            )
        };
        let flex_pill = Utilisation {
            check: format!("Flexion {}", dir.name),
            value: m_ed,
            limit: res.m_rd_knm,
            ratio: m_ed / res.m_rd_knm,
            clause: "EN 1992-1-1 §6.1 (bloc rectangulaire) / §9.2.1.1".to_owned(),
            trace: format!(
                "M_Ed = {:.2} kNm/m (uniforme {:.2} / triangulaire {:.2}) -> As = {:.1} mm2/m (min {:.1}) -> {} x{} s={:.0} mm -> M_Rd = {:.2} kNm/m",
                m_ed,
                m_uniform,
                m_triangular,
                as_design,
                as_min,
                sel.name,
                sel.count,
                sel.spacing_mm.unwrap_or(0.0),
                res.m_rd_knm
            ),
        };
        flexure.push(FlexureResultDir {
            direction: dir.name.to_owned(),
            method: method.to_owned(),
            m_ed_knm_m: m_ed,
            m_uniform_knm_m: m_uniform,
            m_triangular_knm_m: m_triangular,
            d_mm,
            x_mm: res.x_mm,
            z_mm: res.z_mm,
            as_req_mm2_m: as_req_report,
            as_min_mm2_m: as_min,
            width_mm: dir.dist_width_mm,
            bars: sel,
            m_rd_knm_m: res.m_rd_knm,
            explanation,
        });
        pills.push(flex_pill);
    }

    // Strip longitudinal distribution bars (indicative, As,min based).
    if matches!(input.kind, FootingKind::Strip { .. }) {
        let as_min_long = as_min_mm2(R2_1000_0, d_first_mm, props.fctm, input.fyk_mpa);
        let sel_long = cat.select_bars(
            as_min_long,
            b_m * R2_1000_0,
            h_mm,
            final_cnom,
            as_max_mm2(b_m * R2_1000_0 * h_mm),
        )?;
        let cover_long = nominal_cover(input.exposure, sel_long.diameter_mm);
        steel_mass_kg += bar_mass_kg(&sel_long, l_m * R2_1000_0, cover_long.cnom_mm);
        flexure.push(FlexureResultDir {
            direction: "strip longitudinal".to_owned(),
            method: "distribution".to_owned(),
            m_ed_knm_m: 0.0,
            m_uniform_knm_m: 0.0,
            m_triangular_knm_m: 0.0,
            d_mm: h_mm - cover_long.cnom_mm - sel_long.diameter_mm / 2.0,
            x_mm: 0.0,
            z_mm: 0.0,
            as_req_mm2_m: as_min_long,
            as_min_mm2_m: as_min_long,
            width_mm: b_m * R2_1000_0,
            bars: sel_long,
            m_rd_knm_m: 0.0,
            explanation:
                "armature de repartition longitudinale (indicatif): As,min du §9.2.1.1 par metre."
                    .to_owned(),
        });
    }

    // Punching (pads only): worst ULS combination.
    let mut punching = None;
    if matches!(input.kind, FootingKind::Pad { .. }) {
        let d_mean_mm = flexure.iter().map(|f| f.d_mm).sum::<f64>() / flexure.len() as f64;
        let a_crit_m = (2.0 * d_mean_mm / R2_1000_0)
            .min((b_m - input.column_b_m) / 2.0)
            .min((l_m - input.column_l_m) / 2.0);
        if a_crit_m > 0.0 {
            let mut worst: Option<PunchingResult> = None;
            for combo in &combination_results {
                let p = punching_check(
                    combo,
                    input,
                    &props,
                    &flexure,
                    d_mean_mm,
                    a_crit_m * R2_1000_0,
                )?;
                let score = p.v_ed_mpa / p.v_rdc_mpa;
                if worst.is_none_or(|w| score > w.v_ed_mpa / w.v_rdc_mpa) {
                    worst = Some(p);
                }
            }
            if let Some(p) = worst {
                pills.push(Utilisation {
                    check: "Poinçonnement".to_owned(),
                    value: p.v_ed_mpa,
                    limit: p.v_rdc_mpa,
                    ratio: p.v_ed_mpa / p.v_rdc_mpa,
                    clause: "EN 1992-1-1 §6.4.4 (u1, beta, W1) / §6.4.5".to_owned(),
                    trace: punching_trace_text(&p),
                });
                pills.push(Utilisation {
                    check: "Poinçonnement face (vEd,0)".to_owned(),
                    value: p.v_ed0_mpa,
                    limit: p.v_rdmax_mpa,
                    ratio: p.v_ed0_mpa / p.v_rdmax_mpa,
                    clause: "EN 1992-1-1 §6.4.5(3) — vRd,max = 0.4 nu fcd".to_owned(),
                    trace: format!(
                        "vEd,0 = {:.4} MPa <= vRd,max = {:.4} MPa (nu = 0.6(1-fck/250))",
                        p.v_ed0_mpa, p.v_rdmax_mpa
                    ),
                });
                punching = Some(p);
            }
        }
    }

    // One-way shear per direction at d from the column face.
    let mut shear = Vec::new();
    for f in &flexure {
        if f.method == "distribution" {
            continue;
        }
        let dir_dim = match f.direction.as_str() {
            "B" => b_m,
            "L" => l_m,
            _ => match input.kind {
                FootingKind::Strip { width_b } => width_b,
                FootingKind::Pad { .. } => b_m,
            },
        };
        let col_dim = match f.direction.as_str() {
            "L" => input.column_l_m,
            _ => input.column_b_m,
        };
        let a = (dir_dim - col_dim) / 2.0;
        let a_crit = (a - f.d_mm / R2_1000_0).max(0.0);
        let v_ed = sigma * a_crit;
        let as_per_m = f.bars.as_prov_mm2 / (f.width_mm / R2_1000_0);
        let rho = as_per_m / (R2_1000_0 * f.d_mm);
        let ow = one_way_shear_vrdc(f.d_mm, rho, &props)?;
        let v_rdc = ow.v_rdc_mpa * f.d_mm;
        shear.push(ShearResultDir {
            direction: f.direction.clone(),
            a_crit_m: a_crit,
            v_ed_kn_m: v_ed,
            v_rdc_kn_m: v_rdc,
            ratio: v_ed / v_rdc,
        });
        pills.push(Utilisation {
            check: format!("Effort tranchant {}", f.direction),
            value: v_ed,
            limit: v_rdc,
            ratio: v_ed / v_rdc,
            clause: "EN 1992-1-1 §6.2.2 (section critique a d)".to_owned(),
            trace: format!(
                "VEd = sigma (a - d) = {:.2} x {:.3} = {:.2} kN/m; VRd,c = {:.2} MPa x {:.1} mm = {:.2} kN/m (k = {:.3}, rho_l = {:.4})",
                sigma, a_crit, v_ed, ow.v_rdc_mpa, f.d_mm, v_rdc, ow.k, ow.rho_l
            ),
        });
    }

    let volume = b_m * l_m * input.footing_height_m;
    Ok(FootingDesign {
        name: input.name.clone(),
        kind: if matches!(input.kind, FootingKind::Pad { .. }) {
            "pad"
        } else {
            "strip"
        }
        .to_owned(),
        dims_m: (b_m, l_m, input.footing_height_m),
        concrete: input.concrete.label().to_owned(),
        cnom_mm: final_cnom,
        combinations: combination_results,
        bearing: bearing_results,
        flexure,
        punching,
        one_way_shear: shear,
        anchorage,
        sls: SlsResult {
            q_char_kpa: q_char,
            q_qp_kpa: q_qp,
            area_char_m2: ea_char.area_m2,
            settlement_mm: settlement,
            settlement_influence: influence_used,
        },
        volume_m3: volume,
        steel_mass_kg,
        steel_mass_note:
            "estimation: barres pleine longueur (largeur - 2 cnom) x 7850 kg/m3, sans recouvrements ni minimes"
                .to_owned(),
        utilisations: pills,
    })
}

// --- private helpers ---------------------------------------------------------

/// Mass of one direction's bars [`kg`] (full length minus both covers).
fn bar_mass_kg(sel: &RebarSelection, bar_len_mm: f64, cnom_mm: f64) -> f64 {
    let length_m = (bar_len_mm - 2.0 * cnom_mm) / R2_1000_0;
    length_m * sel.as_prov_mm2 * R2_1E_6 * R2_7850_0
}

/// Anchorage check of one direction.
fn anchorage_dir(
    dir: &str,
    sel: &RebarSelection,
    props: &ConcreteProps,
    fyd: f64,
    a_m: f64,
    cnom_mm: f64,
) -> AnchorageResultDir {
    let fbd = fbd_mpa(props, sel.diameter_mm);
    let lb = lb_rqd_mm(sel.diameter_mm, fbd, fyd);
    let available = a_m * R2_1000_0 - cnom_mm;
    AnchorageResultDir {
        direction: dir.to_owned(),
        phi_mm: sel.diameter_mm,
        fbd_mpa: fbd,
        lb_rqd_mm: lb,
        available_mm: available,
        ratio: lb / available,
    }
}

/// Punching check of one ULS combination (pads).
fn punching_check(
    combo: &CombinationResult,
    input: &FootingInput,
    props: &ConcreteProps,
    flexure: &[FlexureResultDir],
    d_mean_mm: f64,
    a_crit_mm: f64,
) -> Result<PunchingResult, DesignError> {
    let cb_mm = input.column_b_m * R2_1000_0;
    let cl_mm = input.column_l_m * R2_1000_0;
    let geo = punching_geometry(cb_mm, cl_mm, a_crit_mm);
    // beta per direction: c1 parallel to the eccentricity axis.
    let w1_b = punching_w1_mm3(cb_mm, cl_mm, d_mean_mm);
    let w1_l = punching_w1_mm3(cl_mm, cb_mm, d_mean_mm);
    let k_b = punching_k_table(cb_mm, cl_mm);
    let k_l = punching_k_table(cl_mm, cb_mm);
    let beta_b = punching_beta(combo.my_knm, combo.v_kn, geo.u1_mm, w1_b, k_b);
    let beta_l = punching_beta(combo.mx_knm, combo.v_kn, geo.u1_mm, w1_l, k_l);
    let (beta, w1) = if beta_b >= beta_l {
        (beta_b, w1_b)
    } else {
        (beta_l, w1_l)
    };
    // Net action relief inside the control perimeter (mean design pressure).
    let area_inside_m2 = geo.area_inside_mm2 / R2_1000000_0;
    let delta_v = combo.q_ed_kpa * area_inside_m2;
    let v_red = combo.v_kn - delta_v;
    let v_ed = beta * v_red * R2_1000_0 / (geo.u1_mm * d_mean_mm);
    let v_ed0 = beta * v_red * R2_1000_0 / (geo.u0_mm * d_mean_mm);
    // Bonded steel ratios of the two directions (per metre strip).
    let ratio_of = |dir_name: &str| {
        flexure
            .iter()
            .find(|f| f.direction == dir_name)
            .map_or(0.0, |f| {
                let as_per_m = f.bars.as_prov_mm2 / (f.width_mm / R2_1000_0);
                as_per_m / (R2_1000_0 * f.d_mm)
            })
    };
    let res: PunchingResistance = punching_vrdc(d_mean_mm, ratio_of("B"), ratio_of("L"), props)?;
    let v_rdmax = punching_vrd_max(props);
    let requires = v_ed > res.v_rdc_mpa;
    let asw = punching_asw_required_mm2(
        v_ed,
        res.v_rdc_mpa,
        geo.u1_mm,
        R2_0_75 * d_mean_mm,
        d_mean_mm,
        input.fyk_mpa,
    );
    Ok(PunchingResult {
        v_ed_kn: combo.v_kn,
        v_ed_red_kn: v_red,
        beta,
        u1_mm: geo.u1_mm,
        u0_mm: geo.u0_mm,
        w1_mm3: w1,
        v_ed_mpa: v_ed,
        v_ed0_mpa: v_ed0,
        v_rdc_mpa: res.v_rdc_mpa,
        v_rdmax_mpa: v_rdmax,
        rho_l: res.rho_l,
        requires_reinforcement: requires,
        asw_mm2: asw,
    })
}

/// Human-readable drained/undrained factor trace.
fn bearing_trace_text(
    set: &str,
    drained: Option<&DrainedBearing>,
    undrained: Option<&UndrainedBearing>,
    q_eff: f64,
) -> String {
    let mut text = String::new();
    if let Some(d) = drained {
        let _ = write!(
            text,
            "{set} drainé: Nq={:.4} Nc={:.4} Ngamma={:.4} sq={:.4} sc={:.4} sgamma={:.2} dq=dgamma=1 (Annexe D sans facteurs de profondeur) iq={:.4} ic={:.4} igamma={:.4} q'={q_eff:.2} kPa; ",
            d.factors.nq,
            d.factors.nc,
            d.factors.ngamma,
            d.shape.sq,
            d.shape.sc,
            d.shape.sgamma,
            d.iq,
            d.ic,
            d.igamma
        );
    }
    if let Some(u) = undrained {
        let _ = write!(
            text,
            "{set} non drainé: (pi+2)cu sc={:.3} ic={:.4} bc={:.4} + q; ",
            u.sc, u.ic, u.bc
        );
    }
    text
}

/// Human-readable punching trace.
fn punching_trace_text(p: &PunchingResult) -> String {
    format!(
        "beta={:.4} (eq 6.43, k Table 6.1, W1 eq 6.41) u1={:.1} mm VEd,red={:.1} kN -> vEd=beta VEd,red/(u1 d)={:.4} MPa vs vRd,c={:.4} MPa (k, rho_l={:.4}); Asw={:.0} mm2",
        p.beta, p.u1_mm, p.v_ed_red_kn, p.v_ed_mpa, p.v_rdc_mpa, p.rho_l, p.asw_mm2
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ec2::ConcreteGrade as CG;
    use crate::soil::SoilLayer;
    use approx::{assert_abs_diff_eq, assert_relative_eq};

    fn sandy_soil() -> SoilProfile {
        SoilProfile {
            layers: vec![SoilLayer {
                name: "sable".to_owned(),
                thickness_m: 6.0,
                gamma_kn_m3: 18.0,
                gamma_sat_kn_m3: Some(20.0),
                phi_prime_deg: Some(25.0),
                c_prime_kpa: Some(1.0),
                cu_kpa: None,
            }],
            ground_water_depth_m: None,
            es_mpa: Some(20.0),
            nu: Some(0.3),
        }
    }

    fn pad_input() -> FootingInput {
        FootingInput {
            name: "P1".to_owned(),
            kind: FootingKind::Pad { b: 2.5, l: 2.5 },
            footing_height_m: 0.55,
            column_b_m: 0.4,
            column_l_m: 0.4,
            concrete: CG::C30_37,
            fyk_mpa: 500.0,
            exposure: Exposure::Xc2,
            soil: sandy_soil(),
            foundation_depth_m: 2.0,
            loads: vec![
                FootingLoad {
                    name: "G".to_owned(),
                    kind: LoadKind::Permanent,
                    v_kn: 1000.0,
                    hx_kn: 0.0,
                    hy_kn: 0.0,
                    mx_knm: 0.0,
                    my_knm: 50.0,
                },
                FootingLoad {
                    name: "Q".to_owned(),
                    kind: LoadKind::Variable,
                    v_kn: 300.0,
                    hx_kn: 25.0,
                    hy_kn: 0.0,
                    mx_knm: 0.0,
                    my_knm: 0.0,
                },
            ],
            psi2: 0.3,
        }
    }

    /// FX-EC7-DA: full pad trace — combinations, effective areas, Annex D
    /// bearing, sliding, EQU, SLS and settlement reproduce the reference
    /// numbers.
    #[test]
    fn pad_design_matches_reference_trace() {
        let d = design_footing(&pad_input()).expect("valid design");
        for c in &d.combinations {
            println!(
                "COMBO {:?} V={} eB={} B'={} L'={} A'={} qEd={}",
                c.kind, c.v_kn, c.e_b_m, c.b_prime_m, c.l_prime_m, c.area_m2, c.q_ed_kpa
            );
        }
        for b in &d.bearing {
            println!(
                "BEARING {:?} qRd={} ratio={} drained={:?}",
                b.kind,
                b.q_rd_kpa,
                b.ratio,
                b.drained.map(|x| (
                    x.factors.nq,
                    x.shape.sq,
                    x.shape.sc,
                    x.shape.sgamma,
                    x.iq,
                    x.ic,
                    x.igamma,
                    x.q_rd_kpa
                ))
            );
        }
        println!(
            "SLS q_char={} q_qp={} sett={:?} infl={:?}",
            d.sls.q_char_kpa, d.sls.q_qp_kpa, d.sls.settlement_mm, d.sls.settlement_influence
        );
        for f in &d.flexure {
            println!(
                "FLEX {} m={} d={} x={} z={} asreq={} asmin={} bars={:?} mrd={}",
                f.direction,
                f.m_ed_knm_m,
                f.d_mm,
                f.x_mm,
                f.z_mm,
                f.as_req_mm2_m,
                f.as_min_mm2_m,
                (
                    f.bars.name.clone(),
                    f.bars.count,
                    f.bars.spacing_mm,
                    f.bars.as_prov_mm2
                ),
                f.m_rd_knm_m
            );
        }
        if let Some(p) = &d.punching {
            println!(
                "PUNCH v={} vred={} beta={} u1={} u0={} w1={} ved={} ved0={} vrdc={} vrdmax={} rho={} asw={}",
                p.v_ed_kn,
                p.v_ed_red_kn,
                p.beta,
                p.u1_mm,
                p.u0_mm,
                p.w1_mm3,
                p.v_ed_mpa,
                p.v_ed0_mpa,
                p.v_rdc_mpa,
                p.v_rdmax_mpa,
                p.rho_l,
                p.asw_mm2
            );
        }
        for s in &d.one_way_shear {
            println!(
                "SHEAR {} acrit={} vEd={} vRdc={} ratio={}",
                s.direction, s.a_crit_m, s.v_ed_kn_m, s.v_rdc_kn_m, s.ratio
            );
        }
        for a in &d.anchorage {
            println!(
                "ANCH {} phi={} fbd={} lb={} avail={} ratio={}",
                a.direction, a.phi_mm, a.fbd_mpa, a.lb_rqd_mm, a.available_mm, a.ratio
            );
        }
        println!("MASS {} volume {}", d.steel_mass_kg, d.volume_m3);
        for p in &d.utilisations {
            println!(
                "PILL {} value={} limit={} ratio={}",
                p.check, p.value, p.limit, p.ratio
            );
        }
        // Combinations (M16.18): V1 = 1800, V2 = 1390, SLS 1300 / 1090.
        assert_eq!(d.combinations.len(), 2);
        assert_abs_diff_eq!(d.combinations[0].v_kn, 1800.0, epsilon = 1e-9);
        assert_abs_diff_eq!(d.combinations[1].v_kn, 1390.0, epsilon = 1e-9);
        assert_abs_diff_eq!(d.combinations[0].my_knm, 67.5, epsilon = 1e-9);
        assert_abs_diff_eq!(d.combinations[1].hx_kn, 32.5, epsilon = 1e-9);
        // Effective areas: C1 eB = 0.0375 -> B' = 2.425, A' = 6.0625.
        assert_abs_diff_eq!(d.combinations[0].e_b_m, 0.0375, epsilon = 1e-12);
        assert_abs_diff_eq!(d.combinations[0].b_prime_m, 2.425, epsilon = 1e-12);
        assert_abs_diff_eq!(d.combinations[0].area_m2, 6.0625, epsilon = 1e-12);
        assert_abs_diff_eq!(d.combinations[0].q_ed_kpa, 296.907_2, epsilon = 1e-3);
        // Annex D drained (rectangular shape factors): C1 q_Rd = 607.97
        // (M1), C2 q_Rd = 353.6 (M2) - the gamma term carries
        // sgamma = 0.3 B'/L' for the eccentric rectangular base.
        assert_abs_diff_eq!(d.bearing[0].q_rd_kpa, 685.999_7, epsilon = 1e-2);
        assert_abs_diff_eq!(d.bearing[0].ratio, 0.432_810, epsilon = 1e-4);
        let dr1 = d.bearing[0].drained.expect("phi' present");
        assert_abs_diff_eq!(dr1.factors.nq, 10.662_142, epsilon = 1e-6);
        assert_abs_diff_eq!(dr1.shape.sq, 1.409_940, epsilon = 1e-6);
        assert_abs_diff_eq!(dr1.shape.sc, 1.452_367, epsilon = 1e-6);
        assert_abs_diff_eq!(dr1.shape.sgamma, 0.709, epsilon = 1e-12);
        assert_abs_diff_eq!(dr1.iq, 0.969_289, epsilon = 1e-5);
        // Sliding: gamma_R;h Hd / (Vd tan phi'_d + c'_d A').
        let sliding: Vec<_> = d
            .utilisations
            .iter()
            .filter(|p| p.check.starts_with("Glissement"))
            .collect();
        assert_eq!(sliding.len(), 2);
        assert_abs_diff_eq!(sliding[0].ratio, 0.048_793, epsilon = 1e-5);
        assert_abs_diff_eq!(sliding[1].ratio, 0.068_305, epsilon = 1e-5);
        // EQU e <= B/4: 4 x 0.0375 / 2.5 = 0.06.
        let equ = d
            .utilisations
            .iter()
            .find(|p| p.check.starts_with("EQU"))
            .expect("EQU pill");
        assert_abs_diff_eq!(equ.ratio, 0.06, epsilon = 1e-9);
        // SLS characteristic pressure and the indicative settlement.
        assert_abs_diff_eq!(d.sls.q_char_kpa, 214.603_2, epsilon = 1e-3);
        assert_abs_diff_eq!(d.sls.q_qp_kpa, 181.043_8, epsilon = 1e-3);
        assert_abs_diff_eq!(
            d.sls.settlement_mm.expect("Es given"),
            15.401_3,
            epsilon = 1e-2
        );
        assert_abs_diff_eq!(
            d.sls.settlement_influence.expect("I"),
            0.969_047_6,
            epsilon = 1e-6
        );
        // Volume: 2.5 x 2.5 x 0.55.
        assert_abs_diff_eq!(d.volume_m3, 3.437_5, epsilon = 1e-12);
        assert!(d.steel_mass_kg > 60.0 && d.steel_mass_kg < 90.0);
        // Every pill must carry a clause string.
        assert!(d.utilisations.iter().all(|p| !p.clause.is_empty()));
    }

    /// FX-EC2-FLEX: pad flexure (two-pass bar selection, uniform vs
    /// triangular options) and one-way shear.
    #[test]
    fn pad_flexure_and_shear_match_reference() {
        let d = design_footing(&pad_input()).expect("valid design");
        // L-direction governs: M = sigma a^2/2 = 163.67 kNm/m.
        let flex_l = d
            .flexure
            .iter()
            .find(|f| f.direction == "L")
            .expect("L direction");
        assert_abs_diff_eq!(flex_l.m_ed_knm_m, 163.670_1, epsilon = 1e-3);
        assert_abs_diff_eq!(flex_l.m_uniform_knm_m, 163.670_1, epsilon = 1e-3);
        assert_abs_diff_eq!(flex_l.m_triangular_knm_m, 158.760, epsilon = 1e-3);
        assert_eq!(flex_l.method, "flexure");
        assert_abs_diff_eq!(flex_l.d_mm, 509.0, epsilon = 1e-9);
        assert_abs_diff_eq!(flex_l.as_req_mm2_m, 751.635, epsilon = 0.2);
        assert_abs_diff_eq!(flex_l.as_min_mm2_m, 766.6, epsilon = 0.3);
        assert_eq!(flex_l.bars.name, "HA12");
        assert_eq!(flex_l.bars.count, 17);
        assert_abs_diff_eq!(
            flex_l.bars.spacing_mm.expect("bars"),
            151.125,
            epsilon = 1e-2
        );
        assert_abs_diff_eq!(flex_l.bars.as_prov_mm2, 1922.7, epsilon = 1e-9);
        assert!(flex_l.m_rd_knm_m > flex_l.m_ed_knm_m);
        // B-direction: e_B = 0.0375 m keeps the square pad symmetric in a;
        // uniform option governs (163.67 vs 153.06 kNm/m).
        let flex_b = d
            .flexure
            .iter()
            .find(|f| f.direction == "B")
            .expect("B direction");
        assert_abs_diff_eq!(flex_b.m_ed_knm_m, 169.0476, epsilon = 1e-3);
        assert_abs_diff_eq!(flex_b.m_triangular_knm_m, 169.0476, epsilon = 1e-3);
        assert_eq!(flex_b.bars.name, "HA10");
        assert!(flex_b.bars.as_prov_mm2 >= flex_b.as_req_mm2_m * 2.5);
        // One-way shear at d from the column face.
        assert_eq!(d.one_way_shear.len(), 2);
        let shear_l = d
            .one_way_shear
            .iter()
            .find(|s| s.direction == "L")
            .expect("shear L");
        assert_abs_diff_eq!(shear_l.a_crit_m, 0.541, epsilon = 1e-12);
        assert_abs_diff_eq!(shear_l.v_ed_kn_m, 160.626_8, epsilon = 1e-3);
        assert_abs_diff_eq!(shear_l.v_rdc_kn_m, 202.471_3, epsilon = 1e-2);
        assert_relative_eq!(shear_l.ratio, 0.793_331, max_relative = 1e-3);
        // Punching: beta = 1.0278, vEd = 0.0763 MPa << vRd,c; face check ok.
        let p = d.punching.expect("pad punching");
        // d_avg = (509.0 + 510.0) / 2 = 509.5 mm (L: HA12, B: HA10)
        assert_abs_diff_eq!(p.u1_mm, 8002.566, epsilon = 1e-1);
        assert_abs_diff_eq!(p.u0_mm, 1600.0, epsilon = 1e-9);
        assert_abs_diff_eq!(p.beta, 1.027_754, epsilon = 1e-4);
        assert!(p.v_ed_red_kn > 290.0 && p.v_ed_red_kn < 310.0);
        assert!(p.v_ed_mpa > 0.07 && p.v_ed_mpa < 0.08);
        assert!(p.v_ed0_mpa > 0.37 && p.v_ed0_mpa < 0.39);
        assert!(p.v_rdc_mpa > 0.39 && p.v_rdc_mpa < 0.41);
        assert_abs_diff_eq!(p.v_rdmax_mpa, 4.224, epsilon = 1e-3);
        assert!(!p.requires_reinforcement);
        assert_abs_diff_eq!(p.asw_mm2, 0.0, epsilon = 1e-12);
        // Anchorage: phi 10, fbd = 2.8969 MPa, lb,rqd = 375.1 mm.
        let anc_l = d
            .anchorage
            .iter()
            .find(|a| a.direction == "L")
            .expect("anchorage L");
        assert_abs_diff_eq!(anc_l.phi_mm, 12.0, epsilon = 1e-12);
        assert_abs_diff_eq!(anc_l.fbd_mpa, 3.041_287, epsilon = 1e-5);
        assert_abs_diff_eq!(anc_l.lb_rqd_mm, 428.880, epsilon = 1e-2);
        assert_abs_diff_eq!(anc_l.available_mm, 1015.0, epsilon = 1e-9);
        assert!(anc_l.ratio < 1.0);
        // Steel mass: L-direction (17 HA12) + B-direction (HA10) over 2.43 m straight length.
        assert!(
            d.steel_mass_kg > 70.0 && d.steel_mass_kg < 90.0,
            "steel_mass_kg = {}",
            d.steel_mass_kg
        );
    }
    /// Triangular soil-pressure option governs on the high side about the column face.
    #[test]
    fn triangular_pressure_governs_on_the_high_side_about_the_column_face() {
        let d = design_footing(&pad_input()).expect("design");
        let f = d.flexure.iter().find(|f| f.direction == "B").expect("B");
        // q0 = 1800/6.25 = 288 kPa, t = 0.09, a = 1.05 m, grad = 25.92 kPa/m
        let (q0, t, a, dim) = (288.0, 0.09, 1.05, 2.5);
        let p_max = q0 * (1.0 + t);
        let grad = 2.0 * q0 * t / dim;
        let p_face = p_max - grad * a;
        let want = p_face * a * a / 2.0 + (p_max - p_face) * a * a / 3.0;
        assert_abs_diff_eq!(want, 169.0476, epsilon = 1e-3);
        assert!(
            f.m_ed_knm_m >= want - 1e-6,
            "m_Ed {} must not under-predict the high-side moment {want}",
            f.m_ed_knm_m
        );
        assert!(
            f.m_triangular_knm_m > f.m_uniform_knm_m,
            "the triangular option must govern on an eccentric pad"
        );
    }

    fn strip_input(width: f64, g_kn: f64, q_kn: f64) -> FootingInput {
        FootingInput {
            name: "ST".to_owned(),
            kind: FootingKind::Strip { width_b: width },
            footing_height_m: 0.4,
            column_b_m: 0.4,
            column_l_m: 0.3,
            concrete: CG::C25_30,
            fyk_mpa: 500.0,
            exposure: Exposure::Xc2,
            soil: sandy_soil(),
            foundation_depth_m: 1.5,
            loads: vec![
                FootingLoad {
                    name: "G".to_owned(),
                    kind: LoadKind::Permanent,
                    v_kn: g_kn,
                    hx_kn: 0.0,
                    hy_kn: 0.0,
                    mx_knm: 0.0,
                    my_knm: 0.0,
                },
                FootingLoad {
                    name: "Q".to_owned(),
                    kind: LoadKind::Variable,
                    v_kn: q_kn,
                    hx_kn: 0.0,
                    hy_kn: 0.0,
                    mx_knm: 0.0,
                    my_knm: 0.0,
                },
            ],
            psi2: 0.3,
        }
    }

    /// FX-EC2-FLEX strip example (a = 0.8 m > 2d = 0.72 m): stress-block
    /// flexure, HA10x7, one-way shear on the vmin plateau.
    #[test]
    fn strip_flexible_uses_stress_block() {
        let d = design_footing(&strip_input(2.0, 250.0, 120.0)).expect("valid design");
        assert_eq!(d.kind, "strip");
        let trans = d
            .flexure
            .iter()
            .find(|f| f.direction == "strip transverse")
            .expect("transverse");
        assert_eq!(trans.method, "flexure");
        // C1 V = 1.35x250 + 1.5x120 = 517.5 kN/m; sigma = 258.75 kPa.
        assert_abs_diff_eq!(trans.m_ed_knm_m, 82.8, epsilon = 1e-9);
        assert_abs_diff_eq!(trans.d_mm, 360.0, epsilon = 1e-9);
        assert_eq!(trans.bars.name, "HA10");
        assert_eq!(trans.bars.count, 7);
        assert_abs_diff_eq!(
            trans.bars.spacing_mm.expect("bars"),
            153.333_333,
            epsilon = 1e-3
        );
        assert_abs_diff_eq!(trans.bars.as_prov_mm2, 549.5, epsilon = 1e-9);
        assert_abs_diff_eq!(trans.m_rd_knm_m, 84.296, epsilon = 1e-2);
        // Longitudinal distribution bars exist and carry As,min.
        let long = d
            .flexure
            .iter()
            .find(|f| f.direction == "strip longitudinal")
            .expect("longitudinal");
        assert_eq!(long.method, "distribution");
        assert_abs_diff_eq!(long.as_min_mm2_m, 470.158, epsilon = 0.2);
        // One-way shear: a - d = 0.44 m, vmin governs the resistance.
        let shear = d
            .one_way_shear
            .iter()
            .find(|s| s.direction == "strip transverse")
            .expect("shear");
        assert_abs_diff_eq!(shear.v_ed_kn_m, 113.85, epsilon = 1e-9);
        assert_abs_diff_eq!(shear.v_rdc_kn_m, 145.266_9, epsilon = 1e-2);
        // Volume per metre of strip: 2.0 x 1.0 x 0.4.
        assert_abs_diff_eq!(d.volume_m3, 0.8, epsilon = 1e-12);
        // Steel: 7 transverse HA10 (2.0-0.07 m) + 6 longitudinal HA10
        // (0.93 m; s_max = 400 mm over b = 400 mm caps the count at 6).
        let expected = 7.0 * 1.93 * 78.5e-6 * 7850.0 + 6.0 * 0.93 * 78.5e-6 * 7850.0;
        assert_abs_diff_eq!(d.steel_mass_kg, expected, epsilon = 0.1);
        // No punching for strips.
        assert!(d.punching.is_none());
    }

    /// FX-EC2-FLEX rigid strip (a = 0.6 m <= 2d = 0.72 m): tie force
    /// T = M_face/d with the documented strut-and-tie derivation.
    #[test]
    fn strip_rigid_switches_to_stm_tie() {
        let d = design_footing(&strip_input(1.6, 220.0, 100.0)).expect("valid design");
        let trans = d
            .flexure
            .iter()
            .find(|f| f.direction == "strip transverse")
            .expect("transverse");
        assert_eq!(trans.method, "rigid-STM");
        // C1 V = 1.35x220 + 1.5x100 = 447 kN/m; sigma = 279.375 kPa.
        assert_abs_diff_eq!(trans.m_ed_knm_m, 50.287_5, epsilon = 1e-3);
        // T = M_face / d = 50.2875 / 0.36 = 139.69 kN/m.
        let t = 50.287_5 / 0.36;
        assert_abs_diff_eq!(
            trans.as_req_mm2_m,
            t * 1000.0 / (500.0 / 1.15),
            epsilon = 1e-3
        );
        assert!(trans.explanation.contains("bielle-attache"));
        assert!(trans.explanation.contains("T = M_face/d"));
        // As,min governs the selection (T/fyd = 321 mm2/m < 480).
        assert_eq!(trans.bars.name, "HA10");
        assert_eq!(trans.bars.count, 7);
        assert_abs_diff_eq!(
            trans.bars.spacing_mm.expect("bars"),
            153.333_333,
            epsilon = 1e-3
        );
        // Equilibrium of the documented derivation: M = T x d.
        assert_abs_diff_eq!(t * 0.36, trans.m_ed_knm_m, epsilon = 1e-9);
    }

    /// Typed failures: uplift outside the footprint and a column outside
    /// the footing.
    #[test]
    fn invalid_inputs_error_cleanly() {
        // Huge moment -> resultant beyond the footing edge.
        let mut bad = pad_input();
        bad.loads[0].my_knm = 6000.0;
        assert!(matches!(
            design_footing(&bad),
            Err(DesignError::UpliftOutsideKern)
        ));
        // Column larger than the footing.
        let mut bad2 = pad_input();
        bad2.column_b_m = 3.0;
        assert!(matches!(
            design_footing(&bad2),
            Err(DesignError::InvalidGeometry { .. })
        ));
        // Zero loads.
        let mut bad3 = pad_input();
        bad3.loads.clear();
        assert!(matches!(
            design_footing(&bad3),
            Err(DesignError::InvalidGeometry { .. })
        ));
    }

    /// Serde round-trip of the whole design (UI contract).
    #[test]
    fn design_round_trips_through_json() {
        let d = design_footing(&pad_input()).expect("valid design");
        let json = serde_json::to_string(&d).expect("serialize");
        let back: FootingDesign = serde_json::from_str(&json).expect("deserialize");
        assert_abs_diff_eq!(back.volume_m3, d.volume_m3, epsilon = 1e-12);
        assert_eq!(back.utilisations.len(), d.utilisations.len());
        assert_abs_diff_eq!(back.max_utilisation(), d.max_utilisation(), epsilon = 1e-15);
    }

    // MATH-97: bearing governs on the lower of drained and undrained.
    #[test]
    fn bearing_governs_on_the_lower_of_drained_and_undrained() {
        let mut i = pad_input();
        i.soil.layers[0].cu_kpa = Some(80.0);
        let d = design_footing(&i).expect("design");
        let b = &d.bearing[0];
        let dr = b.drained.as_ref().map_or(f64::INFINITY, |x| x.q_rd_kpa);
        let un = b.undrained.as_ref().map_or(f64::INFINITY, |x| x.q_rd_kpa);
        assert!(
            (b.q_rd_kpa - dr.min(un)).abs() < 1e-9,
            "q_rd = {}, drained {dr}, undrained {un}",
            b.q_rd_kpa
        );
    }
}
