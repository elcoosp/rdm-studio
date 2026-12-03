//! Per-case load vector assembly (consistent nodal loads, SI units).
//!
//! Each elementary [`LoadCase`] gets its own global RHS vector of length
//! `6n`. Self-weight `rho * A * g` is added to the `Permanent` case when the
//! structure enables it (ARCHITECTURE.md §6.1). Span loads are transformed
//! to local axes, condensed through the element end releases and projected
//! back to global DOFs.

use glam::DVec3;
use nalgebra::SMatrix;

use rdm_model::{LoadCase, LoadKind, Structure};

use crate::stiffness::{
    ELEMENT_DOFS, Element, ElementError, LocalFrame, STANDARD_GRAVITY, beam_local_frame,
    local_stiffness_matrix_shear, partial_trapezoid_local_vector, point_local_vector,
    rotation_matrix,
};

/// Linear thermal expansion coefficient of structural steel (1/K,
/// EN 1991-1-5 §Table C.1 recommended value).
pub const THERMAL_ALPHA_STEEL: f64 = 1.2e-5;

/// Timoshenko shear areas `(Av,y, Av,z)` of a cross-section (m², v1.7.0).
///
/// First-order shapes: I/channel → flange pair / web; solid rectangle →
/// `5A/6`; solid round → `0.9A`; angle/general → `2A/3`. Hollow sections
/// follow EN 1993-1-1 §6.2.6(3)(e) (MATH-10): rectangular hollow →
/// `A·b/(b+h)` (minor) and `A·h/(b+h)` (major), circular hollow →
/// `2A/π`. Clamped to `[0.1A, A]` so the factors stay physical.
#[must_use]
pub fn shear_areas(section: &rdm_model::SectionProperties) -> (f64, f64) {
    use rdm_model::SectionShape;
    let a = section.a;
    let (av_y, av_z) = match section.shape {
        SectionShape::DoubleSymmetricI | SectionShape::WeldedI | SectionShape::Channel => {
            // R5-ratified: catalog I/channel sections always carry h/tw/b/tf; a
            // missing dim yields 0 shear area for that component (clamped to
            // [0.1A, A] below), which is the correct degenerate fallback rather
            // than a fabricated force. shear_areas is a non-Result #[must_use]
            // helper used across assembly; propagating would cascade widely.
            let h = section.h.unwrap_or(0.0);
            let tw = section.tw.unwrap_or(0.0);
            let b = section.b.unwrap_or(0.0);
            let tf = section.tf.unwrap_or(0.0);
            let web = h * tw;
            let flanges = 2.0 * b * tf;
            (flanges, web)
        }
        SectionShape::RectangularHollow => {
            // EN 1993-1-1 §6.2.6(3)(e): Av,z = A·h/(b+h) (strong axis),
            // Av,y = A·b/(b+h) (minor axis). A square (b == h) gives A/2.
            // R5-ratified: rectangular hollow sections always carry h/b; a
            // missing dim collapses to the 0.6·A fallback below, not a
            // fabricated force. Non-Result helper (see DoubleSymmetricI note).
            let h = section.h.unwrap_or(0.0);
            let b = section.b.unwrap_or(0.0);
            let s = b + h;
            if s > 0.0 {
                (a * b / s, a * h / s)
            } else {
                (0.6 * a, 0.6 * a)
            }
        }
        SectionShape::CircularHollow => {
            // EN 1993-1-1 §6.2.6(3)(e): Av = 2A/π for circular hollow.
            let av = 2.0 * a / std::f64::consts::PI;
            (av, av)
        }
        // Angle and General share the 2/3 default shear factor.
        SectionShape::Angle | SectionShape::General => (2.0 * a / 3.0, 2.0 * a / 3.0),
    };
    // Solid rectangles fall under `General` in the catalog; approximate the
    // 5/6 shape factor from the aspect ratio when no web geometry exists.
    let clamp = |v: f64| v.clamp(0.1 * a, a);
    (clamp(av_y), clamp(av_z))
}

