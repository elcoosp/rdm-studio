//! M21.10 — selection v2: window / crossing selection in an orthographic
//! view, typed filters (type, section, level, role, material), saved
//! sets and the 10 k-member performance witness (≤ 20 ms per filter).

use std::time::Instant;

use rdm_model::{
    Beam, MemberBehavior, MemberKind, MemberRole, SavedSelection, SelectionFilter, Structure,
};

use crate::geom::{Aabb, ViewPlane};

/// A rectangular selection window in view coordinates (m).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SelectionWindow {
    /// First corner.
    pub a: [f64; 2],
    /// Second corner (opposite).
    pub b: [f64; 2],
}

impl SelectionWindow {
    /// Normalised box of the two corners.
    #[must_use]
    pub fn aabb(&self) -> Aabb {
        let mut box_ = Aabb::empty();
        box_.include([self.a[0].min(self.b[0]), self.a[1].min(self.b[1]), 0.0]);
        box_.include([self.a[0].max(self.b[0]), self.a[1].max(self.b[1]), 0.0]);
        box_
    }
}

/// Window / crossing mode: window selects members **fully inside** the
/// rectangle, crossing selects every member the rectangle touches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowMode {
    /// Fully-inside selection.
    Window,
    /// Touching selection.
    Crossing,
}

/// Selects members in an orthographic view.
#[must_use]
pub fn select_in_view(
    structure: &Structure,
    view: ViewPlane,
    window: &SelectionWindow,
    mode: WindowMode,
    tol: f64,
) -> Vec<u32> {
    let box_ = window.aabb();
    let mut selected = Vec::new();
    for beam in &structure.beams {
        let (Ok(n1), Ok(n2)) = (structure.node(beam.n1), structure.node(beam.n2)) else {
            continue;
        };
        let pa = view.project([n1.x, n1.y, n1.z]);
        let pb = view.project([n2.x, n2.y, n2.z]);
        let hit = match mode {
            WindowMode::Window => {
                box_.contains([pa[0], pa[1], 0.0], tol) && box_.contains([pb[0], pb[1], 0.0], tol)
            }
            WindowMode::Crossing => {
                // Segment-rectangle intersection: either endpoint inside,
                // or the segment crosses one of the four box edges.
                let inside = |p: [f64; 2]| box_.contains([p[0], p[1], 0.0], tol);
                inside(pa) || inside(pb) || segment_crosses_box(pa, pb, &box_, tol)
            }
        };
        if hit {
            selected.push(beam.id);
        }
    }
    selected
}

/// 2D segment vs axis-aligned box edge intersection (Liang-Barsky clip).
fn segment_crosses_box(a: [f64; 2], b: [f64; 2], box_: &Aabb, tol: f64) -> bool {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let mut t0 = 0.0_f64;
    let mut t1 = 1.0_f64;
    let clip = |p: f64, q: f64, t: &mut (f64, f64)| -> bool {
        if p.abs() < 1e-12 {
            return q >= -tol;
        }
        let r = q / p;
        if p < 0.0 {
            if r > t.1 {
                return false;
            }
            if r > t.0 {
                t.0 = r;
            }
        } else {
            if r < t.0 {
                return false;
            }
            if r < t.1 {
                t.1 = r;
            }
        }
        true
    };
    let mut edge = (t0, t1);
    let ok = clip(-dx, a[0] - box_.min[0] + tol, &mut edge)
        && clip(dx, box_.max[0] - a[0] + tol, &mut edge)
        && clip(-dy, a[1] - box_.min[1] + tol, &mut edge)
        && clip(dy, box_.max[1] - a[1] + tol, &mut edge);
    if ok && edge.0 <= edge.1 {
        t0 = edge.0;
        t1 = edge.1;
        t1 >= t0
    } else {
        false
    }
}

/// Member kind derived from the release tables (truss = axial only).
#[must_use]
pub fn member_kind(beam: &rdm_model::Beam) -> MemberKind {
    let axial_only = beam.releases_start[1..].iter().all(|&r| r)
        && beam.releases_end[1..].iter().all(|&r| r)
        && beam.behavior != MemberBehavior::Standard;
    if axial_only {
        MemberKind::Truss
    } else {
        MemberKind::Frame
    }
}

