//! Catalog & sections domain (M18.02): profile/material catalogs, section
//! outline metadata, composite sections, custom parametric sections and the
//! EC3 group optimizer. Extracted from `bindings/rdm-wasm/src/lib.rs`.

use std::collections::HashMap;

use serde::Serialize;

use crate::support::{ApiFault, ApiResult, cached_solved_model, cached_structure};

/// Summary of one profile designation for the UI pickers.
#[derive(Debug, Clone, Serialize)]
pub struct SectionSummary {
    /// EN designation (e.g. `IPE 200`, `CHS 114.3x6`).
    pub designation: String,
    /// Series family (`IPE`, `HEA`, ...).
    pub family: String,
    /// Governing standard (e.g. `EN 10365`).
    pub standard: String,
}

/// Lists every profile designation of the embedded catalogs.
#[must_use]
pub fn catalog_sections() -> Vec<SectionSummary> {
    let profiles = rdm_eurocode::profile_catalog();
    profiles
        .designations()
        .iter()
        .filter_map(|d| {
            profiles.entry(d).ok().map(|entry| SectionSummary {
                designation: entry.designation.clone(),
                family: format!("{:?}", entry.family),
                standard: entry.family.standard().to_owned(),
            })
        })
        .collect()
}

/// Lists every material designation of the embedded catalog.
#[must_use]
pub fn catalog_materials() -> Vec<String> {
    rdm_eurocode::material_catalog()
        .designations()
        .into_iter()
        .map(ToOwned::to_owned)
        .collect()
}

/// Serializable section outline metadata for the 3D extrusion (bug 2).
#[derive(Debug, Clone, Serialize)]
pub struct SectionShapeDto {
    /// Profile designation (`IPE 200`, ...).
    pub designation: String,
    /// Shape family name (`DoubleSymmetricI`, ...).
    pub shape: String,
    /// Overall depth h (m).
    pub h: Option<f64>,
    /// Flange width b (m).
    pub b: Option<f64>,
    /// Web thickness tw (m).
    pub tw: Option<f64>,
    /// Flange thickness tf (m).
    pub tf: Option<f64>,
    /// Cross-sectional area A (v1.6.0, m²) so `computeModelMassKg` uses the
    /// exact catalog area with zero extra worker roundtrips.
    pub a: f64,
}

/// Lists every profile with its true SI outline dimensions (bug 2: real
/// extruded profiles instead of 80 mm square boxes).
#[must_use]
pub fn catalog_section_shapes() -> Vec<SectionShapeDto> {
    let profiles = rdm_eurocode::profile_catalog();
    profiles
        .designations()
        .into_iter()
        .filter_map(|d| {
            let props = profiles.properties(d).ok()?;
            Some(SectionShapeDto {
                designation: d.to_owned(),
                shape: format!("{:?}", props.shape),
                h: props.h,
                b: props.b,
                tw: props.tw,
                tf: props.tf,
                a: props.a,
            })
        })
        .collect()
}

/// Serializable EN 10365 properties for the Step 1 inspector.
#[derive(Debug, Clone, Serialize)]
pub struct SectionPropertiesDto {
    /// Profile designation.
    pub designation: String,
    /// Area A (m²).
    pub a: f64,
    /// Strong-axis second moment Iy (m⁴).
    pub iy: f64,
    /// Weak-axis second moment Iz (m⁴).
    pub iz: f64,
    /// St-Venant torsion constant It (m⁴).
    pub it: f64,
    /// Warping constant Iw (m⁶, optional).
    pub iw: Option<f64>,
    /// Elastic strong-axis modulus Wely (m³).
    pub wel_y: f64,
    /// Plastic strong-axis modulus Wply (m³, optional).
    pub wpl_y: Option<f64>,
    /// Linear mass (kg/m).
    pub mass_per_m: f64,
}

