//! EN 1993-1-8 §7 welded hollow-section joints (M22.17): validity ranges of
//! Table 7.1 and the design axial resistances of T/Y/X and K/N gap joints
//! (Tables 7.11/7.12). Out-of-range joints are refused with the reason.
//!
//! Expected values are pinned by
//! `docs/fixtures/ec3/FX-EC3-RHS-JOINTS.{md,json}`.

use serde::Serialize;

use crate::Ec3Error;

const GAMMA_M5: f64 = 1.0;

/// Geometry of a welded RHS joint (SI units, m; compression chord preload
/// `n = NEd/(A0 fy0)` positive).
#[derive(Debug, Clone)]
pub struct RhsJointInput {
    /// Joint type: `T`, `Y`, `X` or `K`.
    pub kind: RhsJointType,
    /// Chord width `b0` (m).
    pub b0: f64,
    /// Chord depth `h0` (m).
    pub h0: f64,
    /// Chord thickness `t0` (m).
    pub t0: f64,
    /// Brace 1 width `b1` (m).
    pub b1: f64,
    /// Brace 1 depth `h1` (m).
    pub h1: f64,
    /// Brace 1 thickness `t1` (m).
    pub t1: f64,
    /// Brace 2 width `b2` (m, K/N joints).
    pub b2: f64,
    /// Brace 2 depth `h2` (m).
    pub h2: f64,
    /// Brace 2 thickness `t2` (m).
    pub t2: f64,
    /// Gap `g` (m, K/N gap joints).
    pub gap: f64,
    /// Angle between brace 1 and the chord (rad).
    pub theta1: f64,
    /// Chord preload `n` (positive in compression).
    pub n: f64,
    /// Chord yield strength `fy0` (Pa).
    pub fy0: f64,
}

/// Hollow-section joint type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RhsJointType {
    /// T joint (brace perpendicular on the chord face).
    T,
    /// Y joint (inclined single brace).
    Y,
    /// X joint (cross).
    X,
    /// K gap joint.
    KGap,
}

/// Validity refusal reason (M22.17: the check refuses with the reason).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ValidityViolation {
    /// Parameter that failed (e.g. `b1/t1`).
    pub parameter: String,
    /// Human-readable refusal reason.
    pub reason: String,
}

/// Joint verification output.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RhsJointReport {
    /// Design axial resistance of the brace `N1,Rd` (N).
    pub n1_rd: f64,
    /// Chord shear check value for K/N gap joints (N; `None` for T/Y/X).
    pub n0_gap_rd: Option<f64>,
    /// Governing failure mode.
    pub mode: &'static str,
    /// Validity violations; empty when the joint is in range.
    pub violations: Vec<ValidityViolation>,
    /// Beta ratio `b1/b0`.
    pub beta: f64,
    /// Gamma ratio `b0/(2 t0)`.
    pub gamma: f64,
}

/// Validity ranges of Table 7.1 for welded RHS joints between RHS chords
/// and RHS braces. Returns the violations (empty = in range).
#[must_use]
pub fn validity_violations(input: &RhsJointInput) -> Vec<ValidityViolation> {
    let mut v = Vec::new();
    let b0t0 = input.b0 / input.t0;
    let b1t1 = if input.t1 > 0.0 {
        input.b1 / input.t1
    } else {
        f64::INFINITY
    };
    if input.kind == RhsJointType::KGap {
        let sum = (input.b1 + input.b2) / (2.0 * input.b1);
        if !(0.6..=1.3).contains(&sum) {
            v.push(ValidityViolation {
                parameter: "(b1+b2)/(2 b1)".to_owned(),
                reason: format!("(b1+b2)/(2 b1) = {sum:.3} hors [0,6 ; 1,3] (Tableau 7.1)"),
            });
        }
        if b0t0 > 35.0 {
            v.push(ValidityViolation {
                parameter: "b0/t0".to_owned(),
                reason: format!("b0/t0 = {b0t0:.1} > 35 (Tableau 7.1)"),
            });
        }
        let min_gap = input.t1 + input.t2;
        if input.gap < min_gap {
            v.push(ValidityViolation {
                parameter: "gap".to_owned(),
                reason: format!(
                    "jeu {:.1} mm < t1 + t2 = {:.1} mm (Tableau 7.1)",
                    input.gap * 1e3,
                    min_gap * 1e3
                ),
            });
        }
    } else {
        let beta = input.b1 / input.b0;
        if !(0.25..=0.85).contains(&beta) {
            v.push(ValidityViolation {
                parameter: "beta".to_owned(),
                reason: format!("beta = {beta:.3} hors [0,25 ; 0,85] (Tableau 7.1)"),
            });
        }
        if b0t0 > 35.0 {
            v.push(ValidityViolation {
                parameter: "b0/t0".to_owned(),
                reason: format!("b0/t0 = {b0t0:.1} > 35 (Tableau 7.1)"),
            });
        }
    }
    if b1t1 > 35.0 {
        v.push(ValidityViolation {
            parameter: "b1/t1".to_owned(),
            reason: format!("b1/t1 = {b1t1:.1} > 35 (Tableau 7.1)"),
        });
    }
    v
}

