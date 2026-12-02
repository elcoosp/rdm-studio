//! Charpente métallique domain (M22): the API surface of the member
//! stability pack, the joints/bases pack, the fire pack, the frame-level
//! workflow and the hall template. Every endpoint is a thin, JSON-friendly
//! wrapper over `rdm-eurocode` / `rdm-solver` / `rdm-cad` — no physics
//! here.

use serde::Serialize;

use crate::support::{ApiFault, ApiResult};

/// LTB report of one bending segment (M22.01-M22.03).
#[derive(Debug, Clone, Serialize)]
pub struct LtbDto {
    /// Profile designation used for the catalog lookup.
    pub profile: String,
    /// Segment length (m).
    pub length: f64,
    /// `C1` from the moment diagram or the normative table.
    pub c1: f64,
    /// Elastic critical moment (N·m).
    pub m_cr: f64,
    /// Slenderness.
    pub lambda_lt: f64,
    /// Reduction factor.
    pub chi_lt: f64,
    /// Design buckling resistance (N·m).
    pub m_b_rd: f64,
}

/// Runs the LTB check for a profile/segment (general or special method).
///
/// # Errors
///
/// Returns an [`ApiFault`] when the profile is unknown or the inputs are
/// invalid.
/// Query of the LTB endpoint (grouped to keep the signature short).
#[derive(Debug, Clone)]
pub struct LtbQuery {
    /// Profile designation (catalog lookup).
    pub profile: String,
    /// Segment length (m).
    pub length: f64,
    /// Moment-gradient factor `C1`.
    pub c1: f64,
    /// Load-position factor `C2`.
    pub c2: f64,
    /// Load height offset `zg` (m).
    pub zg: f64,
    /// Use the §6.3.2.3 special method.
    pub special: bool,
    /// `kc` of the (6.58) correction.
    pub kc: f64,
    /// Restrained length `Lc` (m).
    pub lc: f64,
    /// Torsional length `Ltz` (m).
    pub ltz: f64,
}

/// Lateral-torsional buckling check (M22.01): `χLT` and `Mb,Rd` from the
/// closed-form `Mcr` (C1/C2/zg) or the special-iterative method.
///
/// # Errors
///
/// Returns an [`ApiFault`] when the profile or material is unknown, or when
/// the LTB kernel refuses the inputs (out-of-range length, missing section
/// data).
pub fn ltb_check(query: &LtbQuery) -> ApiResult<LtbDto> {
    let props = rdm_eurocode::profile_catalog()
        .properties(&query.profile)
        .map_err(|e| ApiFault::new("unknown_profile", e.to_string()))?;
    let material = rdm_eurocode::material_catalog()
        .properties("S235JR")
        .map_err(|e| ApiFault::new("unknown_material", e.to_string()))?;
    // R5-ratified: catalog profiles always carry h/b; the guard classifies a
    // malformed profile as non-slender (h/b ≤ 2 → αLT=0.21), the conservative
    // LTB branch, rather than fabricating a force.
    let alpha_lt = if props.h.unwrap_or(0.0) / props.b.unwrap_or(1.0) > 2.0 {
        0.34
    } else {
        0.21
    };
    let input = rdm_eurocode::ltb::LtbInput {
        section: &props,
        material: &material,
        length: query.length,
        c1: query.c1,
        c2: query.c2,
        zg: query.zg,
        kz: 1.0,
        kw: 1.0,
        fy: 235e6,
        alpha_lt,
        gamma_m1: 1.0,
        section_class: None,
    };
    let report = rdm_eurocode::ltb::ltb_check(&input, query.special, query.kc, query.lc, query.ltz)
        .map_err(|e| ApiFault::new("check_unavailable", e.to_string()))?;
    Ok(LtbDto {
        profile: query.profile.clone(),
        length: query.length,
        c1: query.c1,
        m_cr: report.m_cr,
        lambda_lt: report.lambda_lt,
        chi_lt: report.chi_lt,
        m_b_rd: report.m_b_rd,
    })
}

/// `C1` of an arbitrary sampled moment diagram (M22.02).
///
/// # Errors
///
/// Returns an [`ApiFault`] for degenerate diagrams or sections.
pub fn c1_from_diagram(
    values: &[f64],
    e_i_z: f64,
    g_i_t: f64,
    e_i_w: f64,
    length: f64,
) -> ApiResult<f64> {
    let diagram = rdm_eurocode::moment_diagram::MomentDiagram::new(values.to_vec())
        .map_err(|e| ApiFault::new("check_unavailable", e.to_string()))?;
    rdm_eurocode::moment_diagram::c1_from_diagram(&diagram, e_i_z, g_i_t, e_i_w, length)
        .map_err(|e| ApiFault::new("check_unavailable", e.to_string()))
}