/// Applies a [`SelectionFilter`]: returns the matching member ids
/// (deterministic ascending member order).
#[must_use]
pub fn apply_filter(structure: &Structure, filter: &SelectionFilter) -> Vec<u32> {
    // Explicit id list wins over every dimension.
    if let Some(ids) = &filter.member_ids {
        return ids
            .iter()
            .copied()
            .filter(|id| structure.beam(*id).is_ok())
            .collect();
    }
    let level_z: Vec<(u32, f64)> = filter
        .level_ids
        .iter()
        .filter_map(|id| {
            structure
                .levels
                .iter()
                .find(|l| l.id == *id)
                .map(|l| (*id, l.elevation))
        })
        .collect();
    let mut selected = Vec::with_capacity(structure.beams.len());
    for beam in &structure.beams {
        if !filter.sections.is_empty() && !filter.sections.contains(&beam.section_id) {
            continue;
        }
        if !filter.materials.is_empty() && !filter.materials.contains(&beam.material_id) {
            continue;
        }
        if !filter.kinds.is_empty() {
            let kind = member_kind(beam);
            if !filter.kinds.contains(&kind) {
                continue;
            }
        }
        if !filter.roles.is_empty() {
            let role = structure
                .member_roles
                .get(&beam.id)
                .cloned()
                .unwrap_or(MemberRole::Primary);
            if !filter.roles.contains(&role) {
                continue;
            }
        }
        if !level_z.is_empty() {
            let (Ok(n1), Ok(n2)) = (structure.node(beam.n1), structure.node(beam.n2)) else {
                continue;
            };
            let mid_z = n1.z.midpoint(n2.z);
            let on_level = level_z.iter().any(|(_, z)| (mid_z - z).abs() <= 1e-6);
            if !on_level {
                continue;
            }
        }
        selected.push(beam.id);
    }
    selected
}

/// Saves a selection set (dense monotonic id).
///
/// # Errors
///
/// Returns the duplicate-name error when the name already exists.
pub fn save_selection(
    structure: &mut Structure,
    name: &str,
    filter: SelectionFilter,
) -> Result<u32, SelectionError> {
    if structure
        .saved_selections
        .iter()
        .any(|s| s.name.eq_ignore_ascii_case(name))
    {
        return Err(SelectionError::DuplicateName {
            name: name.to_owned(),
        });
    }
    let id = structure
        .saved_selections
        .iter()
        .map(|s| s.id)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    structure.saved_selections.push(SavedSelection {
        id,
        name: name.to_owned(),
        filter,
    });
    Ok(id)
}

/// Recalls a saved selection.
///
/// # Errors
///
/// Returns [`SelectionError::UnknownSelection`] for missing ids.
pub fn recall_selection(
    structure: &Structure,
    selection_id: u32,
) -> Result<Vec<u32>, SelectionError> {
    let saved = structure
        .saved_selections
        .iter()
        .find(|s| s.id == selection_id)
        .ok_or(SelectionError::UnknownSelection { id: selection_id })?;
    Ok(apply_filter(structure, &saved.filter))
}

/// Deletes a saved selection.
///
/// # Errors
///
/// Returns [`SelectionError::UnknownSelection`] for missing ids.
pub fn delete_selection(
    structure: &mut Structure,
    selection_id: u32,
) -> Result<(), SelectionError> {
    let before = structure.saved_selections.len();
    structure.saved_selections.retain(|s| s.id != selection_id);
    if structure.saved_selections.len() == before {
        return Err(SelectionError::UnknownSelection { id: selection_id });
    }
    Ok(())
}

/// Selection errors.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SelectionError {
    /// The saved-set id does not exist.
    #[error("unknown saved selection {id}")]
    UnknownSelection {
        /// Missing id.
        id: u32,
    },
    /// The saved-set name is already used.
    #[error("a saved selection named '{name}' already exists")]
    DuplicateName {
        /// Offending name.
        name: String,
    },
}

