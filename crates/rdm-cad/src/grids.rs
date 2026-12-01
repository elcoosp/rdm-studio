//! M21.01 — structural grids and levels as first-class entities.
//!
//! Grid axes (`A, B, …` lettered, `1, 2, …` numbered) are infinite plan
//! lines the dessinateur snaps onto; levels are elevation planes. The
//! done-criterion of the session is the attached-node move: moving an
//! axis (or a level) drags every node lying on it when asked.

use rdm_model::{GridAxis, GridDirection, GridKind, Level, Structure};

use crate::geom::Aabb;

/// Nodes considered "attached" to an axis: their perpendicular plan
/// coordinate lies within `tol` of the axis position.
#[must_use]
pub fn nodes_on_axis(structure: &Structure, axis_id: u32, tol: f64) -> Vec<u32> {
    let Some(axis) = structure.grids.iter().find(|g| g.id == axis_id) else {
        return Vec::new();
    };
    structure
        .nodes
        .iter()
        .filter(|n| match axis.direction {
            GridDirection::AlongX => (n.y - axis.position_m).abs() <= tol,
            GridDirection::AlongY => (n.x - axis.position_m).abs() <= tol,
        })
        .map(|n| n.id)
        .collect()
}

/// Moves one grid axis. When `move_attached` is set, every node lying on
/// the axis (within `tol`) is translated by the axis displacement —
/// members keep their connectivity and stretch to follow.
///
/// # Errors
///
/// Returns [`GridError::UnknownAxis`] when the axis id does not exist and
/// [`GridError::DuplicateLabel`] when another axis already carries the
/// same label (labels are unique plan identifiers).
pub fn move_grid_axis(
    structure: &mut Structure,
    axis_id: u32,
    new_position_m: f64,
    move_attached: bool,
    tol: f64,
) -> Result<Vec<u32>, GridError> {
    if !(new_position_m.is_finite()) {
        return Err(GridError::InvalidPosition(new_position_m));
    }
    let Some(axis) = structure.grids.iter().find(|g| g.id == axis_id) else {
        return Err(GridError::UnknownAxis { id: axis_id });
    };
    let (direction, old_position) = (axis.direction, axis.position_m);
    let delta = new_position_m - old_position;
    let mut moved = Vec::new();
    if move_attached && delta.abs() > 0.0 {
        for node in &mut structure.nodes {
            let on_axis = match direction {
                GridDirection::AlongX => (node.y - old_position).abs() <= tol,
                GridDirection::AlongY => (node.x - old_position).abs() <= tol,
            };
            if on_axis {
                match direction {
                    GridDirection::AlongX => node.y += delta,
                    GridDirection::AlongY => node.x += delta,
                }
                moved.push(node.id);
            }
        }
    }
    let axis = structure
        .grids
        .iter_mut()
        .find(|g| g.id == axis_id)
        .ok_or(GridError::UnknownAxis { id: axis_id })?;
    axis.position_m = new_position_m;
    Ok(moved)
}

/// Adds a grid axis with an explicit label.
///
/// # Errors
///
/// Returns [`GridError::DuplicateLabel`] when the label is already used.
pub fn add_grid_axis(
    structure: &mut Structure,
    direction: GridDirection,
    position_m: f64,
    label: &str,
) -> Result<u32, GridError> {
    if structure
        .grids
        .iter()
        .any(|g| g.label.eq_ignore_ascii_case(label))
    {
        return Err(GridError::DuplicateLabel {
            label: label.to_owned(),
        });
    }
    let next_id = structure
        .grids
        .iter()
        .map(|g| g.id)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    let kind = match direction {
        GridDirection::AlongX => GridKind::Letter,
        GridDirection::AlongY => GridKind::Number,
    };
    structure.grids.push(GridAxis {
        id: next_id,
        label: label.to_owned(),
        direction,
        position_m,
        kind,
    });
    Ok(next_id)
}

/// Adds the next axis of a labeling sequence (`A…`, `1…`) at
/// `position_m`.
///
/// # Errors
///
/// Propagates the auto-label collision error of [`add_grid_axis`].
pub fn add_next_grid_axis(
    structure: &mut Structure,
    direction: GridDirection,
    position_m: f64,
) -> Result<u32, GridError> {
    let kind = match direction {
        GridDirection::AlongX => GridKind::Letter,
        GridDirection::AlongY => GridKind::Number,
    };
    let labels: Vec<String> = structure
        .grids
        .iter()
        .filter(|g| g.kind == kind)
        .map(|g| g.label.clone())
        .collect();
    let label = GridAxis::next_label(kind, &labels);
    add_grid_axis(structure, direction, position_m, &label)
}