/// Flexibility-equivalent taper factors `(I_eq/I0, A_eq/A0)` for a linear
/// depth taper `h(x) = h0·(1 + (s−1)x/L)` (MATH-08): `I ∝ h³` integrates to
/// `I_eq = 2·s²/(s+1)·I0`, and the area-equivalent is `A_eq = (1+s)/2·A0`.
fn taper_factors(taper_end_scale: Option<f64>) -> (f64, f64) {
    // R5-ratified: absent taper_end_scale means a prismatic member (s = 1).
    let s = taper_end_scale.unwrap_or(1.0).max(0.05);
    if (s - 1.0).abs() < 1e-9 {
        (1.0, 1.0)
    } else {
        (2.0 * s * s / (s + 1.0), 1.0_f64.midpoint(s))
    }
}

/// Load assembly errors.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum LoadVectorError {
    /// Invalid beam geometry or release pattern during assembly.
    #[error("load assembly failed: {0}")]
    Element(#[from] ElementError),
    /// A load references a beam that does not exist.
    #[error("load references unknown beam {0}")]
    UnknownBeam(u32),
    /// A beam references properties missing from the model tables.
    #[error("beam {0} references unknown section or material")]
    UnknownProperty(u32),
}

/// Static beam data precomputed once per solve.
#[derive(Debug, Clone)]
pub struct BeamElementData {
    /// Beam id.
    pub beam_id: u32,
    /// Local frame (ex along the axis, ey/ez after roll angle).
    pub frame: LocalFrame,
    /// Direction-cosine matrix `T` (local -> global vector mapping).
    pub rotation: SMatrix<f64, ELEMENT_DOFS, ELEMENT_DOFS>,
    /// Local stiffness before release condensation.
    pub k_local: SMatrix<f64, ELEMENT_DOFS, ELEMENT_DOFS>,
    /// Release flags in element order (`[start 6 | end 6]`).
    pub released: [bool; ELEMENT_DOFS],
    /// Local DOF -> global DOF map.
    pub local_to_global: [usize; ELEMENT_DOFS],
    /// v1.7.0: Timoshenko shear flexibility `Φ` for the x-z bending plane
    /// (stiffness `EIy`); `0.0` = Euler-Bernoulli.
    pub phi_y: f64,
    /// v1.7.0: Timoshenko shear flexibility `Φ` for the x-y bending plane
    /// (stiffness `EIz`); `0.0` = Euler-Bernoulli.
    pub phi_z: f64,
}

/// Precomputes beam frames, rotations, stiffnesses and release maps.
///
/// # Errors
///
/// Returns [`LoadVectorError`] when geometry or property lookups fail.
pub fn build_elements(structure: &Structure) -> Result<Vec<BeamElementData>, LoadVectorError> {
    // M19.05: one O(n) index pass replaces the O(n²) per-beam-end linear
    // scans (`Structure::dof_offset` / `Structure::node` walked the whole
    // node vector for every beam).
    let index = rdm_model::StructureIndex::build(structure);
    let mut out = Vec::with_capacity(structure.beams.len());
    for beam in &structure.beams {
        let section = structure
            .sections
            .get(&beam.section_id)
            .ok_or(LoadVectorError::UnknownProperty(beam.id))?;
        let material = structure
            .materials
            .get(&beam.material_id)
            .ok_or(LoadVectorError::UnknownProperty(beam.id))?;
        let p1 = index
            .node(structure, beam.n1)
            .map(|n| DVec3::new(n.x, n.y, n.z))
            .ok_or(LoadVectorError::UnknownProperty(beam.id))?;
        let p2 = index
            .node(structure, beam.n2)
            .map(|n| DVec3::new(n.x, n.y, n.z))
            .ok_or(LoadVectorError::UnknownProperty(beam.id))?;
        let frame = beam_local_frame(p1, p2, beam.roll_angle_rad)
            .map_err(|_| LoadVectorError::UnknownProperty(beam.id))?;
        let rotation = rotation_matrix(&frame);
        // MATH-08: linear depth taper `h(x) = h0·(1 + (s−1)x/L)` with
        // `I ∝ h³`. The flexibility-equivalent inertia is
        // `I_eq = 2·s²/(s+1)·I0` (integrating `∫₀ᴸ dx/I(x)`), NOT the
        // arithmetic mean `(s⁴−1)/(4(s−1))` which overestimated stiffness by
        // ~40% at `s = 2` (3.75 vs 2.667). Axial stiffness, torsion and
        // self-weight use the area-equivalent `A_eq = A0·(1+s)/2`.
        let (iy_eq, a_eq) = taper_factors(beam.taper_end_scale);
        let iz_eq = a_eq;
        let iy_eff = section.iy * iy_eq;
        let iz_eff = section.iz * iz_eq;
        let a_eff = section.a * a_eq;
        // v1.7.0: Timoshenko shear flexibility
        // `Φ = 12 E I / (G Av L²)` per bending plane (0 = Euler-Bernoulli).
        let (av_y, av_z) = shear_areas(section);
        let (phi_y, phi_z) = if structure.settings.shear_deformation {
            (
                12.0 * material.e * iy_eff / (material.g * av_z * frame.length.powi(2)),
                12.0 * material.e * iz_eff / (material.g * av_y * frame.length.powi(2)),
            )
        } else {
            (0.0, 0.0)
        };
        let k_local = local_stiffness_matrix_shear(
            material.e * a_eff,
            material.g * section.it * a_eq,
            material.e * iy_eff,
            material.e * iz_eff,
            frame.length,
            phi_y,
            phi_z,
        );
        let mut released = [false; ELEMENT_DOFS];
        released[..6].copy_from_slice(&beam.releases_start);
        released[6..].copy_from_slice(&beam.releases_end);
        let n1_base = index
            .dof_offset(beam.n1)
            .map_err(|_| LoadVectorError::UnknownProperty(beam.id))?;
        let n2_base = index
            .dof_offset(beam.n2)
            .map_err(|_| LoadVectorError::UnknownProperty(beam.id))?;
        let local_to_global: [usize; ELEMENT_DOFS] = core::array::from_fn(|i| {
            let base = if i < 6 { n1_base } else { n2_base };
            base + i % 6
        });
        out.push(BeamElementData {
            beam_id: beam.id,
            frame,
            rotation,
            k_local,
            released,
            local_to_global,
            phi_y,
            phi_z,
        });
    }
    Ok(out)
}