/// Full catalog properties of one designation (EN 10365 inspector row).
///
/// # Errors
///
/// Returns an [`ApiFault`] (kind `Catalog`) when the designation is
/// unknown.
pub fn catalog_section_properties(designation: &str) -> ApiResult<SectionPropertiesDto> {
    let profiles = rdm_eurocode::profile_catalog();
    let props = profiles
        .properties(designation)
        .map_err(|e| ApiFault::new("Catalog", e.to_string()))?;
    Ok(SectionPropertiesDto {
        designation: designation.to_owned(),
        a: props.a,
        iy: props.iy,
        iz: props.iz,
        it: props.it,
        iw: props.iw,
        wel_y: props.wel_y,
        wpl_y: props.wpl_y,
        mass_per_m: props.a * 7850.0,
    })
}

/// v1.8.0: custom parametric section preview
/// (`kind`: `WeldedI|Rhs|Chs|SolidRect|SolidRound`).
///
/// # Errors
///
/// Returns an [`ApiFault`] on unknown kinds.
pub fn custom_section_preview(
    kind: &str,
    h: f64,
    b: f64,
    tw: f64,
    tf: f64,
) -> ApiResult<rdm_model::SectionProperties> {
    let section = match kind {
        "WeldedI" | "PRS" => rdm_eurocode::welded_i(h, b, tw, tf),
        "Rhs" => rdm_eurocode::rectangular_hollow(h, b, tw),
        "Chs" => rdm_eurocode::circular_hollow(h, tw),
        "SolidRect" => rdm_eurocode::solid_rect(h, b),
        "SolidRound" => rdm_eurocode::solid_round(h),
        _ => {
            return Err(ApiFault::invalid_model(format!(
                "unknown custom section kind {kind}"
            )));
        }
    };
    Ok(section)
}

/// Canonical JSON of the composite-section result (the string payload the
/// CAD dialog `JSON.parse`s).
///
/// # Errors
///
/// Propagates the preview fault; serialization faults surface as
/// `invalid_model`.
pub fn compute_composite_section_json(def_json: &str) -> ApiResult<String> {
    let result = compute_composite_section(def_json)?;
    serde_json::to_string(&result).map_err(|e| ApiFault::invalid_model(e.to_string()))
}

/// M11.1: exact analytical preview of a composite cross-section
/// (`def_json` = a serialized `CompositeSectionDef`). Returns the full
/// [`rdm_cad::CompositeSectionResult`] — geometry outlines for the studio
/// canvas, every mechanical property and the projected
/// `SectionProperties` the solver consumes.
///
/// # Errors
///
/// Returns an [`ApiFault`] on malformed payloads.
pub fn compute_composite_section(def_json: &str) -> ApiResult<rdm_cad::CompositeSectionResult> {
    let def: rdm_model::CompositeSectionDef = serde_json::from_str(def_json).map_err(|e| {
        ApiFault::invalid_model(format!("malformed composite section payload: {e}"))
    })?;
    rdm_cad::compute_composite_section(&def).map_err(|err| ApiFault::invalid_model(err.to_string()))
}

/// M12.3: one optimizer row per member GROUP (named groups share a single
/// uniform profile); members outside any group keep their own row.
#[derive(Debug, Clone, Serialize)]
pub struct OptimizedGroupDto {
    /// Beam ids of the row.
    pub beam_ids: Vec<u32>,
    /// Named group label when the row aggregates one.
    pub group_name: Option<String>,
    /// True when the row aggregates a named member group (M13.0: the modal
    /// renders the group label prominently for these rows).
    pub is_group: bool,
    /// Chosen designation (`None` = no candidate passes).
    pub chosen: Option<String>,
    /// Iteration passes consumed.
    pub passes: usize,
    /// (designation, mass, utilization) Pareto frontier.
    pub pareto: Vec<(String, f64, f64)>,
}

/// Optimizer payload: per-group rows plus the mass totals.
#[derive(Debug, Clone, Serialize)]
pub struct OptimizeReport {
    /// One row per group (named groups + the ungrouped bucket).
    pub groups: Vec<OptimizedGroupDto>,
    /// Total optimized steel mass split (kg).
    pub totals: rdm_eurocode::OptimizationTotals,
}

