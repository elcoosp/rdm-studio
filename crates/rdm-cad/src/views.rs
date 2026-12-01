//! M21.12 — 2D views: plan, elevation and section views derived from the
//! grids and levels, with member tags, level lines and orthographic
//! projection.
//!
//! A view is a pure derived payload: the UI renders it, the engine
//! guarantees that every member carries its tag (id + section) and that
//! the level / grid lines ride along.

use rdm_model::{GridDirection, Structure};

use crate::geom::ViewPlane;

/// One projected member of a 2D view.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewMember {
    /// Member id.
    pub member_id: u32,
    /// Projected first endpoint (view coordinates, m).
    pub a: [f64; 2],
    /// Projected second endpoint (m).
    pub b: [f64; 2],
    /// Member tag (e.g. `B12`).
    pub tag: String,
    /// Section callout (e.g. `IPE 200`).
    pub section_id: String,
    /// Elevation of the member midpoint (m) — drives level shading.
    pub elevation_m: f64,
}

/// A level line drawn across the view.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewLevelLine {
    /// Level id.
    pub level_id: u32,
    /// Display name.
    pub name: Option<String>,
    /// Vertical position in view coordinates (m).
    pub position: f64,
}

/// A grid axis line drawn across the view.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewGridLine {
    /// Axis id.
    pub axis_id: u32,
    /// Axis label (`A`, `1`, …).
    pub label: String,
    /// Position across the view (m).
    pub position: f64,
}

/// A derived 2D view payload.
#[derive(Debug, Clone, PartialEq)]
pub struct View2D {
    /// View plane of the projection.
    pub plane: ViewPlane,
    /// Projected members.
    pub members: Vec<ViewMember>,
    /// Projected nodes (id + view coordinates).
    pub nodes: Vec<(u32, [f64; 2])>,
    /// Level lines (plan views carry none; elevations show one per level).
    pub levels: Vec<ViewLevelLine>,
    /// Grid axis lines (elevations carry the axis labels of their
    /// cutting plane; plans show both families).
    pub grids: Vec<ViewGridLine>,
}

/// Derives a plan view (looking down −Z): every member projected onto
/// the XY plane with tags, plus both grid families.
#[must_use]
pub fn plan_view(structure: &Structure) -> View2D {
    project_view(structure, ViewPlane::PlanXY)
}

/// Derives an elevation view along the cutting grid axis: members within
/// `depth_tol` of the axis plane project onto the elevation plane.
///
/// `axis_id` selects the grid axis (its plane is perpendicular to the
/// elevation direction); members within `depth_tol` of the axis plane
/// (measured along the depth axis) are drawn.
#[must_use]
pub fn elevation_view(structure: &Structure, axis_id: u32, depth_tol: f64) -> Option<View2D> {
    let axis = structure.grids.iter().find(|g| g.id == axis_id)?;
    let plane = match axis.direction {
        // An elevation on an axis running along X looks perpendicular to
        // it — along Y — and projects onto the XZ plane.
        GridDirection::AlongX => ViewPlane::ElevXZ,
        // An axis running along Y is viewed along X (YZ plane).
        GridDirection::AlongY => ViewPlane::ElevYZ,
    };
    let depth_index = plane.depth_axis();
    let mut view = project_view_filtered(structure, plane, |p| {
        (p[depth_index] - axis.position_m).abs() <= depth_tol
    });
    // The elevation carries the grid labels perpendicular to the view
    // (axes along the viewed direction label the horizontal positions).
    view.grids = structure
        .grids
        .iter()
        .filter(|g| match plane {
            ViewPlane::ElevXZ => g.direction == GridDirection::AlongY,
            ViewPlane::ElevYZ => g.direction == GridDirection::AlongX,
            ViewPlane::PlanXY => true,
        })
        .map(|g| ViewGridLine {
            axis_id: g.id,
            label: g.label.clone(),
            position: g.position_m,
        })
        .collect();
    Some(view)
}

