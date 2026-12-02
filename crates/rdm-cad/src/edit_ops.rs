//! M21.04–M21.06 — continuous draw, move / copy / rotate / mirror and
//! arrays (linear, polar, path).
//!
//! All operations allocate ids through the monotonic `next_ids` arena
//! (never re-used), transform nodes referenced by the selection and
//! carry the attached loads / supports along:
//!
//! - **Move** translates the nodes of the selected members in place
//!   (boundary nodes stretch the unselected members, loads and supports
//!   follow automatically since they key on node / member ids).
//! - **Copy / rotate / mirror with copy** clones the whole selection
//!   (nodes, members, supports, nodal loads, span loads, roles) leaving
//!   the original untouched.

use rdm_model::{Beam, MemberBehavior, Node, Structure, Support};

use crate::geom::{mirror_point, rotate_about_axis, unit_dir};

/// Editing errors surfaced to the UI.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum EditError {
    /// A member id does not exist.
    #[error("unknown member {id}")]
    UnknownMember {
        /// Missing member id.
        id: u32,
    },
    /// A node id does not exist.
    #[error("unknown node {id}")]
    UnknownNode {
        /// Missing node id.
        id: u32,
    },
    /// The selection is empty.
    #[error("empty selection")]
    EmptySelection,
    /// The monotonic id arena is exhausted.
    #[error("id arena exhausted for {family}")]
    IdExhausted {
        /// Arena family name.
        family: &'static str,
    },
    /// A transform request is degenerate (zero spacing, zero radius, …).
    #[error("invalid transform: {0}")]
    InvalidTransform(String),
}

/// Re-seeds the id arenas past the highest existing ids (idempotent;
/// legacy payloads or test fixtures may carry manually-pushed ids).
pub(crate) fn sync_arena(structure: &mut Structure) {
    let mut next_ids = structure.next_ids;
    next_ids.observe_structure(structure);
    structure.next_ids = next_ids;
}

/// Allocates the next monotonic node id.
pub(crate) fn alloc_node(structure: &mut Structure) -> Result<u32, EditError> {
    let id = structure.next_ids.node;
    if id == u32::MAX {
        return Err(EditError::IdExhausted { family: "node" });
    }
    structure.next_ids.node = id.saturating_add(1);
    Ok(id)
}

/// Allocates the next monotonic member id.
pub(crate) fn alloc_member(structure: &mut Structure) -> Result<u32, EditError> {
    let id = structure.next_ids.member;
    if id == u32::MAX {
        return Err(EditError::IdExhausted { family: "member" });
    }
    structure.next_ids.member = id.saturating_add(1);
    Ok(id)
}

/// Id of the node at `p` when one exists within `tol`, else `None`.
#[must_use]
pub fn node_at(structure: &Structure, p: [f64; 3], tol: f64) -> Option<u32> {
    structure.nodes.iter().find_map(|n| {
        let d = [n.x - p[0], n.y - p[1], n.z - p[2]];
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2] <= tol * tol).then_some(n.id)
    })
}

/// Draws one member between two points, reusing coincident nodes
/// (tolerance `tol`) — the single segment step of continuous draw.
///
/// # Errors
///
/// Returns [`EditError::InvalidTransform`] for zero-length segments and
/// [`EditError::UnknownMember`] when a referenced section/material is
/// missing (sections are resolved by the caller's catalog fill).
pub fn draw_segment(
    structure: &mut Structure,
    from: [f64; 3],
    to: [f64; 3],
    section_id: &str,
    material_id: &str,
    behavior: MemberBehavior,
    tol: f64,
) -> Result<(u32, u32, u32), EditError> {
    sync_arena(structure);
    let len2 = (to[0] - from[0]).powi(2) + (to[1] - from[1]).powi(2) + (to[2] - from[2]).powi(2);
    if len2 <= tol * tol {
        return Err(EditError::InvalidTransform(
            "zero-length segment".to_owned(),
        ));
    }
    let n1 = if let Some(existing) = node_at(structure, from, tol) {
        existing
    } else {
        let id = alloc_node(structure)?;
        structure
            .nodes
            .push(Node::new(id, from[0], from[1], from[2]));
        id
    };
    let n2 = if let Some(existing) = node_at(structure, to, tol) {
        existing
    } else {
        let id = alloc_node(structure)?;
        structure.nodes.push(Node::new(id, to[0], to[1], to[2]));
        id
    };
    let member_id = alloc_member(structure)?;
    let mut beam = Beam::frame(member_id, n1, n2, section_id, material_id);
    beam.behavior = behavior;
    if behavior != MemberBehavior::Standard {
        beam.releases_start = Beam::truss(0, 0, 0, "", "").releases_start;
        beam.releases_end = Beam::truss(0, 0, 0, "", "").releases_end;
    }
    structure.beams.push(beam);
    Ok((member_id, n1, n2))
}

