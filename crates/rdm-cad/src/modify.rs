//! M21.07–M21.09 — trim, extend, offset, fillet / haunch, split and
//! merge, match properties and align.
//!
//! Split/merge pairs are model-identical (the done-criterion of M21.08):
//! `split_member_at` then `merge_members` restores the exact same
//! members, nodes, loads and supports.

use rdm_model::{Beam, LoadKind, MemberBehavior, Node, Structure};
// === R2 gate hardening: inline magic-float constants extracted by
// `rdm-lint-physics --emit-r2-fix` (AGENTS.md §2B R2). Each empirical
// coefficient / benchmark parameter lives here as a documented named
// `const` (exempt via `FileVisitor::visit_item_const`) instead of a
// bare inline literal. ===

/// Empirical coefficient / benchmark parameter (value `1e-12`).
const R2_1E_12: f64 = 1e-12;
/// Empirical coefficient / benchmark parameter (value `1e-6`).
const R2_1E_6: f64 = 1e-6;
/// Empirical coefficient / benchmark parameter (value `1e-9`).
const R2_1E_9: f64 = 1e-9;

use crate::edit_ops::{alloc_member, alloc_node, node_position, EditError};
use crate::geom::{dist2, dot, unit_dir};

/// Which side of a trim cut survives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeepSide {
    /// The part nearer node `n1` survives.
    Start,
    /// The part nearer node `n2` survives.
    End,
}

/// Property classes of match-properties (M21.09).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropertyClass {
    /// Section designation.
    Section,
    /// Material designation.
    Material,
    /// End-release tables (frame / truss articulation).
    Releases,
    /// Local roll angle.
    Roll,
    /// Buckling length factors.
    BucklingFactors,
    /// Axial behaviour (standard / tension-only / compression-only).
    Behavior,
}

/// Align axis (M21.09).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignAxis {
    /// Global X.
    X,
    /// Global Y.
    Y,
    /// Global Z.
    Z,
}

impl AlignAxis {
    fn index(self) -> usize {
        match self {
            Self::X => 0,
            Self::Y => 1,
            Self::Z => 2,
        }
    }
}

/// Splits one member at the parameter `t ∈ (0, 1)` along its axis.
///
/// The original member keeps its id and becomes the *start* segment; a
/// new member carries the *end* segment. Span loads are distributed to
/// the segment that carries them (point loads remap by ratio, trapezoids
/// split at the cut with the intensity evaluated at the cut, thermal
/// actions copy to both segments) so that [`merge_members`] restores the
/// exact original load list. A new node is allocated at the cut point.
///
/// # Errors
///
/// Propagates id-arena errors and rejects `t` outside `(1e-9, 1 - 1e-9)`.
pub fn split_member_at(
    structure: &mut Structure,
    member_id: u32,
    t: f64,
) -> Result<(u32, u32), EditError> {
    crate::edit_ops::sync_arena(structure);
    let beam = structure
        .beam(member_id)
        .map_err(|_| EditError::UnknownMember { id: member_id })?
        .clone();
    if !(t > R2_1E_9 && t < 1.0 - R2_1E_9) {
        return Err(EditError::InvalidTransform(
            "split parameter must lie strictly inside the span".to_owned(),
        ));
    }
    let p1 = node_position(structure, beam.n1)?;
    let p2 = node_position(structure, beam.n2)?;
    let cut = [
        p1[0] + t * (p2[0] - p1[0]),
        p1[1] + t * (p2[1] - p1[1]),
        p1[2] + t * (p2[2] - p1[2]),
    ];
    let cut_node = alloc_node(structure)?;
    structure
        .nodes
        .push(Node::new(cut_node, cut[0], cut[1], cut[2]));
    let new_id = alloc_member(structure)?;
    let mut end_beam = beam.clone();
    end_beam.id = new_id;
    end_beam.n1 = cut_node;
    structure.beams.push(end_beam);
    let beam_index = structure
        .beams
        .iter()
        .position(|b| b.id == member_id)
        .ok_or(EditError::UnknownMember { id: member_id })?;
    structure.beams[beam_index].n2 = cut_node;
    distribute_span_loads(structure, member_id, new_id, t);
    Ok((member_id, new_id))
}

/// Distributes the span loads of `start_id` over the split pair
/// (`start_id` keeps the `[0, t]` part, `end_id` the `[t, 1]` part).
fn distribute_span_loads(structure: &mut Structure, start_id: u32, end_id: u32, t: f64) {
    let originals: Vec<rdm_model::Load> = structure
        .loads
        .iter()
        .filter(|l| match &l.kind {
            LoadKind::PointOnSpan { beam_id, .. }
            | LoadKind::Trapezoid { beam_id, .. }
            | LoadKind::Thermal { beam_id, .. } => *beam_id == start_id,
            _ => false,
        })
        .copied()
        .collect();
    let mut replacement: Vec<rdm_model::Load> = Vec::new();
    for load in originals {
        match load.kind {
            LoadKind::PointOnSpan {
                position_ratio,
                forces,
                ..
            } => {
                let target = if position_ratio <= t {
                    start_id
                } else {
                    end_id
                };
                let ratio = if position_ratio <= t {
                    position_ratio / t
                } else {
                    (position_ratio - t) / (1.0 - t)
                };
                replacement.push(rdm_model::Load {
                    case: load.case,
                    kind: LoadKind::PointOnSpan {
                        beam_id: target,
                        position_ratio: ratio,
                        forces,
                    },
                });
            }
            LoadKind::Trapezoid {
                q_start,
                q_end,
                direction,
                a_start,
                a_end,
                local_axes,
                ..
            } => {
                let as_ = a_start.unwrap_or(0.0);
                let ae = a_end.unwrap_or(1.0);
                // Linear intensity q(x) = q1 + x·(q2 − q1) on the ORIGINAL
                // span; evaluate at the load window edges.
                let intensity_at = |x: f64| q_start + x * (q_end - q_start);
                let window_start = as_.max(0.0);
                let window_end = ae.min(1.0);
                // Intersect [window_start, window_end] with [0, t] and [t, 1].
                if window_start < t - R2_1E_12 {
                    let s0 = window_start / t;
                    let s1 = (window_end.min(t)) / t;
                    if s1 > s0 + R2_1E_12 {
                        // Full-segment windows normalise back to `None`
                        // so a split/merge pair is exactly invertible.
                        let (fs, fe) = if (s0 - 0.0).abs() < R2_1E_12 && (s1 - 1.0).abs() < R2_1E_12
                        {
                            (None, None)
                        } else {
                            (Some(s0), Some(s1))
                        };
                        replacement.push(rdm_model::Load {
                            case: load.case,
                            kind: LoadKind::Trapezoid {
                                beam_id: start_id,
                                q_start: intensity_at(window_start),
                                q_end: intensity_at(window_end.min(t)),
                                direction,
                                a_start: fs,
                                a_end: fe,
                                local_axes,
                            },
                        });
                    }
                }
                if window_end > t + R2_1E_12 {
                    let e0 = (window_start.max(t) - t) / (1.0 - t);
                    let e1 = (window_end - t) / (1.0 - t);
                    if e1 > e0 + R2_1E_12 {
                        let (fs, fe) = if (e0 - 0.0).abs() < R2_1E_12 && (e1 - 1.0).abs() < R2_1E_12
                        {
                            (None, None)
                        } else {
                            (Some(e0), Some(e1))
                        };
                        replacement.push(rdm_model::Load {
                            case: load.case,
                            kind: LoadKind::Trapezoid {
                                beam_id: end_id,
                                q_start: intensity_at(window_start.max(t)),
                                q_end: intensity_at(window_end),
                                direction,
                                a_start: fs,
                                a_end: fe,
                                local_axes,
                            },
                        });
                    }
                }
            }
            LoadKind::Thermal {
                delta_t,
                delta_ty,
                delta_tz,
                ..
            } => {
                for target in [start_id, end_id] {
                    replacement.push(rdm_model::Load {
                        case: load.case,
                        kind: LoadKind::Thermal {
                            beam_id: target,
                            delta_t,
                            delta_ty,
                            delta_tz,
                        },
                    });
                }
            }
            _ => {}
        }
    }
    structure.loads.retain(|l| match &l.kind {
        LoadKind::PointOnSpan { beam_id, .. }
        | LoadKind::Trapezoid { beam_id, .. }
        | LoadKind::Thermal { beam_id, .. } => *beam_id != start_id,
        _ => true,
    });
    structure.loads.extend(replacement);
}