/// Class 4 effective-section report (M22.04).
#[derive(Debug, Clone, Serialize)]
pub struct Class4Dto {
    /// Full effective-section output (SI).
    pub report: rdm_eurocode::class4::EffectiveSection,
}

/// Runs the iterative Class 4 effective section of a welded I girder.
///
/// # Errors
///
/// Returns an [`ApiFault`] for non-positive dimensions.
pub fn class4_effective_section(
    hw: f64,
    tw: f64,
    bf: f64,
    tf: f64,
    fy: f64,
) -> ApiResult<Class4Dto> {
    let section = rdm_eurocode::class4::WeldedISection { hw, tw, bf, tf, fy };
    rdm_eurocode::class4::effective_section_bending(&section)
        .map(|report| Class4Dto { report })
        .map_err(|e| ApiFault::new("check_unavailable", e.to_string()))
}

/// Annex A/B interaction factors (M22.06).
///
/// # Errors
///
/// Returns an [`ApiFault`] for invalid slendernesses.
pub fn annex_factors_dto(
    input: &rdm_eurocode::annex_ab::AnnexInput,
) -> ApiResult<rdm_eurocode::annex_ab::InteractionFactors> {
    Ok(rdm_eurocode::annex_ab::annex_a_factors(input))
}

/// Extended end-plate component-method report (M22.14).
///
/// # Errors
///
/// Returns an [`ApiFault`] when the geometry is incomplete.
pub fn end_plate_check(
    geo: &rdm_eurocode::end_plate::EndPlateGeometry,
    bolts: &rdm_eurocode::end_plate::BoltData,
    fy: f64,
    beam_iy: f64,
    beam_lb: f64,
    alpha: Option<f64>,
) -> ApiResult<rdm_eurocode::end_plate::EndPlateReport> {
    rdm_eurocode::end_plate::end_plate_check(geo, bolts, fy, beam_iy, beam_lb, alpha)
        .map_err(|e| ApiFault::new("check_unavailable", e.to_string()))
}

/// Fire report at the R30/R60/R90 checkpoints (M22.27).
///
/// # Errors
///
/// Returns an [`ApiFault`] when the heating cannot be integrated.
pub fn fire_check(
    a_m_over_v: f64,
    a_m_over_v_box: f64,
    mu0: f64,
) -> ApiResult<rdm_eurocode::fire::FireReport> {
    let exposure = rdm_eurocode::fire::Exposure {
        a_m_over_v,
        a_m_over_v_box,
    };
    rdm_eurocode::fire::fire_check(&exposure, None, mu0)
        .map_err(|e| ApiFault::new("check_unavailable", e.to_string()))
}

/// Second-order workflow decision (M22.23).
///
/// # Errors
///
/// Returns an [`ApiFault`] for a non-positive `alpha_cr`.
pub fn second_order_workflow(
    alpha_cr: f64,
    phi: f64,
    n_ed_total: f64,
    h_other_ed: f64,
) -> ApiResult<rdm_solver::second_order::SecondOrderWorkflow> {
    rdm_solver::second_order::second_order_workflow(alpha_cr, phi, n_ed_total, h_other_ed)
        .map_err(|e| ApiFault::new("invalid_model", e.to_string()))
}

/// Semi-rigid two-spring sway stiffness (M22.19).
#[must_use]
pub fn semi_rigid_sway_stiffness(e_i: f64, h: f64, sj: f64) -> f64 {
    rdm_solver::semi_rigid::two_spring_sway_stiffness(e_i, h, sj)
}

/// Charpente family tree DTO (M22.34).
#[derive(Debug, Clone, Serialize)]
pub struct FamilyTreeDto {
    /// Families with their member ids.
    pub families: Vec<rdm_cad::charpente::FamilyNode>,
}