/// Continuous draw: draws the whole polyline in one call; consecutive
/// segments share nodes (and connect to coincident existing nodes).
///
/// # Errors
///
/// Propagates [`draw_segment`] errors; leaves the structure untouched on
/// the first failure (atomic).
pub fn draw_polyline(
    structure: &mut Structure,
    points: &[[f64; 3]],
    section_id: &str,
    material_id: &str,
    behavior: MemberBehavior,
    tol: f64,
) -> Result<Vec<u32>, EditError> {
    if points.len() < 2 {
        return Err(EditError::InvalidTransform(
            "a polyline needs at least 2 points".to_owned(),
        ));
    }
    let mut drawn = Vec::with_capacity(points.len() - 1);
    for window in points.windows(2) {
        match draw_segment(
            structure,
            window[0],
            window[1],
            section_id,
            material_id,
            behavior,
            tol,
        ) {
            Ok((member_id, _, _)) => drawn.push(member_id),
            Err(e) => {
                // Atomic: roll the freshly drawn segments back.
                for id in drawn {
                    undo_last_segment(structure, id);
                }
                return Err(e);
            }
        }
    }
    Ok(drawn)
}

/// Closes a drawn polyline: adds the closing member from the last to the
/// first drawn point (no-op error when already closed).
///
/// # Errors
///
/// Propagates [`draw_segment`] errors.
pub fn close_polyline(
    structure: &mut Structure,
    drawn: &[u32],
    tol: f64,
) -> Result<u32, EditError> {
    let (Some(&first_id), Some(&last_id)) = (drawn.first(), drawn.last()) else {
        return Err(EditError::EmptySelection);
    };
    let first_beam = structure
        .beam(first_id)
        .map_err(|_| EditError::UnknownMember { id: first_id })?
        .clone();
    let last = structure
        .beam(last_id)
        .map_err(|_| EditError::UnknownMember { id: last_id })?
        .n2;
    let already_closed = first_beam.n1 == last
        || structure.beams.iter().any(|b| {
            (b.n1 == first_beam.n1 && b.n2 == last) || (b.n2 == first_beam.n1 && b.n1 == last)
        });
    if already_closed {
        return Err(EditError::InvalidTransform(
            "polyline already closed".to_owned(),
        ));
    }
    let p1 = node_position(structure, first_beam.n1)?;
    let p2 = node_position(structure, last)?;
    let (member_id, _, _) = draw_segment(
        structure,
        p1,
        p2,
        &first_beam.section_id,
        &first_beam.material_id,
        MemberBehavior::Standard,
        tol,
    )?;
    Ok(member_id)
}

/// Undoes the last drawn segment: deletes the member and the nodes it
/// monopolised (silently tolerates a member that is already gone).
pub fn undo_last_segment(structure: &mut Structure, member_id: u32) {
    let Some(position) = structure.beams.iter().position(|b| b.id == member_id) else {
        return;
    };
    let beam = structure.beams.remove(position);
    for node_id in [beam.n1, beam.n2] {
        let still_used = structure
            .beams
            .iter()
            .any(|b| b.n1 == node_id || b.n2 == node_id)
            || structure.supports.iter().any(|s| s.node_id == node_id)
            || structure.loads.iter().any(|l| match &l.kind {
                rdm_model::LoadKind::Nodal { node_id: n, .. } => *n == node_id,
                _ => false,
            });
        if !still_used {
            structure.nodes.retain(|n| n.id != node_id);
        }
    }
}