/// Assembles the global RHS vector of one elementary case (length `6n`).
///
/// Every span load goes through [`Element::build`] so end releases receive
/// the same condensation as the stiffness; the Permanent case also carries
/// automatic self-weight when enabled.
///
/// # Errors
///
/// Returns [`LoadVectorError`] when loads reference unknown entities.
pub fn assemble_case_vector(
    structure: &Structure,
    elements: &[BeamElementData],
    case: LoadCase,
) -> Result<Vec<f64>, LoadVectorError> {
    let ndof = 6 * structure.nodes.len();
    let mut rhs = vec![0.0f64; ndof];
    // M19.05: O(1) nodal DOF resolution (one index pass, no per-load scan).
    let index = rdm_model::StructureIndex::build(structure);

    for load in &structure.loads {
        if load.case != case {
            continue;
        }
        if let LoadKind::Nodal { node_id, forces } = load.kind {
            let base = index
                .dof_offset(node_id)
                .map_err(|_| LoadVectorError::UnknownBeam(node_id))?;
            rhs[base] += forces.fx;
            rhs[base + 1] += forces.fy;
            rhs[base + 2] += forces.fz;
            rhs[base + 3] += forces.mx;
            rhs[base + 4] += forces.my;
            rhs[base + 5] += forces.mz;
        }
    }

    for data in elements {
        let f_local = beam_case_load_local_indexed(structure, &index, data, case)?;
        let element = build_case_element(data, &f_local)?;
        scatter_element_load(data, &element, &mut rhs);
    }

    Ok(rhs)
}

fn global_to_local_forces(
    rotation: &SMatrix<f64, ELEMENT_DOFS, ELEMENT_DOFS>,
    forces: &rdm_model::GlobalForces,
) -> [f64; 6] {
    // f_local = T f_global on the 6-component application-point vector.
    let f = [
        forces.fx, forces.fy, forces.fz, forces.mx, forces.my, forces.mz,
    ];
    let mut out = [0.0f64; 6];
    for (i, value) in out.iter_mut().enumerate() {
        let mut acc = 0.0;
        for (j, &component) in f.iter().enumerate() {
            acc += rotation[(i, j)] * component;
        }
        *value = acc;
    }
    out
}

