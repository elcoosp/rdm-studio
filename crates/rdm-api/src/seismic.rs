//! Seismic domain (M18.02): EN 1998-1 elastic spectrum ordinals and the
//! SRSS / CQC modal combination report (M14.0). Extracted from
//! `bindings/rdm-wasm/src/lib.rs`.

use serde::Serialize;

use crate::support::{ApiFault, ApiResult};

/// Parses `A`..`E` into a [`rdm_solver::GroundType`].
#[must_use]
pub fn parse_ground_type(ground: &str) -> rdm_solver::GroundType {
    match ground {
        "A" => rdm_solver::GroundType::A,
        "B" => rdm_solver::GroundType::B,
        "C" => rdm_solver::GroundType::C,
        "D" => rdm_solver::GroundType::D,
        _ => rdm_solver::GroundType::E,
    }
}

/// Parses `Type1`/`Type2` into a [`rdm_solver::SpectrumType`].
#[must_use]
pub fn parse_spectrum_kind(spectrum: &str) -> rdm_solver::SpectrumType {
    match spectrum {
        "Type1" | "type1" => rdm_solver::SpectrumType::Type1,
        _ => rdm_solver::SpectrumType::Type2,
    }
}

/// Pure helper behind the spectrum endpoint (native-testable).
///
/// # Errors
///
/// Returns a message string on malformed payloads.
pub fn seismic_spectrum_ordinals(
    ag_g: f64,
    ground: &str,
    spectrum: &str,
    periods_json: &str,
) -> Result<Vec<f64>, String> {
    let ground_type = parse_ground_type(ground);
    let kind = parse_spectrum_kind(spectrum);
    let periods: Vec<f64> =
        serde_json::from_str(periods_json).map_err(|e| format!("bad periods: {e}"))?;
    Ok(periods
        .iter()
        .map(|t| rdm_solver::elastic_spectrum(*t, ag_g, ground_type, kind))
        .collect())
}

/// v1.9.0: EN 1998-1 elastic spectrum sampled on the given periods (s).
///
/// # Errors
///
/// Returns an [`ApiFault`] on malformed payloads.
pub fn seismic_spectrum(
    ag_g: f64,
    ground: &str,
    spectrum: &str,
    periods_json: &str,
) -> ApiResult<Vec<f64>> {
    seismic_spectrum_ordinals(ag_g, ground, spectrum, periods_json).map_err(ApiFault::invalid_model)
}

/// Serializable per-mode seismic contribution (M14.0).
#[derive(Debug, Clone, Serialize)]
pub struct SeismicModeContributionDto {
    /// 1-based mode index.
    pub mode_index: usize,
    /// Natural frequency (Hz).
    pub frequency_hz: f64,
    /// Natural period (s).
    pub period_s: f64,
    /// Effective modal mass ratio of the requested direction (fraction).
    pub mass_ratio: f64,
    /// Spectral ordinate `Se(T)` (× g) on the §3.2.2.2 elastic spectrum.
    pub spectral_g: f64,
}

/// SRSS / CQC combined seismic modal report (M14.0: the Der Kiureghian
/// `ρij` correlation of `combine_cqc` is exposed to the Step 4 studio).
#[derive(Debug, Clone, Serialize)]
pub struct SeismicCombineReportDto {
    /// Combination method (`srss` | `cqc`).
    pub method: String,
    /// Ground type letter (`A`..`E`).
    pub ground: String,
    /// Spectrum kind (`Type1` | `Type2`).
    pub spectrum: String,
    /// Peak ground acceleration (× g).
    pub ag_g: f64,
    /// Excitation direction (`X` | `Y` | `Z`).
    pub direction: String,
    /// Per-mode spectral contributions.
    pub modes: Vec<SeismicModeContributionDto>,
    /// Combined response (× g).
    pub combined_g: f64,
    /// Cumulative effective modal mass ratio of the taken modes.
    pub cumulative_mass_ratio: f64,
}

