//! Bar catalogue and deterministic bar selection (M16.32).
//!
//! The catalogue is embedded from the repo-root `data/rebar.json`
//! (`include_str!`, zero code changes needed to extend it). Selection
//! minimises the oversupply `As,prov - As,req` under the EC2 spacing limits:
//!
//! * `s_min = max(phi; aggregate + 5)` (§8.2.2, bars in contact layers),
//! * `s_max = min(3h; 400)` (§9.2.1.1(3) footnote for slabs/foundations),
//! * bar centres span `width - 2*cover - phi`, edges at `cover + phi/2`.
//!
//! Units: areas mm², lengths mm.

use crate::error::DesignError;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// Embedded HA bar table (repo root `data/rebar.json`).
const REBAR_JSON: &str = include_str!("../../../data/rebar.json");

/// One reinforcing-bar size.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bar {
    /// Designation (`HA16`, ...).
    pub name: String,
    /// Bar diameter `phi` [`mm`].
    pub diameter_mm: f64,
    /// Nominal cross-section area [`mm²`].
    pub area_mm2: f64,
}

/// Embedded bar catalogue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RebarCatalog {
    /// Provenance of the table.
    pub standard: String,
    /// Characteristic yield strength [`MPa`].
    pub fyk_mpa: f64,
    /// Maximum aggregate size assumed for spacing limits [`mm`].
    pub aggregate_mm: f64,
    /// Available bar sizes.
    pub bars: Vec<Bar>,
}

/// Parsed catalogue (memoised; the JSON is a compile-time constant).
static CATALOG: OnceLock<Option<RebarCatalog>> = OnceLock::new();

/// Returns the embedded bar catalogue.
///
/// # Errors
///
/// [`DesignError::RebarNotAvailable`] when the embedded JSON cannot be
/// parsed (compile-time data, practically unreachable — guarded by a unit
/// test).
pub fn catalog() -> Result<&'static RebarCatalog, DesignError> {
    CATALOG
        .get_or_init(|| serde_json::from_str(REBAR_JSON).ok())
        .as_ref()
        .ok_or(DesignError::RebarNotAvailable)
}

/// One deterministic bar selection.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RebarSelection {
    /// Bar designation (`HA12`, ...).
    pub name: String,
    /// Bar diameter `phi` [`mm`].
    pub diameter_mm: f64,
    /// Number of bars across the distribution width.
    pub count: usize,
    /// Centre-to-centre spacing [`mm`] (None for a single bar).
    pub spacing_mm: Option<f64>,
    /// Provided steel `As,prov = count * area(phi)` [`mm²`].
    pub as_prov_mm2: f64,
}

impl RebarCatalog {
    /// Minimum centre-to-centre spacing [`mm`] derived from the
    /// EN 1992-1-1 §8.2.2(2) CLEAR distance `max(phi; dg + 5; 20)`:
    /// `s_cc = phi + max(phi; dg + 5; 20)` (MATH-100).
    #[must_use]
    pub fn s_min_mm(&self, diameter_mm: f64) -> f64 {
        diameter_mm + diameter_mm.max(self.aggregate_mm + 5.0).max(20.0)
    }

    /// Maximum spacing for a slab / foundation main bar of depth `h` [`mm`]:
    /// `min(3h; 400)` (EN 1992-1-1 §9.3.1.1(3), MATH-118).
    #[must_use]
    pub fn s_max_mm(&self, h_mm: f64) -> f64 {
        (3.0 * h_mm).min(400.0)
    }

    /// Maximum spacing for a secondary (distribution / transverse) bar of
    /// depth `h` [`mm`]: `min(3.5h; 450)` (EN 1992-1-1 §9.3.1.1(3)).
    #[must_use]
    pub fn s_max_secondary_mm(&self, h_mm: f64) -> f64 {
        (3.5 * h_mm).min(450.0)
    }