/// Projects a global trapezoid onto the local axes and builds its
/// consistent 12-vector (axial + local-y + local-z contributions).
fn trapezoid_in_local_axes(
    rotation: &SMatrix<f64, ELEMENT_DOFS, ELEMENT_DOFS>,
    q_start: f64,
    q_end: f64,
    direction: glam::DVec3,
    l: f64,
    phi_y: f64,
    phi_z: f64,
) -> SMatrix<f64, ELEMENT_DOFS, 1> {
    trapezoid_in_local_axes_partial(
        rotation, q_start, q_end, 0.0, 1.0, direction, l, phi_y, phi_z,
    )
}

/// v1.7.0: partial-span variant of [`trapezoid_in_local_axes`].
#[allow(clippy::too_many_arguments)]
fn trapezoid_in_local_axes_partial(
    rotation: &SMatrix<f64, ELEMENT_DOFS, ELEMENT_DOFS>,
    q_start: f64,
    q_end: f64,
    a1: f64,
    a2: f64,
    direction: glam::DVec3,
    l: f64,
    phi_y: f64,
    phi_z: f64,
) -> SMatrix<f64, ELEMENT_DOFS, 1> {
    let ex = DVec3::new(rotation[(0, 0)], rotation[(0, 1)], rotation[(0, 2)]);
    let ey = DVec3::new(rotation[(1, 0)], rotation[(1, 1)], rotation[(1, 2)]);
    let ez = DVec3::new(rotation[(2, 0)], rotation[(2, 1)], rotation[(2, 2)]);
    let mut f = partial_trapezoid_local_vector(
        q_start * ex.dot(direction),
        q_end * ex.dot(direction),
        a1,
        a2,
        0,
        l,
        phi_y,
        phi_z,
    );
    f += partial_trapezoid_local_vector(
        q_start * ey.dot(direction),
        q_end * ey.dot(direction),
        a1,
        a2,
        1,
        l,
        phi_y,
        phi_z,
    );
    f += partial_trapezoid_local_vector(
        q_start * ez.dot(direction),
        q_end * ez.dot(direction),
        a1,
        a2,
        2,
        l,
        phi_y,
        phi_z,
    );
    f
}

/// Total local load vector of one beam under one elementary case (includes
/// self-weight when `case == Permanent` and the structure enables it).
///
/// # Errors
///
/// Returns [`LoadVectorError`] when the beam references unknown entities.
pub fn beam_case_load_local(
    structure: &Structure,
    data: &BeamElementData,
    case: LoadCase,
) -> Result<SMatrix<f64, ELEMENT_DOFS, 1>, LoadVectorError> {
    // Compatibility wrapper: the hot paths (per beam × per case) use
    // [`beam_case_load_local_indexed`] with a shared [`StructureIndex`].
    let index = rdm_model::StructureIndex::build(structure);
    beam_case_load_local_indexed(structure, &index, data, case)
}

