//! Serviceability of the charpente workflow (M22.08, M22.10, M22.30):
//! deflection limits from the data pack (EN 1993-1-1 §7 and NF EN 1990
//! A1.4), pre-camber, floor natural frequency, and the visible sheeting
//! restraint condition recorded in the calculation notes.

use serde::Serialize;

use crate::Ec3Error;

/// Deflection-limit data pack (`crates/rdm-eurocode/data/deflection_limits.json`).
#[derive(Debug, Clone, serde::Deserialize)]
pub struct DeflectionLimitPack {
    /// Pack provenance.
    pub source_pack: String,
    /// Reviewer status (draft until a human signs it).
    pub reviewer: String,
    /// Review date.
    pub reviewed_on: String,
    /// Draft flag.
    pub draft_mode: bool,
    /// Family rows.
    pub limits: Vec<DeflectionLimitRow>,
    /// Floor-frequency screening limit (Hz).
    pub floor_frequency_limit_hz: f64,
    /// Floor-frequency source.
    pub floor_frequency_source: String,
}

/// One row of the deflection-limit data pack
/// (`crates/rdm-eurocode/data/deflection_limits.json`).
#[derive(Debug, Clone, serde::Deserialize)]
pub struct DeflectionLimitRow {
    /// Member family key (e.g. `panne`, `chevron`, `poutre_plancher`).
    pub family: String,
    /// Ratio denominator for the total deflection `delta_max`.
    pub limit_total: f64,
    /// Ratio denominator for the active (live) deflection `delta_w`.
    pub limit_live: f64,
    /// Normative source of the row.
    pub source: String,
}

/// Limit allowances for a span (M22.08: limits come from the pack only).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DeflectionCheck {
    /// Family the limits were read from.
    pub family: String,
    /// Allowed total deflection (m).
    pub allowance_total: f64,
    /// Allowed live-load deflection (m).
    pub allowance_live: f64,
    /// Computed total deflection (m).
    pub delta_total: f64,
    /// Computed live deflection (m).
    pub delta_live: f64,
    /// Utilizations `(total, live)`.
    pub utilization_total: f64,
    pub utilization_live: f64,
    /// Pre-camber to order (m; 0 when not requested).
    pub pre_camber: f64,
}

/// Verifies the deflections of one member against the pack row.
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] when the span or the pack ratios
/// are non-positive.
pub fn deflection_check(
    row: &DeflectionLimitRow,
    span: f64,
    delta_total: f64,
    delta_live: f64,
    pre_camber: f64,
) -> Result<DeflectionCheck, Ec3Error> {
    if span <= 0.0 || row.limit_total <= 0.0 || row.limit_live <= 0.0 {
        return Err(Ec3Error::CheckUnavailable(
            "deflection check needs a positive span and limits".to_owned(),
        ));
    }
    let allowance_total = span / row.limit_total;
    let allowance_live = span / row.limit_live;
    Ok(DeflectionCheck {
        family: row.family.clone(),
        allowance_total,
        allowance_live,
        delta_total,
        delta_live,
        utilization_total: delta_total / allowance_total,
        utilization_live: delta_live / allowance_live,
        pre_camber,
    })
}

/// Floor vibration (M22.10): the natural frequency of a simply supported
/// floor beam from the static deflection, `f = 18/sqrt(delta_mm)` with
/// `delta` in mm under the permanent + quasi-permanent load. The limit is
/// data-driven (`floor_frequency_limit_hz`, EN 1993-1-1 A.3 / SCI P354
/// screening value).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FloorFrequency {
    /// Static deflection under the relevant load (mm).
    pub delta_mm: f64,
    /// Natural frequency (Hz).
    pub f_hz: f64,
    /// Data-pack limit (Hz).
    pub limit_hz: f64,
    /// True when `f >= limit`.
    pub ok: bool,
}

/// Computes the floor frequency from the beam stiffness.
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] for non-positive inputs.
pub fn floor_frequency(
    w_load: f64,
    span: f64,
    e_i: f64,
    limit_hz: f64,
) -> Result<FloorFrequency, Ec3Error> {
    if w_load <= 0.0 || span <= 0.0 || e_i <= 0.0 {
        return Err(Ec3Error::CheckUnavailable(
            "floor frequency needs a positive load, span and stiffness".to_owned(),
        ));
    }
    // Simply supported beam under uniform load: delta = 5 w L^4 / (384 E I).
    let delta_m = 5.0 * w_load * span.powi(4) / (384.0 * e_i);
    let delta_mm = delta_m * 1e3;
    let f = 18.0 / delta_mm.sqrt();
    Ok(FloorFrequency {
        delta_mm,
        f_hz: f,
        limit_hz,
        ok: f >= limit_hz,
    })
}