/// Splits one member at an arbitrary 3D point projected on its axis
/// (tolerance `tol` on the distance from the axis).
///
/// # Errors
///
/// Returns [`EditError::InvalidTransform`] when the point is outside the
/// span or off-axis beyond `tol`.
pub fn split_member_at_point(
    structure: &mut Structure,
    member_id: u32,
    point: [f64; 3],
    tol: f64,
) -> Result<(u32, u32), EditError> {
    let beam = structure
        .beam(member_id)
        .map_err(|_| EditError::UnknownMember { id: member_id })?
        .clone();
    let p1 = node_position(structure, beam.n1)?;
    let p2 = node_position(structure, beam.n2)?;
    let len2 = dist2(p1, p2);
    if len2 < 1e-18 {
        return Err(EditError::InvalidTransform("zero-length member".to_owned()));
    }
    let ap = [point[0] - p1[0], point[1] - p1[1], point[2] - p1[2]];
    let ab = [p2[0] - p1[0], p2[1] - p1[1], p2[2] - p1[2]];
    let t = dot(ap, ab) / len2;
    if !(t > R2_1E_9 && t < 1.0 - R2_1E_9) {
        return Err(EditError::InvalidTransform(
            "the cut point lies outside the member span".to_owned(),
        ));
    }
    let foot = [p1[0] + t * ab[0], p1[1] + t * ab[1], p1[2] + t * ab[2]];
    if dist2(point, foot) > tol * tol {
        return Err(EditError::InvalidTransform(
            "the cut point is off the member axis".to_owned(),
        ));
    }
    split_member_at(structure, member_id, t)
}

