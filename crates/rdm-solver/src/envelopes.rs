//! Min/max combination envelopes (v1.7.0): per-member extrema of the
//! internal forces and deflections across ALL computed combinations.

use rdm_model::LoadCase;

use crate::static_sparse::{SolveError, SolvedModel};

/// Min/max envelope of one member across the superposed combinations
/// (serialized for the wasm bridge).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct BeamEnvelope {
    /// Beam id.
    pub beam_id: u32,
    /// Axial force envelope (N, signed; `(min, max)`).
    pub n: (f64, f64),
    /// Strong-axis bending envelope (N·m).
    pub my: (f64, f64),
    /// Weak-axis bending envelope (N·m).
    pub mz: (f64, f64),
    /// Weak-axis shear envelope `Vy` (N).
    pub vy: (f64, f64),
    /// Strong-axis shear envelope `Vz` (N).
    pub vz: (f64, f64),
    /// Torsion envelope (N·m).
    pub t: (f64, f64),
}

/// Computes the min/max envelope of every member over `combinations`
/// (each entry = `(label, weights)`). Station extrema come from the
/// 5-station sampling of [`crate::internal_forces::STATIONS`].
///
/// # Errors
///
/// Returns [`SolveError::Load`] when a combination references an unsolved
/// case.
pub fn compute_envelopes(
    structure: &rdm_model::Structure,
    solved: &SolvedModel,
    combinations: &[(&str, &[(LoadCase, f64)])],
) -> Result<Vec<BeamEnvelope>, SolveError> {
    let mut out = Vec::with_capacity(structure.beams.len());
    for (index, beam) in structure.beams.iter().enumerate() {
        let mut n = (f64::INFINITY, f64::NEG_INFINITY);
        let mut my = (f64::INFINITY, f64::NEG_INFINITY);
        let mut mz = (f64::INFINITY, f64::NEG_INFINITY);
        let mut vy = (f64::INFINITY, f64::NEG_INFINITY);
        let mut vz = (f64::INFINITY, f64::NEG_INFINITY);
        let mut t = (f64::INFINITY, f64::NEG_INFINITY);
        for (_, weights) in combinations {
            // v2.0.2: full superposition through `superimposed_beam_state` —
            // the span reconstruction now carries the weighted Variable /
            // Wind / Snow distributed loads (the old path sampled only the
            // Permanent case and re-ran `build_elements` per station).
            let state =
                crate::section_cut::superimposed_beam_state(structure, solved, weights, index)?;
            for ratio in crate::internal_forces::member_stations(&state.spans) {
                let forces = crate::internal_forces::station_forces(
                    &state.end_forces,
                    &state.spans,
                    state.length,
                    ratio,
                );
                n.0 = n.0.min(forces.n_axial);
                n.1 = n.1.max(forces.n_axial);
                my.0 = my.0.min(forces.my);
                my.1 = my.1.max(forces.my);
                mz.0 = mz.0.min(forces.mz);
                mz.1 = mz.1.max(forces.mz);
                vy.0 = vy.0.min(forces.vy);
                vy.1 = vy.1.max(forces.vy);
                vz.0 = vz.0.min(forces.vz);
                vz.1 = vz.1.max(forces.vz);
                t.0 = t.0.min(forces.t);
                t.1 = t.1.max(forces.t);
            }
        }
        out.push(BeamEnvelope {
            beam_id: beam.id,
            n,
            my,
            mz,
            vy,
            vz,
            t,
        });
    }
    Ok(out)
}