/// Visible condition recorded in the calculation notes (M22.30): the
/// sheeting restrains the purlin compression flange, as assumed by the
/// stability checks.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SheetingRestraintCondition {
    /// Member family the condition applies to.
    pub family: String,
    /// Normative basis of the assumption.
    pub clause: String,
    /// Human-readable condition (FR).
    pub condition_fr: String,
    /// Continuous shear stiffness `S` provided by the sheeting (N/m).
    pub shear_stiffness: f64,
    /// Required stiffness per Annex BB.2.1 (BB.2) (N/m).
    pub required_stiffness: f64,
    /// True when the assumption holds.
    pub verified: bool,
}

/// Verifies the (BB.2) lateral-restraint condition of the sheeting:
/// `S >= (EIw pi^2/L^2 + GIt + EIz pi^2/L^2 0.25 h^2) 70/h^2`.
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] for non-positive inputs.
pub fn sheeting_restraint(
    family: &str,
    e_iw: f64,
    g_it: f64,
    e_iz: f64,
    h: f64,
    length: f64,
    s_provided: f64,
) -> Result<SheetingRestraintCondition, Ec3Error> {
    if h <= 0.0 || length <= 0.0 || e_iz <= 0.0 {
        return Err(Ec3Error::CheckUnavailable(
            "sheeting restraint needs positive depth, length and stiffness".to_owned(),
        ));
    }
    let pi2 = std::f64::consts::PI * std::f64::consts::PI;
    let required =
        (e_iw * pi2 / (length * length) + g_it + e_iz * pi2 / (length * length) * 0.25 * h * h)
            * 70.0
            / (h * h);
    Ok(SheetingRestraintCondition {
        family: family.to_owned(),
        clause: "NF EN 1993-1-1:2005 Annexe BB.2.1 (BB.2)".to_owned(),
        condition_fr: "La tôle nervurée est supposée empêcher le déversement de la semelle \
            comprimée de la panne ; l'hypothèse est vérifiée par le (BB.2) tant que la \
            fixation n'est pas espacée d'une nervure sur deux."
            .to_owned(),
        shear_stiffness: s_provided,
        required_stiffness: required,
        verified: s_provided >= required,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::{assert_abs_diff_eq, assert_relative_eq};

    fn load_pack() -> DeflectionLimitPack {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/deflection_limits.json");
        serde_json::from_str(&std::fs::read_to_string(path).expect("pack")).expect("pack")
    }

    #[test]
    fn deflection_limits_come_from_the_pack() {
        let pack = load_pack();
        assert!(
            pack.limits.len() >= 4,
            "the pack must cover the charpente families"
        );
        assert!(pack.draft_mode);
        assert!(pack.floor_frequency_limit_hz >= 3.0);
        let panne = pack
            .limits
            .iter()
            .find(|r| r.family == "panne")
            .expect("panne row");
        let check = deflection_check(panne, 6.0, 0.020, 0.015, 0.0).expect("check");
        assert_relative_eq!(
            check.allowance_total,
            6.0 / panne.limit_total,
            epsilon = 1e-12
        );
        assert!(check.utilization_total > 0.0 && check.utilization_total < 1.0);
        assert_abs_diff_eq!(check.pre_camber, 0.0, epsilon = 1e-15);
        // Every row carries its normative source.
        for row in &pack.limits {
            assert!(!row.source.is_empty(), "{} needs a source", row.family);
        }
    }

    #[test]
    fn floor_frequency_matches_the_closed_form() {
        // IPE 300 floor beam, span 6 m, load 5 kN/m:
        // delta = 5 w L^4/(384 E I) and f = 18/sqrt(delta_mm).
        let props = crate::profile_catalog()
            .properties("IPE 300")
            .expect("IPE 300");
        let e_i = 210e9 * props.iy;
        let floor = floor_frequency(5e3, 6.0, e_i, 3.0).expect("frequency");
        let delta = 5.0 * 5e3 * 1296.0 / (384.0 * e_i) * 1e3;
        assert_relative_eq!(floor.delta_mm, delta, max_relative = 2e-6);
        assert_relative_eq!(floor.f_hz, 18.0 / delta.sqrt(), max_relative = 2e-6);
        assert!(floor.ok);
        // A heavier load lowers the frequency below the limit.
        let heavy = floor_frequency(30e3, 8.0, e_i, 3.0).expect("frequency");
        assert!(!heavy.ok);
    }

    #[test]
    fn sheeting_restraint_condition_is_visible_and_flagged() {
        let props = crate::profile_catalog()
            .properties("IPE 200")
            .expect("IPE 200");
        let cond = sheeting_restraint(
            "panne",
            210e9 * props.iw.expect("iw"),
            81e9 * props.it,
            210e9 * props.iz,
            props.h.expect("h"),
            6.0,
            2e7,
        )
        .expect("restraint");
        assert!(cond.verified);
        assert!(cond.condition_fr.contains("tôle"));
        assert_ne!(cond.clause, "");
        // A negligible stiffness fails the (BB.2) requirement.
        let weak = sheeting_restraint(
            "panne",
            210e9 * props.iw.expect("iw"),
            81e9 * props.it,
            210e9 * props.iz,
            props.h.expect("h"),
            6.0,
            1.0,
        )
        .expect("restraint");
        assert!(!weak.verified);
    }
}