/// Position of a node.
///
/// # Errors
///
/// Returns [`EditError::UnknownNode`] for missing ids.
pub fn node_position(structure: &Structure, node_id: u32) -> Result<[f64; 3], EditError> {
    let n = structure
        .node(node_id)
        .map_err(|_| EditError::UnknownNode { id: node_id })?;
    Ok([n.x, n.y, n.z])
}

/// Node ids referenced by the given members (deduplicated, stable order).
#[must_use]
pub fn member_nodes(structure: &Structure, member_ids: &[u32]) -> Vec<u32> {
    let mut nodes = Vec::new();
    for beam in &structure.beams {
        if member_ids.contains(&beam.id) {
            for n in [beam.n1, beam.n2] {
                if !nodes.contains(&n) {
                    nodes.push(n);
                }
            }
        }
    }
    nodes
}

/// Validates the selection exists.
///
/// # Errors
///
/// Returns [`EditError::UnknownMember`] / [`EditError::EmptySelection`].
pub fn check_selection(structure: &Structure, member_ids: &[u32]) -> Result<(), EditError> {
    if member_ids.is_empty() {
        return Err(EditError::EmptySelection);
    }
    for &id in member_ids {
        if structure.beam(id).is_err() {
            return Err(EditError::UnknownMember { id });
        }
    }
    Ok(())
}

/// Moves the selection by `delta` (m): every node of the selected
/// members translates; attached supports / loads follow by identity.
///
/// # Errors
///
/// Propagates [`check_selection`] errors; atomic on failure.
pub fn move_members(
    structure: &mut Structure,
    member_ids: &[u32],
    delta: [f64; 3],
) -> Result<Vec<u32>, EditError> {
    check_selection(structure, member_ids)?;
    let nodes = member_nodes(structure, member_ids);
    for node in &mut structure.nodes {
        if nodes.contains(&node.id) {
            node.x += delta[0];
            node.y += delta[1];
            node.z += delta[2];
        }
    }
    Ok(nodes)
}

/// Clone payload of one transform-copy operation.
#[derive(Debug, Clone, PartialEq)]
pub struct CopyOutcome {
    /// New node ids, in the order of the source nodes.
    pub new_nodes: Vec<u32>,
    /// New member ids, in the order of the source members.
    pub new_members: Vec<u32>,
}

/// Clones the selection with a point transform applied to the cloned
/// nodes: copies (translate), rotated copies, mirrored copies. Attached
/// supports / loads / roles follow the copies (M21.05 done-criterion).
///
/// # Errors
///
/// Propagates [`check_selection`] and id-arena errors; atomic on failure.
pub fn transformed_copy(
    structure: &mut Structure,
    member_ids: &[u32],
    transform: impl Fn([f64; 3]) -> [f64; 3],
) -> Result<CopyOutcome, EditError> {
    check_selection(structure, member_ids)?;
    sync_arena(structure);
    let source_nodes = member_nodes(structure, member_ids);
    let mut node_map: std::collections::BTreeMap<u32, u32> = std::collections::BTreeMap::new();
    let mut new_nodes = Vec::with_capacity(source_nodes.len());
    for &node_id in &source_nodes {
        let position = node_position(structure, node_id)?;
        let new_id = alloc_node(structure)?;
        let p = transform(position);
        structure.nodes.push(Node::new(new_id, p[0], p[1], p[2]));
        node_map.insert(node_id, new_id);
        new_nodes.push(new_id);
    }
    let mut new_members = Vec::with_capacity(member_ids.len());
    for &source_id in member_ids {
        let beam = structure
            .beam(source_id)
            .map_err(|_| EditError::UnknownMember { id: source_id })?
            .clone();
        let new_id = alloc_member(structure)?;
        let mut copy = beam.clone();
        copy.id = new_id;
        copy.n1 = *node_map
            .get(&beam.n1)
            .ok_or(EditError::UnknownNode { id: beam.n1 })?;
        copy.n2 = *node_map
            .get(&beam.n2)
            .ok_or(EditError::UnknownNode { id: beam.n2 })?;
        structure.beams.push(copy.clone());
        new_members.push(new_id);
        // Span loads on the member follow the copy.
        let span_loads: Vec<rdm_model::Load> = structure
            .loads
            .iter()
            .filter(|l| {
                matches!(&l.kind,
                rdm_model::LoadKind::PointOnSpan { beam_id, .. }
                | rdm_model::LoadKind::Trapezoid { beam_id, .. }
                | rdm_model::LoadKind::Thermal { beam_id, .. } if *beam_id == source_id)
            })
            .copied()
            .collect();
        for load in span_loads {
            let mut copy = load;
            if let rdm_model::LoadKind::PointOnSpan { beam_id, .. }
            | rdm_model::LoadKind::Trapezoid { beam_id, .. }
            | rdm_model::LoadKind::Thermal { beam_id, .. } = &mut copy.kind
            {
                *beam_id = new_id;
            }
            structure.loads.push(copy);
        }
        // Role follows the copy.
        if let Some(role) = structure.member_roles.get(&source_id).cloned() {
            structure.member_roles.insert(new_id, role);
        }
        // Layer membership follows the copy.
        for layer in &mut structure.layers {
            if layer.member_ids.contains(&source_id) {
                layer.member_ids.push(new_id);
            }
        }
    }
    // Nodal loads and supports at the cloned nodes follow.
    let nodal_loads: Vec<rdm_model::Load> = structure
        .loads
        .iter()
        .filter(|l| {
            matches!(&l.kind,
            rdm_model::LoadKind::Nodal { node_id, .. } if source_nodes.contains(node_id))
        })
        .copied()
        .collect();
    for load in nodal_loads {
        let mut copy = load;
        if let rdm_model::LoadKind::Nodal { node_id, .. } = &mut copy.kind {
            *node_id = *node_map
                .get(node_id)
                .ok_or(EditError::UnknownNode { id: *node_id })?;
        }
        structure.loads.push(copy);
    }
    let supports: Vec<Support> = structure
        .supports
        .iter()
        .filter(|s| source_nodes.contains(&s.node_id))
        .copied()
        .collect();
    for support in supports {
        let mut copy = support;
        copy.node_id = *node_map
            .get(&support.node_id)
            .ok_or(EditError::UnknownNode {
                id: support.node_id,
            })?;
        structure.supports.push(copy);
    }
    Ok(CopyOutcome {
        new_nodes,
        new_members,
    })
}