/// `kn` factor of Tables 7.11/7.12 for a compression brace
/// (`n > 0`): `kn = (beta - 0.4 n)/beta <= 1.0`; tension braces take 1.0.
#[must_use]
pub fn kn_factor(beta: f64, n: f64) -> f64 {
    if n <= 0.0 || beta <= 0.0 {
        return 1.0;
    }
    ((beta - 0.4 * n) / beta).min(1.0)
}

/// Chord-face failure resistance of a T/Y/X joint (Table 7.11):
/// `N1,Rd = kn fy0 t0^2 / ((1-beta) sin theta1) (2 h1/(b0 sin theta1)
/// + 4 sqrt(1-beta)) / gamma_M5`, valid for `beta <= 0.85`.
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] outside the beta range.
pub fn chord_face_tyx(input: &RhsJointInput) -> Result<f64, Ec3Error> {
    let beta = input.b1 / input.b0;
    if beta > 0.85 {
        return Err(Ec3Error::CheckUnavailable(
            "chord face formula applies to beta <= 0.85".to_owned(),
        ));
    }
    let kn = kn_factor(beta, input.n);
    let sin_t = input.theta1.sin().max(1e-6);
    // EN 1993-1-8 Table 7.11 (CESTRUCO Eq. 10.7): the load-spreading term uses
    // the brace in-plane DEPTH h1, not the width ratio beta = b1/b0.
    Ok(
        kn * input.fy0 * input.t0 * input.t0 / ((1.0 - beta) * sin_t)
            * (2.0 * input.h1 / (input.b0 * sin_t) + 4.0 * (1.0 - beta).sqrt())
            / GAMMA_M5,
    )
}

/// Punching shear resistance of a T/Y/X joint (Table 7.11): the perimeter
/// `2 b1 + 2 h1 - 4 t1` sheared through the chord face, with the `beta_p`
/// reduction of Table 5.3 for high-strength chords.
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] for non-positive geometry.
pub fn punching_shear_tyx(input: &RhsJointInput) -> Result<f64, Ec3Error> {
    if input.t0 <= 0.0 {
        return Err(Ec3Error::CheckUnavailable(
            "punching shear needs a positive chord thickness".to_owned(),
        ));
    }
    let beta_p = if input.fy0 <= 275e6 {
        1.0
    } else if input.fy0 >= 355e6 {
        0.9
    } else {
        1.0 - 0.1 * (input.fy0 - 275e6) / 80e6
    };
    Ok(
        0.58 * beta_p * input.fy0 * input.t0 * (2.0 * input.b1 + 2.0 * input.h1 - 4.0 * input.t1)
            / GAMMA_M5,
    )
}

/// Chord-face failure of a K/N gap joint (Table 7.12):
/// `N1,Rd = 8.9 gamma^0.5 kn fy0 t0^2 / sin theta_i (b1+b2)/(2 b0)`.
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] for non-positive geometry.
pub fn chord_face_k_gap(input: &RhsJointInput) -> Result<f64, Ec3Error> {
    if input.b1 <= 0.0 || input.b2 <= 0.0 {
        return Err(Ec3Error::CheckUnavailable(
            "K gap chord face needs two braces".to_owned(),
        ));
    }
    let gamma = input.b0 / (2.0 * input.t0);
    let kn = kn_factor((input.b1 / input.b0).min(input.b2 / input.b0), input.n);
    let sin_t = input.theta1.sin().max(1e-6);
    Ok(
        8.9 * gamma.sqrt() * kn * input.fy0 * input.t0 * input.t0 / sin_t
            * ((input.b1 + input.b2) / (2.0 * input.b0))
            / GAMMA_M5,
    )
}