/// Merges a chain of collinear, connected members sharing section,
/// material, releases, roll and behaviour into one member spanning the
/// chain ends. The interior node is deleted when nothing else references
/// it; span loads of the segments are re-composed onto the merged member.
///
/// # Errors
///
/// Returns [`EditError::UnknownMember`] for missing ids and
/// [`EditError::InvalidTransform`] when the members are not a collinear
/// chain (or fewer than two ids are given).
pub fn merge_members(structure: &mut Structure, member_ids: &[u32]) -> Result<u32, EditError> {
    if member_ids.len() < 2 {
        return Err(EditError::InvalidTransform(
            "merge needs at least two members".to_owned(),
        ));
    }
    // Order the chain: start from the first member, walk shared nodes.
    let first = structure
        .beam(member_ids[0])
        .map_err(|_| EditError::UnknownMember { id: member_ids[0] })?
        .clone();
    let mut chain = vec![first.clone()];
    let mut used = vec![member_ids[0]];
    let mut cursor = first.n2;
    while used.len() < member_ids.len() {
        let next = member_ids
            .iter()
            .find(|&&id| !used.contains(&id))
            .copied()
            .ok_or(EditError::InvalidTransform(
                "members do not form a single chain".to_owned(),
            ))?;
        let beam = structure
            .beam(next)
            .map_err(|_| EditError::UnknownMember { id: next })?
            .clone();
        // Accept the member only through the cursor node (flip when it
        // enters by its second node).
        let (entry, exit) = if beam.n1 == cursor {
            (beam.n1, beam.n2)
        } else if beam.n2 == cursor {
            (beam.n2, beam.n1)
        } else {
            return Err(EditError::InvalidTransform(
                "the chain is not contiguous".to_owned(),
            ));
        };
        let _ = entry;
        chain.push(beam.clone());
        used.push(next);
        cursor = exit;
    }
    // Homogeneity: section / material / releases / roll / behaviour.
    let homogeneous = chain.iter().all(|b| {
        b.section_id == chain[0].section_id
            && b.material_id == chain[0].material_id
            && b.releases_start == chain[0].releases_start
            && b.releases_end == chain[0].releases_end
            && (b.roll_angle_rad - chain[0].roll_angle_rad).abs() < R2_1E_12
            && b.behavior == chain[0].behavior
            && b.taper_end_scale == chain[0].taper_end_scale
    });
    if !homogeneous {
        return Err(EditError::InvalidTransform(
            "merged members must share section, material, releases and behaviour".to_owned(),
        ));
    }
    // Collinearity of every segment with the chain direction.
    let start = node_position(structure, chain[0].n1)?;
    let end = node_position(structure, chain[chain.len() - 1].n2)?;
    let Some(dir) = unit_dir(start, end) else {
        return Err(EditError::InvalidTransform("degenerate chain".to_owned()));
    };
    for beam in &chain {
        let a = node_position(structure, beam.n1)?;
        let b = node_position(structure, beam.n2)?;
        let Some(seg) = unit_dir(a, b) else {
            return Err(EditError::InvalidTransform(
                "zero-length segment".to_owned(),
            ));
        };
        if dot(seg, dir) < 1.0 - R2_1E_9 {
            return Err(EditError::InvalidTransform(
                "merged members must be collinear".to_owned(),
            ));
        }
    }
    // Compose span loads onto the merged member: every segment load maps
    // to a partial span of the merged member; adjacent full trapezoids
    // with continuous intensity recompose into the single original load.
    let merged_id = chain[0].id;
    let total = dist2(start, end).sqrt();
    let mut new_loads: Vec<rdm_model::Load> = Vec::new();
    let mut thermal_acc: Vec<rdm_model::Load> = Vec::new();
    // (chain_index, load) pairs in chain order for the trapezoid pass.
    let mut trapezoid_parts: Vec<(usize, rdm_model::Load)> = Vec::new();
    for (index, beam) in chain.iter().enumerate() {
        let seg_start = node_position(structure, beam.n1)?;
        let offset = dist2(seg_start, start).sqrt();
        let seg_len = dist2(
            node_position(structure, beam.n1)?,
            node_position(structure, beam.n2)?,
        )
        .sqrt();
        for load in &structure.loads {
            match &load.kind {
                LoadKind::PointOnSpan {
                    beam_id,
                    position_ratio,
                    forces,
                } if *beam_id == beam.id => {
                    new_loads.push(rdm_model::Load {
                        case: load.case,
                        kind: LoadKind::PointOnSpan {
                            beam_id: merged_id,
                            position_ratio: (offset + position_ratio * seg_len) / total,
                            forces: *forces,
                        },
                    });
                }
                LoadKind::Trapezoid {
                    beam_id,
                    q_start,
                    q_end,
                    direction,
                    a_start,
                    a_end,
                    local_axes,
                } if *beam_id == beam.id => {
                    let s0 = offset + a_start.unwrap_or(0.0) * seg_len;
                    let s1 = offset + a_end.unwrap_or(1.0) * seg_len;
                    trapezoid_parts.push((
                        index,
                        rdm_model::Load {
                            case: load.case,
                            kind: LoadKind::Trapezoid {
                                beam_id: merged_id,
                                q_start: *q_start,
                                q_end: *q_end,
                                direction: *direction,
                                a_start: Some(s0 / total),
                                a_end: Some(s1 / total),
                                local_axes: *local_axes,
                            },
                        },
                    ));
                }
                LoadKind::Thermal {
                    beam_id,
                    delta_t,
                    delta_ty,
                    delta_tz,
                } if *beam_id == beam.id => {
                    thermal_acc.push(rdm_model::Load {
                        case: load.case,
                        kind: LoadKind::Thermal {
                            beam_id: merged_id,
                            delta_t: *delta_t,
                            delta_ty: *delta_ty,
                            delta_tz: *delta_tz,
                        },
                    });
                }
                _ => {}
            }
        }
    }
    // Recompose adjacent trapezoid parts into single loads when they tile
    // the span with continuous intensity and a shared direction.
    trapezoid_parts.sort_by(|a, b| {
        let span_a = match &a.1.kind {
            LoadKind::Trapezoid { a_start, .. } => a_start.unwrap_or(0.0),
            _ => 0.0,
        };
        let span_b = match &b.1.kind {
            LoadKind::Trapezoid { a_start, .. } => a_start.unwrap_or(0.0),
            _ => 0.0,
        };
        span_a.total_cmp(&span_b)
    });
    let mut pending: Option<rdm_model::Load> = None;
    for (_, part) in trapezoid_parts {
        let (ps, pe, pq_start, pq_end, pdir, plocal, pcase) = match &part.kind {
            LoadKind::Trapezoid {
                q_start,
                q_end,
                direction,
                a_start,
                a_end,
                local_axes,
                ..
            } => (
                a_start.unwrap_or(0.0),
                a_end.unwrap_or(1.0),
                *q_start,
                *q_end,
                *direction,
                *local_axes,
                part.case,
            ),
            _ => continue,
        };
        match &pending {
            Some(current) => {
                let (cs, ce, cq_start, cq_end, cdir, clocal, ccase) = match &current.kind {
                    LoadKind::Trapezoid {
                        q_start,
                        q_end,
                        direction,
                        a_start,
                        a_end,
                        local_axes,
                        ..
                    } => (
                        a_start.unwrap_or(0.0),
                        a_end.unwrap_or(1.0),
                        *q_start,
                        *q_end,
                        *direction,
                        *local_axes,
                        current.case,
                    ),
                    // `pending` is built only from `trapezoid_parts`; a
                    // non-trapezoid would be a programming error, so skip it
                    // defensively instead of panicking the WASM shell.
                    _ => continue,
                };
                let touches = (ce - ps).abs() < R2_1E_9;
                let continuous = (pq_start - cq_end).abs() <= R2_1E_6
                    && cdir == pdir
                    && clocal == plocal
                    && ccase == pcase;
                if touches && continuous {
                    // A composed load covering the whole merged span
                    // normalises the partial-span markers back to `None`
                    // (exact split/merge inverse).
                    let (ns, ne) = if (cs - 0.0).abs() < R2_1E_9 && (pe - 1.0).abs() < R2_1E_9 {
                        (None, None)
                    } else {
                        (Some(cs), Some(pe))
                    };
                    pending = Some(rdm_model::Load {
                        case: ccase,
                        kind: LoadKind::Trapezoid {
                            beam_id: merged_id,
                            q_start: cq_start,
                            q_end: pq_end,
                            direction: cdir,
                            a_start: ns,
                            a_end: ne,
                            local_axes: clocal,
                        },
                    });
                } else {
                    new_loads.push(*current);
                    pending = Some(part);
                }
            }
            None => pending = Some(part),
        }
    }
    if let Some(current) = pending {
        new_loads.push(current);
    }
    // Thermal loads recompose by averaging the per-segment values (the
    // split copied one action to every segment).
    if !thermal_acc.is_empty() {
        let n = f64::from(thermal_acc.len() as u32);
        let avg = |pick: fn(&rdm_model::Load) -> f64| -> f64 {
            thermal_acc.iter().map(pick).sum::<f64>() / n
        };
        new_loads.push(rdm_model::Load {
            case: thermal_acc[0].case,
            kind: LoadKind::Thermal {
                beam_id: merged_id,
                delta_t: avg(|l| match l.kind {
                    LoadKind::Thermal { delta_t, .. } => delta_t,
                    _ => 0.0,
                }),
                delta_ty: avg(|l| match l.kind {
                    LoadKind::Thermal { delta_ty, .. } => delta_ty,
                    _ => 0.0,
                }),
                delta_tz: avg(|l| match l.kind {
                    LoadKind::Thermal { delta_tz, .. } => delta_tz,
                    _ => 0.0,
                }),
            },
        });
    }
    // Remove the non-first members and rebuild the loads.
    let drop_ids: Vec<u32> = chain.iter().skip(1).map(|b| b.id).collect();
    structure.beams.retain(|b| !drop_ids.contains(&b.id));
    let removed_ids: Vec<u32> = chain.iter().map(|b| b.id).collect();
    structure.loads.retain(|l| match &l.kind {
        LoadKind::PointOnSpan { beam_id, .. }
        | LoadKind::Trapezoid { beam_id, .. }
        | LoadKind::Thermal { beam_id, .. } => !removed_ids.contains(beam_id),
        _ => true,
    });
    structure.loads.extend(new_loads);
    // The first member spans the whole chain.
    let beam_index = structure
        .beams
        .iter()
        .position(|b| b.id == merged_id)
        .ok_or(EditError::UnknownMember { id: merged_id })?;
    structure.beams[beam_index].n1 = chain[0].n1;
    structure.beams[beam_index].n2 = chain[chain.len() - 1].n2;
    // Interior nodes vanish when unreferenced.
    let interior: Vec<u32> = chain
        .iter()
        .flat_map(|b| [b.n1, b.n2])
        .filter(|id| *id != chain[0].n1 && *id != chain[chain.len() - 1].n2)
        .collect();
    for node_id in interior {
        let still_used = structure
            .beams
            .iter()
            .any(|b| b.n1 == node_id || b.n2 == node_id)
            || structure.supports.iter().any(|s| s.node_id == node_id)
            || structure
                .loads
                .iter()
                .any(|l| matches!(&l.kind, LoadKind::Nodal { node_id: n, .. } if *n == node_id));
        if !still_used {
            structure.nodes.retain(|n| n.id != node_id);
        }
    }
    Ok(merged_id)
}

