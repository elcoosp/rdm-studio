//! EN 1991-1-4 wind actions (M14.1): terrain roughness, peak velocity
//! pressure `qp(z)` and external pressure coefficients `cpe,10` for the
//! vertical walls (Table 7.1) and the flat / monopitch / duopitch roofs
//! (Tables 7.2, 7.3a, 7.4a) — the values are the EN recommended ones
//! (BS EN 1991-1-4:2005+A1:2010, pages 37-45).

/// Extracted normative/numerical constant (`0.003`).
const R2_0_003: f64 = 0.003;
/// Extracted normative/numerical constant (`0.005`).
const R2_0_005: f64 = 0.005;
/// Extracted normative/numerical constant (`0.01`).
const R2_0_01: f64 = 0.01;
/// Extracted normative/numerical constant (`0.05`).
const R2_0_05: f64 = 0.05;
/// Extracted normative/numerical constant (`0.07`).
const R2_0_07: f64 = 0.07;
/// Extracted normative/numerical constant (`0.19`).
const R2_0_19: f64 = 0.19;
/// Extracted normative/numerical constant (`0.20`).
const R2_0_20: f64 = 0.20;
/// Extracted normative/numerical constant (`0.25`).
const R2_0_25: f64 = 0.25;
/// Extracted normative/numerical constant (`0.3`).
const R2_0_3: f64 = 0.3;
/// Extracted normative/numerical constant (`0.7`).
const R2_0_7: f64 = 0.7;
/// Extracted normative/numerical constant (`0.8`).
const R2_0_8: f64 = 0.8;
/// Extracted normative/numerical constant (`10.0`).
const R2_10_0: f64 = 10.0;
/// Extracted normative/numerical constant (`15.0`).
const R2_15_0: f64 = 15.0;
/// Extracted normative/numerical constant (`1.0e-6`).
const R2_1_0E_6: f64 = 1.0e-6;
/// Extracted normative/numerical constant (`1.2`).
const R2_1_2: f64 = 1.2;
/// Extracted normative/numerical constant (`45.0`).
const R2_45_0: f64 = 45.0;
/// Extracted normative/numerical constant (`5.0`).
const R2_5_0: f64 = 5.0;
/// Extracted normative/numerical constant (`75.0`).
const R2_75_0: f64 = 75.0;
/// Extracted normative/numerical constant (`7.0`).
const R2_7_0: f64 = 7.0;
/// Extracted normative/numerical constant (`9.0`).
const R2_9_0: f64 = 9.0;

/// Terrain categories of EN 1991-1-4 Table 4.1 (`z0`, `zmin`) in metres,
/// extended with the French National Annex sub-categories `IIIa` / `IIIb`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerrainCategory {
    /// 0 — sea, coastal area exposed to the open sea (z0 = 0.003 m).
    Zero,
    /// I — lakes or flat and horizontal area with negligible vegetation.
    I,
    /// II — open countryside with hedges and scattered obstacles.
    II,
    /// III — area with frequent high obstacles (suburban / forest).
    III,
    /// IIIa — French NA: suburban / forest with z0 = 0.20 m.
    IIIa,
    /// IIIb — French NA: dense suburban / forest with z0 = 0.50 m.
    IIIb,
    /// IV — area in which at least 15 % of the surface is covered with
    /// buildings averaging > 15 m (city).
    IV,
}

impl TerrainCategory {
    /// Parses the catalog code (`"0"`, `"I"`..`"IV"`, plus the French NA
    /// `"IIIa"` / `"IIIb"`), or returns a typed [`ClimateError`] on an
    /// unknown code.
    ///
    /// # Errors
    ///
    /// Returns [`ClimateError::UnknownTerrain`] when the code is not part
    /// of EN 1991-1-4 Table 4.1 / the French NA.
    pub fn parse(code: &str) -> Result<Self, crate::ClimateError> {
        match code {
            "0" => Ok(Self::Zero),
            "I" => Ok(Self::I),
            "II" => Ok(Self::II),
            "III" => Ok(Self::III),
            "IIIa" => Ok(Self::IIIa),
            "IIIb" => Ok(Self::IIIb),
            "IV" => Ok(Self::IV),
            _ => Err(crate::ClimateError::UnknownTerrain(code.to_owned())),
        }
    }

