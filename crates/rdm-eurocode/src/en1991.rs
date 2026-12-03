//! EN 1991 action generators (v1.7.0): imposed loads (EN 1991-1-1),
//! snow (EN 1991-1-3) and wind (EN 1991-1-4) — each returns the loads
//! to append to a model for the matching elementary case.

use rdm_model::{Direction, GlobalForces, Load, LoadCase, LoadKind};

/// Extracted normative/numerical constant (`0.8`).
const R2_0_8: f64 = 0.8;
/// Extracted normative/numerical constant (`2000.0`).
const R2_2000_0: f64 = 2000.0;
/// Extracted normative/numerical constant (`3000.0`).
const R2_3000_0: f64 = 3000.0;
/// Extracted normative/numerical constant (`30.0`).
const R2_30_0: f64 = 30.0;
/// Extracted normative/numerical constant (`4000.0`).
const R2_4000_0: f64 = 4000.0;
/// Extracted normative/numerical constant (`5000.0`).
const R2_5000_0: f64 = 5000.0;
/// Extracted normative/numerical constant (`60.0`).
const R2_60_0: f64 = 60.0;
/// Extracted normative/numerical constant (`7500.0`).
const R2_7500_0: f64 = 7500.0;

/// Imposed-load categories of EN 1991-1-1 Table 6.2 (recommended `q_k`
/// and `Q_k` values, kN/m² and kN).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImposedCategory {
    /// Category A — residential (floors: 2.0 kN/m²).
    A,
    /// Category B — offices (3.0 kN/m²).
    B,
    /// Category C — congregation (4.0 kN/m²).
    C,
    /// Category D — shopping (5.0 kN/m²).
    D,
    /// Category E — storage (7.5 kN/m²).
    E,
}

/// Recommended `q_k` of the category (kN/m² → N/m²).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1991-1-1:6.2-T6.2",
    oracle = "EN 1991-1-1:2003 Table 6.2 recommended qk values (cat. A 2.0, B 3.0, C 4.0, D 5.0, E 7.5 kN/m2)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn imposed_qk(category: ImposedCategory) -> f64 {
    match category {
        ImposedCategory::A => R2_2000_0,
        ImposedCategory::B => R2_3000_0,
        ImposedCategory::C => R2_4000_0,
        ImposedCategory::D => R2_5000_0,
        ImposedCategory::E => R2_7500_0,
    }
}

/// Builds a downward uniformly distributed imposed load per member.
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1991-1-1:6.2-qk-load",
    oracle = "EN 1991-1-1:2003 Table 6.2 imposed load qk applied over the member tributary width",
    by = "audit",
    on = "2026-12-03"
)]
pub fn imposed_load(beam_id: u32, category: ImposedCategory, tributary_width_m: f64) -> Load {
    let q = imposed_qk(category) * tributary_width_m;
    Load {
        case: LoadCase::Variable,
        kind: LoadKind::Trapezoid {
            beam_id,
            q_start: q,
            q_end: q,
            direction: Direction::gravity(),
            a_start: None,
            a_end: None,
            local_axes: None,
        },
    }
}

/// Snow load (EN 1991-1-3 §5.2): `s = μ1 · Ce · Ct · sk` for a monopitch
/// roof; `μ1` interpolates on the roof slope (0.8 up to 15°, then the
/// 15°..60° linear branch down to 0.8 at 60°).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1991-1-3:5.2-snow",
    oracle = "EN 1991-1-3:2003 §5.2 s = mu1 Ce Ct sk with the Table 5.2 roof shape coefficient mu1",
    by = "audit",
    on = "2026-12-03"
)]
pub fn snow_load(beam_id: u32, sk: f64, roof_slope_deg: f64, tributary_width_m: f64) -> Load {
    let alpha = roof_slope_deg.clamp(0.0, R2_60_0);
    // EN 1991-1-3 Table 5.2: μ1 = 0.8 up to 30°, linear 0.8 → 0 to 60°.
    let mu1 = if alpha <= R2_30_0 {
        R2_0_8
    } else {
        R2_0_8 * (R2_60_0 - alpha) / R2_30_0
    };
    let s = mu1 * 1.0 * 1.0 * sk * tributary_width_m;
    Load {
        case: LoadCase::Snow,
        kind: LoadKind::Trapezoid {
            beam_id,
            q_start: s,
            q_end: s,
            direction: Direction::gravity(),
            a_start: None,
            a_end: None,
            local_axes: None,
        },
    }
}