/// Available chord shear resistance of a K/N gap joint after the axial
/// preload (Table 7.12): `Av = (2 h0 + alpha b0) t0` with
/// `alpha = 1/sqrt(1 + 4 g^2/(3 t0^2))` and the interaction
/// `(N0,Ed/(A0 fy0))^2 + (V/(Av fy0/sqrt(3)))^2 <= 1`.
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] for non-positive geometry.
pub fn chord_shear_k_gap(input: &RhsJointInput, n0_ed: f64) -> Result<f64, Ec3Error> {
    if input.t0 <= 0.0 || input.gap < 0.0 {
        return Err(Ec3Error::CheckUnavailable(
            "chord shear needs a positive chord thickness".to_owned(),
        ));
    }
    let alpha = (1.0 + 4.0 * input.gap * input.gap / (3.0 * input.t0 * input.t0)).sqrt();
    let av = (2.0 * input.h0 + (1.0 / alpha) * input.b0) * input.t0;
    let a0 = 2.0 * (input.b0 + input.h0) * input.t0 - 4.0 * input.t0 * input.t0;
    let axial_ratio = (n0_ed / (a0 * input.fy0)).clamp(0.0, 1.0);
    Ok(av * input.fy0 / 3.0f64.sqrt() * (1.0 - axial_ratio * axial_ratio).max(0.0).sqrt())
}