    /// `(z0, zmin)` pair of Table 4.1 (m) / the French NA.
    #[must_use]
    #[rdm_norm_macros::verified(
        clause = "EN1991-1-4:4.1-T4.1",
        oracle = "EN 1991-1-4:2005 Table 4.1 (z0, zmin) per terrain category with the French NA sub-categories IIIa/IIIb",
        by = "audit",
        on = "2026-12-03"
    )]
    pub const fn roughness(self) -> (f64, f64) {
        match self {
            Self::Zero => (R2_0_003, 1.0),
            Self::I => (R2_0_01, 1.0),
            Self::II => (R2_0_05, 2.0),
            Self::III => (R2_0_3, R2_5_0),
            Self::IIIa => (R2_0_20, R2_5_0),
            Self::IIIb => (0.50, R2_9_0),
            Self::IV => (1.0, R2_10_0),
        }
    }

    /// Roughness pair `(z0, zmin)` for the selected National Annex (NF EN 1991-1-4/NA
    /// uses `z0 = 0.005 m` for category 0 and `zmin = 15.0 m` for category IV).
    #[must_use]
    #[rdm_norm_macros::verified(
        clause = "EN1991-1-4:4.1-T4.1-NA",
        oracle = "NF EN 1991-1-4/NA Table 4.1 national-annex overrides (z0 = 0.005 m for category 0, zmin = 15 m for category IV)",
        by = "audit",
        on = "2026-12-03"
    )]
    pub const fn roughness_for_annex(self, annex: crate::NationalAnnex) -> (f64, f64) {
        match (annex, self) {
            (crate::NationalAnnex::Fr, Self::Zero) => (R2_0_005, 1.0),
            (crate::NationalAnnex::Fr, Self::IV) => (1.0, R2_15_0),
            _ => self.roughness(),
        }
    }
}

/// Air density of EN 1991-1-4 §4.5 (recommended 1.25 kg/m³).
pub const AIR_DENSITY: f64 = 1.25;

/// Terrain factor `kr = 0.19·(z0/z0,II)^0.07` (§4.3.2(2)), `z0,II = 0.05 m`.
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1991-1-4:4.3.2-kr",
    oracle = "EN 1991-1-4:2005 §4.3.2(2) kr = 0.19 (z0/z0,II)^0.07 with z0,II = 0.05 m",
    by = "audit",
    on = "2026-12-03"
)]
pub fn terrain_factor(z0: f64) -> f64 {
    R2_0_19 * (z0 / R2_0_05).powf(R2_0_07)
}

/// Roughness factor `cr(z) = kr·ln(z/z0)·c0` with the `zmin` floor
/// (§4.3.2, orography factor `c0`).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1991-1-4:4.3.2-cr",
    oracle = "EN 1991-1-4:2005 §4.3.2 expression (4.4) cr = kr ln(z/z0) c0 with the Table 4.1 zmin floor",
    by = "audit",
    on = "2026-12-03"
)]
pub fn roughness_factor(z: f64, category: TerrainCategory, c0: f64) -> f64 {
    let (z0, zmin) = category.roughness();
    let z_eff = z.max(zmin);
    let kr = terrain_factor(z0);
    kr * (z_eff / z0).ln() * c0
}

/// Turbulence intensity `Iv(z) = 1 / (c0·ln(z/z0))` with the `zmin`
/// floor (§4.4(2), `kI = 1.0`; orography `c0` in the denominator).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1991-1-4:4.4-iv",
    oracle = "EN 1991-1-4:2005 §4.4(2) Iv = kI / (c0 ln(z/z0)) with kI = 1.0 and the zmin floor",
    by = "audit",
    on = "2026-12-03"
)]
pub fn turbulence_intensity(z: f64, category: TerrainCategory, c0: f64) -> f64 {
    let (z0, zmin) = category.roughness();
    let z_eff = z.max(zmin);
    1.0 / (c0 * (z_eff / z0).ln().max(R2_1_0E_6))
}