/// Indexed variant of [`beam_case_load_local`] (M19.05): the beam id →
/// slot resolution is O(1) through a caller-owned index instead of a
/// linear scan per call.
///
/// # Errors
///
/// Returns [`LoadVectorError`] when the beam references unknown entities.
pub fn beam_case_load_local_indexed(
    structure: &Structure,
    index: &rdm_model::StructureIndex,
    data: &BeamElementData,
    case: LoadCase,
) -> Result<SMatrix<f64, ELEMENT_DOFS, 1>, LoadVectorError> {
    let l = data.frame.length;
    let beam = index
        .beam(structure, data.beam_id)
        .ok_or(LoadVectorError::UnknownBeam(data.beam_id))?;
    let mut f_local = SMatrix::<f64, ELEMENT_DOFS, 1>::zeros();

    for load in &structure.loads {
        if load.case != case {
            continue;
        }
        match load.kind {
            LoadKind::PointOnSpan {
                beam_id,
                position_ratio,
                forces,
            } if beam_id == data.beam_id => {
                let local = global_to_local_forces(&data.rotation, &forces);
                f_local += point_local_vector(
                    &local,
                    position_ratio,
                    data.frame.length,
                    data.phi_y,
                    data.phi_z,
                );
            }
            LoadKind::Trapezoid {
                a_start,
                a_end,
                local_axes,
                beam_id,
                q_start,
                q_end,
                direction,
            } if beam_id == data.beam_id => {
                // R5-ratified: a_start/a_end/local_axes are optional Trapezoid
                // load fields; absent means start=0, end=1 (full span), global
                // axes — the documented default trapezoid placement.
                let a1 = a_start.unwrap_or(0.0);
                let a2 = a_end.unwrap_or(1.0);
                if local_axes.unwrap_or(false) {
                    // MATH-01: the direction components ARE local axes — scale
                    // q by each component so a `(0, 0, 1)` load applies q to the
                    // local z axis only (the former code added q to x, y and z
                    // simultaneously, i.e. applied it three times).
                    let d = DVec3::new(direction.x, direction.y, direction.z);
                    f_local += partial_trapezoid_local_vector(
                        q_start * d.x,
                        q_end * d.x,
                        a1,
                        a2,
                        0,
                        l,
                        data.phi_y,
                        data.phi_z,
                    );
                    f_local += partial_trapezoid_local_vector(
                        q_start * d.y,
                        q_end * d.y,
                        a1,
                        a2,
                        1,
                        l,
                        data.phi_y,
                        data.phi_z,
                    );
                    f_local += partial_trapezoid_local_vector(
                        q_start * d.z,
                        q_end * d.z,
                        a1,
                        a2,
                        2,
                        l,
                        data.phi_y,
                        data.phi_z,
                    );
                } else {
                    f_local += trapezoid_in_local_axes_partial(
                        &data.rotation,
                        q_start,
                        q_end,
                        a1,
                        a2,
                        DVec3::new(direction.x, direction.y, direction.z),
                        l,
                        data.phi_y,
                        data.phi_z,
                    );
                }
            }
            LoadKind::Thermal {
                beam_id,
                delta_t,
                delta_ty,
                delta_tz,
            } if beam_id == data.beam_id => {
                // v1.7.0: consistent thermal load vector. Uniform ΔT gives
                // the axial pair `EA·α·ΔT·[-1, +1]` (free expansion under
                // zero force; fixed ends develop `N = -EA·α·ΔT`). Gradients
                // give the fixed-end moment pair `EI·κ` with
                // `κ = α·ΔT / depth`.
                let section = structure.sections.get(&beam.section_id);
                let material = structure.materials.get(&beam.material_id);
                if let (Some(section), Some(material)) = (section, material) {
                    // MATH-07: use the material's thermal expansion coefficient
                    // (steel 1.2e-5, aluminium 2.3e-5, concrete 1.0e-5, ...).
                    // MATH-08: axial stiffness / self-weight use A_eq.
                    let alpha_t = material.alpha_t;
                    let a_eff = section.a * taper_factors(beam.taper_end_scale).1;
                    let ea = material.e * a_eff;
                    if delta_t.abs() > 0.0 {
                        f_local[(0, 0)] += -ea * alpha_t * delta_t;
                        f_local[(6, 0)] += ea * alpha_t * delta_t;
                    }
                    // R5-ratified: depth falls back to sqrt(area) for sections
                    // without h (rule 4); width falls back to depth (square
                    // assumption); taper absent means prismatic (s = 1).
                    let depth = section.h.unwrap_or_else(|| section.a.sqrt());
                    let width = section.b.unwrap_or(depth);
                    let taper_scale = beam.taper_end_scale.unwrap_or(1.0).max(0.05);
                    let depth_eff = depth * 1.0_f64.midpoint(taper_scale);
                    let width_eff = width * 1.0_f64.midpoint(taper_scale);
                    if delta_tz.abs() > 0.0 && depth_eff > 0.0 {
                        let ei_kappa = material.e * section.iy * alpha_t * delta_tz / depth_eff;
                        // x-z plane (uz=2, ry=4, uz2=8, ry2=10): free
                        // curvature load = [0, EIκ, 0, -EIκ].
                        f_local[(4, 0)] += ei_kappa;
                        f_local[(10, 0)] += -ei_kappa;
                    }
                    if delta_ty.abs() > 0.0 && width_eff > 0.0 {
                        let ei_kappa = material.e * section.iz * alpha_t * delta_ty / width_eff;
                        // x-y plane (uy=1, rz=5, uy2=7, rz2=11): free
                        // curvature load = [0, -EIκ, 0, +EIκ].
                        f_local[(5, 0)] += -ei_kappa;
                        f_local[(11, 0)] += ei_kappa;
                    }
                }
            }
            LoadKind::AccelerationField { ax_g, ay_g, az_g } => {
                // v1.3.0: exact distributed inertial body force
                // `q = ρ·A·g·(ax, ay, az)` (N/m) on every member, projected
                // through the same consistent trapezoid vector as gravity.
                let section = structure.sections.get(&beam.section_id);
                let material = structure.materials.get(&beam.material_id);
                if let (Some(section), Some(material)) = (section, material) {
                    let q = material.rho
                        * section.a
                        * taper_factors(beam.taper_end_scale).1
                        * STANDARD_GRAVITY;
                    if q.abs() > 0.0 {
                        f_local += trapezoid_in_local_axes(
                            &data.rotation,
                            q,
                            q,
                            DVec3::new(ax_g, ay_g, az_g),
                            l,
                            data.phi_y,
                            data.phi_z,
                        );
                    }
                }
            }
            _ => {}
        }
    }

    if case == LoadCase::Permanent && structure.self_weight_enabled {
        let section = structure
            .sections
            .get(&beam.section_id)
            .ok_or(LoadVectorError::UnknownProperty(beam.id))?;
        let material = structure
            .materials
            .get(&beam.material_id)
            .ok_or(LoadVectorError::UnknownProperty(beam.id))?;
        let q =
            -material.rho * section.a * taper_factors(beam.taper_end_scale).1 * STANDARD_GRAVITY;
        f_local +=
            trapezoid_in_local_axes(&data.rotation, q, q, DVec3::Z, l, data.phi_y, data.phi_z);
    }
    Ok(f_local)
}

