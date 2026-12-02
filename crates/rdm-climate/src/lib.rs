//! EN 1991 climatic load generator (M14.1): projects the EN 1991-1-4
//! wind pressures and the EN 1991-1-3 snow loads of a portal-frame
//! family model onto its members as tributary line loads (N/m) in the
//! `Wind` (`W`) and `Snow` (`S`) elementary cases. Strictly SI, zero
//! panics — typed [`ClimateError`] everywhere.

pub mod project;
pub mod snow;
pub mod wind;

use serde::{Deserialize, Serialize};

use crate::project::classify_members_with_direction;
use crate::snow::{duopitch_arrangements, monopitch_arrangement};
use crate::wind::{
    TerrainCategory, basic_velocity_pressure, duopitch_coefficients, flat_roof_coefficients,
    monopitch_coefficients, peak_velocity_pressure, reference_velocity, roughness_factor,
    turbulence_intensity, wall_coefficients,
};
use rdm_model::{Direction, Load, LoadCase, LoadKind, ProjectFile};

/// Errors of the climatic generator.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ClimateError {
    /// Malformed project or params JSON payload.
    #[error("malformed payload: {0}")]
    Payload(String),
    /// The model has no members the generator can load.
    #[error("the model has no beams to load")]
    NoBeams,
    /// Unknown snow zone code.
    #[error("unknown snow zone {0:?} (expected A1..E)")]
    UnknownSnowZone(String),
    /// Unknown terrain category code.
    #[error("unknown terrain category {0:?} (expected 0, I..IV, IIIa, IIIb)")]
    UnknownTerrain(String),
    /// Unknown snow arrangement id.
    #[error("unknown snow arrangement {0:?} (expected undrifted, drifted_left, drifted_right)")]
    UnknownArrangement(String),
    /// Unknown wind direction (expected `X` or `Y`).
    #[error("unknown wind direction {0:?} (expected X or Y)")]
    UnknownWindDirection(String),
    /// Interpolation over a malformed / empty anchor table.
    #[error("interpolation error: {0}")]
    Interpolation(String),
    /// A distributed load direction collapsed to zero norm.
    #[error("load direction error: {0}")]
    LoadDirection(String),
}

/// National Annex selection for the climatic generator. `FR` applies the
/// French NA altitude ramps and terrain sub-categories; legacy callers that
/// omit the field default to `FR`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum NationalAnnex {
    /// French National Annex (default).
    #[default]
    Fr,
}

/// Wind parameters (EN 1991-1-4, strict SI).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WindParams {
    /// Map value of the basic wind velocity `vb,map` (m/s). France
    /// default 28 m/s (zone 4 of the French national map).
    #[serde(default = "default_vb_map")]
    pub vb_map: f64,
    /// Direction factor `cdir` (§4.2, default 1.0).
    #[serde(default = "default_one")]
    pub c_dir: f64,
    /// Season factor `cseason` (§4.2, default 1.0).
    #[serde(default = "default_one")]
    pub c_season: f64,
    /// Orography factor `c0` (§4.3.1, default 1.0 — kept informational,
    /// the √c0 enters `ve` in the NA formulations).
    #[serde(default = "default_one")]
    pub c0: f64,
    /// Terrain category code (`0`, `I`, `II`, `III`, `IV`).
    #[serde(default = "default_terrain")]
    pub terrain: String,
    /// Wind direction on the plan (`X` or `Y`, default `X`).
    #[serde(default = "default_wind_dir")]
    pub direction: String,
}

fn default_vb_map() -> f64 {
    28.0
}

fn default_one() -> f64 {
    1.0
}

fn default_terrain() -> String {
    "II".to_owned()
}

fn default_wind_dir() -> String {
    "X".to_owned()
}

impl Default for WindParams {
    fn default() -> Self {
        Self {
            vb_map: default_vb_map(),
            c_dir: 1.0,
            c_season: 1.0,
            c0: 1.0,
            terrain: default_terrain(),
            direction: default_wind_dir(),
        }
    }
}