/// Copies the selection by `delta` (m).
///
/// # Errors
///
/// Propagates [`transformed_copy`] errors.
pub fn copy_members(
    structure: &mut Structure,
    member_ids: &[u32],
    delta: [f64; 3],
) -> Result<CopyOutcome, EditError> {
    transformed_copy(structure, member_ids, |p| {
        [p[0] + delta[0], p[1] + delta[1], p[2] + delta[2]]
    })
}

/// Rotates the selection in plan about `base` by `angle_rad`, optionally
/// as rotated copies.
///
/// # Errors
///
/// Propagates [`check_selection`] / [`transformed_copy`] errors.
pub fn rotate_members(
    structure: &mut Structure,
    member_ids: &[u32],
    base: [f64; 3],
    angle_rad: f64,
    copy: bool,
) -> Result<CopyOutcome, EditError> {
    if copy {
        transformed_copy(structure, member_ids, |p| {
            rotate_about_axis(p, base, [0.0, 0.0, 1.0], angle_rad)
        })
    } else {
        check_selection(structure, member_ids)?;
        let nodes = member_nodes(structure, member_ids);
        for node in &mut structure.nodes {
            if nodes.contains(&node.id) {
                let p =
                    rotate_about_axis([node.x, node.y, node.z], base, [0.0, 0.0, 1.0], angle_rad);
                node.x = p[0];
                node.y = p[1];
                node.z = p[2];
            }
        }
        Ok(CopyOutcome {
            new_nodes: nodes,
            new_members: member_ids.to_vec(),
        })
    }
}

/// Mirrors the selection across the plane through `point` with unit
/// normal `normal`, optionally as mirrored copies.
///
/// # Errors
///
/// Propagates [`check_selection`] / [`transformed_copy`] errors; the
/// normal must be unit-length (caller normalises).
pub fn mirror_members(
    structure: &mut Structure,
    member_ids: &[u32],
    point: [f64; 3],
    normal: [f64; 3],
    copy: bool,
) -> Result<CopyOutcome, EditError> {
    if copy {
        transformed_copy(structure, member_ids, |p| mirror_point(p, point, normal))
    } else {
        check_selection(structure, member_ids)?;
        let nodes = member_nodes(structure, member_ids);
        for node in &mut structure.nodes {
            if nodes.contains(&node.id) {
                let p = mirror_point([node.x, node.y, node.z], point, normal);
                node.x = p[0];
                node.y = p[1];
                node.z = p[2];
            }
        }
        Ok(CopyOutcome {
            new_nodes: nodes,
            new_members: member_ids.to_vec(),
        })
    }
}