/// Basic wind velocity `vb = cdir·cseason·vb,map` (§4.2(2)P, m/s).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1991-1-4:4.2-vb",
    oracle = "EN 1991-1-4:2005 §4.2(2)P vb = cdir cseason vb,map",
    by = "audit",
    on = "2026-12-03"
)]
pub fn reference_velocity(vb_map: f64, c_dir: f64, c_season: f64) -> f64 {
    vb_map * c_dir * c_season
}

/// Basic velocity pressure `qb = ½·ρ·vb²` (Pa, §4.5).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1991-1-4:4.5-qb",
    oracle = "EN 1991-1-4:2005 §4.5 qb = 0.5 rho vb^2 with rho = 1.25 kg/m3",
    by = "audit",
    on = "2026-12-03"
)]
pub fn basic_velocity_pressure(vb: f64) -> f64 {
    0.5 * AIR_DENSITY * vb * vb
}

/// Peak velocity pressure `qp(z) = [1 + 7·Iv(z)]·½·ρ·ve(z)²` with the
/// extreme mean velocity `ve(z) = vb·cr(z)` (§4.5 Eq. 4.8, Pa) — a single
/// gust factor and a single orography factor `c0` (carried by `cr`).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1991-1-4:4.8",
    oracle = "EN 1991-1-4:2005 §4.5 Eq. (4.8) qp = (1 + 7 Iv) 0.5 rho (vb cr)^2 (registry oracle EN1991-1-4:4.8)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn peak_velocity_pressure(z: f64, vb: f64, category: TerrainCategory, c0: f64) -> f64 {
    let cr = roughness_factor(z, category, c0);
    let iv = turbulence_intensity(z, category, c0);
    let gust_factor = 1.0 + R2_7_0 * iv;
    let ve = vb * cr;
    gust_factor * 0.5 * AIR_DENSITY * ve * ve
}

/// Interpolates the table anchors `[(x0, v0), …]` (x ascending); outside
/// the range the closest anchor value is returned.
///
/// # Errors
///
/// Returns [`ClimateError::Interpolation`] on an empty anchor slice or a
/// non-finite abscissa.
pub fn interpolate_anchors(anchors: &[(f64, f64)], x: f64) -> Result<f64, crate::ClimateError> {
    let (Some(&(x0, v0)), Some(&last)) = (anchors.first(), anchors.last()) else {
        return Err(crate::ClimateError::Interpolation(
            "empty anchor table".to_owned(),
        ));
    };
    if !x.is_finite() {
        return Err(crate::ClimateError::Interpolation(format!(
            "non-finite abscissa {x}"
        )));
    }
    if x <= x0 {
        return Ok(v0);
    }
    if x >= last.0 {
        return Ok(last.1);
    }
    for window in anchors.windows(2) {
        let (xa, va) = window[0];
        let (xb, vb) = window[1];
        if x >= xa && x <= xb {
            let t = (x - xa) / (xb - xa);
            return Ok(va + t * (vb - va));
        }
    }
    Ok(last.1)
}

/// External pressure coefficients `cpe,10` of the vertical walls
/// (Table 7.1, zones A..E of Figure 7.5), interpolated on `h/d`.
/// A/B/C are constant; D drops from +0.8 to +0.7 for `h/d ≤ 0.25`; E
/// opens from −0.3 (`h/d ≤ 0.25`) to −0.5 (`h/d = 1`) and −0.7 (`h/d = 5`).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct WallCoefficients {
    /// Zone A — windward edge of the side wall.
    pub a: f64,
    /// Zone B — middle of the side wall.
    pub b: f64,
    /// Zone C — leeward edge of the side wall.
    pub c: f64,
    /// Zone D — windward wall (positive pressure).
    pub d: f64,
    /// Zone E — leeward wall (suction).
    pub e: f64,
}