/// Snow parameters (EN 1991-1-3, strict SI).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SnowParams {
    /// Ground snow load zone (`A1`..`E`, France). Overridden by an
    /// explicit positive `sk`.
    #[serde(default = "default_zone")]
    pub zone: String,
    /// Explicit ground snow load `sk` (N/m²) — wins over the zone table
    /// when `> 0` (altitude cases).
    #[serde(default)]
    pub sk: f64,
    /// Exposure factor `Ce` (§5.2(7), default 1.0).
    #[serde(default = "default_one")]
    pub ce: f64,
    /// Thermal factor `Ct` (§5.2(8), default 1.0).
    #[serde(default = "default_one")]
    pub ct: f64,
    /// Snow arrangement to project (`undrifted`, `drifted_left`,
    /// `drifted_right`; default `undrifted`).
    #[serde(default = "default_arrangement")]
    pub arrangement: String,
    /// Site altitude (m) for the French NA Table NA.2 ramps. When `> 200`
    /// the ground snow load is increased by `Δs1(A)` / `Δs2(A)`.
    #[serde(default)]
    pub altitude_m: Option<f64>,
}

fn default_zone() -> String {
    "C1".to_owned()
}

fn default_arrangement() -> String {
    "undrifted".to_owned()
}

impl Default for SnowParams {
    fn default() -> Self {
        Self {
            zone: default_zone(),
            sk: 0.0,
            ce: 1.0,
            ct: 1.0,
            arrangement: default_arrangement(),
            altitude_m: None,
        }
    }
}

/// Combined climatic parameters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClimateParams {
    /// Wind block (EN 1991-1-4).
    #[serde(default)]
    pub wind: WindParams,
    /// Snow block (EN 1991-1-3).
    #[serde(default)]
    pub snow: SnowParams,
    /// Tributary spacing of the frame family (m) — every loaded member
    /// carries `pressure × spacing` as a line load.
    #[serde(default = "default_spacing")]
    pub frame_spacing_m: f64,
    /// National Annex applied to the projections (default `FR`).
    #[serde(default)]
    pub national_annex: NationalAnnex,
}

fn default_spacing() -> f64 {
    5.0
}

impl Default for ClimateParams {
    fn default() -> Self {
        Self {
            wind: WindParams::default(),
            snow: SnowParams::default(),
            frame_spacing_m: default_spacing(),
            national_annex: NationalAnnex::default(),
        }
    }
}

/// Terrain + velocity summary of the wind block (serialized to the UI).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WindSummary {
    /// Basic wind velocity `vb` (m/s).
    pub vb: f64,
    /// Terrain factor `kr`.
    pub kr: f64,
    /// Roughness factor `cr(z_ref)`.
    pub cr: f64,
    /// Turbulence intensity `Iv(z_ref)`.
    pub iv: f64,
    /// Basic velocity pressure `qb` (Pa).
    pub qb: f64,
    /// Peak velocity pressure `qp(z_ref)` (Pa).
    pub qp: f64,
    /// Reference height used for the profile (m).
    pub z_ref: f64,
    /// Terrain category code.
    pub terrain: String,
}

/// Snow summary of the snow block (serialized to the UI).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SnowSummary {
    /// Ground snow load used (N/m²).
    pub sk: f64,
    /// Exposure factor `Ce`.
    pub ce: f64,
    /// Thermal factor `Ct`.
    pub ct: f64,
    /// Roof shape coefficient `μ1(α)`.
    pub mu1: f64,
    /// Roof shape coefficient `μ2(α)` (valley drift reference).
    pub mu2: f64,
    /// Pitch angle used (degrees).
    pub alpha_deg: f64,
    /// Roof snow load `s = μ1·Ce·Ct·sk` (N/m²).
    pub s: f64,
    /// Zone code (echoed).
    pub zone: String,
}

/// One generated tributary line load (serialized preview; the loads are
/// also provided as canonical `rdm_model::Load` JSON).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LineLoadPreview {
    /// Loaded beam id.
    pub beam_id: u32,
    /// Case code (`W` | `S`).
    pub case: String,
    /// Engineering label (zone + member role, e.g. `Vent zone D`).
    pub label: String,
    /// Line load intensity (N/m, signed along the direction).
    pub w: f64,
    /// Global direction unit vector.
    pub direction: [f64; 3],
}

/// Full climatic generator report.
#[derive(Debug, Clone, Serialize)]
pub struct ClimateReport {
    /// EN 1991-1-4 summary.
    pub wind: WindSummary,
    /// EN 1991-1-3 summary.
    pub snow: SnowSummary,
    /// Wall `cpe,10` zones D / E / A / B / C (Table 7.1).
    pub walls: wind::WallCoefficients,
    /// Roof zone coefficients actually used (per slope for pitched roofs,
    /// flat zones otherwise).
    pub roof_zones: Vec<wind::ZoneCoefficient>,
    /// Detected member classification counts.
    pub n_columns: usize,
    pub n_roof_members: usize,
    /// Generated line loads (preview labels for the UI).
    pub loads_preview: Vec<LineLoadPreview>,
    /// Canonical `rdm_model::Load` array (strict SI JSON) ready to inject.
    pub loads: Vec<Load>,
}

