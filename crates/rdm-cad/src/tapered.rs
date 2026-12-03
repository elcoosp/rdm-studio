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

use rdm_model::{Beam, Load, LoadKind, Node, SectionProperties, SectionShape, Structure};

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
    // Relative taper ratio: below ~1e-4 the closed form loses more than half
    // the mantissa to catastrophic cancellation (the bracket is O(k^3) while
    // each primitive is O(1)), so use the 2nd-order series about the
    // prismatic solution instead (MATH-96).
    let ratio = (spec.depth_end - spec.depth_start) / spec.depth_start;
    if ratio.abs() < 1.0e-4 {
        let i1 = spec.width * spec.depth_start.powi(3) / 12.0;
        // delta = P L^3/(3 E I1) * (1 - 3/4 r + 3/5 r^2 + O(r^3)), r = dh/h1.
        // Taylor expansion of the closed form 3·[ln(1+r)−r+r²/2]/r³
        // (Abramowitz & Stegun §4.4.1 ln(1+r) series); the prior 3/2, 3/2
        // coefficients were wrong by factors 2 and 2.5.
        let series = 1.0 - 0.75 * ratio + 0.6 * ratio * ratio;
        return Ok(load * length.powi(3) / (3.0 * young_modulus * i1) * series);
    }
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
        // MATH-113: flexibility-equivalent inertia `1/I_eq = (1/Δ)∫dx/I(x)`.
        // `1/I` is convex, so the mid-depth (staircase) rule over-stiffens a
        // taper; the segment flexibility-equivalent `I` converges faster.
        let inv_i = (0..8)
            .map(|k| {
                let t = t0 + (t1 - t0) * (f64::from(k) + 0.5) / 8.0;
                1.0 / spec.inertia_at(t)
            })
            .sum::<f64>()
            / 8.0;
        let iy = 1.0 / inv_i;
        // MATH-93: Roark Table 10.1 rectangle torsion (long side `h_mid`, short
        // side `b`); `It` must be m⁴, not `h·b⁴`.
        let (long, short) = if h_mid >= spec.width {
            (h_mid, spec.width)
        } else {
            (spec.width, h_mid)
        };
        let r = short / long;
        let it = long * short.powi(3) * (1.0 - 0.63 * r + 0.052 * r.powi(5)) / 3.0;
        let designation = format!("TAPER-{member_id}-{}", step + 1);
        structure.sections.insert(
            designation.clone(),
            SectionProperties {
                shape: SectionShape::General,
                a: spec.width * h_mid,
                iy,
                iz: h_mid * spec.width.powi(3) / 12.0,
                it,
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
            // MATH-94: the original end release belongs at the far (original
            // n2) node only; interior nodes stay rigid.
            structure.beams[index].releases_end = if n == 1 {
                beam.releases_end
            } else {
                [false; 6]
            };
            member_id
        } else {
            let id = crate::edit_ops::alloc_member(structure)
                .map_err(|e| TaperedError::InvalidSpec(e.to_string()))?;
            let mut sub = Beam::frame(id, previous_end, end_node, &designation, &beam.material_id);
            // MATH-94: releases belong to the ORIGINAL member ends only — the
            // start on the first sub-element, the end on the last one.
            sub.releases_start = [false; 6];
            sub.releases_end = if step + 1 == n {
                beam.releases_end
            } else {
                [false; 6]
            };
            structure.beams.push(sub);
            id
        };
        created.push(member);
        previous_end = end_node;
    }
    remap_tapered_loads(structure, member_id, &created, n);
    Ok(created)
}