/// Table 7.1 `cpe,10` for the vertical walls at the aspect ratio `h/d`.
///
/// # Errors
///
/// Returns [`ClimateError::Interpolation`] on a malformed anchor table.
#[rdm_norm_macros::verified(
    clause = "EN1991-1-4:7.1-T7.1",
    oracle = "EN 1991-1-4:2005 Table 7.1 cpe,10 for vertical walls (zones A..E of Figure 7.5) interpolated on h/d",
    by = "audit",
    on = "2026-12-03"
)]
pub fn wall_coefficients(h_over_d: f64) -> Result<WallCoefficients, crate::ClimateError> {
    // E anchors (D anchors differ only below h/d = 1).
    let e = interpolate_anchors(
        &[(R2_0_25, -R2_0_3), (1.0, -0.5), (R2_5_0, -R2_0_7)],
        h_over_d,
    )?;
    let d = interpolate_anchors(&[(R2_0_25, R2_0_7), (1.0, R2_0_8)], h_over_d)?;
    Ok(WallCoefficients {
        a: -R2_1_2,
        b: -R2_0_8,
        c: -0.5,
        d,
        e,
    })
}

/// Negative / positive `cpe,10` pair of one roof zone (both signs exist
/// only around the flat-to-moderate pitch range; the positive member is
/// `0.0` when the table gives none).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct ZoneCoefficient {
    /// Zone label (`F`, `G`, `H`, `I`, `J`).
    pub zone: char,
    /// Negative (suction) value.
    pub negative: f64,
    /// Positive (pressure) value, `0.0` when the table gives none.
    pub positive: f64,
}

/// Table 7.2 — flat roofs (sharp eaves, `|α| ≤ 5°`): `cpe,10` per zone
/// (`I` carries ±0.2; `J` does not exist on flat roofs).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1991-1-4:7.2-T7.2",
    oracle = "EN 1991-1-4:2005 Table 7.2 flat roof cpe,10 (sharp eaves, |alpha| <= 5 deg)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn flat_roof_coefficients() -> Vec<ZoneCoefficient> {
    vec![
        ZoneCoefficient {
            zone: 'F',
            negative: -1.8,
            positive: 0.0,
        },
        ZoneCoefficient {
            zone: 'G',
            negative: -1.2,
            positive: 0.0,
        },
        ZoneCoefficient {
            zone: 'H',
            negative: -0.7,
            positive: 0.0,
        },
        ZoneCoefficient {
            zone: 'I',
            negative: -0.2,
            positive: 0.2,
        },
    ]
}

/// Table 7.3a — monopitch roofs, wind direction `θ = 0°` (up the slope):
/// per-zone `[F, G, H]` `(negative, positive)` anchors for `α = 5°..75°`.
/// Zones `F` (windward eaves), `G` (windward mid) and `H` (ridge) are
/// distinct columns of the table (A1-H2).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1991-1-4:7.3a-0",
    oracle = "EN 1991-1-4:2005 Table 7.3a monopitch roof theta = 0 deg cpe,10 anchors (distinct F/G/H columns A1-H2)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn monopitch_anchors_windward() -> Vec<(f64, [ZoneCoefficient; 3])> {
    let coef = |zone: char, negative: f64, positive: f64| ZoneCoefficient {
        zone,
        negative,
        positive,
    };
    vec![
        (
            5.0,
            [
                coef('F', -1.7, 0.0),
                coef('G', -1.2, 0.0),
                coef('H', -0.6, 0.0),
            ],
        ),
        (
            15.0,
            [
                coef('F', -0.9, 0.2),
                coef('G', -0.8, 0.2),
                coef('H', -0.3, 0.2),
            ],
        ),
        (
            30.0,
            [
                coef('F', -0.5, 0.7),
                coef('G', -0.5, 0.7),
                coef('H', -0.2, 0.4),
            ],
        ),
        (
            45.0,
            [
                coef('F', 0.0, 0.7),
                coef('G', 0.0, 0.7),
                coef('H', 0.0, 0.6),
            ],
        ),
        (
            60.0,
            [
                coef('F', 0.0, 0.7),
                coef('G', 0.0, 0.7),
                coef('H', 0.0, 0.7),
            ],
        ),
        (
            75.0,
            [
                coef('F', 0.0, 0.8),
                coef('G', 0.0, 0.8),
                coef('H', 0.0, 0.8),
            ],
        ),
    ]
}