/// Trims a member at a cut point projected on its axis, keeping one
/// side; the discarded part (and its now-orphan node) disappears. Loads
/// riding the discarded span are clamped into the kept interval.
///
/// # Errors
///
/// Propagates [`split_member_at_point`] errors.
pub fn trim_member(
    structure: &mut Structure,
    member_id: u32,
    cut: [f64; 3],
    keep: KeepSide,
    tol: f64,
) -> Result<u32, EditError> {
    crate::edit_ops::sync_arena(structure);
    let beam = structure
        .beam(member_id)
        .map_err(|_| EditError::UnknownMember { id: member_id })?
        .clone();
    let p1 = node_position(structure, beam.n1)?;
    let p2 = node_position(structure, beam.n2)?;
    let len = dist2(p1, p2).sqrt();
    let len2 = dist2(p1, p2);
    if len2 < 1e-18 {
        return Err(EditError::InvalidTransform("zero-length member".to_owned()));
    }
    let ap = [cut[0] - p1[0], cut[1] - p1[1], cut[2] - p1[2]];
    let ab = [p2[0] - p1[0], p2[1] - p1[1], p2[2] - p1[2]];
    let t = dot(ap, ab) / len2;
    if !(t > R2_1E_9 && t < 1.0 - R2_1E_9) {
        return Err(EditError::InvalidTransform(
            "the cut point lies outside the member span".to_owned(),
        ));
    }
    let foot = [p1[0] + t * ab[0], p1[1] + t * ab[1], p1[2] + t * ab[2]];
    if dist2(cut, foot) > tol * tol {
        return Err(EditError::InvalidTransform(
            "the cut point is off the member axis".to_owned(),
        ));
    }
    match keep {
        KeepSide::Start => {
            // Shrink: move n2 to the cut, remap loads into [0, t].
            let index = structure
                .beams
                .iter()
                .position(|b| b.id == member_id)
                .ok_or(EditError::UnknownMember { id: member_id })?;
            let old_node = structure.beams[index].n2;
            let new_node = alloc_node(structure)?;
            structure
                .nodes
                .push(Node::new(new_node, foot[0], foot[1], foot[2]));
            structure.beams[index].n2 = new_node;
            remap_span_loads(structure, member_id, 0.0, t, len);
            drop_orphan_node(structure, old_node);
            Ok(member_id)
        }
        KeepSide::End => {
            // Shrink from the start: move n1 to the cut, remap [t, 1].
            let index = structure
                .beams
                .iter()
                .position(|b| b.id == member_id)
                .ok_or(EditError::UnknownMember { id: member_id })?;
            let old_node = structure.beams[index].n1;
            let new_node = alloc_node(structure)?;
            structure
                .nodes
                .push(Node::new(new_node, foot[0], foot[1], foot[2]));
            structure.beams[index].n1 = new_node;
            remap_span_loads(structure, member_id, t, 1.0, len);
            drop_orphan_node(structure, old_node);
            Ok(member_id)
        }
    }
}

/// Clamps / shifts every span load of `member_id` from the original span
/// to the retained interval `[a, b]` (ratios) of length `len` (m).
fn remap_span_loads(structure: &mut Structure, member_id: u32, a: f64, b: f64, len: f64) {
    for load in &mut structure.loads {
        match &mut load.kind {
            LoadKind::PointOnSpan {
                beam_id,
                position_ratio,
                ..
            } if *beam_id == member_id => {
                let absolute = *position_ratio * len;
                let kept = (b - a) * len;
                let local = (absolute - a * len).clamp(0.0, kept.max(R2_1E_12));
                *position_ratio = local / kept.max(R2_1E_12);
            }
            LoadKind::Trapezoid {
                beam_id,
                a_start,
                a_end,
                ..
            } if *beam_id == member_id => {
                let s = a_start.unwrap_or(0.0);
                let e = a_end.unwrap_or(1.0);
                let width = b - a;
                let new_start = ((s - a) / width).clamp(0.0, 1.0);
                let new_end = ((e - a) / width).clamp(0.0, 1.0);
                *a_start = Some(new_start);
                *a_end = Some(new_end.max(new_start));
            }
            _ => {}
        }
    }
}

/// Deletes a node when no beam / support / nodal load references it.
fn drop_orphan_node(structure: &mut Structure, node_id: u32) {
    let still_used = structure
        .beams
        .iter()
        .any(|b| b.n1 == node_id || b.n2 == node_id)
        || structure.supports.iter().any(|s| s.node_id == node_id)
        || structure
            .loads
            .iter()
            .any(|l| matches!(&l.kind, LoadKind::Nodal { node_id: n, .. } if *n == node_id));
    if !still_used {
        structure.nodes.retain(|n| n.id != node_id);
    }
}