/// Linear array: `count` copies at `spacing` along `direction`
/// (normalised internally). Copy 1 sits at `spacing·direction`.
///
/// # Errors
///
/// Propagates [`copy_members`] errors; rejects non-positive counts and
/// spacings.
pub fn linear_array(
    structure: &mut Structure,
    member_ids: &[u32],
    direction: [f64; 3],
    count: u32,
    spacing: f64,
) -> Result<Vec<CopyOutcome>, EditError> {
    check_selection(structure, member_ids)?;
    if count == 0 {
        return Err(EditError::InvalidTransform(
            "array count must be ≥ 1".to_owned(),
        ));
    }
    let Some(unit) = unit_dir([0.0; 3], direction) else {
        return Err(EditError::InvalidTransform(
            "array direction must be non-zero".to_owned(),
        ));
    };
    if !(spacing.is_finite() && spacing > 0.0) {
        return Err(EditError::InvalidTransform(
            "array spacing must be positive".to_owned(),
        ));
    }
    let mut outcomes = Vec::with_capacity(count as usize);
    for step in 1..=count {
        let d = spacing * f64::from(step);
        outcomes.push(copy_members(
            structure,
            member_ids,
            [unit[0] * d, unit[1] * d, unit[2] * d],
        )?);
    }
    Ok(outcomes)
}

/// Polar array (CAD convention): `count` is the total number of array
/// elements *including* the original selection; `count − 1` rotated
/// copies land at `i · total_angle / count` for `i = 1..count − 1`
/// (a full-circle array never duplicates the original).
///
/// # Errors
///
/// Propagates [`rotate_members`] errors; rejects counts below 2.
pub fn polar_array(
    structure: &mut Structure,
    member_ids: &[u32],
    center: [f64; 3],
    count: u32,
    total_angle_rad: f64,
) -> Result<Vec<CopyOutcome>, EditError> {
    check_selection(structure, member_ids)?;
    if count < 2 {
        return Err(EditError::InvalidTransform(
            "a polar array needs at least 2 elements (original + copy)".to_owned(),
        ));
    }
    let mut outcomes = Vec::with_capacity(count as usize - 1);
    for step in 1..count {
        let angle = total_angle_rad * f64::from(step) / f64::from(count);
        outcomes.push(rotate_members(structure, member_ids, center, angle, true)?);
    }
    Ok(outcomes)
}