/// Performance witness (M21.10 done-criterion): builds a 10 k-member
/// model, runs the filter and asserts the ≤ 20 ms budget.
#[must_use]
pub fn filter_10k_members_under_20ms() -> (bool, f64) {
    let mut structure = Structure::default();
    for i in 0..10_000_u32 {
        let id = i + 1;
        let x = f64::from(i % 100) * 6.0;
        let z = f64::from(i / 100) * 3.0;
        structure.nodes.push(rdm_model::Node::new(id, x, 0.0, z));
        structure
            .nodes
            .push(rdm_model::Node::new(id + 10_000, x + 6.0, 0.0, z));
        let mut beam = rdm_model::Beam::frame(
            id,
            id,
            id + 10_000,
            if i.is_multiple_of(2) {
                "IPE 200"
            } else {
                "IPE 140"
            },
            "S235JR",
        );
        if i % 7 == 0 {
            beam.behavior = MemberBehavior::TensionOnly;
            beam.releases_start = Beam::truss(0, 0, 0, "", "").releases_start;
            beam.releases_end = Beam::truss(0, 0, 0, "", "").releases_end;
        }
        structure.beams.push(beam);
        if i % 3 == 0 {
            structure.member_roles.insert(id, MemberRole::Purlin);
        }
    }
    structure.levels.push(rdm_model::Level {
        id: 1,
        elevation: f64::from(3) * 3.0,
        name: Some("R+3".to_owned()),
    });
    let filter = SelectionFilter {
        sections: vec!["IPE 200".to_owned()],
        kinds: vec![MemberKind::Truss],
        roles: vec![MemberRole::Purlin],
        materials: Vec::new(),
        level_ids: Vec::new(),
        member_ids: None,
    };
    // Warm-up pass (first touch of pages / caches excluded from the
    // budget, matching the ROADMAP perf-budget convention).
    let _ = apply_filter(&structure, &filter);
    let started = Instant::now();
    let result = apply_filter(&structure, &filter);
    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
    (!result.is_empty() && elapsed_ms <= 20.0, elapsed_ms)
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;
    use rdm_model::{Beam, Node};

    fn frame_hall() -> Structure {
        let mut s = Structure::default();
        // Two frames at y = 0 and y = 6; each 2 columns + 1 rafter.
        for (fid, y) in [(0, 0.0), (1, 6.0)] {
            let nbase = fid * 4;
            let bbase = fid * 3;
            s.nodes.push(Node::new(nbase + 1, 0.0, y, 0.0));
            s.nodes.push(Node::new(nbase + 2, 6.0, y, 0.0));
            s.nodes.push(Node::new(nbase + 3, 6.0, y, 4.0));
            s.nodes.push(Node::new(nbase + 4, 0.0, y, 4.0));
            s.beams.push(Beam::frame(
                bbase + 1,
                nbase + 1,
                nbase + 4,
                "IPE 200",
                "S235JR",
            ));
            s.beams.push(Beam::frame(
                bbase + 2,
                nbase + 4,
                nbase + 3,
                "IPE 200",
                "S235JR",
            ));
            s.beams.push(Beam::frame(
                bbase + 3,
                nbase + 3,
                nbase + 2,
                "IPE 200",
                "S235JR",
            ));
        }
        s.levels.push(rdm_model::Level {
            id: 1,
            elevation: 0.0,
            name: Some("RDC".to_owned()),
        });
        s.member_roles.insert(1, MemberRole::Primary);
        s.member_roles.insert(2, MemberRole::Bracing);
        s
    }

    #[test]
    fn window_selects_fully_inside_crossing_selects_touching() {
        let s = frame_hall();
        // Window fully covering frame 1 (y = 0).
        let window = SelectionWindow {
            a: [-1.0, -1.0],
            b: [7.0, 1.0],
        };
        let inside = select_in_view(&s, ViewPlane::PlanXY, &window, WindowMode::Window, 1e-6);
        assert_eq!(inside, vec![1, 2, 3]);
        // Crossing touches the members of frame 2 too (plan band up to
        // y = 7 reaches the second frame at y = 6).
        let window = SelectionWindow {
            a: [-1.0, -1.0],
            b: [7.0, 7.0],
        };
        let crossing = select_in_view(&s, ViewPlane::PlanXY, &window, WindowMode::Crossing, 1e-6);
        assert_eq!(crossing.len(), 6);
    }

    #[test]
    fn crossing_catches_a_segment_through_the_box() {
        let s = frame_hall();
        // A thin band around y = 3 in plan: no endpoint inside, but the
        // elevation members (y = 0..6 in 3D project onto plan y) cross
        // it — in plan the members are horizontal lines at y = 0 / 6, so
        // a band at y = 3 touches nothing.
        let window = SelectionWindow {
            a: [2.0, 2.5],
            b: [4.0, 3.5],
        };
        let crossing = select_in_view(&s, ViewPlane::PlanXY, &window, WindowMode::Crossing, 1e-6);
        assert_eq!(crossing.len(), 0);
        // A band across z = 3..5 in the XZ elevation crosses both
        // rafters (z = 4, spanning x = 0..6).
        let band = SelectionWindow {
            a: [2.0, 3.0],
            b: [4.0, 5.0],
        };
        let crossing = select_in_view(&s, ViewPlane::ElevXZ, &band, WindowMode::Crossing, 1e-6);
        assert_eq!(crossing.len(), 2, "both rafters cross the band");
    }

    #[test]
    fn filter_matches_each_dimension() {
        let mut s = frame_hall();
        // Truss member for the kind filter.
        let mut diagonal = Beam::frame(7, 1, 3, "IPE 140", "S235JR");
        diagonal.releases_start = Beam::truss(0, 0, 0, "", "").releases_start;
        diagonal.releases_end = Beam::truss(0, 0, 0, "", "").releases_end;
        diagonal.behavior = MemberBehavior::TensionOnly;
        s.beams.push(diagonal);
        s.member_roles.insert(7, MemberRole::Bracing);
        // Section filter.
        let f = SelectionFilter {
            sections: vec!["IPE 140".to_owned()],
            ..SelectionFilter::default()
        };
        assert_eq!(apply_filter(&s, &f), vec![7]);
        // Kind filter.
        let f = SelectionFilter {
            kinds: vec![MemberKind::Truss],
            ..SelectionFilter::default()
        };
        assert_eq!(apply_filter(&s, &f), vec![7]);
        // Role filter.
        let f = SelectionFilter {
            roles: vec![MemberRole::Bracing],
            ..SelectionFilter::default()
        };
        assert_eq!(apply_filter(&s, &f), vec![2, 7]);
        // Material filter (all members).
        let f = SelectionFilter {
            materials: vec!["S235JR".to_owned()],
            ..SelectionFilter::default()
        };
        assert_eq!(apply_filter(&s, &f).len(), 7);
        // Level filter: only a member with its midpoint on the level
        // plane matches (the ground beam below, not the 0..4 columns).
        s.beams.push(Beam::frame(8, 1, 2, "IPE 200", "S235JR"));
        let f = SelectionFilter {
            level_ids: vec![1],
            ..SelectionFilter::default()
        };
        assert_eq!(apply_filter(&s, &f), vec![8]);
        // Explicit id list wins.
        let f = SelectionFilter {
            member_ids: Some(vec![1, 3, 999]),
            ..SelectionFilter::default()
        };
        assert_eq!(apply_filter(&s, &f), vec![1, 3]);
    }

    #[test]
    fn saved_selections_round_trip() {
        let mut s = frame_hall();
        let id = save_selection(
            &mut s,
            "Poteaux",
            SelectionFilter {
                member_ids: Some(vec![1, 4]),
                ..SelectionFilter::default()
            },
        )
        .expect("save");
        assert_eq!(recall_selection(&s, id).expect("recall"), vec![1, 4]);
        assert!(matches!(
            save_selection(&mut s, "poteaux", SelectionFilter::default()),
            Err(SelectionError::DuplicateName { .. })
        ));
        delete_selection(&mut s, id).expect("delete");
        assert!(matches!(
            recall_selection(&s, id),
            Err(SelectionError::UnknownSelection { id: _ })
        ));
    }

    #[test]
    fn ten_thousand_member_filter_meets_the_20ms_budget() {
        let (ok, ms) = filter_10k_members_under_20ms();
        assert!(ok, "10k filter took {ms} ms (> 20 ms)");
    }

    #[test]
    fn member_kind_classifies_frame_and_truss() {
        let frame = Beam::frame(1, 1, 2, "IPE 200", "S235JR");
        assert_eq!(member_kind(&frame), MemberKind::Frame);
        let truss = Beam::truss(2, 1, 2, "IPE 200", "S235JR");
        let mut truss = truss;
        truss.behavior = MemberBehavior::TensionOnly;
        assert_eq!(member_kind(&truss), MemberKind::Truss);
        // Frame behaviour overrides released tables.
        let mut pinned = Beam::truss(3, 1, 2, "IPE 200", "S235JR");
        pinned.behavior = MemberBehavior::Standard;
        assert_eq!(member_kind(&pinned), MemberKind::Frame);
        assert_abs_diff_eq!(pinned.k_buckling_y, 1.0);
    }
}