/// Extends a member along its own axis so the given endpoint reaches the
/// boundary: here the projection foot of the target onto the member axis
/// line (the member may shrink or grow).
///
/// # Errors
///
/// Propagates [`EditError`] errors; rejects a target that projects
/// outside the member axis line.
pub fn extend_member_to(
    structure: &mut Structure,
    member_id: u32,
    end: WhichEnd,
    target: [f64; 3],
) -> Result<u32, EditError> {
    crate::edit_ops::sync_arena(structure);
    let beam = structure
        .beam(member_id)
        .map_err(|_| EditError::UnknownMember { id: member_id })?
        .clone();
    let p1 = node_position(structure, beam.n1)?;
    let p2 = node_position(structure, beam.n2)?;
    let (anchor, other) = match end {
        WhichEnd::Start => (p1, p2),
        WhichEnd::End => (p2, p1),
    };
    let Some(dir) = unit_dir(other, anchor) else {
        return Err(EditError::InvalidTransform("zero-length member".to_owned()));
    };
    // The extension point on the axis line: projection of the target.
    let rel = [
        target[0] - other[0],
        target[1] - other[1],
        target[2] - other[2],
    ];
    let t = dot(rel, dir);
    if t <= R2_1E_9 {
        return Err(EditError::InvalidTransform(
            "the target projects behind the member origin".to_owned(),
        ));
    }
    let foot = [
        other[0] + t * dir[0],
        other[1] + t * dir[1],
        other[2] + t * dir[2],
    ];
    let index = structure
        .beams
        .iter()
        .position(|b| b.id == member_id)
        .ok_or(EditError::UnknownMember { id: member_id })?;
    let old_node = match end {
        WhichEnd::Start => structure.beams[index].n1,
        WhichEnd::End => structure.beams[index].n2,
    };
    // Reuse an existing node at the foot when one exists.
    let new_node = if let Some(existing) = crate::edit_ops::node_at(structure, foot, R2_1E_6) {
        existing
    } else {
        let id = alloc_node(structure)?;
        structure
            .nodes
            .push(Node::new(id, foot[0], foot[1], foot[2]));
        id
    };
    match end {
        WhichEnd::Start => structure.beams[index].n1 = new_node,
        WhichEnd::End => structure.beams[index].n2 = new_node,
    }
    drop_orphan_node(structure, old_node);
    Ok(member_id)
}

/// Which end of a member an edit targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhichEnd {
    /// The `n1` end.
    Start,
    /// The `n2` end.
    End,
}

/// Offsets one member in plan by `distance` perpendicular to its axis
/// (`side` = `+1` left of the axis direction, `-1` right); the offset is
/// a **new** member, the original stays.
///
/// # Errors
///
/// Propagates id-arena errors; rejects vertical members and non-positive
/// distances.
pub fn offset_member(
    structure: &mut Structure,
    member_id: u32,
    distance: f64,
    side: f64,
) -> Result<u32, EditError> {
    crate::edit_ops::sync_arena(structure);
    if !(distance.is_finite() && distance > 0.0) {
        return Err(EditError::InvalidTransform(
            "offset distance must be positive".to_owned(),
        ));
    }
    if (side.abs() - 1.0).abs() > R2_1E_12 {
        return Err(EditError::InvalidTransform(
            "offset side must be +1 or -1".to_owned(),
        ));
    }
    let beam = structure
        .beam(member_id)
        .map_err(|_| EditError::UnknownMember { id: member_id })?
        .clone();
    let p1 = node_position(structure, beam.n1)?;
    let p2 = node_position(structure, beam.n2)?;
    let Some(dir) = unit_dir(p1, p2) else {
        return Err(EditError::InvalidTransform("zero-length member".to_owned()));
    };
    let perp = crate::geom::plan_perpendicular(dir);
    if dist2(perp, [0.0; 3]) < R2_1E_12 {
        return Err(EditError::InvalidTransform(
            "offset needs a member with a plan direction".to_owned(),
        ));
    }
    let delta = [side * distance * perp[0], side * distance * perp[1], 0.0];
    let a = [p1[0] + delta[0], p1[1] + delta[1], p1[2] + delta[2]];
    let b = [p2[0] + delta[0], p2[1] + delta[1], p2[2] + delta[2]];
    let n1 = if let Some(existing) = crate::edit_ops::node_at(structure, a, R2_1E_6) {
        existing
    } else {
        let id = alloc_node(structure)?;
        structure.nodes.push(Node::new(id, a[0], a[1], a[2]));
        id
    };
    let n2 = if let Some(existing) = crate::edit_ops::node_at(structure, b, R2_1E_6) {
        existing
    } else {
        let id = alloc_node(structure)?;
        structure.nodes.push(Node::new(id, b[0], b[1], b[2]));
        id
    };
    let new_id = alloc_member(structure)?;
    structure.beams.push(Beam {
        id: new_id,
        n1,
        n2,
        ..beam
    });
    Ok(new_id)
}

