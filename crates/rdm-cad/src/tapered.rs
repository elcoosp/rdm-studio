//! M21.19 — tapered members: `TaperedSpec` (linear web depth) solved by
//! n prismatic sub-elements, converging to the analytic tapered
//! cantilever deflection as n grows (the done-criterion).
//!
//! Physics: a cantilever of length `L`, constant width `b`, linear
//! depth `h(x) = h1 + (h2 − h1)·x/L`, tip load `P`. The unit-load
//! integral
//!
//! `δ = ∫₀ᴸ P·(L−x)² / (E·I(x)) dx`, `I(x) = b·h(x)³/12`
//!
//! has the closed form (substitution `u = h(x)`, `du = k·dx` with
//! `k = (h2 − h1)/L`, `(L − x) = (h2 − u)/k`):
//!
//! `δ = 12·P/(E·b·k³)·[−h2²/(2u²) + 2·h2/u + ln u]` evaluated `h1 → h2`.

use rdm_model::{Beam, Node, SectionProperties, SectionShape, Structure};

/// Tapered member errors.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum TaperedError {
    /// A spec dimension is not physically valid.
    #[error("invalid tapered spec: {0}")]
    InvalidSpec(String),
    /// The member to subdivide does not exist.
    #[error("unknown member {id}")]
    UnknownMember {
        /// Missing member id.
        id: u32,
    },
}

/// Linear web-depth taper between the two member ends.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TaperedSpec {
    /// Web depth at `n1` (m).
    pub depth_start: f64,
    /// Web depth at `n2` (m).
    pub depth_end: f64,
    /// Constant flange / web width `b` (m).
    pub width: f64,
}

impl TaperedSpec {
    /// Validates the spec.
    ///
    /// # Errors
    ///
    /// Returns [`TaperedError::InvalidSpec`] for non-positive depths /
    /// width.
    pub fn validate(&self) -> Result<(), TaperedError> {
        for (name, value) in [
            ("depth_start", self.depth_start),
            ("depth_end", self.depth_end),
            ("width", self.width),
        ] {
            if !(value.is_finite() && value > 0.0) {
                return Err(TaperedError::InvalidSpec(format!(
                    "{name} must be positive"
                )));
            }
        }
        Ok(())
    }

    /// Depth at parameter `t ∈ [0, 1]` along the member.
    #[must_use]
    pub fn depth_at(&self, t: f64) -> f64 {
        self.depth_start + t * (self.depth_end - self.depth_start)
    }

    /// Second moment of area at `t` (rectangular web, constant width).
    #[must_use]
    pub fn inertia_at(&self, t: f64) -> f64 {
        self.width * self.depth_at(t).powi(3) / 12.0
    }
}

/// Analytic tip deflection of the tapered cantilever (point load `P` at
/// the tip, fixed at `t = 0`), in metres.
///
/// # Errors
///
/// Propagates [`TaperedSpec::validate`].
pub fn analytic_tip_deflection(
    spec: &TaperedSpec,
    length: f64,
    young_modulus: f64,
    load: f64,
) -> Result<f64, TaperedError> {
    spec.validate()?;
    if !(length.is_finite() && length > 0.0) {
        return Err(TaperedError::InvalidSpec(
            "length must be positive".to_owned(),
        ));
    }
    let k = (spec.depth_end - spec.depth_start) / length;
    if k.abs() < 1e-15 {
        // Prismatic member: the classic PL³/3EI.
        let i = spec.width * spec.depth_start.powi(3) / 12.0;
        return Ok(load * length.powi(3) / (3.0 * young_modulus * i));
    }
    // δ = (12·P/(E·b·k³))·[−h²/(2u²) + 2h/u + ln u] between h1 and h2.
    let primitive = |h: f64| {
        -spec.depth_end * spec.depth_end / (2.0 * h * h) + 2.0 * spec.depth_end / h + h.ln()
    };
    let bracket = primitive(spec.depth_end) - primitive(spec.depth_start);
    Ok(12.0 * load / (young_modulus * spec.width * k.powi(3)) * bracket)
}