/// Pure helper behind the modal-combination endpoint (native-testable):
/// runs the modal analysis, attaches the §3.2.2.2 spectral ordinate of
/// every mode and combines the responses with SRSS or CQC.
///
/// # Errors
///
/// Returns a message string on malformed payloads or solve failures.
pub fn seismic_modal_combine_structure(
    project_json: &str,
    ag_g: f64,
    ground: &str,
    spectrum: &str,
    method: &str,
    direction: &str,
) -> Result<SeismicCombineReportDto, String> {
    let project: rdm_model::ProjectFile =
        serde_json::from_str(project_json).map_err(|e| format!("malformed .rdm payload: {e}"))?;
    let mut structure = project.structure;
    crate::support::resolve_properties(&mut structure);
    let ground_type = parse_ground_type(ground);
    let kind = parse_spectrum_kind(spectrum);
    let direction_index = match direction {
        "X" => 0usize,
        "Y" => 1,
        _ => 2,
    };
    let report = rdm_solver::modal_analysis(&structure, 6).map_err(|e| e.to_string())?;
    let responses: Vec<rdm_solver::ModalResponse> = report
        .modes
        .iter()
        .map(|m| {
            let period_s = if m.frequency_hz > 1e-9 {
                1.0 / m.frequency_hz
            } else {
                0.0
            };
            let spectral_g = rdm_solver::elastic_spectrum(period_s, ag_g, ground_type, kind);
            rdm_solver::ModalResponse {
                mode_index: m.mode_index,
                frequency_hz: m.frequency_hz,
                mass_ratio: m.effective_mass_ratios[direction_index],
                spectral_g,
            }
        })
        .collect();
    let combined_g = match method {
        "cqc" => rdm_solver::combine_cqc(&responses),
        _ => rdm_solver::combine_srss(&responses),
    };
    let modes = responses
        .iter()
        .map(|r| SeismicModeContributionDto {
            mode_index: r.mode_index,
            frequency_hz: r.frequency_hz,
            period_s: if r.frequency_hz > 1e-9 {
                1.0 / r.frequency_hz
            } else {
                0.0
            },
            mass_ratio: r.mass_ratio,
            spectral_g: r.spectral_g,
        })
        .collect();
    Ok(SeismicCombineReportDto {
        method: if method == "cqc" {
            "cqc".to_owned()
        } else {
            "srss".to_owned()
        },
        ground: ground.to_owned(),
        spectrum: if kind == rdm_solver::SpectrumType::Type1 {
            "Type1".to_owned()
        } else {
            "Type2".to_owned()
        },
        ag_g,
        direction: direction.to_owned(),
        modes,
        combined_g,
        cumulative_mass_ratio: rdm_solver::cumulative_mass_ratio(&responses),
    })
}

/// M14.0: SRSS / CQC modal combination of the seismic response — the
/// `cqc` method applies the Der Kiureghian `ρij` correlation so closely
/// spaced modes no longer cancel (EN 1998-1 §B.1).
///
/// # Errors
///
/// Returns an [`ApiFault`] on malformed payloads.
pub fn seismic_modal_combine(
    project_json: &str,
    ag_g: f64,
    ground: &str,
    spectrum: &str,
    method: &str,
    direction: &str,
) -> ApiResult<SeismicCombineReportDto> {
    seismic_modal_combine_structure(project_json, ag_g, ground, spectrum, method, direction)
        .map_err(|message| ApiFault::new("invalid_payload", message))
}
#[cfg(test)]
mod seismic_combine_tests {
    use super::*;
    use rdm_model::Structure;
    use rdm_model::Support;