/// Deletes a grid axis (nodes stay put — a grid is annotation, not
/// topology).
///
/// # Errors
///
/// Returns [`GridError::UnknownAxis`] when the axis id does not exist.
pub fn delete_grid_axis(structure: &mut Structure, axis_id: u32) -> Result<(), GridError> {
    let before = structure.grids.len();
    structure.grids.retain(|g| g.id != axis_id);
    if structure.grids.len() == before {
        return Err(GridError::UnknownAxis { id: axis_id });
    }
    Ok(())
}

/// Generates a rectangular grid from the model extent: numbered axes
/// across X every `spacing_x`, lettered axes across Y every `spacing_y`.
/// The extent is rounded outwards to whole spacings so edges always carry
/// an axis.
pub fn grid_from_extent(structure: &mut Structure, extent: &Aabb, spacing_x: f64, spacing_y: f64) {
    let round_out = |value: f64, spacing: f64, up: bool| -> f64 {
        let steps = if up {
            (value / spacing).ceil()
        } else {
            (value / spacing).floor()
        };
        steps * spacing
    };
    let x0 = round_out(extent.min[0], spacing_x, false);
    let x1 = round_out(extent.max[0], spacing_x, true);
    let y0 = round_out(extent.min[1], spacing_y, false);
    let y1 = round_out(extent.max[1], spacing_y, true);
    let mut x = x0;
    while x <= x1 + 1e-9 {
        let _ = add_next_grid_axis(structure, GridDirection::AlongY, x);
        x += spacing_x;
    }
    let mut y = y0;
    while y <= y1 + 1e-9 {
        let _ = add_next_grid_axis(structure, GridDirection::AlongX, y);
        y += spacing_y;
    }
}

/// Adds a level to the model (dense monotonic id).
///
/// # Errors
///
/// Returns [`GridError::DuplicateLevel`] when a level already sits within
/// `1e-6` m of `elevation`.
pub fn add_level(
    structure: &mut Structure,
    elevation: f64,
    name: Option<&str>,
) -> Result<u32, GridError> {
    if !(elevation.is_finite()) {
        return Err(GridError::InvalidPosition(elevation));
    }
    if structure
        .levels
        .iter()
        .any(|l| (l.elevation - elevation).abs() < 1e-6)
    {
        return Err(GridError::DuplicateLevel { elevation });
    }
    let id = structure
        .levels
        .iter()
        .map(|l| l.id)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    structure.levels.push(Level {
        id,
        elevation,
        name: name.map(str::to_owned),
    });
    Ok(id)
}

/// Moves a level. When `move_attached` is set, every node whose elevation
/// lies within `tol` of the old level plane follows the displacement.
///
/// # Errors
///
/// Returns [`GridError::UnknownLevel`] when the level id does not exist.
pub fn move_level(
    structure: &mut Structure,
    level_id: u32,
    new_elevation: f64,
    move_attached: bool,
    tol: f64,
) -> Result<Vec<u32>, GridError> {
    let Some(level) = structure.levels.iter().find(|l| l.id == level_id) else {
        return Err(GridError::UnknownLevel { id: level_id });
    };
    let old = level.elevation;
    let delta = new_elevation - old;
    let mut moved = Vec::new();
    if move_attached && delta.abs() > 0.0 {
        for node in &mut structure.nodes {
            if (node.z - old).abs() <= tol {
                node.z += delta;
                moved.push(node.id);
            }
        }
    }
    let level = structure
        .levels
        .iter_mut()
        .find(|l| l.id == level_id)
        .ok_or(GridError::UnknownLevel { id: level_id })?;
    level.elevation = new_elevation;
    Ok(moved)
}

/// Nodes lying on a level plane (elevation within `tol` of it).
#[must_use]
pub fn nodes_on_level(structure: &Structure, level_id: u32, tol: f64) -> Vec<u32> {
    let Some(level) = structure.levels.iter().find(|l| l.id == level_id) else {
        return Vec::new();
    };
    structure
        .nodes
        .iter()
        .filter(|n| (n.z - level.elevation).abs() <= tol)
        .map(|n| n.id)
        .collect()
}