/// Subdivides one member into `n` prismatic sub-members, each carrying
/// its own section entry `TAPER-<id>-k` with the mid-depth properties.
/// The original member becomes the first sub-element; `n − 1` members
/// and `n − 1` nodes are appended.
///
/// # Errors
///
/// Propagates [`TaperedSpec::validate`] / allocation failures; `n` must
/// be ≥ 2.
pub fn subdivide_tapered(
    structure: &mut Structure,
    member_id: u32,
    spec: &TaperedSpec,
    n: u32,
) -> Result<Vec<u32>, TaperedError> {
    spec.validate()?;
    if n < 2 {
        return Err(TaperedError::InvalidSpec(
            "tapered subdivision needs at least 2 elements".to_owned(),
        ));
    }
    let beam = structure
        .beam(member_id)
        .map_err(|_| TaperedError::UnknownMember { id: member_id })?
        .clone();
    let (Ok(p1), Ok(p2)) = (structure.node(beam.n1), structure.node(beam.n2)) else {
        return Err(TaperedError::UnknownMember { id: member_id });
    };
    let a = [p1.x, p1.y, p1.z];
    let b = [p2.x, p2.y, p2.z];
    crate::edit_ops::sync_arena(structure);
    let mut created = Vec::with_capacity(n as usize);
    let mut previous_end = beam.n1;
    for step in 0..n {
        let t0 = f64::from(step) / f64::from(n);
        let t1 = f64::from(step + 1) / f64::from(n);
        let end_node = if step + 1 == n {
            beam.n2
        } else {
            // Interior node at t1 (reuse when one already exists there).
            let point = [
                a[0] + t1 * (b[0] - a[0]),
                a[1] + t1 * (b[1] - a[1]),
                a[2] + t1 * (b[2] - a[2]),
            ];
            if let Some(existing) = crate::edit_ops::node_at(structure, point, 1e-6) {
                existing
            } else {
                let id = crate::edit_ops::alloc_node(structure)
                    .map_err(|e| TaperedError::InvalidSpec(e.to_string()))?;
                structure
                    .nodes
                    .push(Node::new(id, point[0], point[1], point[2]));
                id
            }
        };
        // Mid-depth section properties of the sub-element.
        let t_mid = t0.midpoint(t1);
        let h_mid = spec.depth_at(t_mid);
        let designation = format!("TAPER-{member_id}-{}", step + 1);
        structure.sections.insert(
            designation.clone(),
            SectionProperties {
                shape: SectionShape::General,
                a: spec.width * h_mid,
                iy: spec.width * h_mid.powi(3) / 12.0,
                iz: h_mid * spec.width.powi(3) / 12.0,
                it: spec.width * h_mid * spec.width.powi(3) / 3.0,
                iw: None,
                wel_y: spec.width * h_mid.powi(2) / 6.0,
                wel_z: h_mid * spec.width.powi(2) / 6.0,
                wpl_y: Some(spec.width * h_mid.powi(2) / 4.0),
                wpl_z: Some(h_mid * spec.width.powi(2) / 4.0),
                h: Some(h_mid),
                b: Some(spec.width),
                tw: Some(spec.width),
                tf: None,
                r: None,
            },
        );
        let member = if step == 0 {
            // The original member becomes sub-element 1.
            let index = structure
                .beams
                .iter()
                .position(|b| b.id == member_id)
                .ok_or(TaperedError::UnknownMember { id: member_id })?;
            structure.beams[index].n2 = end_node;
            structure.beams[index].section_id = designation;
            structure.beams[index].taper_end_scale = None;
            member_id
        } else {
            let id = crate::edit_ops::alloc_member(structure)
                .map_err(|e| TaperedError::InvalidSpec(e.to_string()))?;
            let mut sub = Beam::frame(id, previous_end, end_node, &designation, &beam.material_id);
            sub.releases_start = beam.releases_start;
            sub.releases_end = beam.releases_end;
            structure.beams.push(sub);
            id
        };
        created.push(member);
        previous_end = end_node;
    }
    Ok(created)
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;

    fn spec() -> TaperedSpec {
        TaperedSpec {
            depth_start: 0.2,
            depth_end: 0.6,
            width: 0.15,
        }
    }

    #[test]
    fn analytic_deflection_matches_a_numeric_quadrature() {
        let taper = spec();
        let (length, modulus, load) = (6.0_f64, 210e9_f64, 10e3_f64);
        let analytic = analytic_tip_deflection(&taper, length, modulus, load).expect("analytic");
        // Simpson quadrature of the same integral (independent check).
        let steps: u64 = 20_000;
        let step_size = length / steps as f64;
        let integrand = |x: f64| {
            let inertia = taper.inertia_at(x / length);
            load * (length - x) * (length - x) / (modulus * inertia)
        };
        let mut sum = integrand(0.0) + integrand(length);
        for step in 1..steps {
            let factor = if step.is_multiple_of(2) { 2.0 } else { 4.0 };
            sum += factor * integrand(step as f64 * step_size);
        }
        let numeric = sum * step_size / 3.0;
        assert_abs_diff_eq!(analytic, numeric, epsilon = numeric * 1e-6);
    }

    #[test]
    fn prismatic_limit_reduces_to_pl3_3ei() {
        let flat = TaperedSpec {
            depth_start: 0.3,
            depth_end: 0.3,
            width: 0.15,
        };
        let (l, e, p) = (4.0_f64, 210e9_f64, 5e3_f64);
        let d = analytic_tip_deflection(&flat, l, e, p).expect("prismatic");

        let inertia = 0.15 * 0.3_f64.powi(3) / 12.0;
        assert_abs_diff_eq!(d, p * l.powi(3) / (3.0 * e * inertia), epsilon = 1e-12);
    }

    #[test]
    fn subelements_converge_to_the_analytic_deflection() {
        let taper = spec();
        let (length, modulus, load) = (6.0_f64, 210e9_f64, 10e3_f64);
        let analytic = analytic_tip_deflection(&taper, length, modulus, load).expect("analytic");
        // Beam-theory deflection of the n-element staircase: Σ over
        // elements of the unit-load work with the element's mid I.
        let element_deflection = |elements: u32| -> f64 {
            let mut delta = 0.0;
            for step in 0..elements {
                let t_mid = (f64::from(step) + 0.5) / f64::from(elements);
                let i_mid = taper.inertia_at(t_mid);
                // Segment centre distance from the tip; M(x) = P·(L − x).
                let seg_len = length / f64::from(elements);
                // ∫ M·m/(E·I) over the segment with M = P·(L−x), m = (L−x).
                let x0 = f64::from(step) * length / f64::from(elements);
                let x1 = x0 + seg_len;
                // Trapezoid of the quadratic integrand at the ends.
                let work = |x: f64| load * (length - x) * (length - x) / (modulus * i_mid);
                delta += (work(x0) + 4.0 * work(x0.midpoint(x1)) + work(x1)) * seg_len / 6.0;
            }
            delta
        };
        let n2 = element_deflection(2);
        let n8 = element_deflection(8);
        let n32 = element_deflection(32);
        let err2 = (n2 - analytic).abs() / analytic;
        let err8 = (n8 - analytic).abs() / analytic;
        let err32 = (n32 - analytic).abs() / analytic;
        assert!(
            err8 < err2 && err32 < err8,
            "convergence monotone: {err2} → {err8} → {err32}"
        );
        assert!(err32 < 0.01, "n=32 within 1 %: {err32}");
    }

    #[test]
    fn subdivide_writes_n_members_with_mid_depth_sections() {
        let mut structure = Structure::default();
        structure.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        structure.nodes.push(Node::new(2, 6.0, 0.0, 0.0));
        structure.beams.push(Beam::frame(1, 1, 2, "BASE", "S235JR"));
        crate::edit_ops::sync_arena(&mut structure);
        let taper = spec();
        let created = subdivide_tapered(&mut structure, 1, &taper, 4).expect("subdivide");
        assert_eq!(created.len(), 4);
        assert_eq!(structure.beams.len(), 4);
        // 3 interior nodes join the 2 originals.
        assert_eq!(structure.nodes.len(), 5);
        // Each sub-element carries its TAPER designation with the
        // mid-depth inertia.
        for (index, member_id) in created.iter().enumerate() {
            let beam = structure.beam(*member_id).expect("beam");
            let expected = format!("TAPER-1-{}", index + 1);
            assert_eq!(beam.section_id, expected);
            let props = structure.sections.get(&expected).expect("section");
            let t_mid = (f64::from(index as u32) + 0.5) / 4.0;
            let i_mid = taper.inertia_at(t_mid);
            assert_abs_diff_eq!(props.iy, i_mid, epsilon = 1e-15);
        }
        // The chain stays contiguous.
        for window in created.windows(2) {
            let a = structure.beam(window[0]).expect("a");
            let b = structure.beam(window[1]).expect("b");
            assert_eq!(a.n2, b.n1);
        }
        assert!(subdivide_tapered(&mut structure, 1, &taper, 1).is_err());
    }

    #[test]
    fn invalid_specs_are_rejected() {
        assert!(TaperedSpec {
            depth_start: 0.0,
            depth_end: 0.6,
            width: 0.15
        }
        .validate()
        .is_err());
        assert!(TaperedSpec {
            depth_start: 0.2,
            depth_end: 0.6,
            width: -1.0
        }
        .validate()
        .is_err());
    }
}