/// Computes the ground snow load from the params (explicit `sk` wins,
/// otherwise the zone base value plus the French NA altitude ramp).
///
/// # Errors
///
/// Returns [`ClimateError::UnknownSnowZone`] when only an unknown zone is given.
pub fn resolve_snow_load(params: &SnowParams) -> Result<f64, ClimateError> {
    resolve_snow_load_for_annex(params, NationalAnnex::Fr)
}

/// Annex-aware variant of [`resolve_snow_load`]: the altitude ramp is only
/// applied under the French NA (the sole annex currently shipped).
///
/// # Errors
///
/// Returns [`ClimateError::UnknownSnowZone`] when only an unknown zone is given.
pub fn resolve_snow_load_for_annex(
    params: &SnowParams,
    annex: NationalAnnex,
) -> Result<f64, ClimateError> {
    if params.sk > 0.0 {
        return Ok(params.sk);
    }
    let altitude = match annex {
        NationalAnnex::Fr => params.altitude_m,
    };
    snow::ground_snow_load_with_altitude(&params.zone, altitude)
        .ok_or_else(|| ClimateError::UnknownSnowZone(params.zone.clone()))
}

/// Generates the EN 1991 climatic loads of the project (M14.1).
///
/// # Errors
///
/// Returns [`ClimateError`] on malformed geometry, empty models or
/// unknown zones.
pub fn generate_climatic_loads(
    project: &ProjectFile,
    params: &ClimateParams,
) -> Result<ClimateReport, ClimateError> {
    let structure = &project.structure;
    if structure.beams.is_empty() {
        return Err(ClimateError::NoBeams);
    }
    if params.frame_spacing_m <= 0.0 {
        return Err(ClimateError::Payload(
            "frame_spacing_m must be positive".to_owned(),
        ));
    }
    let classified =
        classify_members_with_direction(structure, params.wind.direction.eq_ignore_ascii_case("Y"));

    // --- Geometry reference heights -------------------------------------
    let z_max = classified.roof_height_m;
    let alpha_deg = classified.roof_pitch_deg;
    let depth = classified.building_depth_m.max(1.0e-6);

    // --- EN 1991-1-4 wind block -----------------------------------------
    // The National Annex is threaded through (default FR for legacy
    // callers); it selects the terrain sub-categories and altitude ramps.
    let category = TerrainCategory::parse(&params.wind.terrain)?;
    let c0 = params.wind.c0;
    let vb = reference_velocity(params.wind.vb_map, params.wind.c_dir, params.wind.c_season);
    let qp = peak_velocity_pressure(z_max, vb, category, c0);
    let walls = wall_coefficients((z_max / depth).clamp(0.05, 25.0))?;
    let kr = wind::terrain_factor(category.roughness().0);
    let wind_summary = WindSummary {
        vb,
        kr,
        cr: roughness_factor(z_max, category, c0),
        iv: turbulence_intensity(z_max, category, c0),
        qb: basic_velocity_pressure(vb),
        qp,
        z_ref: z_max,
        terrain: params.wind.terrain.clone(),
    };

    let mut loads: Vec<Load> = Vec::new();
    let mut preview: Vec<LineLoadPreview> = Vec::new();

    // Wall pressures on the columns: zone D on the windward set, zone E
    // on the leeward set — both push ALONG the wind direction (the
    // leeward suction pulls the face downwind).
    let along_wind = match params.wind.direction.to_ascii_uppercase().as_str() {
        "X" => [1.0, 0.0, 0.0],
        "Y" => [0.0, 1.0, 0.0],
        _ => {
            return Err(ClimateError::UnknownWindDirection(
                params.wind.direction.clone(),
            ));
        }
    };
    let w_d = qp * walls.d * params.frame_spacing_m;
    let w_e = qp * walls.e.abs() * params.frame_spacing_m;
    for beam_id in &classified.windward_columns {
        emit_line_load(
            &mut loads,
            &mut preview,
            *beam_id,
            LoadCase::Wind,
            "Vent zone D (au vent)",
            w_d,
            along_wind,
        )?;
    }
    for beam_id in &classified.leeward_columns {
        emit_line_load(
            &mut loads,
            &mut preview,
            *beam_id,
            LoadCase::Wind,
            "Vent zone E (sous le vent)",
            w_e,
            along_wind,
        )?;
    }

    // Roof pressures (vertical): pitched roofs use the duopitch zones
    // (windward slope F/G, ridge H, leeward slope I/J), flat roofs use
    // Table 7.2 F/G/H by member order.
    let roof_zones: Vec<wind::ZoneCoefficient> = if classified.is_flat_roof {
        flat_roof_coefficients()
    } else if classified.is_monopitch {
        monopitch_coefficients(alpha_deg)?.to_vec()
    } else {
        duopitch_coefficients(alpha_deg)?.to_vec()
    };
    // Suction (negative cpe) lifts the roof: −Z. Pressure (positive)
    // pushes it down: +Z.
    let zone_line_load = |cpe: f64| qp * cpe * params.frame_spacing_m;
    for member in &classified.roof_members {
        let zones = roof_zone_for_member(&classified, member, &roof_zones);
        for (label, cpe) in zones {
            let w = zone_line_load(cpe);
            if w.abs() <= 1.0e-12 {
                continue;
            }
            let direction = if cpe < 0.0 {
                [0.0, 0.0, -1.0]
            } else {
                [0.0, 0.0, 1.0]
            };
            emit_line_load(
                &mut loads,
                &mut preview,
                member.beam_id,
                LoadCase::Wind,
                label,
                w.abs(),
                direction,
            )?;
        }
    }

    // --- EN 1991-1-3 snow block -----------------------------------------
    let sk = resolve_snow_load_for_annex(&params.snow, params.national_annex)?;
    let arrangement = if classified.is_flat_roof || classified.is_monopitch {
        monopitch_arrangement(alpha_deg)
    } else {
        let arrangements = duopitch_arrangements(alpha_deg);
        arrangements
            .iter()
            .find(|a| a.id == params.snow.arrangement)
            .copied()
            .ok_or_else(|| ClimateError::UnknownArrangement(params.snow.arrangement.clone()))?
    };
    let s_roof = snow::roof_snow_load(arrangement.mu_windward, params.snow.ce, params.snow.ct, sk);
    let snow_summary = SnowSummary {
        sk,
        ce: params.snow.ce,
        ct: params.snow.ct,
        mu1: snow::mu1(alpha_deg),
        mu2: snow::mu2(alpha_deg),
        alpha_deg,
        s: s_roof,
        zone: params.snow.zone.clone(),
    };
    for member in &classified.roof_members {
        let mu = if member.windward_slope {
            arrangement.mu_windward
        } else {
            arrangement.mu_leeward
        };
        let w =
            snow::roof_snow_load(mu, params.snow.ce, params.snow.ct, sk) * params.frame_spacing_m;
        if w.abs() <= 1.0e-12 {
            continue;
        }
        emit_line_load(
            &mut loads,
            &mut preview,
            member.beam_id,
            LoadCase::Snow,
            "Neige EN 1991-1-3",
            w,
            [0.0, 0.0, -1.0],
        )?;
    }

    Ok(ClimateReport {
        n_columns: classified.windward_columns.len()
            + classified.leeward_columns.len()
            + classified.side_columns.len(),
        n_roof_members: classified.roof_members.len(),
        wind: wind_summary,
        snow: snow_summary,
        walls,
        roof_zones,
        loads_preview: preview,
        loads,
    })
}