    /// Two parallel simply-supported spans (4.0 m and 4.78 m, two elements
    /// each) — their first vertical modes are closely spaced (β ≈ 0.7,
    /// ρ ≈ 0.071), so the CQC correlation must lift the combined response
    /// measurably above SRSS while the pair stays tractable for the
    /// deflated inverse iteration. Midspan nodes carry free `Uz` DOFs so
    /// the vertical modes hold real effective modal mass.
    fn parallel_spans_project() -> String {
        let mut s = Structure::default();
        s.nodes.push(rdm_model::Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(rdm_model::Node::new(2, 2.0, 0.0, 0.0));
        s.nodes.push(rdm_model::Node::new(3, 4.0, 0.0, 0.0));
        s.nodes.push(rdm_model::Node::new(4, 0.0, 1.0, 0.0));
        s.nodes.push(rdm_model::Node::new(5, 2.39, 1.0, 0.0));
        s.nodes.push(rdm_model::Node::new(6, 4.78, 1.0, 0.0));
        s.beams
            .push(rdm_model::Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s.beams
            .push(rdm_model::Beam::frame(2, 2, 3, "IPE 200", "S235JR"));
        s.beams
            .push(rdm_model::Beam::frame(3, 4, 5, "IPE 200", "S235JR"));
        s.beams
            .push(rdm_model::Beam::frame(4, 5, 6, "IPE 200", "S235JR"));
        // Pin (+ torsion lock) at the first end, roller (Ux released) at the
        // other; midspan nodes stay fully free so Uz carries modal mass.
        for (node_id, pinned) in [(1u32, true), (3, false), (4, true), (6, false)] {
            s.supports.push(Support {
                node_id,
                locked_dofs: [true, true, true, pinned, false, false],
                spring_stiffness: [0.0; 6],
                incline: None,
                settlement: [0.0; 6],
            });
        }
        serde_json::to_string(&rdm_model::ProjectFile::new("seisme", s)).expect("serialize project")
    }

    #[test]
    fn cqc_lifts_closely_spaced_modes_over_srss() {
        let project = parallel_spans_project();
        let srss = seismic_modal_combine_structure(&project, 0.25, "A", "Type1", "srss", "Z")
            .expect("srss combines");
        let cqc = seismic_modal_combine_structure(&project, 0.25, "A", "Type1", "cqc", "Z")
            .expect("cqc combines");
        assert!(cqc.combined_g >= srss.combined_g, "CQC ≥ SRSS");
        assert!(
            cqc.combined_g > srss.combined_g * 1.02,
            "closely spaced modes must correlate strictly: {} vs {}",
            cqc.combined_g,
            srss.combined_g
        );
        // The two near-degenerate modes carry the dominant Z mass ratios.
        assert!(srss.modes.len() >= 2, "at least two modes extracted");
        // Report metadata round-trips.
        assert_eq!(srss.method, "srss");
        assert_eq!(cqc.method, "cqc");
        assert_eq!(srss.direction, "Z");
        // Per-mode payloads are consistent: period = 1/frequency.
        let first = &srss.modes[0];
        assert!((first.period_s * first.frequency_hz - 1.0).abs() < 1e-9);
        assert!(first.spectral_g > 0.0);
        assert!(srss.cumulative_mass_ratio > 0.0);
    }

    #[test]
    fn ascending_branch_ordinals_flow_through_the_helper() {
        // Ground D Type 1: S = 1.35, TB = 0.20 → Se(0) = ag·S exactly.
        let parsed =
            seismic_spectrum_ordinals(0.3, "D", "Type1", "[0.0, 0.1, 0.2]").expect("ordinals");
        let expected = [
            0.3 * 1.35,
            0.3 * 1.35 * (1.0 + (0.1 / 0.2) * 1.5),
            0.3 * 1.35 * 2.5,
        ];
        for (got, want) in parsed.iter().zip(expected.iter()) {
            assert!((got - want).abs() < 1e-9, "got {got}, want {want}");
        }
    }

    #[test]
    fn malformed_project_payload_fails_with_a_message() {
        let err = seismic_modal_combine_structure("not json", 0.25, "A", "Type1", "cqc", "Z")
            .expect_err("malformed payload fails");
        assert!(err.contains("malformed"));
    }
}