/// Grid and level errors surfaced to the UI.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum GridError {
    /// The axis id does not exist.
    #[error("unknown grid axis {id}")]
    UnknownAxis {
        /// Missing axis id.
        id: u32,
    },
    /// The level id does not exist.
    #[error("unknown level {id}")]
    UnknownLevel {
        /// Missing level id.
        id: u32,
    },
    /// An axis label is already in use.
    #[error("duplicate grid axis label '{label}'")]
    DuplicateLabel {
        /// Offending label.
        label: String,
    },
    /// A level already exists at this elevation.
    #[error("a level already exists at elevation {elevation} m")]
    DuplicateLevel {
        /// Offending elevation (m).
        elevation: f64,
    },
    /// A position / elevation is not a finite number.
    #[error("invalid position {0}")]
    InvalidPosition(f64),
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;
    use rdm_model::{Beam, Node};

    /// Two-bay portal: nodes at x = 0/6/12 on the ground and at 5 m.
    fn sample() -> Structure {
        let mut s = Structure::default();
        for (id, x, z) in [
            (1, 0.0, 0.0),
            (2, 6.0, 0.0),
            (3, 12.0, 0.0),
            (4, 0.0, 5.0),
            (5, 6.0, 5.0),
            (6, 12.0, 5.0),
        ] {
            s.nodes.push(Node::new(id, x, 0.0, z));
        }
        s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s.beams.push(Beam::frame(2, 2, 3, "IPE 200", "S235JR"));
        s
    }

    #[test]
    fn moving_an_axis_moves_attached_nodes_when_asked() {
        let mut s = sample();
        let axis = add_grid_axis(&mut s, GridDirection::AlongY, 6.0, "1").expect("axis");
        // Nodes 2 and 5 sit on axis "1" (x = 6).
        assert_eq!(nodes_on_axis(&s, axis, 1e-6), vec![2, 5]);
        let moved = move_grid_axis(&mut s, axis, 8.0, true, 1e-6).expect("move");
        assert_eq!(moved, vec![2, 5]);
        let node2 = s.node(2).expect("node");
        assert_abs_diff_eq!(node2.x, 8.0);
        let node5 = s.node(5).expect("node");
        assert_abs_diff_eq!(node5.x, 8.0);
        // Members keep their connectivity (they stretch to follow).
        let beam1 = s.beam(1).expect("beam");
        assert_eq!((beam1.n1, beam1.n2), (1, 2));
        // Without the flag the nodes stay put.
        let unmoved = move_grid_axis(&mut s, axis, 0.0, false, 1e-6).expect("move");
        assert_eq!(unmoved.len(), 0);
        assert_abs_diff_eq!(s.node(2).expect("node").x, 8.0);
    }

    #[test]
    fn axis_labels_are_unique_and_sequences_advance() {
        let mut s = Structure::default();
        let a = add_next_grid_axis(&mut s, GridDirection::AlongX, 0.0).expect("A");
        let b = add_next_grid_axis(&mut s, GridDirection::AlongX, 4.0).expect("B");
        let n1 = add_next_grid_axis(&mut s, GridDirection::AlongY, 0.0).expect("1");
        let axis_a = &s.grids.iter().find(|g| g.id == a).expect("axis").clone();
        let axis_n1 = &s.grids.iter().find(|g| g.id == n1).expect("axis").clone();
        assert_eq!(axis_a.label, "A");
        assert_eq!(s.grids.iter().find(|g| g.id == b).expect("axis").label, "B");
        assert_eq!(axis_n1.label, "1");
        assert!(matches!(
            add_grid_axis(&mut s, GridDirection::AlongX, 8.0, "A"),
            Err(GridError::DuplicateLabel { .. })
        ));
    }

    #[test]
    fn grid_from_extent_rounds_outwards() {
        let mut s = sample();
        let extent = Aabb::of_points(&s.nodes.iter().map(|n| [n.x, n.y, n.z]).collect::<Vec<_>>());
        grid_from_extent(&mut s, &extent, 6.0, 6.0);
        let xs: Vec<f64> = s
            .grids
            .iter()
            .filter(|g| g.direction == GridDirection::AlongY)
            .map(|g| g.position_m)
            .collect();
        assert_eq!(xs, vec![0.0, 6.0, 12.0]);
        // The portal lives in the XZ plane (y = 0 everywhere): the
        // lettered family degenerates to the single axis at y = 0.
        let ys: Vec<f64> = s
            .grids
            .iter()
            .filter(|g| g.direction == GridDirection::AlongX)
            .map(|g| g.position_m)
            .collect();
        assert_eq!(ys, vec![0.0]);
    }

    #[test]
    fn levels_are_first_class_and_move_attached_nodes() {
        let mut s = sample();
        let level = add_level(&mut s, 5.0, Some("R+1")).expect("level");
        assert_eq!(nodes_on_level(&s, level, 1e-6), vec![4, 5, 6]);
        assert!(matches!(
            add_level(&mut s, 5.0 + 1e-9, None),
            Err(GridError::DuplicateLevel { .. })
        ));
        let moved = move_level(&mut s, level, 6.5, true, 1e-6).expect("move level");
        assert_eq!(moved, vec![4, 5, 6]);
        assert_abs_diff_eq!(s.node(4).expect("node").z, 6.5);
        assert!(matches!(
            move_level(&mut s, 99, 0.0, false, 1e-6),
            Err(GridError::UnknownLevel { .. })
        ));
        // Deleting an unknown axis errors, deleting a real one works.
        assert!(matches!(
            delete_grid_axis(&mut s, 99),
            Err(GridError::UnknownAxis { .. })
        ));
        let axis = add_grid_axis(&mut s, GridDirection::AlongY, 0.0, "2").expect("axis");
        delete_grid_axis(&mut s, axis).expect("delete");
        assert!(s.grids.iter().all(|g| g.id != axis));
    }
}
