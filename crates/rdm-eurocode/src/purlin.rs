//! Selection of cold-formed Z/C purlins and side rails from manufacturer
//! load tables (M22.29). The pack carries the published span / capacity
//! table — the code interpolates it, it never invents a resistance.
//!
//! Expected values are pinned by
//! `docs/fixtures/manuf/FX-MANUF-PURLIN.{md,json}` (Steelway SBS table).

use serde::Serialize;

use crate::Ec3Error;

/// One section of the manufacturer pack.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct PurlinSection {
    /// Manufacturer designation (e.g. `09Z10`).
    pub designation: String,
    /// Mass per metre (kg/m).
    pub mass_kg_m: f64,
    /// Unbraced lengths `Lu` (m) of the table columns.
    pub unbraced_lengths_m: Vec<f64>,
    /// Factored moment resistances `Mr` (N·m) at each `Lu`.
    pub mr_nm: Vec<f64>,
    /// Allowable uniformly distributed load `w` (N/m) per `Lu`
    /// (`w = 8 Mr / L^2`, isostatic span).
    pub w_allow_n_per_m: Vec<f64>,
}

/// Manufacturer purlin pack (`crates/rdm-eurocode/data/manuf_purlin_pack.json`).
#[derive(Debug, Clone, serde::Deserialize)]
pub struct PurlinPack {
    /// Source of the table (manufacturer + document).
    pub source: String,
    /// Reviewer status (draft until a human signs it).
    pub reviewer: String,
    /// Review date.
    pub reviewed_on: String,
    /// Draft mode flag (ROADMAP §5).
    pub draft_mode: bool,
    /// Sections of the pack.
    pub sections: Vec<PurlinSection>,
}

/// Linear interpolation of `y` at `x` on a strictly monotone grid.
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] when the grid is degenerate or
/// `x` is out of range.
pub fn interpolate(xs: &[f64], ys: &[f64], x: f64) -> Result<f64, Ec3Error> {
    if xs.len() < 2 || xs.len() != ys.len() {
        return Err(Ec3Error::CheckUnavailable(
            "the table needs at least two aligned columns".to_owned(),
        ));
    }
    if x < xs[0] || x > xs[xs.len() - 1] {
        return Err(Ec3Error::CheckUnavailable(
            "interpolation outside the tabulated range is refused".to_owned(),
        ));
    }
    for (xs_pair, ys_pair) in xs.windows(2).zip(ys.windows(2)) {
        if x >= xs_pair[0] && x <= xs_pair[1] {
            let t = (x - xs_pair[0]) / (xs_pair[1] - xs_pair[0]);
            return Ok(ys_pair[0] + t * (ys_pair[1] - ys_pair[0]));
        }
    }
    Err(Ec3Error::CheckUnavailable(
        "the grid is not strictly monotone".to_owned(),
    ))
}

/// Selection output.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PurlinSelection {
    /// Selected designation.
    pub designation: String,
    /// Interpolated moment resistance at the demand unbraced length (N·m).
    pub mr_nm: f64,
    /// Interpolated allowable load at the demand span (N/m).
    pub w_allow_n_per_m: f64,
    /// Utilization of the applied load.
    pub utilization: f64,
    /// Mass per metre (kg/m).
    pub mass_kg_m: f64,
    /// True while the pack is unsigned (results labelled "brouillon").
    pub draft: bool,
}