/// Picks the roof zones of one member: flat roofs use F (first member),
/// G (others); pitched windward slope gets F/G, the ridge region H and
/// the leeward slope I/J (per Figure 7.8, `e/10` edges collapsed to the
/// member order).
fn roof_zone_for_member<'a>(
    classified: &'a project::MemberClassification,
    member: &'a project::RoofMember,
    zones: &'a [wind::ZoneCoefficient],
) -> Vec<(&'static str, f64)> {
    let find = |zone: char| {
        zones
            .iter()
            .find(|z| z.zone == zone)
            .copied()
            .unwrap_or(wind::ZoneCoefficient {
                zone,
                negative: 0.0,
                positive: 0.0,
            })
    };
    if classified.is_flat_roof || classified.is_monopitch {
        // Monopitch: windward column of Table 7.3a (F/G) up-slope, H down-slope.
        let cpe = if member.windward_slope {
            let f = find('F');
            let g = find('G');
            vec![
                ("Vent toiture F/G (−)", f.negative),
                ("Vent toiture F/G (+)", f.positive.max(g.positive)),
            ]
        } else {
            let h = find('H');
            vec![("Vent toiture H (−)", h.negative)]
        };
        return cpe;
    }
    // Duopitch: index along the wind direction decides the zone band.
    if member.windward_slope {
        if member.order_in_slope == 0 {
            let f = find('F');
            vec![
                ("Vent toiture F (−)", f.negative),
                ("Vent toiture F (+)", f.positive),
            ]
        } else {
            let g = find('G');
            vec![
                ("Vent toiture G (−)", g.negative),
                ("Vent toiture G (+)", g.positive),
            ]
        }
    } else if member.order_in_slope == 0 {
        // First member after the ridge on the leeward face: zone J.
        let j = find('J');
        vec![
            ("Vent toiture J (−)", j.negative),
            ("Vent toiture J (+)", j.positive),
        ]
    } else {
        let i = find('I');
        vec![
            ("Vent toiture I (−)", i.negative),
            ("Vent toiture I (+)", i.positive),
        ]
    }
}