/// Derives a vertical section view on the cutting plane `position` along
/// `plane.depth_axis()`: `ViewPlane::ElevXZ` cuts at a fixed
/// `y = position` (looking along Y); `ViewPlane::ElevYZ` cuts at a fixed
/// `x = position`. Members are drawn when either endpoint lies within
/// `depth_tol` of the cutting plane; with `clip_at_plane` set, a member
/// with exactly one endpoint near the plane is drawn shortened to its
/// crossing point with the plane.
#[must_use]
pub fn section_view(
    structure: &Structure,
    plane: ViewPlane,
    position_m: f64,
    depth_tol: f64,
    clip_at_plane: bool,
) -> View2D {
    let depth_index = plane.depth_axis();
    let near = |p: [f64; 3]| (p[depth_index] - position_m).abs() <= depth_tol;
    let mut members = Vec::new();
    let mut nodes = Vec::new();
    for beam in &structure.beams {
        let (Ok(n1), Ok(n2)) = (structure.node(beam.n1), structure.node(beam.n2)) else {
            continue;
        };
        let p1 = [n1.x, n1.y, n1.z];
        let p2 = [n2.x, n2.y, n2.z];
        let d1 = p1[depth_index] - position_m;
        let d2 = p2[depth_index] - position_m;
        let near1 = d1.abs() <= depth_tol;
        let near2 = d2.abs() <= depth_tol;
        let crosses = d1 * d2 < 0.0;
        if !near1 && !near2 && !crosses {
            continue;
        }
        let (mut a, mut b) = (plane.project(p1), plane.project(p2));
        if crosses && !near1 && !near2 {
            // A member cut by the plane: the section shows the cut point.
            let t = (0.0 - d1) / (d2 - d1);
            let crossing = [
                p1[0] + t * (p2[0] - p1[0]),
                p1[1] + t * (p2[1] - p1[1]),
                p1[2] + t * (p2[2] - p1[2]),
            ];
            let projected = plane.project(crossing);
            a = projected;
            b = projected;
        } else if clip_at_plane && near1 != near2 {
            let (near_p, far_p) = if near1 { (p1, p2) } else { (p2, p1) };
            let t = (position_m - far_p[depth_index])
                / (near_p[depth_index] - far_p[depth_index]).max(1e-12);
            let crossing = [
                far_p[0] + t * (near_p[0] - far_p[0]),
                far_p[1] + t * (near_p[1] - far_p[1]),
                far_p[2] + t * (near_p[2] - far_p[2]),
            ];
            let projected = plane.project(crossing);
            if near1 {
                a = projected;
            } else {
                b = projected;
            }
        }
        members.push(ViewMember {
            member_id: beam.id,
            a,
            b,
            tag: format!("B{}", beam.id),
            section_id: beam.section_id.clone(),
            elevation_m: p1[2].midpoint(p2[2]),
        });
    }
    for node in &structure.nodes {
        let p = [node.x, node.y, node.z];
        if near(p) {
            nodes.push((node.id, plane.project(p)));
        }
    }
    let levels = structure
        .levels
        .iter()
        .map(|l| ViewLevelLine {
            level_id: l.id,
            name: l.name.clone(),
            position: l.elevation,
        })
        .collect();
    View2D {
        plane,
        members,
        nodes,
        levels,
        grids: Vec::new(),
    }
}

/// Full projection (no depth filter).
fn project_view(structure: &Structure, plane: ViewPlane) -> View2D {
    project_view_filtered(structure, plane, |_| true)
}