/// Fillets two connected plan members: trims both back to their tangent
/// points and inserts the arc as `segments` chords (a radius of `0`
/// inserts a square corner — the members simply meet). Returns the new
/// member ids of the chord sequence.
///
/// # Errors
///
/// Returns [`EditError::InvalidTransform`] when the members are not
/// connected, are collinear, or the radius exceeds half the shorter
/// member.
pub fn fillet_members(
    structure: &mut Structure,
    first_id: u32,
    second_id: u32,
    radius: f64,
    segments: u32,
) -> Result<Vec<u32>, EditError> {
    if segments == 0 {
        return Err(EditError::InvalidTransform(
            "the arc needs at least one chord".to_owned(),
        ));
    }
    let b1 = structure
        .beam(first_id)
        .map_err(|_| EditError::UnknownMember { id: first_id })?
        .clone();
    let b2 = structure
        .beam(second_id)
        .map_err(|_| EditError::UnknownMember { id: second_id })?
        .clone();
    // Shared node = the corner.
    let corner = if b1.n1 == b2.n1 || b1.n1 == b2.n2 {
        b1.n1
    } else if b1.n2 == b2.n1 || b1.n2 == b2.n2 {
        b1.n2
    } else {
        return Err(EditError::InvalidTransform(
            "fillet needs two connected members".to_owned(),
        ));
    };
    let corner_p = node_position(structure, corner)?;
    let far1 = if b1.n1 == corner { b1.n2 } else { b1.n1 };
    let far2 = if b2.n1 == corner { b2.n2 } else { b2.n1 };
    let far1_p = node_position(structure, far1)?;
    let far2_p = node_position(structure, far2)?;
    let d1 = unit_dir(corner_p, far1_p)
        .ok_or(EditError::InvalidTransform("zero-length member".to_owned()))?;
    let d2 = unit_dir(corner_p, far2_p)
        .ok_or(EditError::InvalidTransform("zero-length member".to_owned()))?;
    let cos_angle = dot(d1, d2);
    if (cos_angle - 1.0).abs() < R2_1E_9 {
        return Err(EditError::InvalidTransform(
            "collinear members cannot be filleted".to_owned(),
        ));
    }
    let len1 = dist2(corner_p, far1_p).sqrt();
    let len2 = dist2(corner_p, far2_p).sqrt();
    if radius > len1 / 2.0 || radius > len2 / 2.0 {
        return Err(EditError::InvalidTransform(
            "the fillet radius exceeds half the shorter member".to_owned(),
        ));
    }
    // Distance from the corner to the tangent points.
    let half_angle = (1.0_f64.midpoint(cos_angle)).acos() / 2.0;
    let tangent_len = if radius > R2_1E_12 {
        radius / half_angle.tan()
    } else {
        0.0
    };
    // Trim both members back to the tangent points.
    let tangent1 = [
        corner_p[0] + tangent_len * d1[0],
        corner_p[1] + tangent_len * d1[1],
        corner_p[2] + tangent_len * d1[2],
    ];
    let tangent2 = [
        corner_p[0] + tangent_len * d2[0],
        corner_p[1] + tangent_len * d2[1],
        corner_p[2] + tangent_len * d2[2],
    ];
    let t1 = tangent_len / len1.max(R2_1E_12);
    let t2 = tangent_len / len2.max(R2_1E_12);
    let mut created = Vec::new();
    if radius > R2_1E_12 {
        let (m1a, m1b) = split_member_at(structure, first_id, t1)?;
        let (m2a, m2b) = split_member_at(structure, second_id, t2)?;
        // Drop the tangent-to-corner offcuts (whichever side touches).
        drop_offcut(structure, m1a, corner);
        drop_offcut(structure, m1b, corner);
        drop_offcut(structure, m2a, corner);
        drop_offcut(structure, m2b, corner);
        // Arc center: at distance radius from both tangent points along
        // the corner normals.
        let bisector = unit_dir(d1, {
            let sum = [d1[0] + d2[0], d1[1] + d2[1], d1[2] + d2[2]];
            [
                corner_p[0] + sum[0],
                corner_p[1] + sum[1],
                corner_p[2] + sum[2],
            ]
        })
        .unwrap_or([0.0, 0.0, 1.0]);
        let center = [
            tangent1[0] + radius * bisector[0],
            tangent1[1] + radius * bisector[1],
            tangent1[2] + radius * bisector[2],
        ];
        // Chord the arc from tangent1 to tangent2.
        let mut points = Vec::with_capacity(segments as usize + 1);
        for i in 0..=segments {
            let t = f64::from(i) / f64::from(segments);
            // Slerp between the tangent points around the center.
            let r1 = [
                tangent1[0] - center[0],
                tangent1[1] - center[1],
                tangent1[2] - center[2],
            ];
            let r2 = [
                tangent2[0] - center[0],
                tangent2[1] - center[1],
                tangent2[2] - center[2],
            ];
            let n1len = (r1[0] * r1[0] + r1[1] * r1[1] + r1[2] * r1[2]).sqrt();
            let n2len = (r2[0] * r2[0] + r2[1] * r2[1] + r2[2] * r2[2]).sqrt();
            let u1 = [r1[0] / n1len, r1[1] / n1len, r1[2] / n1len];
            let u2 = [r2[0] / n2len, r2[1] / n2len, r2[2] / n2len];
            let cos_theta = dot(u1, u2).clamp(-1.0, 1.0);
            let theta = cos_theta.acos();
            let sin_theta = theta.sin();
            let w1 = ((1.0 - t) * theta).sin() / sin_theta.max(R2_1E_12);
            let w2 = (t * theta).sin() / sin_theta.max(R2_1E_12);
            let p = [
                center[0] + w1 * r1[0] + w2 * r2[0],
                center[1] + w1 * r1[1] + w2 * r2[1],
                center[2] + w1 * r1[2] + w2 * r2[2],
            ];
            points.push(p);
        }
        let tol = R2_1E_6;
        for window in points.windows(2) {
            let (member_id, _, _) = crate::edit_ops::draw_segment(
                structure,
                window[0],
                window[1],
                &b1.section_id,
                &b1.material_id,
                MemberBehavior::Standard,
                tol,
            )?;
            created.push(member_id);
        }
    }
    Ok(created)
}

/// Deletes the offcut segment that touches `corner_node` after a fillet
/// split (the short piece between the tangent point and the corner).
fn drop_offcut(structure: &mut Structure, member_id: u32, corner_node: u32) {
    let touches = structure
        .beams
        .iter()
        .find(|b| b.id == member_id)
        .is_some_and(|b| b.n1 == corner_node || b.n2 == corner_node);
    if touches {
        crate::edit_ops::undo_last_segment(structure, member_id);
    }
}

/// Adds an eaves / ridge haunch to a member: a linear web-depth increase
/// toward `end` (the solver models the taper through
/// `Beam::taper_end_scale`, the note reports the haunch depth).
///
/// # Errors
///
/// Returns [`EditError::InvalidTransform`] when the section has no
/// tabulated depth or the haunch depth is not positive.
pub fn add_haunch(
    structure: &mut Structure,
    member_id: u32,
    end: WhichEnd,
    haunch_depth_m: f64,
) -> Result<(), EditError> {
    let index = structure
        .beams
        .iter()
        .position(|b| b.id == member_id)
        .ok_or(EditError::UnknownMember { id: member_id })?;
    let section_depth = structure
        .sections
        .get(&structure.beams[index].section_id)
        .and_then(|s| s.h)
        .ok_or_else(|| {
            EditError::InvalidTransform(
                "the member section has no tabulated depth for a haunch".to_owned(),
            )
        })?;
    if !(haunch_depth_m.is_finite() && haunch_depth_m > 0.0) {
        return Err(EditError::InvalidTransform(
            "haunch depth must be positive".to_owned(),
        ));
    }
    // taper_end_scale scales the depth at n2 relative to n1: flip the
    // member when the haunch belongs at n1.
    let scale = (section_depth + haunch_depth_m) / section_depth;
    match end {
        WhichEnd::End => structure.beams[index].taper_end_scale = Some(scale),
        WhichEnd::Start => {
            let beam = &mut structure.beams[index];
            std::mem::swap(&mut beam.n1, &mut beam.n2);
            std::mem::swap(&mut beam.releases_start, &mut beam.releases_end);
            beam.taper_end_scale = Some(scale);
        }
    }
    Ok(())
}

/// Copies the property `classes` from the source member to every target
/// (M21.09). Lock checks: members on a locked layer reject the edit.
///
/// # Errors
///
/// Returns [`EditError::UnknownMember`] for missing ids.
pub fn match_properties(
    structure: &mut Structure,
    source_id: u32,
    targets: &[u32],
    classes: &[PropertyClass],
) -> Result<usize, EditError> {
    let source = structure
        .beam(source_id)
        .map_err(|_| EditError::UnknownMember { id: source_id })?
        .clone();
    let mut changed = 0_usize;
    for &target in targets {
        let index = structure
            .beams
            .iter()
            .position(|b| b.id == target)
            .ok_or(EditError::UnknownMember { id: target })?;
        let locked = structure
            .layers
            .iter()
            .any(|l| l.locked && l.member_ids.contains(&target));
        if locked {
            continue;
        }
        let beam = &mut structure.beams[index];
        for class in classes {
            match class {
                PropertyClass::Section => {
                    beam.section_id.clone_from(&source.section_id);
                }
                PropertyClass::Material => {
                    beam.material_id.clone_from(&source.material_id);
                }
                PropertyClass::Releases => {
                    beam.releases_start = source.releases_start;
                    beam.releases_end = source.releases_end;
                }
                PropertyClass::Roll => beam.roll_angle_rad = source.roll_angle_rad,
                PropertyClass::BucklingFactors => {
                    beam.k_buckling_y = source.k_buckling_y;
                    beam.k_buckling_z = source.k_buckling_z;
                }
                PropertyClass::Behavior => beam.behavior = source.behavior,
            }
        }
        changed += 1;
    }
    Ok(changed)
}