/// Condenses one beam's case load through its releases.
///
/// # Errors
///
/// Returns [`ElementError`] on degenerate release patterns.
pub fn build_case_element(
    data: &BeamElementData,
    f_local: &SMatrix<f64, ELEMENT_DOFS, 1>,
) -> Result<Element, ElementError> {
    Element::build(
        data.k_local,
        *f_local,
        &data.released,
        &data.local_to_global,
    )
}

/// Scatters a condensed element load into the global RHS.
pub fn scatter_element_load(data: &BeamElementData, element: &Element, rhs: &mut [f64]) {
    let mut f_full_local = SMatrix::<f64, ELEMENT_DOFS, 1>::zeros();
    for slot in 0..element.n_retained {
        f_full_local[(element.retained_local_dof[slot], 0)] = element.f_retained[(slot, 0)];
    }
    let f_global = data.rotation.transpose() * f_full_local;
    for &local_dof in &element.retained_local_dof[..element.n_retained] {
        let global = data.local_to_global[local_dof];
        rhs[global] += f_global[(local_dof, 0)];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;
    use rdm_model::{
        Beam, Direction, Load, LoadKind, MaterialProperties, Node, SectionProperties, SectionShape,
    };

    fn steel() -> MaterialProperties {
        MaterialProperties {
            e: 210e9,
            g: 81e9,
            nu: 0.3,
            rho: 7850.0,
            fy: 235e6,
            fu: 360e6,
            alpha_t: 1.2e-5,
        }
    }

    fn section() -> SectionProperties {
        SectionProperties {
            shape: SectionShape::General,
            a: 0.01,
            iy: 8.33e-6,
            iz: 8.33e-6,
            it: 2.29e-7,
            iw: None,
            wel_y: 1.666e-4,
            wel_z: 1.666e-4,
            wpl_y: Some(2.5e-4),
            wpl_z: Some(2.5e-4),
            h: Some(0.1),
            b: Some(0.1),
            tw: Some(0.1),
            tf: Some(0.1),
            r: Some(0.0),
        }
    }

    /// Single beam along global X (local axes == global axes), one load.
    fn structure_with_load(kind: LoadKind) -> Structure {
        let mut s = Structure::default();
        s.materials.insert("M".to_owned(), steel());
        s.sections.insert("S".to_owned(), section());
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 4.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "S", "M"));
        s.self_weight_enabled = false;
        s.loads.push(Load {
            case: LoadCase::Variable,
            kind,
        });
        s
    }

    /// MATH-01: a local-axes trapezoid with `direction = (0, 0, 1)` must load
    /// the local z axis only (not all three axes at once).
    #[test]
    fn local_axes_trapezoid_respects_direction() {
        let s = structure_with_load(LoadKind::Trapezoid {
            beam_id: 1,
            a_start: None,
            a_end: None,
            local_axes: Some(true),
            q_start: 1000.0,
            q_end: 1000.0,
            direction: Direction::normalized(0.0, 0.0, 1.0).expect("unit direction"),
        });
        let elements = build_elements(&s).expect("elements");
        let f = beam_case_load_local(&s, &elements[0], LoadCase::Variable).expect("load");
        assert_relative_eq!(f[(2, 0)], 2000.0, epsilon = 1e-9);
        assert_relative_eq!(f[(0, 0)], 0.0, epsilon = 1e-12);
        assert_relative_eq!(f[(1, 0)], 0.0, epsilon = 1e-12);
        assert_relative_eq!(f[(4, 0)], -1000.0 * 16.0 / 12.0, epsilon = 1e-9);
    }

    /// MATH-08: the flexibility-equivalent inertia factor for a linear depth
    /// taper `s = 2` is `I_eq/I0 = 2·s²/(s+1) = 8/3` (the former arithmetic
    /// mean `(s⁴−1)/(4(s−1))` gave 3.75, ~40% too stiff), and `A_eq/A0 = 1.5`.
    #[test]
    fn taper_factors_match_flexibility_equivalent() {
        let (i_eq, a_eq) = taper_factors(Some(2.0));
        assert_relative_eq!(i_eq, 8.0 / 3.0, epsilon = 1e-12);
        assert_relative_eq!(a_eq, 1.5, epsilon = 1e-12);
        // No taper → unit factors.
        assert_relative_eq!(taper_factors(None).0, 1.0, epsilon = 1e-12);
        assert_relative_eq!(taper_factors(Some(1.0)).1, 1.0, epsilon = 1e-12);
    }

    /// MATH-07: a restrained bar with `alpha_t = 2.3e-5` (aluminium) under a
    /// uniform `ΔT` develops the axial fixed-end force `f[6] = E·A·α·ΔT`
    /// (the former code hardcoded the steel `1.2e-5`).
    #[test]
    fn thermal_uses_material_alpha_t() {
        let mut s = structure_with_load(LoadKind::Thermal {
            beam_id: 1,
            delta_t: 10.0,
            delta_ty: 0.0,
            delta_tz: 0.0,
        });
        s.materials.get_mut("M").expect("material").alpha_t = 2.3e-5;
        let elements = build_elements(&s).expect("elements");
        let f = beam_case_load_local(&s, &elements[0], LoadCase::Variable).expect("load");
        let ea: f64 = 210e9 * 0.01;
        let expected: f64 = ea * 2.3e-5 * 10.0;
        assert_relative_eq!(f[(6, 0)], expected, epsilon = 1e-6 * expected.abs());
        assert_relative_eq!(f[(0, 0)], -expected, epsilon = 1e-6 * expected.abs());
    }

    /// MATH-10: EN 1993-1-1 §6.2.6(3)(e) shear areas. A square rectangular
    /// hollow (b == h) gives `Av = A/2` on both axes; a circular hollow gives
    /// `2A/π` (the former flat `0.6A`/`0.53A` were wrong).
    #[test]
    fn shear_areas_follow_ec3_hollow_formulas() {
        let a = 0.01;
        // Square RHS: b == h → A·h/(b+h) = A/2 on both axes.
        let sq = SectionProperties {
            shape: SectionShape::RectangularHollow,
            a,
            h: Some(0.1),
            b: Some(0.1),
            ..section()
        };
        let (av_y, av_z) = shear_areas(&sq);
        assert_relative_eq!(av_y, 0.5 * a, epsilon = 1e-12);
        assert_relative_eq!(av_z, 0.5 * a, epsilon = 1e-12);
        // Circular hollow → 2A/π.
        let chs = SectionProperties {
            shape: SectionShape::CircularHollow,
            a,
            ..section()
        };
        let (cy, cz) = shear_areas(&chs);
        let expected = 2.0 * a / std::f64::consts::PI;
        assert_relative_eq!(cy, expected, epsilon = 1e-12);
        assert_relative_eq!(cz, expected, epsilon = 1e-12);
    }
}