/// Projection with a depth filter.
fn project_view_filtered(
    structure: &Structure,
    plane: ViewPlane,
    keep: impl Fn([f64; 3]) -> bool,
) -> View2D {
    let mut members = Vec::new();
    let mut nodes = Vec::new();
    for (index, beam) in structure.beams.iter().enumerate() {
        let (Ok(n1), Ok(n2)) = (structure.node(beam.n1), structure.node(beam.n2)) else {
            continue;
        };
        let p1 = [n1.x, n1.y, n1.z];
        let p2 = [n2.x, n2.y, n2.z];
        if !keep(p1) && !keep(p2) {
            continue;
        }
        members.push(ViewMember {
            member_id: beam.id,
            a: plane.project(p1),
            b: plane.project(p2),
            tag: format!("B{}", beam.id),
            section_id: beam.section_id.clone(),
            elevation_m: p1[2].midpoint(p2[2]),
        });
        let _ = index;
    }
    for node in &structure.nodes {
        let p = [node.x, node.y, node.z];
        if keep(p) {
            nodes.push((node.id, plane.project(p)));
        }
    }
    let levels = match plane {
        ViewPlane::PlanXY => Vec::new(),
        _ => structure
            .levels
            .iter()
            .map(|l| ViewLevelLine {
                level_id: l.id,
                name: l.name.clone(),
                position: l.elevation,
            })
            .collect(),
    };
    let grids = if plane == ViewPlane::PlanXY {
        structure
            .grids
            .iter()
            .map(|g| ViewGridLine {
                axis_id: g.id,
                label: g.label.clone(),
                position: g.position_m,
            })
            .collect()
    } else {
        Vec::new()
    };
    View2D {
        plane,
        members,
        nodes,
        levels,
        grids,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;
    use rdm_model::{Beam, GridAxis, GridKind, Node};

    fn portal_with_grids() -> Structure {
        let mut s = Structure::default();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 6.0, 0.0, 0.0));
        s.nodes.push(Node::new(3, 6.0, 0.0, 4.0));
        s.nodes.push(Node::new(4, 0.0, 0.0, 4.0));
        s.beams.push(Beam::frame(1, 1, 4, "IPE 200", "S235JR"));
        s.beams.push(Beam::frame(2, 4, 3, "IPE 200", "S235JR"));
        s.beams.push(Beam::frame(3, 3, 2, "IPE 200", "S235JR"));
        s.grids.push(GridAxis {
            id: 1,
            label: "A".to_owned(),
            direction: GridDirection::AlongX,
            position_m: 0.0,
            kind: GridKind::Letter,
        });
        s.grids.push(GridAxis {
            id: 2,
            label: "1".to_owned(),
            direction: GridDirection::AlongY,
            position_m: 0.0,
            kind: GridKind::Number,
        });
        s.grids.push(GridAxis {
            id: 3,
            label: "2".to_owned(),
            direction: GridDirection::AlongY,
            position_m: 6.0,
            kind: GridKind::Number,
        });
        s.levels.push(rdm_model::Level {
            id: 1,
            elevation: 4.0,
            name: Some("R+1".to_owned()),
        });
        s
    }

    #[test]
    fn plan_view_shows_members_tags_and_grid_lines() {
        let s = portal_with_grids();
        let view = plan_view(&s);
        assert_eq!(view.plane, ViewPlane::PlanXY);
        assert_eq!(view.members.len(), 3);
        // Tags carry the member id and the section callout.
        let member = &view.members[0];
        assert_eq!(member.tag, "B1");
        assert_eq!(member.section_id, "IPE 200");
        // Both grid families label the plan (A + 1 + 2).
        assert_eq!(view.grids.len(), 3);
        assert_eq!(view.grids[0].label, "A");
        // Levels do not draw in plan (they are points there).
        assert_eq!(view.levels.len(), 0);
    }

    #[test]
    fn elevation_view_uses_the_grid_axis_and_shows_levels() {
        let s = portal_with_grids();
        // The elevation on axis "2" (x = 6) looks along X: members 2 and
        // 3 touch x = 6 (member 3 with both ends there).
        let view = elevation_view(&s, 3, 0.5).expect("elevation");
        assert_eq!(view.plane, ViewPlane::ElevYZ);
        assert_eq!(view.members.len(), 2);
        // The level line at z = 4 shows with its name.
        assert_eq!(view.levels.len(), 1);
        assert_eq!(view.levels[0].name.as_deref(), Some("R+1"));
        assert_abs_diff_eq!(view.levels[0].position, 4.0);
        // Member elevations differ (rafter mid 4.0, column 2.0).
        let elevations: Vec<f64> = view.members.iter().map(|m| m.elevation_m).collect();
        assert!(elevations.contains(&2.0));
        assert!(elevations.contains(&4.0));
        // Lettered axes label the elevation's horizontal positions.
        assert_eq!(view.grids.len(), 1);
        assert_eq!(view.grids[0].label, "A");
        // An unknown axis gives no view.
        assert!(elevation_view(&s, 99, 0.5).is_none());
    }

    #[test]
    fn section_view_clips_crossing_members_at_the_plane() {
        let mut s = portal_with_grids();
        // A diagonal crossing the x = 3 plane.
        s.nodes.push(Node::new(5, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(6, 6.0, 0.0, 6.0));
        s.beams.push(Beam::frame(4, 5, 6, "IPE 140", "S235JR"));
        // Section at x = 3 (ElevYZ looks along X): the diagonal from
        // (0,0,0) to (6,0,6) is cut at (3, 0, 3) and shows only there.
        let view = section_view(&s, ViewPlane::ElevYZ, 3.0, 0.5, true);
        let diagonal = view
            .members
            .iter()
            .find(|m| m.member_id == 4)
            .expect("diag");
        // ElevYZ projects onto (y, z): the diagonal cut lands at (0, 3)
        // and the rafter cut at (0, 4).
        assert_abs_diff_eq!(diagonal.a[0], 0.0, epsilon = 1e-9);
        assert_abs_diff_eq!(diagonal.a[1], 3.0, epsilon = 1e-9);
        assert_abs_diff_eq!(diagonal.b[1], 3.0, epsilon = 1e-9);
        let rafter = view
            .members
            .iter()
            .find(|m| m.member_id == 2)
            .expect("rafter");
        assert_abs_diff_eq!(rafter.a[1], 4.0, epsilon = 1e-9);
        // The columns at x = 0 / 6 stay out of the cut.
        assert_eq!(view.members.len(), 2);
    }

    #[test]
    fn orthographic_projection_preserves_the_view_geometry() {
        let s = portal_with_grids();
        let view = plan_view(&s);
        // Orthographic: no perspective foreshortening — the 6 m rafter
        // stays 6 m long in the plan view.
        let rafter = view
            .members
            .iter()
            .find(|m| m.member_id == 2)
            .expect("rafter");
        let dx = rafter.b[0] - rafter.a[0];
        let dy = rafter.b[1] - rafter.a[1];
        assert_abs_diff_eq!((dx * dx + dy * dy).sqrt(), 6.0, epsilon = 1e-12);
    }
}