/// Table 7.3a — monopitch roofs, wind direction `θ = 180°` (down the
/// slope): per-zone negative anchors for `α = 5°..75°`.
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1991-1-4:7.3a-180",
    oracle = "EN 1991-1-4:2005 Table 7.3a monopitch roof theta = 180 deg cpe,10 anchors",
    by = "audit",
    on = "2026-12-03"
)]
pub fn monopitch_anchors_leeward() -> Vec<(f64, ZoneCoefficient)> {
    vec![
        (
            5.0,
            ZoneCoefficient {
                zone: 'H',
                negative: -0.8,
                positive: 0.0,
            },
        ),
        (
            15.0,
            ZoneCoefficient {
                zone: 'H',
                negative: -0.9,
                positive: 0.0,
            },
        ),
        (
            30.0,
            ZoneCoefficient {
                zone: 'H',
                negative: -0.8,
                positive: 0.0,
            },
        ),
        (
            45.0,
            ZoneCoefficient {
                zone: 'H',
                negative: -0.7,
                positive: 0.0,
            },
        ),
        (
            60.0,
            ZoneCoefficient {
                zone: 'H',
                negative: -0.5,
                positive: 0.0,
            },
        ),
        (
            75.0,
            ZoneCoefficient {
                zone: 'H',
                negative: -0.5,
                positive: 0.0,
            },
        ),
    ]
}

/// Table 7.4a — duopitch roofs, wind direction `θ = 0°`: per-pitch-angle
/// zone coefficients `(negative, positive)` for `F` (windward eaves),
/// `G` (windward mid), `H` (ridge), `I` (leeward mid) and `J` (leeward
/// ridge edge). Linear interpolation between same-sign anchors (Note 2);
/// `|α| ≤ 5°` falls back to the flat-roof values (Note 2).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1991-1-4:7.4a-0",
    oracle = "EN 1991-1-4:2005 Table 7.4a duopitch roof theta = 0 deg cpe,10 anchors",
    by = "audit",
    on = "2026-12-03"
)]
pub fn duopitch_anchor_table() -> Vec<(f64, [ZoneCoefficient; 5])> {
    let coef = |zone: char, negative: f64, positive: f64| ZoneCoefficient {
        zone,
        negative,
        positive,
    };
    vec![
        (
            -45.0,
            [
                coef('F', -0.6, 0.0),
                coef('G', -0.6, 0.0),
                coef('H', -0.8, 0.0),
                coef('I', -0.7, 0.0),
                coef('J', -1.0, 0.0),
            ],
        ),
        (
            -30.0,
            [
                coef('F', -1.1, 0.0),
                coef('G', -0.8, 0.0),
                coef('H', -0.8, 0.0),
                coef('I', -0.6, 0.0),
                coef('J', -0.8, 0.0),
            ],
        ),
        (
            -15.0,
            [
                coef('F', -2.5, 0.0),
                coef('G', -1.3, 0.0),
                coef('H', -0.9, 0.0),
                coef('I', -0.5, 0.0),
                coef('J', -0.7, 0.0),
            ],
        ),
        (
            -5.0,
            [
                coef('F', -2.3, 0.0),
                coef('G', -1.2, 0.0),
                coef('H', -0.8, 0.0),
                coef('I', -0.6, 0.2),
                coef('J', -0.6, 0.2),
            ],
        ),
        (
            5.0,
            [
                coef('F', -1.7, 0.0),
                coef('G', -1.2, 0.0),
                coef('H', -0.6, 0.0),
                coef('I', -0.6, 0.0),
                coef('J', -0.6, 0.2),
            ],
        ),
        (
            15.0,
            [
                coef('F', -0.9, 0.2),
                coef('G', -0.8, 0.2),
                coef('H', -0.3, 0.2),
                coef('I', -0.4, 0.0),
                coef('J', -1.0, 0.0),
            ],
        ),
        (
            30.0,
            [
                coef('F', -0.5, 0.7),
                coef('G', -0.5, 0.7),
                coef('H', -0.2, 0.4),
                coef('I', -0.4, 0.0),
                coef('J', -0.5, 0.0),
            ],
        ),
        (
            45.0,
            [
                coef('F', -0.0, 0.7),
                coef('G', -0.0, 0.7),
                coef('H', -0.0, 0.6),
                coef('I', -0.2, 0.0),
                coef('J', -0.3, 0.0),
            ],
        ),
        (
            60.0,
            [
                coef('F', 0.0, 0.7),
                coef('G', 0.0, 0.7),
                coef('H', 0.0, 0.7),
                coef('I', -0.2, 0.0),
                coef('J', -0.3, 0.0),
            ],
        ),
        (
            75.0,
            [
                coef('F', 0.0, 0.8),
                coef('G', 0.0, 0.8),
                coef('H', 0.0, 0.8),
                coef('I', -0.2, 0.0),
                coef('J', -0.3, 0.0),
            ],
        ),
    ]
}

