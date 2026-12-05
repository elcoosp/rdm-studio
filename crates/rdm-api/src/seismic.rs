//! Seismic domain (M18.02): EN 1998-1 elastic spectrum ordinals and the
//! SRSS / CQC modal combination report (M14.0). Extracted from
//! `bindings/rdm-wasm/src/lib.rs`.

use serde::Serialize;

use crate::support::{ApiFault, ApiResult};

/// French NA seismic zone → peak ground acceleration `a_gr` (m/s²) of
/// NF EN 1998-1/NA. `ag_g` (× g) is the dimensionless ratio used by the
/// elastic spectrum; `ag` (m/s²) is `ag_g · 9.81`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrenchSeismicZone {
    /// Zone 1 — `a_gr = 0.4 m/s²`.
    Zone1,
    /// Zone 2 — `a_gr = 0.7 m/s²`.
    Zone2,
    /// Zone 3 — `a_gr = 1.1 m/s²`.
    Zone3,
    /// Zone 4 — `a_gr = 1.6 m/s²`.
    Zone4,
    /// Zone 5 — `a_gr = 3.0 m/s²`.
    Zone5,
}

impl FrenchSeismicZone {
    /// Parses `Zone1`..`Zone5` (or `1`..`5`).
    ///
    /// # Errors
    ///
    /// Returns an [`ApiFault`] on an unknown zone code.
    pub fn parse(code: &str) -> ApiResult<Self> {
        match code {
            "Zone1" | "1" => Ok(Self::Zone1),
            "Zone2" | "2" => Ok(Self::Zone2),
            "Zone3" | "3" => Ok(Self::Zone3),
            "Zone4" | "4" => Ok(Self::Zone4),
            "Zone5" | "5" => Ok(Self::Zone5),
            other => Err(ApiFault::invalid_model(format!(
                "unknown French seismic zone {other:?} (expected Zone1..Zone5)"
            ))),
        }
    }

    /// Peak ground acceleration `a_gr` in m/s².
    #[must_use]
    pub fn a_gr(self) -> f64 {
        match self {
            Self::Zone1 => 0.4,
            Self::Zone2 => 0.7,
            Self::Zone3 => 1.1,
            Self::Zone4 => 1.6,
            Self::Zone5 => 3.0,
        }
    }

    /// Peak ground acceleration ratio `ag_g = a_gr / 9.81` (× g).
    #[must_use]
    pub fn ag_g(self) -> f64 {
        self.a_gr() / 9.81
    }

    /// Spectrum type of NF EN 1998-1/NA (Zone 5 Antilles uses Type 1; Zones 1–4 use Type 2).
    #[must_use]
    pub const fn spectrum_type(self) -> rdm_solver::SpectrumType {
        match self {
            Self::Zone5 => rdm_solver::SpectrumType::Type1,
            Self::Zone1 | Self::Zone2 | Self::Zone3 | Self::Zone4 => {
                rdm_solver::SpectrumType::Type2
            }
        }
    }

    /// Soil factor `S` for a ground type A–E (NF EN 1998-1/NA Table NA.1).
    #[must_use]
    pub const fn soil_factor(self, ground: rdm_solver::GroundType) -> f64 {
        use rdm_solver::GroundType;
        match ground {
            GroundType::A => 1.0,
            GroundType::B => match self {
                Self::Zone5 => 1.20,
                _ => 1.35,
            },
            GroundType::C => match self {
                Self::Zone5 => 1.15,
                _ => 1.50,
            },
            GroundType::D => match self {
                Self::Zone5 => 1.35,
                _ => 1.60,
            },
            GroundType::E => match self {
                Self::Zone5 => 1.40,
                _ => 1.80,
            },
        }
    }
}

/// Parses `A`..`E` into a [`rdm_solver::GroundType`].
///
/// # Errors
///
/// Returns an [`ApiFault`] on an unknown ground type.
pub fn parse_ground_type(ground: &str) -> ApiResult<rdm_solver::GroundType> {
    match ground {
        "A" => Ok(rdm_solver::GroundType::A),
        "B" => Ok(rdm_solver::GroundType::B),
        "C" => Ok(rdm_solver::GroundType::C),
        "D" => Ok(rdm_solver::GroundType::D),
        "E" => Ok(rdm_solver::GroundType::E),
        other => Err(ApiFault::invalid_model(format!(
            "unknown ground type {other:?} (expected A..E)"
        ))),
    }
}

/// Parses `Type1`/`Type2` into a [`rdm_solver::SpectrumType`].
///
/// # Errors
///
/// Returns an [`ApiFault`] on an unknown spectrum kind.
pub fn parse_spectrum_kind(spectrum: &str) -> ApiResult<rdm_solver::SpectrumType> {
    match spectrum {
        "Type1" | "type1" => Ok(rdm_solver::SpectrumType::Type1),
        "Type2" | "type2" => Ok(rdm_solver::SpectrumType::Type2),
        other => Err(ApiFault::invalid_model(format!(
            "unknown spectrum kind {other:?} (expected Type1 or Type2)"
        ))),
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
    let ground_type = parse_ground_type(ground).map_err(|f| f.message)?;
    let kind = parse_spectrum_kind(spectrum).map_err(|f| f.message)?;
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
    let ground_type = parse_ground_type(ground)?;
    let kind = parse_spectrum_kind(spectrum)?;
    let periods: Vec<f64> = serde_json::from_str(periods_json)
        .map_err(|e| ApiFault::invalid_model(format!("bad periods: {e}")))?;
    Ok(periods
        .iter()
        .map(|t| rdm_solver::elastic_spectrum(*t, ag_g, ground_type, kind))
        .collect())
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
    let ground_type = parse_ground_type(ground).map_err(|f| f.message)?;
    let kind = parse_spectrum_kind(spectrum).map_err(|f| f.message)?;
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
        // Restrain out-of-plane Uy at midspans so vertical Uz bending occupies the
        // lowest two modes regardless of torsional polar-inertia ordering.
        for node_id in [2u32, 5] {
            s.supports.push(Support {
                node_id,
                locked_dofs: [false, true, false, true, false, false],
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

    #[test]
    fn french_seismic_zones_and_typed_parsers() {
        // a_gr (m/s²) and ag_g (× g) are distinct, documented units.
        assert!((FrenchSeismicZone::Zone4.a_gr() - 1.6).abs() < 1e-12);
        assert!((FrenchSeismicZone::Zone4.ag_g() - 1.6 / 9.81).abs() < 1e-12);
        assert!((FrenchSeismicZone::Zone5.a_gr() - 3.0).abs() < 1e-12);
        // Soil factors S for ground A–E.
        assert!(
            (FrenchSeismicZone::Zone3.soil_factor(rdm_solver::GroundType::A) - 1.0).abs() < 1e-12
        );
        assert!(
            (FrenchSeismicZone::Zone3.soil_factor(rdm_solver::GroundType::D) - 1.60).abs() < 1e-12
        );
        assert!(
            (FrenchSeismicZone::Zone5.soil_factor(rdm_solver::GroundType::B) - 1.20).abs() < 1e-12
        );
        // Unknown zone / ground / spectrum are typed errors (no silent default).
        assert!(FrenchSeismicZone::parse("Zone9").is_err());
        assert!(parse_ground_type("Z").is_err());
        assert!(parse_spectrum_kind("Type9").is_err());
    }
}