/// Selects the lightest pack section that carries `w_ed` over `span` with
/// an unbraced compression flange of `lu`.
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] when the pack has no usable
/// section or the demand falls outside every tabulated range.
pub fn select_purlin(
    pack: &PurlinPack,
    w_ed: f64,
    span: f64,
    lu: f64,
) -> Result<PurlinSelection, Ec3Error> {
    if w_ed <= 0.0 || span <= 0.0 {
        return Err(Ec3Error::CheckUnavailable(
            "purlin selection needs a positive load and span".to_owned(),
        ));
    }
    let mut best: Option<(&PurlinSection, f64, f64)> = None;
    for section in &pack.sections {
        if section.unbraced_lengths_m.len() != section.mr_nm.len()
            || section.unbraced_lengths_m.len() != section.w_allow_n_per_m.len()
        {
            continue;
        }
        let mr = interpolate(&section.unbraced_lengths_m, &section.mr_nm, lu)?;
        let w_allow = interpolate(&section.unbraced_lengths_m, &section.w_allow_n_per_m, span)?;
        // The load demand must satisfy both the moment capacity and the
        // published load table at the actual span.
        let moment_demand = w_ed * span * span / 8.0;
        if mr >= moment_demand && w_allow >= w_ed {
            let _utilization = (w_ed / w_allow).max(moment_demand / mr);
            let better = best
                .is_none_or(|(b, _, _)| section.mass_kg_m < b.mass_kg_m);
            if better {
                best = Some((section, mr, w_allow));
            }
        }
    }
    let (section, mr, w_allow) = best.ok_or_else(|| {
        Ec3Error::CheckUnavailable(
            "no pack section carries the demand: enlarge the pack or the section".to_owned(),
        )
    })?;
    Ok(PurlinSelection {
        designation: section.designation.clone(),
        mr_nm: mr,
        w_allow_n_per_m: w_allow,
        utilization: w_ed / w_allow,
        mass_kg_m: section.mass_kg_m,
        draft: pack.draft_mode,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::{assert_abs_diff_eq, assert_relative_eq};

    fn fixture(name: &str) -> serde_json::Value {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/fixtures/manuf")
            .join(name);
        serde_json::from_str(&std::fs::read_to_string(path).expect("fixture")).expect("json")
    }

    fn load_pack() -> PurlinPack {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/manuf_purlin_pack.json");
        serde_json::from_str(&std::fs::read_to_string(path).expect("pack")).expect("pack")
    }

    #[test]
    fn interpolation_matches_the_fixture() {
        let fx = fixture("FX-MANUF-PURLIN.json");
        let expected = &fx["expected_interpolation"];
        let pack = load_pack();
        let s09 = pack
            .sections
            .iter()
            .find(|s| s.designation == "09Z10")
            .expect("09Z10");
        let mr = interpolate(
            &s09.unbraced_lengths_m,
            &s09.mr_nm,
            expected["lu_query_m"].as_f64().expect("x"),
        )
        .expect("interp");
        assert_relative_eq!(
            mr,
            expected["mr_interpolated_kNm"].as_f64().expect("mr") * 1e3,
            max_relative = 2e-5
        );
        let w = interpolate(
            &s09.unbraced_lengths_m,
            &s09.w_allow_n_per_m,
            expected["lu_query_m"].as_f64().expect("x"),
        )
        .expect("interp");
        assert_relative_eq!(
            w,
            expected["w_allow_kN_per_m"].as_f64().expect("w") * 1e3,
            max_relative = 2e-5
        );
    }

    #[test]
    fn selection_picks_the_lightest_sufficient_section() {
        let pack = load_pack();
        // Demand: 0.8 kN/m over a 4.5 m span with a 2.5 m unbraced length.
        let sel = select_purlin(&pack, 0.8e3, 4.5, 2.5).expect("selection");
        assert!(sel.utilization <= 1.0, "the selection must carry the load");
        assert!(sel.draft, "the pack is unsigned -> brouillon labelling");
        // A heavier demand needs a heavier section than the light one.
        let heavy = select_purlin(&pack, 1.6e3, 5.0, 3.0).expect("selection");
        assert!(heavy.mass_kg_m >= sel.mass_kg_m);
        // Out-of-range interpolation is refused, never extrapolated.
        let err = select_purlin(&pack, 1.0e3, 30.0, 2.0).expect_err("refused");
        assert!(matches!(err, Ec3Error::CheckUnavailable(_)));
    }

    #[test]
    fn pack_carries_provenance() {
        let pack = load_pack();
        assert_ne!(pack.source, "");
        assert_ne!(pack.reviewer, "");
        assert_ne!(pack.reviewed_on, "");
        assert!(pack.draft_mode);
    }

    #[test]
    fn interpolate_is_strict() {
        let xs = [1.0, 2.0, 3.0];
        let ys = [10.0, 20.0, 30.0];
        assert_abs_diff_eq!(
            interpolate(&xs, &ys, 1.5).expect("ok"),
            15.0,
            epsilon = 1e-12
        );
        assert!(interpolate(&xs, &ys, 3.5).is_err());
        assert!(interpolate(&[1.0], &[1.0], 1.0).is_err());
    }
}