/// v1.8.0: iterative EC3 section optimizer over the catalog-like
/// candidate list supplied by the caller.
///
/// # Errors
///
/// Returns an [`ApiFault`] on malformed payloads.
pub fn optimize_sections(project_json: &str, candidates_json: &str) -> ApiResult<OptimizeReport> {
    let candidates: Vec<rdm_eurocode::ProfileCandidate> = serde_json::from_str(candidates_json)
        .map_err(|e| ApiFault::invalid_model(format!("bad candidates: {e}")))?;
    // v2.0.1: parse + resolve through the cache — the mass totals read the
    // resolved section table instead of an always-empty one.
    let structure = cached_structure(project_json)?;
    // v2.0.1: reuse the one-entry factorization cache — the optimizer and
    // the solve share the same factorization instead of doubling it.
    let solved = cached_solved_model(project_json)?;
    let fy = structure.materials.values().next().map_or(235e6, |m| m.fy);
    let mut group_of_beam: HashMap<u32, (usize, String)> = HashMap::new();
    for (gi, group) in structure.groups.iter().enumerate() {
        for id in &group.beam_ids {
            group_of_beam.insert(*id, (gi, group.name.clone()));
        }
    }
    let member_demand = |index: usize, beam: &rdm_model::Beam| -> (f64, f64, f64) {
        let base = 12 * index;
        let mut n = 0.0_f64;
        let mut my = 0.0_f64;
        for (_, sol) in &solved.cases {
            n = n.min(sol.beam_end_forces[base]);
            my = my.max(sol.beam_end_forces[base + 4].abs());
        }
        let length = match (structure.node(beam.n1), structure.node(beam.n2)) {
            (Ok(a), Ok(b)) => {
                ((b.x - a.x).powi(2) + (b.y - a.y).powi(2) + (b.z - a.z).powi(2)).sqrt()
            }
            _ => 4.0,
        };
        (n, my, length)
    };
    let demand_for = |members: &[(usize, u32, String)]| -> rdm_eurocode::GroupDemand {
        let mut n = 0.0_f64;
        let mut my = 0.0_f64;
        let mut length = 0.0_f64;
        for (index, _id, _name) in members {
            let beam = &structure.beams[*index];
            let (bn, bmy, blen) = member_demand(*index, beam);
            n = n.min(bn);
            my = my.max(bmy);
            length = length.max(blen);
        }
        rdm_eurocode::GroupDemand {
            n_ed: n,
            my_ed: my,
            mz_ed: 0.0,
            v_ed: 0.0,
            length_m: if length > 0.0 { length } else { 4.0 },
            defl_limit_ratio: 250.0,
            defl_ed_m: 0.0,
        }
    };
    let mut members_by_group: Vec<Vec<(usize, u32, String)>> =
        vec![Vec::new(); structure.groups.len()];
    let mut ungrouped: Vec<(usize, u32, String)> = Vec::new();
    for (index, beam) in structure.beams.iter().enumerate() {
        match group_of_beam.get(&beam.id) {
            Some((gi, name)) => members_by_group[*gi].push((index, beam.id, name.clone())),
            None => ungrouped.push((index, beam.id, String::new())),
        }
    }
    let locked: std::collections::BTreeSet<u32> =
        structure.locked_members.iter().copied().collect();
    let mut groups: Vec<OptimizedGroupDto> = Vec::new();
    for members in members_by_group.iter().chain(std::iter::once(&ungrouped)) {
        if members.is_empty() {
            continue;
        }
        // M21.34: locked members never change — their current section
        // pins the whole group's choice (the heaviest lock wins), so the
        // optimiser can only up-size the unlocked companions.
        let locked_in_group: Vec<&(usize, u32, String)> = members
            .iter()
            .filter(|(_, id, _)| locked.contains(id))
            .collect();
        if !locked_in_group.is_empty() {
            let pinned_group_name = members
                .iter()
                .map(|(_, _, name)| name.clone())
                .find(|name| !name.is_empty());
            let pinned = locked_in_group
                .iter()
                .filter_map(|(index, _, _)| {
                    structure.sections.get(&structure.beams[*index].section_id)
                })
                .map(|sec| sec.a * 7850.0)
                .fold(0.0_f64, f64::max);
            let pinned_designation = locked_in_group.iter().find_map(|(index, _, _)| {
                let sec = structure
                    .sections
                    .get(&structure.beams[*index].section_id)?;
                ((sec.a * 7850.0 - pinned).abs() < 1e-9)
                    .then(|| structure.beams[*index].section_id.clone())
            });
            groups.push(OptimizedGroupDto {
                beam_ids: members.iter().map(|(_, id, _)| *id).collect(),
                is_group: pinned_group_name.is_some(),
                group_name: pinned_group_name,
                chosen: pinned_designation,
                passes: 0,
                pareto: Vec::new(),
            });
            continue;
        }
        let group_name = members
            .iter()
            .map(|(_, _, name)| name.clone())
            .find(|name| !name.is_empty());
        let demand = demand_for(members);
        // v2.3.1: with the second-order P-Δ pass enabled the optimizer must
        // NOT down-size. The lightest linear-EC3 profile can sit below the
        // frame's second-order critical load (λcr < 1 — witnessed on the 12 m
        // gallery portique: all-IPE 200 diverged at ~30 kN, λcr = 0.75), so
        // an applied lighter design would fault the very next solve. The
        // candidate pool is floored at the current group mass; up-sizing for
        // utilization stays available.
        let current_mass = members
            .iter()
            .filter_map(|(index, _, _)| {
                let beam = &structure.beams[*index];
                structure
                    .sections
                    .get(&beam.section_id)
                    .map(|sec| sec.a * 7850.0)
                    // Templates carry `sections: {}` (designation-derived) —
                    // fall back to the candidate table's own mass entry so
                    // the P-Δ floor still applies to the CURRENT design.
                    .or_else(|| {
                        candidates
                            .iter()
                            .find(|c| c.designation == beam.section_id)
                            .map(|c| c.mass_per_m)
                    })
            })
            .fold(0.0_f64, f64::max);
        let pool: Vec<rdm_eurocode::ProfileCandidate> =
            if structure.settings.p_delta && current_mass > 0.0 {
                let floored: Vec<rdm_eurocode::ProfileCandidate> = candidates
                    .iter()
                    .filter(|c| c.mass_per_m >= current_mass * (1.0 - 1e-9))
                    .cloned()
                    .collect();
                if floored.is_empty() {
                    candidates.clone()
                } else {
                    floored
                }
            } else {
                candidates.clone()
            };
        let opt =
            rdm_eurocode::optimize_group(&demand, &pool, fy, structure.settings.national_annex, 10);
        groups.push(OptimizedGroupDto {
            beam_ids: members.iter().map(|(_, id, _)| *id).collect(),
            is_group: group_name.is_some(),
            group_name,
            chosen: opt.chosen,
            passes: opt.passes,
            pareto: opt.pareto,
        });
    }
    let totals = rdm_eurocode::totals(
        structure
            .beams
            .iter()
            .map(|beam| {
                groups
                    .iter()
                    .find(|r| r.beam_ids.contains(&beam.id))
                    .and_then(|r| r.chosen.as_ref())
                    .and_then(|designation| {
                        candidates.iter().find(|c| &c.designation == designation)
                    })
                    .map_or(
                        structure
                            .sections
                            .get(&beam.section_id)
                            .map_or(0.0, |sec| sec.a * 7850.0),
                        |c| c.mass_per_m,
                    )
            })
            .sum(),
    );
    Ok(OptimizeReport { groups, totals })
}