/// Path array: `count` copies distributed along the polyline `path`
/// (cumulative chord length; each copy translated to its station).
///
/// # Errors
///
/// Propagates [`copy_members`] errors; rejects degenerate paths.
pub fn path_array(
    structure: &mut Structure,
    member_ids: &[u32],
    path: &[[f64; 3]],
    count: u32,
) -> Result<Vec<CopyOutcome>, EditError> {
    check_selection(structure, member_ids)?;
    if count == 0 {
        return Err(EditError::InvalidTransform(
            "array count must be ≥ 1".to_owned(),
        ));
    }
    if path.len() < 2 {
        return Err(EditError::InvalidTransform(
            "array path needs at least 2 points".to_owned(),
        ));
    }
    // Cumulative chord length of the path.
    let mut stations = vec![0.0_f64];
    for window in path.windows(2) {
        let seg = [
            window[1][0] - window[0][0],
            window[1][1] - window[0][1],
            window[1][2] - window[0][2],
        ];
        let len = (seg[0] * seg[0] + seg[1] * seg[1] + seg[2] * seg[2]).sqrt();
        if len < 1e-12 {
            continue;
        }
        stations.push(stations[stations.len() - 1] + len);
    }
    let total = stations[stations.len() - 1];
    if total < 1e-9 {
        return Err(EditError::InvalidTransform(
            "array path has zero length".to_owned(),
        ));
    }
    // Point at the cumulative distance `target` along the path.
    let point_at = |target: f64| -> [f64; 3] {
        let mut station = 0.0_f64;
        for window in path.windows(2) {
            let seg = [
                window[1][0] - window[0][0],
                window[1][1] - window[0][1],
                window[1][2] - window[0][2],
            ];
            let len = (seg[0] * seg[0] + seg[1] * seg[1] + seg[2] * seg[2]).sqrt();
            if len < 1e-12 {
                continue;
            }
            if target <= station + len
                || window[1]
                    .iter()
                    .zip(path[path.len() - 1].iter())
                    .all(|(a, b)| (a - b).abs() < 1e-12)
            {
                let t = ((target - station) / len).clamp(0.0, 1.0);
                return [
                    window[0][0] + t * seg[0],
                    window[0][1] + t * seg[1],
                    window[0][2] + t * seg[2],
                ];
            }
            station += len;
        }
        path[path.len() - 1]
    };
    let mut outcomes = Vec::with_capacity(count as usize);
    for step in 1..=count {
        let target = total * f64::from(step) / f64::from(count);
        let station = point_at(target);
        let origin = path[0];
        outcomes.push(copy_members(
            structure,
            member_ids,
            [
                station[0] - origin[0],
                station[1] - origin[1],
                station[2] - origin[2],
            ],
        )?);
    }
    Ok(outcomes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;
    use rdm_model::{GlobalForces, Load, LoadCase, LoadKind, MemberRole, Support};

    fn catalog(s: &mut Structure) {
        use rdm_model::{MaterialProperties, SectionProperties, SectionShape};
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

    /// One 6 m portal frame: 2 columns + 1 rafter, supports + loads.
    fn portal() -> Structure {
        let mut s = Structure::default();
        catalog(&mut s);
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 0.0, 0.0, 5.0));
        s.nodes.push(Node::new(3, 6.0, 0.0, 5.0));
        s.nodes.push(Node::new(4, 6.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s.beams.push(Beam::frame(2, 2, 3, "IPE 200", "S235JR"));
        s.beams.push(Beam::frame(3, 3, 4, "IPE 200", "S235JR"));
        s.supports.push(Support {
            node_id: 1,
            locked_dofs: [true, true, true, false, false, false],
            spring_stiffness: [0.0; 6],
            incline: None,
            settlement: [0.0; 6],
        });
        s.supports.push(Support {
            node_id: 4,
            locked_dofs: [false, true, true, false, false, false],
            spring_stiffness: [0.0; 6],
            incline: None,
            settlement: [0.0; 6],
        });
        s.loads.push(Load {
            case: LoadCase::Permanent,
            kind: LoadKind::Nodal {
                node_id: 2,
                forces: GlobalForces::vertical(-1000.0),
            },
        });
        s.loads.push(Load {
            case: LoadCase::Permanent,
            kind: LoadKind::Trapezoid {
                beam_id: 2,
                q_start: -2000.0,
                q_end: -2000.0,
                direction: rdm_model::Direction::gravity(),
                a_start: None,
                a_end: None,
                local_axes: None,
            },
        });
        s.member_roles.insert(2, MemberRole::Purlin);
        crate::edit_ops::sync_arena(&mut s);
        s
    }

    #[test]
    fn continuous_draw_reuses_coincident_nodes() {
        let mut s = Structure::default();
        catalog(&mut s);
        let drawn = draw_polyline(
            &mut s,
            &[
                [0.0, 0.0, 0.0],
                [4.0, 0.0, 0.0],
                [4.0, 3.0, 0.0],
                [0.0, 3.0, 0.0],
            ],
            "IPE 200",
            "S235JR",
            MemberBehavior::Standard,
            1e-6,
        )
        .expect("draw");
        assert_eq!(drawn.len(), 3);
        // 3 segments share nodes: 4 distinct nodes total.
        assert_eq!(s.nodes.len(), 4);
        let closing = close_polyline(&mut s, &drawn, 1e-6).expect("close");
        assert_eq!(s.beams.len(), 4);
        // Closing again errors.
        assert!(close_polyline(&mut s, &drawn, 1e-6).is_err());
        // Undo last segment removes the closing member and no nodes.
        undo_last_segment(&mut s, closing);
        assert_eq!(s.beams.len(), 3);
        assert_eq!(s.nodes.len(), 4);
    }

    #[test]
    fn zero_length_draw_is_rejected_atomically() {
        let mut s = Structure::default();
        catalog(&mut s);
        let err = draw_polyline(
            &mut s,
            &[[0.0, 0.0, 0.0], [3.0, 0.0, 0.0], [3.0, 0.0, 0.0]],
            "IPE 200",
            "S235JR",
            MemberBehavior::Standard,
            1e-6,
        );
        assert!(matches!(err, Err(EditError::InvalidTransform(_))));
        // Atomic rollback: the first segment is gone again.
        assert_eq!(s.beams.len(), 0);
        assert_eq!(s.nodes.len(), 0);
    }

    #[test]
    fn move_translates_nodes_and_attached_entities_follow_by_identity() {
        let mut s = portal();
        let moved = move_members(&mut s, &[1, 2, 3], [1.0, 2.0, 0.0]).expect("move");
        assert_eq!(moved.len(), 4);
        assert_abs_diff_eq!(s.node(1).expect("n").y, 2.0);
        assert_abs_diff_eq!(s.node(2).expect("n").z, 5.0);
        // Supports and loads keep their ids (they follow by identity).
        assert_eq!(s.supports[0].node_id, 1);
        assert!(matches!(
            &s.loads[0].kind,
            LoadKind::Nodal { node_id: 2, .. }
        ));
    }

    #[test]
    fn copy_clones_attached_loads_and_supports() {
        let mut s = portal();
        let outcome = copy_members(&mut s, &[1, 2, 3], [0.0, 6.0, 0.0]).expect("copy");
        assert_eq!(outcome.new_members.len(), 3);
        assert_eq!(outcome.new_nodes.len(), 4);
        // 4 new nodes, 3 new members, 2 new supports, 2 new loads.
        assert_eq!(s.nodes.len(), 8);
        assert_eq!(s.beams.len(), 6);
        assert_eq!(s.supports.len(), 4);
        assert_eq!(s.loads.len(), 4);
        // The original is untouched.
        assert_abs_diff_eq!(s.node(1).expect("n").y, 0.0);
        // The copy carries the loads: the nodal load rides the cloned
        // node and the trapezoid rides the cloned member.
        let node_copy = outcome.new_nodes[1];
        let member_copy = outcome.new_members[1];
        assert!(s.loads.iter().any(|l| matches!(
            &l.kind,
            LoadKind::Nodal { node_id, .. } if *node_id == node_copy
        )));
        assert!(s.loads.iter().any(|l| matches!(
            &l.kind,
            LoadKind::Trapezoid { beam_id, .. } if *beam_id == member_copy
        )));
        // The role follows the copy.
        assert_eq!(
            s.member_roles.get(&outcome.new_members[1]),
            Some(&MemberRole::Purlin)
        );
    }

    #[test]
    fn rotate_copies_turn_about_the_base() {
        let mut s = Structure::default();
        catalog(&mut s);
        draw_polyline(
            &mut s,
            &[[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]],
            "IPE 200",
            "S235JR",
            MemberBehavior::Standard,
            1e-6,
        )
        .expect("draw");
        let outcome =
            rotate_members(&mut s, &[1], [0.0; 3], 90f64.to_radians(), true).expect("rotate");
        let new_node = s.node(outcome.new_nodes[1]).expect("node");
        assert_abs_diff_eq!(new_node.x, 0.0, epsilon = 1e-9);
        assert_abs_diff_eq!(new_node.y, 4.0, epsilon = 1e-9);
        // In-place rotate moves the original.
        rotate_members(&mut s, &[1], [0.0; 3], 90f64.to_radians(), false).expect("rotate");
        assert_abs_diff_eq!(s.node(2).expect("node").y, 4.0, epsilon = 1e-9);
    }

    #[test]
    fn mirror_copies_flip_across_the_plane() {
        let mut s = portal();
        let outcome = mirror_members(&mut s, &[1, 2, 3], [3.0, 0.0, 0.0], [1.0, 0.0, 0.0], true)
            .expect("mirror");
        // The mirrored column foot sits at x = 6 (mirrored from x = 0).
        let mirrored_foot = s.node(outcome.new_nodes[0]).expect("node");
        assert_abs_diff_eq!(mirrored_foot.x, 6.0, epsilon = 1e-12);
        assert_abs_diff_eq!(mirrored_foot.z, 0.0);
    }

    #[test]
    fn linear_array_builds_a_ten_frame_hall_in_one_command() {
        let mut s = portal(); // one frame at y = 0
        let frame: Vec<u32> = s.beams.iter().map(|b| b.id).collect();
        let outcomes = linear_array(&mut s, &frame, [0.0, 1.0, 0.0], 9, 5.0).expect("array");
        assert_eq!(outcomes.len(), 9);
        // 10 frames total: 10 × 3 members, 10 × 4 nodes.
        assert_eq!(s.beams.len(), 30);
        assert_eq!(s.nodes.len(), 40);
        assert_eq!(s.supports.len(), 20);
        assert_eq!(s.loads.len(), 20);
        // Frame 10 sits at y = 45 m.
        let last_nodes = outcomes[8].new_nodes.clone();
        let y = s.node(last_nodes[0]).expect("node").y;
        assert_abs_diff_eq!(y, 45.0, epsilon = 1e-12);
    }

    #[test]
    fn polar_array_rotates_about_the_center() {
        let mut s = Structure::default();
        catalog(&mut s);
        draw_polyline(
            &mut s,
            &[[3.0, 0.0, 0.0], [5.0, 0.0, 0.0]],
            "IPE 200",
            "S235JR",
            MemberBehavior::Standard,
            1e-6,
        )
        .expect("draw");
        // 4 elements on a full circle: copies at 90°, 180°, 270°.
        let outcomes = polar_array(&mut s, &[1], [0.0; 3], 4, 2.0 * std::f64::consts::PI)
            .expect("polar array");
        assert_eq!(outcomes.len(), 3);
        assert_eq!(s.beams.len(), 4);
        // The last copy is rotated by 270° (atan2 lands in [-π, π]).
        let tip = s.node(outcomes[2].new_nodes[1]).expect("node");
        let angle = tip.y.atan2(tip.x);
        assert_abs_diff_eq!(angle, -90f64.to_radians(), epsilon = 1e-9);
    }

    #[test]
    fn path_array_follows_the_polyline_path() {
        let mut s = Structure::default();
        catalog(&mut s);
        draw_polyline(
            &mut s,
            &[[0.0, 0.0, 0.0], [2.0, 0.0, 0.0]],
            "IPE 200",
            "S235JR",
            MemberBehavior::Standard,
            1e-6,
        )
        .expect("draw");
        let outcomes = path_array(
            &mut s,
            &[1],
            &[[0.0, 0.0, 0.0], [0.0, 6.0, 0.0], [8.0, 6.0, 0.0]],
            2,
        )
        .expect("path array");
        assert_eq!(outcomes.len(), 2);
        // The path totals 14 m (6 + 8): copy 1 sits 7 m along — 1 m into
        // the second leg — and copy 2 at the path end.
        let p = s.node(outcomes[0].new_nodes[0]).expect("node");
        assert_abs_diff_eq!(p.x, 1.0, epsilon = 1e-9);
        assert_abs_diff_eq!(p.y, 6.0, epsilon = 1e-9);
        let p = s.node(outcomes[1].new_nodes[0]).expect("node");
        assert_abs_diff_eq!(p.x, 8.0, epsilon = 1e-9);
        assert_abs_diff_eq!(p.y, 6.0, epsilon = 1e-9);
    }

    #[test]
    fn invalid_selections_and_transforms_error() {
        let mut s = portal();
        assert!(matches!(
            move_members(&mut s, &[], [0.0; 3]),
            Err(EditError::EmptySelection)
        ));
        assert!(matches!(
            move_members(&mut s, &[99], [0.0; 3]),
            Err(EditError::UnknownMember { id: 99 })
        ));
        assert!(linear_array(&mut s, &[1], [1.0, 0.0, 0.0], 0, 3.0).is_err());
        assert!(linear_array(&mut s, &[1], [1.0, 0.0, 0.0], 2, -1.0).is_err());
        assert!(linear_array(&mut s, &[1], [0.0, 0.0, 0.0], 2, 3.0).is_err());
        assert!(path_array(&mut s, &[1], &[[0.0; 3]], 2).is_err());
    }
}
