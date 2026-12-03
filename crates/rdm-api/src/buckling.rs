//! Buckling domain (M18.02): linear buckling modes plus the EN 1993-1-1
//! §5.2.2 sway classifier and per-column effective-length factors.
//! Extracted from `bindings/rdm-wasm/src/lib.rs`.

use serde::Serialize;

use crate::support::{ApiFault, ApiResult};

/// v1.9.0: linear buckling — top `n_modes` critical load factors.
///
/// # Errors
///
/// Returns an [`ApiFault`] on malformed payloads.
pub fn buckling_analysis(
    project_json: &str,
    n_modes: usize,
) -> ApiResult<rdm_solver::BucklingReport> {
    // v2.0.1: parse + resolve through the one-entry cache — repeated mounts
    // reuse the parsed structure (no fresh serde walk per call).
    let structure = crate::support::cached_structure(project_json)?;
    rdm_solver::buckling_analysis(&structure, n_modes)
        .map_err(|e| ApiFault::new(e.fault_kind(), e.to_string()))
}

/// Serializable auto-buckling report (M14.2).
#[derive(Debug, Clone, Serialize)]
pub struct AutoBucklingReportDto {
    /// Global elastic critical load factor `αcr = Fcr/FEd`.
    pub alpha_cr: f64,
    /// `true` when the frame is sway-sensitive (`αcr < 10`).
    pub sway: bool,
    /// Per-column recommended effective length factors.
    pub columns: Vec<rdm_solver::ColumnBucklingLengths>,
}

/// M14.2 core: global `αcr` + sway classification + per-column
/// `k_y`/`k_z` (native-testable helper behind the endpoint).
///
/// # Errors
///
/// Returns a fault message on malformed payloads or solve failures.
pub fn auto_buckling_structure(project_json: &str) -> Result<AutoBucklingReportDto, String> {
    let project: rdm_model::ProjectFile =
        serde_json::from_str(project_json).map_err(|e| format!("malformed .rdm payload: {e}"))?;
    let mut structure = project.structure;
    crate::support::resolve_properties(&mut structure);
    // Global elastic critical load factor (first buckling mode).
    let buckling = rdm_solver::buckling_analysis(&structure, 4).map_err(|e| e.to_string())?;
    let alpha_cr = buckling
        .modes
        .iter()
        .find(|m| m.lambda_cr > 0.0)
        .map_or(0.0, |m| m.lambda_cr);
    let sway = rdm_solver::SwayClass::from_alpha_cr(alpha_cr);
    // Design axial forces of the Permanent case drive the per-column k.
    let axials = rdm_solver::permanent_axial_forces(&structure).map_err(|e| e.to_string())?;
    let elements = rdm_solver::build_elements(&structure).map_err(|e| e.to_string())?;
    let node_position = |node_id: u32| -> Option<[f64; 3]> {
        structure
            .nodes
            .iter()
            .find(|n| n.id == node_id)
            .map(|n| [n.x, n.y, n.z])
    };
    let mut columns = Vec::new();
    for (index, data) in elements.iter().enumerate() {
        // Columns: members whose axis is near-vertical (dz / L > 0.85).
        let beam = structure
            .beams
            .iter()
            .find(|b| b.id == data.beam_id)
            .ok_or_else(|| format!("beam {} vanished", data.beam_id))?;
        let Some(start) = node_position(beam.n1) else {
            continue;
        };
        let Some(end) = node_position(beam.n2) else {
            continue;
        };
        let dz = end[2] - start[2];
        let length = ((end[0] - start[0]).powi(2) + (end[1] - start[1]).powi(2) + dz * dz).sqrt();
        if length <= 1.0e-9 || dz.abs() / length < 0.85 {
            continue;
        }
        let n_ed = axials.get(index).copied().ok_or_else(|| {
            // M22-audit R5: a short `axials` vector must surface as a fault,
            // not fabricate 0 N — a zero `n_ed` reports "no compression" for
            // a column that IS compressed (a wrong buckling answer).
            format!("axial force missing for beam {}", data.beam_id)
        })?;
        let lengths = rdm_solver::column_buckling_lengths(&structure, beam.id, n_ed)
            .map_err(|e| e.to_string())?;
        columns.push(lengths);
    }
    Ok(AutoBucklingReportDto {
        alpha_cr,
        sway: sway == rdm_solver::SwayClass::Sway,
        columns,
    })
}