/// Wind base velocity parameters (EN 1991-1-4 §4).
///
/// The wind model re-uses the verified EN 1991-1-4 owner
/// [`rdm_climate::wind::peak_velocity_pressure`] (AGENTS.md R1 — one formula,
/// one owner): `terrain` selects the Table 4.1 roughness pair and `c0` is the
/// orography factor; there is no bundled `exposure` multiplier any more (the
/// former 1.25-gust / 2.0-cr² heuristic had no clause source, AGENTS.md R8).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindParameters {
    /// Basic wind velocity `vb` (m/s).
    pub vb: f64,
    /// Reference height `z` (m) for the profile.
    pub z: f64,
    /// Terrain category of EN 1991-1-4 Table 4.1.
    pub terrain: rdm_climate::wind::TerrainCategory,
    /// Orography factor `c0` (1.0 without orography).
    pub c0: f64,
    /// Force coefficient `c_f` of the member (Table 7.6 shape factor).
    pub cf: f64,
    /// Member tributary area (m²).
    pub area_m2: f64,
}

/// Peak velocity pressure `q_p(z)` (N/m²) — delegates to the single EN
/// 1991-1-4 §4.5 Eq. (4.8) owner in `rdm_climate::wind` (AGENTS.md R1).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1991-1-4:4.8-gen",
    oracle = "EN 1991-1-4:2005 §4.5 Eq. (4.8) qp = (1 + 7 Iv) 0.5 rho vm^2 — delegates to the verified owner rdm_climate::wind::peak_velocity_pressure (clause EN1991-1-4:4.8)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn peak_velocity_pressure(p: &WindParameters) -> f64 {
    rdm_climate::wind::peak_velocity_pressure(p.z, p.vb, p.terrain, p.c0)
}

/// Horizontal wind force `Fw = cf · qp(z) · A` applied along +Y (N).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1991-1-4:5.2-Fw",
    oracle = "EN 1991-1-4:2005 §5.2(4) Fw = cf qp area applied as a nodal force along +Y",
    by = "audit",
    on = "2026-12-03"
)]
pub fn wind_load(beam_id: u32, p: &WindParameters) -> Load {
    let force = p.cf * peak_velocity_pressure(p) * p.area_m2;
    Load {
        case: LoadCase::Wind,
        kind: LoadKind::Nodal {
            node_id: beam_id,
            forces: GlobalForces {
                fx: 0.0,
                fy: force,
                fz: 0.0,
                mx: 0.0,
                my: 0.0,
                mz: 0.0,
            },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;

    #[test]
    fn imposed_categories_match_recommended_values() {
        assert_abs_diff_eq!(imposed_qk(ImposedCategory::A), 2000.0);
        assert_abs_diff_eq!(imposed_qk(ImposedCategory::E), 7500.0);
    }

    #[test]
    fn snow_mu1_branches_match_table_5_2() {
        let flat = snow_load(1, 1000.0, 10.0, 1.0);
        let LoadKind::Trapezoid { q_start, .. } = flat.kind else {
            panic!("trapezoid expected");
        };
        assert_abs_diff_eq!(q_start, 800.0, epsilon = 1e-9);
        let steep = snow_load(1, 1000.0, 60.0, 1.0);
        let LoadKind::Trapezoid { q_start, .. } = steep.kind else {
            panic!("trapezoid expected");
        };
        assert_abs_diff_eq!(q_start, 0.0, epsilon = 1e-9);
    }

    #[test]
    fn wind_force_scales_with_area_and_cf() {
        let p = WindParameters {
            vb: 28.0,
            z: 10.0,
            terrain: rdm_climate::wind::TerrainCategory::II,
            c0: 1.0,
            cf: 1.3,
            area_m2: 2.0,
        };
        let load = wind_load(1, &p);
        let LoadKind::Nodal { forces, .. } = load.kind else {
            panic!("nodal expected");
        };
        assert!(forces.fy > 0.0);
        assert_abs_diff_eq!(
            forces.fy,
            1.3 * peak_velocity_pressure(&p) * 2.0,
            epsilon = 1e-6
        );
    }
}