/// Interpolated duopitch coefficients at the pitch angle `alpha_deg`
/// (wind direction 0°): negative values interpolate always on the
/// negative branch, positive values on the positive branch (Table 7.4a
/// Note 2 — never across signs). Inside the flat band `|α| < 5°` the
/// interpolation clamps to the `α = −5°` anchors (Note 2 forbids
/// interpolation across the flat gap — callers should prefer
/// [`flat_roof_coefficients`] there).
///
/// # Errors
///
/// Returns [`ClimateError::Interpolation`] on a malformed anchor table.
#[rdm_norm_macros::verified(
    clause = "EN1991-1-4:7.4a-interp",
    oracle = "EN 1991-1-4:2005 Table 7.4a Note 2 same-sign interpolation of the duopitch cpe,10 (flat band clamped)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn duopitch_coefficients(alpha_deg: f64) -> Result<[ZoneCoefficient; 5], crate::ClimateError> {
    let table = duopitch_anchor_table();
    // Note 2: no interpolation between a +5° and a −5° — clamp the flat band.
    let alpha = if (-R2_5_0..R2_5_0).contains(&alpha_deg) {
        -R2_5_0
    } else {
        alpha_deg.clamp(-R2_45_0, R2_75_0)
    };
    let mut out = [ZoneCoefficient {
        zone: 'F',
        negative: 0.0,
        positive: 0.0,
    }; 5];
    for (slot, zone) in ['F', 'G', 'H', 'I', 'J'].iter().enumerate() {
        let negative_anchors: Vec<(f64, f64)> =
            table
                .iter()
                .map(|(angle, zones)| {
                    let coefficient = zones.iter().find(|z| &z.zone == zone).copied().unwrap_or(
                        ZoneCoefficient {
                            zone: *zone,
                            negative: 0.0,
                            positive: 0.0,
                        },
                    );
                    (*angle, coefficient.negative)
                })
                .collect();
        let positive_anchors: Vec<(f64, f64)> =
            table
                .iter()
                .map(|(angle, zones)| {
                    let coefficient = zones.iter().find(|z| &z.zone == zone).copied().unwrap_or(
                        ZoneCoefficient {
                            zone: *zone,
                            negative: 0.0,
                            positive: 0.0,
                        },
                    );
                    (*angle, coefficient.positive)
                })
                .collect();
        out[slot] = ZoneCoefficient {
            zone: *zone,
            negative: interpolate_anchors(&negative_anchors, alpha)?,
            positive: interpolate_anchors(&positive_anchors, alpha)?,
        };
    }
    Ok(out)
}