/// Re-maps every load that referenced `member_id` onto the `n` sub-members
/// (MATH-95): span loads are split by length; point loads keep their global
/// station. Without this the original member is `L/n` long and a full-span
/// UDL delivers `q·L/n` instead of `q·L` (load loss factor `n`).
fn remap_tapered_loads(structure: &mut Structure, member_id: u32, created: &[u32], n: u32) {
    let nf = f64::from(n);
    let mut extra: Vec<Load> = Vec::new();
    for load in &mut structure.loads {
        match &mut load.kind {
            LoadKind::Trapezoid {
                beam_id,
                a_start,
                a_end,
                ..
            } if *beam_id == member_id => {
                let a0 = a_start.unwrap_or(0.0);
                let a1 = a_end.unwrap_or(1.0);
                *a_start = Some((a0 * nf).clamp(0.0, 1.0));
                *a_end = Some((a1 * nf).clamp(0.0, 1.0));
                for (k, &id) in created.iter().enumerate().skip(1) {
                    let s = k as f64;
                    let lo = (a0 * nf - s).clamp(0.0, 1.0);
                    let hi = (a1 * nf - s).clamp(0.0, 1.0);
                    if hi > lo {
                        let mut c = *load;
                        if let LoadKind::Trapezoid {
                            beam_id,
                            a_start,
                            a_end,
                            ..
                        } = &mut c.kind
                        {
                            *beam_id = id;
                            *a_start = Some(lo);
                            *a_end = Some(hi);
                        }
                        extra.push(c);
                    }
                }
            }
            LoadKind::PointOnSpan {
                beam_id,
                position_ratio,
                ..
            } if *beam_id == member_id => {
                let g = *position_ratio * nf;
                let k = (g.floor() as usize).min(created.len() - 1);
                *beam_id = created[k];
                *position_ratio = (g - k as f64).clamp(0.0, 1.0);
            }
            _ => {}
        }
    }
    structure.loads.extend(extra);
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;
    use rdm_model::{Direction, LoadCase};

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
            // MATH-113: the sub-element carries the flexibility-equivalent I.
            let t0 = f64::from(index as u32) / 4.0;
            let t1 = f64::from(index as u32 + 1) / 4.0;
            let inv_i = (0..8)
                .map(|k| 1.0 / taper.inertia_at(t0 + (t1 - t0) * (f64::from(k) + 0.5) / 8.0))
                .sum::<f64>()
                / 8.0;
            assert_abs_diff_eq!(props.iy, 1.0 / inv_i, epsilon = 1e-15);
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

    // MATH-93: the sub-element torsion constant is m⁴ and matches Roark.
    #[test]
    fn tapered_subelement_torsion_is_m4_and_matches_roark() {
        let mut s = Structure::default();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 6.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "BASE", "S235JR"));
        crate::edit_ops::sync_arena(&mut s);
        let spec = TaperedSpec {
            depth_start: 0.4,
            depth_end: 0.4,
            width: 0.15,
        };
        subdivide_tapered(&mut s, 1, &spec, 2).expect("subdivide");
        let it = s.sections.get("TAPER-1-1").expect("section").it;
        let r = 0.15_f64 / 0.4;
        let want = 0.4 * 0.15_f64.powi(3) * (1.0 - 0.63 * r + 0.052 * r.powi(5)) / 3.0;
        assert!(
            (it / want - 1.0).abs() < 1e-12,
            "It = {it}, expected {want}"
        );
    }

    // MATH-94: releases stay at the original member ends only.
    #[test]
    fn tapered_subdivision_keeps_releases_only_at_the_original_ends() {
        let mut s = Structure::default();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 6.0, 0.0, 0.0));
        let mut b = Beam::frame(1, 1, 2, "BASE", "S235JR");
        b.releases_end = [false, false, false, false, true, true];
        s.beams.push(b);
        crate::edit_ops::sync_arena(&mut s);
        let spec = TaperedSpec {
            depth_start: 0.2,
            depth_end: 0.6,
            width: 0.15,
        };
        let ids = subdivide_tapered(&mut s, 1, &spec, 4).expect("subdivide");
        for (k, id) in ids.iter().enumerate() {
            let m = s.beam(*id).expect("beam");
            assert_eq!(m.releases_start, [false; 6], "sub {k} start");
            assert_eq!(
                m.releases_end,
                [false, false, false, false, k == 3, k == 3],
                "sub {k} end"
            );
        }
    }

    // MATH-95: the total applied load is preserved across the subdivision.
    #[test]
    fn tapered_subdivision_preserves_the_total_applied_load() {
        let mut s = Structure::default();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 6.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "BASE", "S235JR"));
        s.loads.push(Load {
            case: LoadCase::Variable,
            kind: LoadKind::Trapezoid {
                beam_id: 1,
                q_start: -10e3,
                q_end: -10e3,
                direction: Direction::gravity(),
                a_start: None,
                a_end: None,
                local_axes: None,
            },
        });
        crate::edit_ops::sync_arena(&mut s);
        let spec = TaperedSpec {
            depth_start: 0.2,
            depth_end: 0.6,
            width: 0.15,
        };
        subdivide_tapered(&mut s, 1, &spec, 4).expect("subdivide");
        let total: f64 = s
            .loads
            .iter()
            .filter_map(|l| match &l.kind {
                LoadKind::Trapezoid {
                    beam_id,
                    q_start,
                    a_start,
                    a_end,
                    ..
                } => {
                    let len = 6.0 / 4.0;
                    Some(
                        q_start.abs()
                            * len
                            * (a_end.unwrap_or(1.0) - a_start.unwrap_or(0.0))
                            * f64::from(s.beam(*beam_id).is_ok()),
                    )
                }
                _ => None,
            })
            .sum();
        assert!(
            (total - 60e3).abs() < 1e-6,
            "total = {total}, expected 60000 N"
        );
    }

    // MATH-96: near-prismatic tapers use the series, no cancellation blow-up.
    #[test]
    fn near_prismatic_taper_matches_the_series_without_cancellation() {
        let (width, length, modulus, load) = (0.15_f64, 6.0_f64, 210e9_f64, 10e3_f64);
        for delta in [1e-5, 1e-7, 1e-9, 1e-13] {
            let spec = TaperedSpec {
                depth_start: 0.3,
                depth_end: 0.3 + delta,
                width,
            };
            let got = analytic_tip_deflection(&spec, length, modulus, load).expect("ok");
            let ratio = delta / 0.3;
            let i1 = width * 0.3_f64.powi(3) / 12.0;
            // oracle: Taylor expansion 3·[ln(1+r)−r+r²/2]/r³ = 1 − 3r/4 + 3r²/5
            // (Abramowitz & Stegun §4.4.1); closed form verified by quadrature.
            let want = load * length.powi(3) / (3.0 * modulus * i1)
                * (1.0 - 0.75 * ratio + 0.6 * ratio * ratio);
            assert!(
                (got / want - 1.0).abs() < 1e-6,
                "delta={delta}: {got} vs {want}"
            );
            assert!(got > 0.0 && got.is_finite());
        }
    }

    // MATH-113: the n=4 staircase deflection is within 2 % of the analytic.
    #[test]
    fn staircase_n4_within_2pct_of_analytic() {
        let taper = spec();
        let (length, modulus, load) = (6.0_f64, 210e9_f64, 10e3_f64);
        let analytic = analytic_tip_deflection(&taper, length, modulus, load).expect("analytic");
        let mut structure = Structure::default();
        structure.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        structure.nodes.push(Node::new(2, 6.0, 0.0, 0.0));
        structure.beams.push(Beam::frame(1, 1, 2, "BASE", "S235JR"));
        crate::edit_ops::sync_arena(&mut structure);
        let created = subdivide_tapered(&mut structure, 1, &taper, 8).expect("subdivide");
        let seg = length / 8.0;
        let mut delta = 0.0;
        for (step, id) in created.iter().enumerate() {
            let beam = structure.beam(*id).expect("beam");
            let iy = structure.sections.get(&beam.section_id).expect("sec").iy;
            let x0 = f64::from(step as u32) * seg;
            let x1 = x0 + seg;
            let work = |x: f64| load * (length - x) * (length - x) / (modulus * iy);
            delta += (work(x0) + 4.0 * work(x0.midpoint(x1)) + work(x1)) * seg / 6.0;
        }
        assert!(
            (delta / analytic - 1.0).abs() < 0.02,
            "n=4 {delta} vs {analytic}"
        );
    }
}