/// Appends one trapezoid line load + its preview entry.
///
/// # Errors
///
/// Returns [`ClimateError::LoadDirection`] when the direction collapses.
fn emit_line_load(
    loads: &mut Vec<Load>,
    preview: &mut Vec<LineLoadPreview>,
    beam_id: u32,
    case: LoadCase,
    label: &str,
    w: f64,
    direction: [f64; 3],
) -> Result<(), ClimateError> {
    let dir = Direction::normalized(direction[0], direction[1], direction[2])
        .map_err(|e| ClimateError::LoadDirection(e.to_string()))?;
    loads.push(Load {
        case,
        kind: LoadKind::Trapezoid {
            beam_id,
            q_start: w,
            q_end: w,
            direction: dir,
            a_start: None,
            a_end: None,
            local_axes: None,
        },
    });
    preview.push(LineLoadPreview {
        beam_id,
        case: case.code().to_owned(),
        label: label.to_owned(),
        w,
        direction,
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rdm_model::{
        Beam, MaterialProperties, Node, SectionProperties, SectionShape, Structure, Support,
    };

    /// 6 m × 10 m portal frame, 5 m eaves, 2.5 m ridge rise (15° pitch?).
    fn portal_frame() -> ProjectFile {
        let mut s = Structure::default();
        s.materials.insert(
            "S235".to_owned(),
            MaterialProperties {
                e: 210e9,
                g: 80.8e9,
                nu: 0.3,
                rho: 7850.0,
                fy: 235e6,
                fu: 360e6,
                alpha_t: 1.2e-5,
            },
        );
        s.sections.insert(
            "IPE".to_owned(),
            SectionProperties {
                shape: SectionShape::General,
                a: 0.005,
                iy: 1.0e-5,
                iz: 1.0e-6,
                it: 1.0e-7,
                iw: None,
                wel_y: 1.0e-4,
                wel_z: 1.0e-5,
                wpl_y: Some(2.0e-4),
                wpl_z: Some(2.0e-5),
                h: Some(0.2),
                b: Some(0.1),
                tw: Some(0.01),
                tf: Some(0.01),
                r: Some(0.0),
            },
        );
        // Columns at x = 0 and x = 6, eaves 5 m, ridge 6.5 m at x = 3.
        for (id, x, z) in [
            (1u32, 0.0, 0.0),
            (2, 0.0, 5.0),
            (3, 6.0, 0.0),
            (4, 6.0, 5.0),
            (5, 3.0, 6.5),
        ] {
            s.nodes.push(Node::new(id, x, 0.0, z));
        }
        s.beams.push(Beam::frame(1, 1, 2, "IPE", "S235"));
        s.beams.push(Beam::frame(2, 3, 4, "IPE", "S235"));
        s.beams.push(Beam::frame(3, 2, 5, "IPE", "S235")); // windward rafter
        s.beams.push(Beam::frame(4, 5, 4, "IPE", "S235")); // leeward rafter
        s.supports.push(Support::fixed(1));
        s.supports.push(Support::fixed(3));
        ProjectFile::new("portique", s)
    }

    #[test]
    fn portal_frame_generates_wind_and_snow_line_loads() {
        let project = portal_frame();
        let report = generate_climatic_loads(&project, &ClimateParams::default())
            .expect("portal frame generates");
        // Two columns loaded (D + E) and two rafters (F/J + G/I).
        assert_eq!(report.n_columns, 2);
        assert_eq!(report.n_roof_members, 2);
        // Wind summary: vb = 28 m/s on terrain II.
        assert!((report.wind.vb - 28.0).abs() < 1e-12);
        assert!(report.wind.qp > 0.0);
        // Snow: zone C1 → sk = 650 N/m², μ1(15°) = 0.8 → s = 520 Pa.
        assert_abs_diff_eq!(report.snow.sk, 650.0, epsilon = 1e-9);
        assert_abs_diff_eq!(report.snow.s, 520.0, epsilon = 1e-9);
        // Line loads at 26.57° pitch, one rafter per slope:
        // walls D + E (2) + roof wind F− / F+ / J− (3; J+ = 0.0 skipped)
        // + snow μ1 on both slopes (2) = 7.
        assert_eq!(report.loads.len(), 7);
        let wind_loads = report
            .loads
            .iter()
            .filter(|l| l.case == LoadCase::Wind)
            .count();
        let snow_loads = report
            .loads
            .iter()
            .filter(|l| l.case == LoadCase::Snow)
            .count();
        assert_eq!(wind_loads, 5);
        assert_eq!(snow_loads, 2);
        // Every snow load pulls down (−Z) with intensity s·spacing.
        for load in &report.loads {
            if load.case == LoadCase::Snow {
                let LoadKind::Trapezoid {
                    q_start, direction, ..
                } = &load.kind
                else {
                    panic!("trapezoid expected");
                };
                assert_abs_diff_eq!(*q_start, 520.0 * 5.0, epsilon = 1e-9);
                assert_abs_diff_eq!(direction.z, -1.0, epsilon = 1e-12);
            }
        }
    }

    #[test]
    fn drifted_arrangement_changes_the_snow_intensity() {
        let project = portal_frame();
        let mut params = ClimateParams::default();
        params.snow.arrangement = "drifted_left".to_owned();
        let report = generate_climatic_loads(&project, &params).expect("generates");
        let snow: Vec<&Load> = report
            .loads
            .iter()
            .filter(|l| l.case == LoadCase::Snow)
            .collect();
        assert_eq!(snow.len(), 2);
        // Windward slope 0.5μ1, leeward μ1.
        let mut intensities: Vec<f64> = snow
            .iter()
            .map(|l| match &l.kind {
                LoadKind::Trapezoid { q_start, .. } => *q_start,
                _ => 0.0,
            })
            .collect();
        intensities.sort_by(f64::total_cmp);
        assert_abs_diff_eq!(intensities[0], 260.0 * 5.0, epsilon = 1e-9);
        assert_abs_diff_eq!(intensities[1], 520.0 * 5.0, epsilon = 1e-9);
    }

    #[test]
    fn explicit_sk_and_wind_direction_are_honoured() {
        let project = portal_frame();
        let mut params = ClimateParams::default();
        params.snow.sk = 900.0;
        params.wind.direction = "Y".to_owned();
        let report = generate_climatic_loads(&project, &params).expect("generates");
        assert_abs_diff_eq!(report.snow.sk, 900.0, epsilon = 1e-9);
        // Wall loads now point along +Y.
        let wind_along_y = report
            .loads_preview
            .iter()
            .any(|p| p.case == "W" && (p.direction[1] - 1.0).abs() < 1e-12);
        assert!(
            wind_along_y,
            "wall loads follow the requested wind direction"
        );
    }

    #[test]
    fn empty_model_fails_with_a_typed_error() {
        let project = ProjectFile::new("vide", rdm_model::Structure::default());
        let err = generate_climatic_loads(&project, &ClimateParams::default())
            .expect_err("empty model fails");
        assert!(matches!(err, ClimateError::NoBeams));
    }

    #[test]
    fn unknown_zone_fails_with_a_typed_error() {
        let project = portal_frame();
        let mut params = ClimateParams::default();
        params.snow.zone = "Z9".to_owned();
        params.snow.sk = 0.0;
        let err = generate_climatic_loads(&project, &params).expect_err("bad zone fails");
        assert!(matches!(err, ClimateError::UnknownSnowZone(_)));
    }

    use approx::assert_abs_diff_eq;
}