/// M14.2: the auto-buckling report as canonical JSON (the string payload
/// the worker `JSON.parse`s).
///
/// # Errors
///
/// Propagates the analysis fault; serialization faults surface as
/// `internal`.
pub fn auto_buckling_lengths_json(project_json: &str) -> crate::support::ApiResult<String> {
    let report = auto_buckling_structure(project_json)
        .map_err(|message| crate::support::ApiFault::new("invalid_payload", message))?;
    serde_json::to_string(&report)
        .map_err(|e| crate::support::ApiFault::new("internal", e.to_string()))
}
#[cfg(test)]
mod m14_tests {
    use super::*;
    use rdm_model::Structure;

    /// Portal frame with gravity (compression in the columns) + a lateral
    /// wind push — the M14 auto-buckling & pushover demo model.
    fn portal_project() -> String {
        let mut s = Structure::default();
        s.materials.insert(
            "S235".to_owned(),
            rdm_model::MaterialProperties {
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
            rdm_model::SectionProperties {
                shape: rdm_model::SectionShape::General,
                a: 0.005,
                iy: 1.0e-5,
                iz: 1.0e-6,
                it: 1.0e-7,
                iw: None,
                wel_y: 1.0e-4,
                wel_z: 1.0e-5,
                wpl_y: Some(2.5e-4),
                wpl_z: Some(2.5e-5),
                h: Some(0.2),
                b: Some(0.1),
                tw: Some(0.01),
                tf: Some(0.01),
                r: Some(0.0),
            },
        );
        for (id, x, z) in [
            (1u32, 0.0, 0.0),
            (2, 0.0, 3.0),
            (3, 4.0, 3.0),
            (4, 4.0, 0.0),
        ] {
            s.nodes.push(rdm_model::Node::new(id, x, 0.0, z));
        }
        s.beams.push(rdm_model::Beam::frame(1, 1, 2, "IPE", "S235"));
        s.beams.push(rdm_model::Beam::frame(2, 2, 3, "IPE", "S235"));
        s.beams.push(rdm_model::Beam::frame(3, 3, 4, "IPE", "S235"));
        s.supports.push(rdm_model::Support::fixed(1));
        s.supports.push(rdm_model::Support::fixed(4));
        s.loads.push(rdm_model::Load {
            case: rdm_model::LoadCase::Permanent,
            kind: rdm_model::LoadKind::Nodal {
                node_id: 2,
                forces: rdm_model::GlobalForces {
                    fx: 0.0,
                    fy: 0.0,
                    fz: -50_000.0,
                    mx: 0.0,
                    my: 0.0,
                    mz: 0.0,
                },
            },
        });
        s.loads.push(rdm_model::Load {
            case: rdm_model::LoadCase::Wind,
            kind: rdm_model::LoadKind::Nodal {
                node_id: 2,
                forces: rdm_model::GlobalForces {
                    fx: 0.0,
                    fy: 2_000.0,
                    fz: 0.0,
                    mx: 0.0,
                    my: 0.0,
                    mz: 0.0,
                },
            },
        });
        serde_json::to_string(&rdm_model::ProjectFile::new("portique", s)).expect("serialize")
    }

    #[test]
    fn auto_buckling_reports_alpha_cr_sway_and_column_factors() {
        let project = portal_project();
        let report = auto_buckling_structure(&project).expect("auto buckling runs");
        assert!(report.alpha_cr > 0.0, "αcr positive");
        // Two columns classified; compressed ones get clamped factors,
        // tension members skip the check entirely (k = 0).
        assert_eq!(report.columns.len(), 2, "columns detected");
        for column in &report.columns {
            if column.n_ed < 0.0 {
                assert!(column.k_y >= 0.5 && column.k_y <= 2.0);
                assert!(column.k_z >= 0.5 && column.k_z <= 2.0);
            } else {
                assert!(column.k_y == 0.0 && column.k_z == 0.0);
            }
        }
        // The sway badge flips around the EN threshold.
        assert_eq!(
            rdm_solver::SwayClass::from_alpha_cr(report.alpha_cr) == rdm_solver::SwayClass::Sway,
            report.sway
        );
        let err = auto_buckling_structure("bad json").expect_err("malformed fails");
        assert!(err.contains("malformed"));
    }

    #[test]
    fn pushover_produces_capacity_curve_and_hinges() {
        let project = portal_project();
        let report = crate::pushover::pushover_structure(&project, "{}").expect("pushover runs");
        assert!(!report.points.is_empty(), "capacity points");
        assert!(report.points[0].lambda > 0.0);
        assert!(report.points[0].displacement_m >= 0.0);
        assert!(report.points[0].base_shear_n >= 0.0);
        assert!(report.monitored_node > 0, "monitored node resolved");
        let err = crate::pushover::pushover_structure("bad", "{}").expect_err("malformed fails");
        assert!(err.contains("malformed"));
    }
}