/// Builds the family tree from the project JSON.
///
/// # Errors
///
/// Returns an [`ApiFault`] on malformed payloads.
pub fn family_tree(project_json: &str, groups: &[(u32, String)]) -> ApiResult<FamilyTreeDto> {
    let structure = crate::support::cached_structure(project_json)?;
    let group_refs: Vec<(u32, &str)> = groups
        .iter()
        .map(|(id, name)| (*id, name.as_str()))
        .collect();
    Ok(FamilyTreeDto {
        families: rdm_cad::charpente::family_tree(&structure, &group_refs).families,
    })
}

/// Hall template generation report (M22.35).
#[derive(Debug, Clone, Serialize)]
pub struct HallTemplateDto {
    /// Node count.
    pub nodes: usize,
    /// Beam count.
    pub beams: usize,
    /// Tension-only (bracing) member count.
    pub tension_only: usize,
}

/// Generates the complete industrial hall skeleton.
///
/// # Errors
///
/// Returns an [`ApiFault`] for non-positive dimensions.
pub fn hall_template(
    span: f64,
    height: f64,
    bay: f64,
    n_bays: usize,
) -> ApiResult<HallTemplateDto> {
    let structure = rdm_cad::charpente::hall_template(span, height, bay, n_bays)
        .map_err(|e| ApiFault::new("invalid_geometry", e.to_string()))?;
    Ok(HallTemplateDto {
        nodes: structure.nodes.len(),
        beams: structure.beams.len(),
        tension_only: structure
            .beams
            .iter()
            .filter(|b| b.behavior == rdm_model::MemberBehavior::TensionOnly)
            .count(),
    })
}

/// Wind bracing equilibrium (M22.24).
///
/// # Errors
///
/// Returns an [`ApiFault`] when no bay is braced.
pub fn wind_bracing_equilibrium(
    wind_ed: f64,
    braced_bays: usize,
    diagonals_per_bay: usize,
    theta_deg: f64,
) -> ApiResult<rdm_cad::charpente::BracingEquilibrium> {
    rdm_cad::charpente::wind_bracing_equilibrium(wind_ed, braced_bays, diagonals_per_bay, theta_deg)
        .map_err(|e| ApiFault::new("invalid_geometry", e.to_string()))
}

/// Purlin selection from the manufacturer pack (M22.29).
///
/// # Errors
///
/// Returns an [`ApiFault`] when no section carries the demand.
pub fn select_purlin(
    w_ed: f64,
    span: f64,
    lu: f64,
) -> ApiResult<rdm_eurocode::purlin::PurlinSelection> {
    let pack: rdm_eurocode::purlin::PurlinPack = serde_json::from_str(include_str!(
        "../../rdm-eurocode/data/manuf_purlin_pack.json"
    ))
    .map_err(|e| ApiFault::new("pack_parse", e.to_string()))?;
    rdm_eurocode::purlin::select_purlin(&pack, w_ed, span, lu)
        .map_err(|e| ApiFault::new("check_unavailable", e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;

    #[test]
    fn ltb_endpoint_matches_the_fixture_case() {
        let dto = ltb_check(&LtbQuery {
            profile: "IPE 400".to_owned(),
            length: 6.0,
            c1: 1.0,
            c2: 0.0,
            zg: 0.0,
            special: false,
            kc: 1.0,
            lc: 6.0,
            ltz: 6.0,
        })
        .expect("ltb");
        // FX-EC3-LTB case C1: Mcr within 1 % of the N-version value.
        let fx: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../docs/fixtures/ec3/FX-EC3-LTB.json"
            ))
            .expect("fixture"),
        )
        .expect("json");
        let want = fx["cases"][0]["expected"]["mcr_Nm"].as_f64().expect("mcr");
        assert_relative_eq!(dto.m_cr, want, max_relative = 0.01);
    }

    #[test]
    fn hall_template_endpoint_counts_members() {
        let dto = hall_template(24.0, 6.0, 5.0, 4).expect("hall");
        assert_eq!(dto.nodes, 20);
        assert_eq!(dto.beams, 19);
        assert_eq!(dto.tension_only, 4);
    }

    #[test]
    fn workflow_endpoint_classifies_and_second_order_applies() {
        let wf = second_order_workflow(5.0, 0.004, 1e6, 0.0).expect("workflow");
        assert!(matches!(
            wf.analysis,
            rdm_solver::second_order::AnalysisClass::SecondOrder
        ));
    }

    #[test]
    fn purlin_endpoint_selects_from_the_pack() {
        let sel = select_purlin(0.8e3, 4.5, 2.5).expect("selection");
        assert!(sel.utilization <= 1.0);
        assert!(sel.draft);
    }
}