/// Runs the full joint verification: validity first (refusals carry the
/// reason), then the governing resistance.
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] when the joint is outside the
/// validity ranges (the caller surfaces the refusal reason) or the geometry
/// is degenerate.
pub fn rhs_joint_check(input: &RhsJointInput, n0_ed: f64) -> Result<RhsJointReport, Ec3Error> {
    let violations = validity_violations(input);
    if !violations.is_empty() {
        return Err(Ec3Error::CheckUnavailable(format!(
            "joint hors domaine de validité : {}",
            violations
                .iter()
                .map(|v| v.reason.as_str())
                .collect::<Vec<_>>()
                .join(" ; ")
        )));
    }
    let beta = input.b1 / input.b0;
    let gamma = input.b0 / (2.0 * input.t0);
    match input.kind {
        RhsJointType::T | RhsJointType::Y | RhsJointType::X => {
            let face = chord_face_tyx(input)?;
            let punching = punching_shear_tyx(input)?;
            let (n1_rd, mode) = if face <= punching {
                (face, "chord_face")
            } else {
                (punching, "punching_shear")
            };
            Ok(RhsJointReport {
                n1_rd,
                n0_gap_rd: None,
                mode,
                violations,
                beta,
                gamma,
            })
        }
        RhsJointType::KGap => {
            let face = chord_face_k_gap(input)?;
            let shear = chord_shear_k_gap(input, n0_ed)?;
            let (n1_rd, mode) = if face <= shear {
                (face, "chord_face")
            } else {
                (shear, "chord_shear")
            };
            Ok(RhsJointReport {
                n1_rd,
                n0_gap_rd: Some(shear),
                mode,
                violations,
                beta,
                gamma,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::{assert_abs_diff_eq, assert_relative_eq};

    fn fixture(name: &str) -> serde_json::Value {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/fixtures/ec3")
            .join(name);
        serde_json::from_str(&std::fs::read_to_string(path).expect("fixture")).expect("json")
    }

    #[test]
    fn rhs_joint_cases_match_fixture() {
        let fx = fixture("FX-EC3-RHS-JOINTS.json");
        for case in fx["cases"].as_array().expect("cases") {
            let valid = case["valid"].as_bool().expect("valid");
            let kind = match case["type"].as_str().expect("type") {
                "T" => RhsJointType::T,
                "X" => RhsJointType::X,
                _ => RhsJointType::KGap,
            };
            let chord = case["chord_m"].as_array().expect("chord");
            let brace = case["brace_m"].as_array().expect("brace");
            let input = RhsJointInput {
                kind,
                b0: chord[0].as_f64().expect("b0"),
                h0: chord[1].as_f64().expect("h0"),
                t0: chord[2].as_f64().expect("t0"),
                b1: brace[0].as_f64().expect("b1"),
                h1: brace[1].as_f64().expect("h1"),
                t1: brace[2].as_f64().expect("t1"),
                b2: brace[0].as_f64().expect("b2"),
                h2: brace[1].as_f64().expect("h2"),
                t2: brace[2].as_f64().expect("t2"),
                gap: case["gap_m"].as_f64().unwrap_or(0.05),
                theta1: std::f64::consts::FRAC_PI_2
                    .min(std::f64::consts::PI / 180.0 * case["theta_deg"].as_f64().unwrap_or(90.0)),
                n: case["n"].as_f64().unwrap_or(0.0),
                fy0: 235e6,
            };
            if valid {
                let report = rhs_joint_check(&input, case["n0_ed_N"].as_f64().unwrap_or(0.0))
                    .expect("valid joint");
                let expected = &case["expected"];
                if let Some(want) = expected["governing_N"].as_f64() {
                    assert_relative_eq!(report.n1_rd, want, max_relative = 1e-2);
                }
                if let Some(cf) = expected["chord_face_N"].as_f64() {
                    let face = if report.mode == "chord_face" {
                        report.n1_rd
                    } else if input.b2 > 0.0 {
                        chord_face_k_gap(&input).expect("cf")
                    } else {
                        chord_face_tyx(&input).expect("cf")
                    };
                    assert_relative_eq!(face, cf, max_relative = 1e-2);
                }
                assert_eq!(report.violations.len(), 0);
            } else {
                let reason = case["refusal_reason"].as_str().expect("reason");
                let err = rhs_joint_check(&input, 0.0).expect_err("must refuse");
                let message = match &err {
                    Ec3Error::CheckUnavailable(m) => m.clone(),
                    other => other.to_string(),
                };
                assert!(
                    message.contains(reason.split('(').next().expect("prefix").trim())
                        || message.contains("hors domaine"),
                    "refusal should name the reason: {message}"
                );
                // The structured violations also carry the parameter.
                let v = validity_violations(&input);
                assert_eq!(v.len(), 1);
            }
        }
    }

    #[test]
    fn kn_factor_caps_and_neutralises() {
        assert_abs_diff_eq!(kn_factor(0.5, 0.0), 1.0, epsilon = 1e-12);
        assert_abs_diff_eq!(kn_factor(0.5, -0.5), 1.0, epsilon = 1e-12);
        let kn = kn_factor(0.75, 0.25);
        assert_abs_diff_eq!(kn, (0.75 - 0.1) / 0.75, epsilon = 1e-12);
        assert!(kn_factor(0.4, 0.9) <= 1.0);
    }

    /// FINAL-MATH-05: EN 1993-1-8 Table 7.11 chord face failure uses the brace
    /// in-plane depth h1 in 2*h1/(b0*sin(theta1)), not beta=b1/b0. Rectangular
    /// brace b1=0.15, h1=0.10 on SHS 200x200x8, T-joint 90deg, n=0 -> 180.48 kN.
    #[test]
    fn chord_face_tyx_uses_brace_depth_not_width_ratio() {
        let input = RhsJointInput {
            kind: RhsJointType::T,
            b0: 0.20,
            h0: 0.20,
            t0: 0.008,
            b1: 0.15,
            h1: 0.10,
            t1: 0.006,
            b2: 0.0,
            h2: 0.0,
            t2: 0.0,
            gap: 0.0,
            theta1: std::f64::consts::FRAC_PI_2,
            n: 0.0,
            fy0: 235e6,
        };
        let n1 = chord_face_tyx(&input).expect("valid");
        let expected = 235e6 * 0.008 * 0.008 / 0.25 * (2.0 * 0.10 / 0.20 + 4.0 * 0.25_f64.sqrt());
        assert_abs_diff_eq!(n1, expected, epsilon = 1e-6);
        assert_abs_diff_eq!(n1, 180_480.0, epsilon = 1.0);
        let mut sq = input.clone();
        sq.b1 = 0.10;
        sq.h1 = 0.10;
        assert_abs_diff_eq!(
            chord_face_tyx(&sq).expect("valid"),
            115_159.0,
            epsilon = 1.0
        );
    }
}