    /// Selects the bar size and count minimising the oversupply while
    /// keeping `As,prov >= As,req`, `As,prov <= as_max_mm2` and
    /// `s_min <= s <= s_max`.
    ///
    /// Bars are distributed over `width_mm` (edge distance `cover_mm +
    /// phi/2`, usable span `width - 2 cover - phi`).
    ///
    /// # Errors
    ///
    /// [`DesignError::InvalidGeometry`] on non-positive widths/heights or a
    /// cover that leaves no usable span, [`DesignError::RebarNotAvailable`]
    /// when no catalogue entry satisfies the area and spacing constraints
    /// (including the `As,max = 0.04 Ac` ceiling, MATH-118).
    pub fn select_bars(
        &self,
        as_req_mm2: f64,
        width_mm: f64,
        h_mm: f64,
        cover_mm: f64,
        as_max_mm2: f64,
    ) -> Result<RebarSelection, DesignError> {
        if !crate::f64_gt(width_mm, 0.0)
            || !crate::f64_gt(h_mm, 0.0)
            || !crate::f64_ge(cover_mm, 0.0)
            || !crate::f64_gt(as_req_mm2, 0.0)
        {
            return Err(DesignError::InvalidGeometry {
                reason: "bar selection needs positive width, height, As and cover >= 0".to_owned(),
            });
        }
        let s_max = self.s_max_mm(h_mm);
        let mut best: Option<(f64, f64, RebarSelection)> = None;
        for bar in &self.bars {
            let usable = width_mm - 2.0 * cover_mm - bar.diameter_mm;
            if usable <= 0.0 {
                continue;
            }
            let s_min = self.s_min_mm(bar.diameter_mm);
            let n_area = (as_req_mm2 / bar.area_mm2).ceil().max(1.0);
            // s_max forces a minimum distribution: n - 1 >= usable / s_max
            // whenever the usable span exceeds one spacing step.
            let n_smax = if usable > s_max {
                (usable / s_max).ceil() + 1.0
            } else {
                1.0
            };
            let n = n_area.max(n_smax);
            // Upper bound from s_min: n - 1 <= usable / s_min.
            let n_cap = if usable >= s_min {
                (usable / s_min).floor() + 1.0
            } else {
                1.0
            };
            if n > n_cap {
                continue;
            }
            let n = n as usize;
            let spacing = if n > 1 {
                Some(usable / (n - 1) as f64)
            } else {
                None
            };
            if let Some(s) = spacing
                && (s < s_min * (1.0 - 1e-9) || s > s_max * (1.0 + 1e-9))
            {
                continue;
            }
            let as_prov = n as f64 * bar.area_mm2;
            // MATH-118: As,max = 0.04 Ac ceiling.
            if as_prov > as_max_mm2 {
                continue;
            }
            let candidate = (
                as_prov,
                -bar.diameter_mm,
                RebarSelection {
                    name: bar.name.clone(),
                    diameter_mm: bar.diameter_mm,
                    count: n,
                    spacing_mm: spacing,
                    as_prov_mm2: as_prov,
                },
            );
            let better = match &best {
                None => true,
                Some((as_best, neg_d_best, _)) => {
                    candidate.0 < *as_best - 1e-9
                        || ((candidate.0 - *as_best).abs() <= 1e-9 && candidate.1 > *neg_d_best)
                }
            };
            if better {
                best = Some(candidate);
            }
        }
        best.map(|(_, _, sel)| sel)
            .ok_or(DesignError::RebarNotAvailable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;

    fn sel(as_req: f64, width: f64, h: f64, cover: f64) -> RebarSelection {
        catalog()
            .expect("catalogue parses")
            .select_bars(as_req, width, h, cover, f64::INFINITY)
            .expect("feasible selection")
    }

    /// The embedded table parses and carries the six HA sizes with the
    /// mandated areas.
    #[test]
    fn catalogue_parses_with_six_ha_sizes() {
        let cat = catalog().expect("catalogue parses");
        assert_eq!(cat.bars.len(), 6);
        assert_abs_diff_eq!(cat.fyk_mpa, 500.0, epsilon = 1e-12);
        assert_abs_diff_eq!(cat.aggregate_mm, 20.0, epsilon = 1e-12);
        let expected = [
            ("HA10", 10.0, 78.5),
            ("HA12", 12.0, 113.1),
            ("HA14", 14.0, 154.0),
            ("HA16", 16.0, 201.1),
            ("HA20", 20.0, 314.2),
            ("HA25", 25.0, 490.9),
        ];
        for (bar, (name, dia, area)) in cat.bars.iter().zip(expected) {
            assert_eq!(bar.name, name);
            assert_abs_diff_eq!(bar.diameter_mm, dia, epsilon = 1e-12);
            assert_abs_diff_eq!(bar.area_mm2, area, epsilon = 1e-12);
        }
    }

    /// FX-EC2-FLEX pad selection: 2054.72 mm2 over 2500 mm (h = 500,
    /// cover 35) gives 27 HA10 at 93.08 mm (As,prov = 2119.5 mm2).
    #[test]
    fn pad_selection_minimises_oversupply() {
        let s = sel(2054.72, 2500.0, 500.0, 35.0);
        assert_eq!(s.name, "HA10");
        assert_eq!(s.count, 27);
        assert_abs_diff_eq!(s.spacing_mm.expect("many bars"), 93.076_923, epsilon = 1e-4);
        assert_abs_diff_eq!(s.as_prov_mm2, 2119.5, epsilon = 1e-9);
        assert!(s.as_prov_mm2 >= 2054.72);
    }

    /// Strip transverse selection: 478.83 mm2 over 1000 mm (h = 400,
    /// cover 35) gives 7 HA10 at 153.33 mm.
    #[test]
    fn strip_selection_respects_smax_400() {
        let s = sel(478.83, 1000.0, 400.0, 35.0);
        assert_eq!(s.name, "HA10");
        assert_eq!(s.count, 7);
        assert_abs_diff_eq!(
            s.spacing_mm.expect("many bars"),
            153.333_333,
            epsilon = 1e-4
        );
        assert_abs_diff_eq!(s.as_prov_mm2, 549.5, epsilon = 1e-9);
        let cat = catalog().expect("catalogue");
        assert!(s.spacing_mm.expect("many bars") <= cat.s_max_mm(400.0));
    }

    /// Single-bar selection has no spacing constraint: a tiny demand with a
    /// usable span inside one s_max step takes one HA10.
    #[test]
    fn single_bar_selection_has_no_spacing() {
        let s = sel(30.0, 480.0, 300.0, 40.0);
        assert_eq!(s.name, "HA10");
        assert_eq!(s.count, 1);
        assert!(s.spacing_mm.is_none());
        assert_abs_diff_eq!(s.as_prov_mm2, 78.5, epsilon = 1e-12);
    }

    /// Impossible requests fail with the typed error.
    #[test]
    fn infeasible_selection_errors() {
        let cat = catalog().expect("catalogue");
        // Cover leaves no usable span.
        assert!(matches!(
            cat.select_bars(500.0, 300.0, 300.0, 150.0, f64::INFINITY),
            Err(DesignError::RebarNotAvailable)
        ));
        // Huge As with tight width: s_min caps the bar count.
        assert!(matches!(
            cat.select_bars(80_000.0, 400.0, 300.0, 40.0, f64::INFINITY),
            Err(DesignError::RebarNotAvailable)
        ));
        // MATH-118: As,max = 0.04 Ac ceiling refuses an over-reinforced mesh.
        assert!(matches!(
            cat.select_bars(5000.0, 400.0, 300.0, 40.0, 4800.0),
            Err(DesignError::RebarNotAvailable)
        ));
        assert!(matches!(
            cat.select_bars(-1.0, 1000.0, 300.0, 30.0, f64::INFINITY),
            Err(DesignError::InvalidGeometry { .. })
        ));
    }

    /// Property: whenever a selection exists, `As,prov >= As,req` and the
    /// spacing stays inside `[s_min, s_max]`.
    #[test]
    fn selection_always_covers_demand_and_respects_spacing() {
        let cat = catalog().expect("catalogue");
        let grid = [
            (250.0, 600.0, 250.0, 25.0),
            (500.0, 1000.0, 300.0, 30.0),
            (1000.0, 1200.0, 350.0, 35.0),
            (2000.0, 1600.0, 400.0, 40.0),
            (3000.0, 2000.0, 500.0, 35.0),
            (4500.0, 2500.0, 600.0, 40.0),
            (8000.0, 3000.0, 800.0, 45.0),
            (12_000.0, 4000.0, 1000.0, 50.0),
        ];
        for &(as_req, width, h, cover) in &grid {
            if let Ok(s) = cat.select_bars(as_req, width, h, cover, f64::INFINITY) {
                assert!(
                    s.as_prov_mm2 >= as_req - 1e-9,
                    "As,prov {} < As,req {as_req}",
                    s.as_prov_mm2
                );
                if let Some(sp) = s.spacing_mm {
                    assert!(sp >= cat.s_min_mm(s.diameter_mm) - 1e-9);
                    assert!(sp <= cat.s_max_mm(h) + 1e-9);
                }
            }
        }
    }

    // MATH-100: s_min is a clear distance + the bar diameter (EN 1992-1-1
    // §8.2.2(2)), with the 20 mm floor.
    #[test]
    fn bar_spacing_respects_the_ec2_clear_distance() {
        let cat = catalog().expect("catalogue");
        for phi in [10.0, 16.0, 20.0, 25.0] {
            let s = cat.s_min_mm(phi);
            let clear = s - phi;
            assert!(
                clear >= phi.max(cat.aggregate_mm + 5.0).max(20.0) - 1e-9,
                "phi {phi}: clear {clear} mm"
            );
        }
    }
}

// Property-based invariant (proptest dev-dependency): for arbitrary
// feasible requests an `Ok` selection must cover the demand and respect
// the spacing limits.
#[cfg(test)]
mod proptests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn ok_selection_covers_demand_and_respects_spacing(
            as_req in 50.0..120_000.0f64,
            width in 200.0..6_000.0f64,
            h in 150.0..2_000.0f64,
            cover in 20.0..75.0f64,
        ) {
            let cat = catalog().expect("catalogue parses");
            let Ok(sel) = cat.select_bars(as_req, width, h, cover, f64::INFINITY) else {
                return Ok(());
            };
            prop_assert!(sel.as_prov_mm2 >= as_req - 1e-9);
            if let Some(sp) = sel.spacing_mm {
                prop_assert!(sp >= cat.s_min_mm(sel.diameter_mm) - 1e-9);
                prop_assert!(sp <= cat.s_max_mm(h) + 1e-9);
            }
        }
    }
}