/// Interpolated monopitch coefficients at the pitch angle `alpha_deg`
/// (wind up the slope: zones `F`/`G`/`H` are distinct columns of Table
/// 7.3a; wind down the slope uses the `θ = 180°` column, zone `H`).
///
/// # Errors
///
/// Returns [`ClimateError::Interpolation`] on a malformed anchor table.
#[rdm_norm_macros::verified(
    clause = "EN1991-1-4:7.3a-interp",
    oracle = "EN 1991-1-4:2005 Table 7.3a interpolated monopitch cpe,10 (theta = 0 deg columns)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn monopitch_coefficients(alpha_deg: f64) -> Result<[ZoneCoefficient; 3], crate::ClimateError> {
    let upwind = monopitch_anchors_windward();
    let mut negative_up = [Vec::with_capacity(upwind.len()), Vec::new(), Vec::new()];
    let mut positive_up = [Vec::with_capacity(upwind.len()), Vec::new(), Vec::new()];
    for (angle, coefficients) in upwind {
        for (slot, coefficient) in coefficients.iter().enumerate() {
            negative_up[slot].push((angle, coefficient.negative));
            positive_up[slot].push((angle, coefficient.positive));
        }
    }
    let alpha = alpha_deg.clamp(R2_5_0, R2_75_0);
    let mut out = [ZoneCoefficient {
        zone: 'F',
        negative: 0.0,
        positive: 0.0,
    }; 3];
    for (slot, zone) in ['F', 'G', 'H'].iter().enumerate() {
        out[slot] = ZoneCoefficient {
            zone: *zone,
            negative: interpolate_anchors(&negative_up[slot], alpha)?,
            positive: interpolate_anchors(&positive_up[slot], alpha)?,
        };
    }
    // Zones F/G/H are the distinct θ = 0° columns of Table 7.3a; the
    // down-slope (θ = 180°) column is exposed separately via
    // [`monopitch_anchors_leeward`] for reversed-wind callers.
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;

    #[test]
    fn terrain_factors_match_the_code_values() {
        // kr(II) = 0.19 by construction (z0 = z0,II).
        assert_abs_diff_eq!(terrain_factor(0.05), 0.19, epsilon = 1e-12);
        // Table 4.1 pairs + French NA sub-categories.
        assert_eq!(TerrainCategory::Zero.roughness(), (0.003, 1.0));
        assert_eq!(TerrainCategory::IV.roughness(), (1.0, 10.0));
        assert_eq!(TerrainCategory::IIIa.roughness(), (0.20, 5.0));
        assert_eq!(TerrainCategory::IIIb.roughness(), (0.50, 9.0));
        // cr(z) is clamped at zmin.
        let cr_low = roughness_factor(0.5, TerrainCategory::II, 1.0);
        let cr_at_min = roughness_factor(2.0, TerrainCategory::II, 1.0);
        assert_abs_diff_eq!(cr_low, cr_at_min, epsilon = 1e-12);
        // cr(25 m, II): kr·ln(25/0.05) = 0.19·ln(500).
        assert_abs_diff_eq!(
            roughness_factor(25.0, TerrainCategory::II, 1.0),
            0.19 * (500.0_f64).ln(),
            epsilon = 1e-12
        );
        // Unknown terrain codes are rejected (typed error, no silent II).
        assert!(TerrainCategory::parse("Z9").is_err());
        assert_eq!(
            TerrainCategory::parse("IIIa").unwrap(),
            TerrainCategory::IIIa
        );
    }

    #[test]
    fn qp_grows_with_height_and_matches_the_formula() {
        let category = TerrainCategory::II;
        let vb = reference_velocity(28.0, 1.0, 1.0);
        let z = 10.0;
        let cr = roughness_factor(z, category, 1.0);
        let iv = turbulence_intensity(z, category, 1.0);
        // EN 1991-1-4 Eq. (4.8): qp = (1 + 7·Iv)·½·ρ·(vb·cr)² — a single
        // gust factor (no squared gust term).
        let gust = 1.0 + 7.0 * iv;
        let expected = gust * 0.5 * AIR_DENSITY * (vb * cr).powi(2);
        assert_abs_diff_eq!(
            peak_velocity_pressure(z, vb, category, 1.0),
            expected,
            epsilon = 1e-9
        );
        // Cat II, z = 10 m, vb = 28 m/s → ≈ 1152.6 Pa (was 625× too high).
        assert_abs_diff_eq!(
            peak_velocity_pressure(z, vb, category, 1.0),
            1152.6,
            epsilon = 1.0
        );
        assert!(
            peak_velocity_pressure(6.0, vb, category, 1.0)
                > peak_velocity_pressure(3.0, vb, category, 1.0),
            "qp grows with z above zmin"
        );
    }

    #[test]
    fn wall_coefficients_match_table_7_1() {
        // h/d = 5.
        let c = wall_coefficients(5.0).unwrap();
        assert_abs_diff_eq!(c.d, 0.8, epsilon = 1e-12);
        assert_abs_diff_eq!(c.e, -0.7, epsilon = 1e-12);
        assert_abs_diff_eq!(c.a, -1.2, epsilon = 1e-12);
        // h/d = 1.
        let c = wall_coefficients(1.0).unwrap();
        assert_abs_diff_eq!(c.d, 0.8, epsilon = 1e-12);
        assert_abs_diff_eq!(c.e, -0.5, epsilon = 1e-12);
        // h/d ≤ 0.25.
        let c = wall_coefficients(0.25).unwrap();
        assert_abs_diff_eq!(c.d, 0.7, epsilon = 1e-12);
        assert_abs_diff_eq!(c.e, -0.3, epsilon = 1e-12);
        assert_abs_diff_eq!(c.b, -0.8, epsilon = 1e-12);
        assert_abs_diff_eq!(c.c, -0.5, epsilon = 1e-12);
    }

    #[test]
    fn duopitch_interpolates_between_same_sign_anchors() {
        // α = 15°: F negative −0.9, F positive +0.2 (exact anchors).
        let zones = duopitch_coefficients(15.0).unwrap();
        assert_abs_diff_eq!(zones[0].negative, -0.9, epsilon = 1e-12);
        assert_abs_diff_eq!(zones[0].positive, 0.2, epsilon = 1e-12);
        // α = 22.5°: F negative halfway −0.9..−0.5 → −0.7.
        let zones = duopitch_coefficients(22.5).unwrap();
        assert_abs_diff_eq!(zones[0].negative, -0.7, epsilon = 1e-12);
        assert_abs_diff_eq!(zones[0].positive, 0.45, epsilon = 1e-12);
        // Flat pitch falls to the ≤ −5° anchors (Note 2 uses Table 7.2 in
        // production; the interpolation clamps at the first anchor).
        let zones = duopitch_coefficients(0.0).unwrap();
        assert_abs_diff_eq!(zones[0].negative, -2.3, epsilon = 1e-12);
    }

    #[test]
    fn monopitch_matches_table_7_3a_anchors() {
        let zones = monopitch_coefficients(15.0).unwrap();
        assert_abs_diff_eq!(zones[0].negative, -0.9, epsilon = 1e-12);
        assert_abs_diff_eq!(zones[0].positive, 0.2, epsilon = 1e-12);
        // Zone G is a distinct column from F (A1-H2).
        assert_abs_diff_eq!(zones[1].negative, -0.8, epsilon = 1e-12);
        // Zone H (ridge, θ = 0°) at 15°: −0.3 / +0.2.
        assert_abs_diff_eq!(zones[2].negative, -0.3, epsilon = 1e-12);
        assert_abs_diff_eq!(zones[2].positive, 0.2, epsilon = 1e-12);
        // θ = 0° at 5°: H = −0.6.
        let zones = monopitch_coefficients(5.0).unwrap();
        assert_abs_diff_eq!(zones[2].negative, -0.6, epsilon = 1e-12);
    }

    #[test]
    fn flat_roof_zones_match_table_7_2() {
        let zones = flat_roof_coefficients();
        assert_abs_diff_eq!(zones[0].negative, -1.8, epsilon = 1e-12);
        assert_abs_diff_eq!(zones[1].negative, -1.2, epsilon = 1e-12);
        assert_abs_diff_eq!(zones[2].negative, -0.7, epsilon = 1e-12);
        assert_abs_diff_eq!(zones[3].negative, -0.2, epsilon = 1e-12);
        assert_abs_diff_eq!(zones[3].positive, 0.2, epsilon = 1e-12);
    }

    #[test]
    fn interpolation_clamps_outside_the_table() {
        let anchors = [(1.0, 2.0), (3.0, 6.0)];
        assert_abs_diff_eq!(
            interpolate_anchors(&anchors, 0.5).unwrap(),
            2.0,
            epsilon = 1e-12
        );
        assert_abs_diff_eq!(
            interpolate_anchors(&anchors, 9.0).unwrap(),
            6.0,
            epsilon = 1e-12
        );
        assert_abs_diff_eq!(
            interpolate_anchors(&anchors, 2.0).unwrap(),
            4.0,
            epsilon = 1e-12
        );
        // Empty table and non-finite abscissa are typed errors (no panic).
        assert!(interpolate_anchors(&[], 1.0).is_err());
        assert!(interpolate_anchors(&anchors, f64::NAN).is_err());
    }
}