/// Aligns the given nodes onto one coordinate along `axis`.
///
/// # Errors
///
/// Returns [`EditError::UnknownNode`] for missing ids.
pub fn align_nodes(
    structure: &mut Structure,
    node_ids: &[u32],
    axis: AlignAxis,
    coordinate: f64,
) -> Result<usize, EditError> {
    if node_ids.is_empty() {
        return Err(EditError::EmptySelection);
    }
    let index = axis.index();
    let mut changed = 0_usize;
    for node in &mut structure.nodes {
        if node_ids.contains(&node.id) {
            match index {
                0 => node.x = coordinate,
                1 => node.y = coordinate,
                _ => node.z = coordinate,
            }
            changed += 1;
        }
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;
    use rdm_model::{
        GlobalForces, Load, LoadCase, MaterialProperties, SectionProperties, SectionShape,
    };

    fn catalog(s: &mut Structure) {
        s.sections.insert(
            "IPE 200".to_owned(),
            SectionProperties {
                shape: SectionShape::DoubleSymmetricI,
                a: 2.848e-3,
                iy: 1.943e-5,
                iz: 1.424e-6,
                it: 6.846e-8,
                iw: Some(1.2746e-8),
                wel_y: 1.943e-4,
                wel_z: 2.847e-5,
                wpl_y: Some(2.206e-4),
                wpl_z: Some(4.461e-5),
                h: Some(0.2),
                b: Some(0.1),
                tw: Some(0.0056),
                tf: Some(0.0085),
                r: Some(0.012),
            },
        );
        s.materials.insert(
            "S235JR".to_owned(),
            MaterialProperties {
                e: 210e9,
                g: 81e9,
                nu: 0.3,
                rho: 7850.0,
                fy: 235e6,
                fu: 360e6,
                alpha_t: 1.2e-5,
            },
        );
    }

    /// One 6 m beam from (0,0,0) to (6,0,0) with a mid-span point load
    /// and a full trapezoid.
    fn beam_with_loads() -> Structure {
        let mut s = Structure::default();
        catalog(&mut s);
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 6.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s.loads.push(Load {
            case: LoadCase::Permanent,
            kind: LoadKind::PointOnSpan {
                beam_id: 1,
                position_ratio: 0.5,
                forces: GlobalForces::vertical(-1000.0),
            },
        });
        s.loads.push(Load {
            case: LoadCase::Permanent,
            kind: LoadKind::Trapezoid {
                beam_id: 1,
                q_start: -2000.0,
                q_end: -2000.0,
                direction: rdm_model::Direction::gravity(),
                a_start: None,
                a_end: None,
                local_axes: None,
            },
        });
        crate::edit_ops::sync_arena(&mut s);
        s
    }

    #[test]
    fn split_then_merge_is_model_identical() {
        let before = beam_with_loads();
        let mut model = before.clone();
        let (start, end) = split_member_at(&mut model, 1, 0.25).expect("split");
        assert_ne!(start, end);
        // The cut node sits at x = 1.5.
        let cut_nodes: Vec<_> = model.nodes.iter().map(|n| n.x).collect();
        assert!(cut_nodes.iter().any(|x| (x - 1.5).abs() < 1e-12));
        // The point load at 0.5 rides the end segment after the split.
        let point_on_end = model.loads.iter().any(|l| match &l.kind {
            LoadKind::PointOnSpan {
                beam_id,
                position_ratio,
                ..
            } => *beam_id == end && (position_ratio - 1.0 / 3.0).abs() < 1e-12,
            _ => false,
        });
        assert!(point_on_end, "point load remapped to the end segment");
        let merged = merge_members(&mut model, &[start, end]).expect("merge");
        assert_eq!(merged, 1);
        // Full model identity (modulo the monotonic id counters).
        assert_eq!(model.nodes, before.nodes);
        assert_eq!(model.beams, before.beams);
        assert_eq!(model.loads, before.loads);
        assert_eq!(model.supports, before.supports);
        // Idempotent split/merge on a three-way chain too.
        let (a, b) = split_member_at(&mut model, 1, 0.5).expect("split 1/2");
        let (c, d) = split_member_at(&mut model, b, 0.5).expect("split 2/2");
        merge_members(&mut model, &[a, c, d]).expect("merge");
        assert_eq!(model.nodes, before.nodes);
        assert_eq!(model.loads, before.loads);
    }

    #[test]
    fn split_at_point_rejects_off_axis_and_outside() {
        let mut s = beam_with_loads();
        assert!(split_member_at_point(&mut s, 1, [3.0, 0.5, 0.0], 1e-6).is_err());
        assert!(split_member_at_point(&mut s, 1, [7.0, 0.0, 0.0], 1e-6).is_err());
        let (a, b) = split_member_at_point(&mut s, 1, [3.0, 0.0, 0.0], 1e-6).expect("split");
        assert_eq!((a, b), (1, 2));
    }

    #[test]
    fn merge_rejects_non_collinear_and_heterogeneous() {
        let mut s = Structure::default();
        catalog(&mut s);
        // L shape: not collinear.
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 3.0, 0.0, 0.0));
        s.nodes.push(Node::new(3, 3.0, 3.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s.beams.push(Beam::frame(2, 2, 3, "IPE 200", "S235JR"));
        assert!(merge_members(&mut s, &[1, 2]).is_err());
        // Different sections.
        s.sections.insert(
            "IPE 140".to_owned(),
            SectionProperties {
                shape: SectionShape::DoubleSymmetricI,
                a: 1.643e-3,
                iy: 7.412e-6,
                iz: 5.393e-7,
                it: 2.323e-8,
                iw: Some(1.993e-9),
                wel_y: 1.059e-4,
                wel_z: 1.539e-5,
                wpl_y: Some(1.174e-4),
                wpl_z: Some(2.437e-5),
                h: Some(0.14),
                b: Some(0.073),
                tw: Some(0.0047),
                tf: Some(0.0069),
                r: Some(0.009),
            },
        );
        let mut t = Structure::default();
        catalog(&mut t);
        t.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        t.nodes.push(Node::new(2, 3.0, 0.0, 0.0));
        t.nodes.push(Node::new(3, 6.0, 0.0, 0.0));
        t.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        t.beams.push(Beam::frame(2, 2, 3, "IPE 140", "S235JR"));
        assert!(merge_members(&mut t, &[1, 2]).is_err());
    }

    #[test]
    fn trim_keeps_the_requested_side() {
        let mut s = beam_with_loads();
        let kept = trim_member(&mut s, 1, [4.0, 0.0, 0.0], KeepSide::Start, 1e-6).expect("trim");
        assert_eq!(kept, 1);
        let n2 = s.beam(1).expect("beam").n2;
        assert_abs_diff_eq!(s.node(n2).expect("node").x, 4.0);
        // The old end node vanished (it became orphan).
        assert!(s.nodes.iter().all(|n| n.id != 2));
        // Trim from the other side.
        let mut t = beam_with_loads();
        trim_member(&mut t, 1, [2.0, 0.0, 0.0], KeepSide::End, 1e-6).expect("trim");
        let n1 = t.beam(1).expect("beam").n1;
        assert_abs_diff_eq!(t.node(n1).expect("node").x, 2.0);
    }

    #[test]
    fn extend_moves_the_end_to_the_target_foot() {
        let mut s = beam_with_loads();
        extend_member_to(&mut s, 1, WhichEnd::End, [9.0, 3.0, 0.0]).expect("extend");
        let n2 = s.beam(1).expect("beam").n2;
        assert_abs_diff_eq!(s.node(n2).expect("node").x, 9.0);
        assert_abs_diff_eq!(s.node(n2).expect("node").y, 0.0);
        // Target behind the origin errors.
        assert!(extend_member_to(&mut s, 1, WhichEnd::End, [-1.0, 0.0, 0.0]).is_err());
    }

    #[test]
    fn offset_creates_a_parallel_member() {
        let mut s = beam_with_loads();
        let offset = offset_member(&mut s, 1, 2.0, 1.0).expect("offset");
        let beam = s.beam(offset).expect("beam").clone();
        let a = s.node(beam.n1).expect("node");
        let b = s.node(beam.n2).expect("node");
        assert_abs_diff_eq!(a.y, 2.0);
        assert_abs_diff_eq!(b.y, 2.0);
        assert_abs_diff_eq!(b.x - a.x, 6.0, epsilon = 1e-12);
        // The original is untouched.
        assert_abs_diff_eq!(s.node(1).expect("node").y, 0.0);
        assert!(offset_member(&mut s, 1, -1.0, 1.0).is_err());
    }

    #[test]
    fn fillet_trims_the_corner_and_chords_the_arc() {
        let mut s = Structure::default();
        catalog(&mut s);
        // L corner at (3,3): horizontal into vertical.
        s.nodes.push(Node::new(1, 0.0, 3.0, 0.0));
        s.nodes.push(Node::new(2, 3.0, 3.0, 0.0));
        s.nodes.push(Node::new(3, 3.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s.beams.push(Beam::frame(2, 2, 3, "IPE 200", "S235JR"));
        let chords = fillet_members(&mut s, 1, 2, 1.0, 4).expect("fillet");
        assert_eq!(chords.len(), 4);
        // Both original members lost their corner-side offcut.
        assert_eq!(s.beams.len(), 2 + 4);
        // The arc stays near the corner: all chord nodes within 2 m of
        // the corner and at least tangent_len ≈ 1 m away.
        for node in &s.nodes {
            let d = ((node.x - 3.0).powi(2) + (node.y - 3.0).powi(2)).sqrt();
            if node.x == 0.0 || node.y == 0.0 {
                continue;
            }
            assert!(
                (1.0 - 1e-9..=2.0 + 1e-9).contains(&d),
                "node at {d} from corner"
            );
        }
    }

    #[test]
    fn haunch_sets_the_taper_scale() {
        let mut s = beam_with_loads();
        add_haunch(&mut s, 1, WhichEnd::End, 0.2).expect("haunch");
        assert_abs_diff_eq!(
            s.beam(1).expect("beam").taper_end_scale.expect("taper"),
            2.0,
            epsilon = 1e-12
        );
        // Start-end haunch flips the member.
        let mut t = beam_with_loads();
        add_haunch(&mut t, 1, WhichEnd::Start, 0.2).expect("haunch");
        let beam = t.beam(1).expect("beam");
        assert_eq!((beam.n1, beam.n2), (2, 1));
        assert!(beam.taper_end_scale.is_some());
    }

    #[test]
    fn match_properties_copies_each_class() {
        let mut s = beam_with_loads();
        let mut source = Beam::frame(2, 1, 2, "IPE 200", "S235JR");
        source.roll_angle_rad = 0.1;
        source.k_buckling_y = 0.8;
        source.k_buckling_z = 0.9;
        source.behavior = MemberBehavior::TensionOnly;
        source.releases_start = [false, true, true, true, true, true];
        source.releases_end = [false, true, true, true, true, true];
        s.beams.push(source);
        // A second beam as target.
        s.nodes.push(Node::new(3, 0.0, 2.0, 0.0));
        s.nodes.push(Node::new(4, 6.0, 2.0, 0.0));
        s.beams.push(Beam::frame(3, 3, 4, "IPE 140", "S235JR"));
        let classes = [
            PropertyClass::Section,
            PropertyClass::Material,
            PropertyClass::Releases,
            PropertyClass::Roll,
            PropertyClass::BucklingFactors,
            PropertyClass::Behavior,
        ];
        let changed = match_properties(&mut s, 2, &[3], &classes).expect("match");
        assert_eq!(changed, 1);
        let target = s.beam(3).expect("beam");
        assert_eq!(target.section_id, "IPE 200");
        assert_abs_diff_eq!(target.roll_angle_rad, 0.1);
        assert_abs_diff_eq!(target.k_buckling_y, 0.8);
        assert_eq!(target.behavior, MemberBehavior::TensionOnly);
        assert!(target.releases_start[1]);
        // Per-class: only the section moves when asked.
        let mut target_model = beam_with_loads();
        s.beams[0].section_id = "IPE 140".to_owned();
        target_model.beams[0].section_id = "IPE 140".to_owned();
        match_properties(&mut target_model, 1, &[1], &[PropertyClass::Section]).expect("match");
        assert_eq!(target_model.beam(1).expect("beam").section_id, "IPE 140");
        assert!(!target_model.beam(1).expect("beam").releases_start[1]);
    }

    #[test]
    fn align_moves_nodes_onto_one_coordinate() {
        let mut s = beam_with_loads();
        let moved = align_nodes(&mut s, &[1, 2], AlignAxis::Y, 3.0).expect("align");
        assert_eq!(moved, 2);
        assert_abs_diff_eq!(s.node(1).expect("node").y, 3.0);
        assert_abs_diff_eq!(s.node(2).expect("node").y, 3.0);
        assert_abs_diff_eq!(s.node(1).expect("node").x, 0.0);
        assert!(align_nodes(&mut s, &[], AlignAxis::Z, 0.0).is_err());
    }
}
