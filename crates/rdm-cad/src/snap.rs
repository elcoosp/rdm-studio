//! M21.02 — snap engine v2.
//!
//! Twelve snap configurations with explicit priority and the visual cue
//! each one draws (`DESIGN.md` §7 snap reticle: cobalt square on nodes,
//! cyan triangle at midpoints, slate crosshair on grid intersections).
//!
//! The engine is a pure function: raw pointer (m) + context → the best
//! candidate in priority order. The UI renders the cue; the engine
//! never touches rendering state.

use rdm_model::{Node, Structure};

use crate::geom::{dist2, line_line_params, project_on_segment, unit_dir};

/// Snap modes, in evaluation priority order (most specific first).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnapMode {
    /// Exact existing node.
    Node,
    /// Member endpoint.
    Endpoint,
    /// Member midpoint.
    Midpoint,
    /// Intersection of two members.
    Intersection,
    /// Center of a closed member loop.
    Center,
    /// Foot of the perpendicular from the raw point onto a member.
    Perpendicular,
    /// Point aligned parallel to a reference direction through the
    /// reference point.
    Parallel,
    /// Continuation of a member direction beyond its endpoint.
    Extension,
    /// Metric grid intersection.
    Grid,
    /// Angular snap at a polar increment from the base point.
    Polar,
    /// Orthogonal axis lock from the base point.
    Ortho,
    /// Nearest point on any member (fallback).
    Nearest,
}

/// Visual cue glyph the UI draws for a snap (`DESIGN.md` §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapCue {
    /// Cobalt square (`#1D4ED8`) — existing node.
    NodeSquare,
    /// Cyan triangle (`#06B6D4`) — midpoint / endpoint hint.
    MidTriangle,
    /// Slate crosshair (`#64748B`) — grid / derived geometry.
    Crosshair,
    /// Cobalt ring — parallel / perpendicular / polar derived point.
    DerivedRing,
}

/// One snap candidate.
#[derive(Debug, Clone, PartialEq)]
pub struct Snap {
    /// Winning mode.
    pub mode: SnapMode,
    /// Snapped point (m).
    pub point: [f64; 3],
    /// Glyph to draw at the cursor.
    pub cue: SnapCue,
    /// Label the UI may display (`Endpoint`, `Intersection A×2`, …).
    pub label: String,
}

/// Reference geometry the snap engine may use: the last drawn point
/// (polar / ortho base) and an optional direction reference (parallel /
/// perpendicular guides).
#[derive(Debug, Clone, Copy, Default)]
pub struct SnapContext {
    /// Base point of the running command (last placed point).
    pub base: Option<[f64; 3]>,
    /// Reference direction for parallel / perpendicular snaps.
    pub reference_dir: Option<[f64; 3]>,
    /// Reference point for parallel / perpendicular snaps.
    pub reference_point: Option<[f64; 3]>,
}

/// Engine configuration: tolerance (m) and the polar / grid increments.
#[derive(Debug, Clone, Copy)]
pub struct SnapSettings {
    /// Capture tolerance (m) — the raw point must come this close.
    pub tolerance_m: f64,
    /// Metric grid step (m).
    pub grid_step_m: f64,
    /// Polar angle increment (rad).
    pub polar_increment_rad: f64,
}

impl Default for SnapSettings {
    fn default() -> Self {
        Self {
            tolerance_m: 0.05,
            grid_step_m: 1.0,
            polar_increment_rad: 15.0f64.to_radians(),
        }
    }
}

/// Snap engine over one structure snapshot.
pub struct SnapEngine<'a> {
    structure: &'a Structure,
    settings: SnapSettings,
}

impl<'a> SnapEngine<'a> {
    /// Builds an engine over a model snapshot.
    #[must_use]
    pub fn new(structure: &'a Structure, settings: SnapSettings) -> Self {
        Self {
            structure,
            settings,
        }
    }

    /// Evaluates every enabled mode in priority order and returns the
    /// first candidate within tolerance.
    #[must_use]
    pub fn snap(&self, raw: [f64; 3], enabled: &[SnapMode], context: &SnapContext) -> Option<Snap> {
        for &mode in enabled {
            if let Some(snap) = self.evaluate(mode, raw, context) {
                return Some(snap);
            }
        }
        None
    }

    fn evaluate(&self, mode: SnapMode, raw: [f64; 3], context: &SnapContext) -> Option<Snap> {
        let tol2 = self.settings.tolerance_m * self.settings.tolerance_m;
        let within = |d2: f64| d2 <= tol2;
        match mode {
            SnapMode::Node => self
                .structure
                .nodes
                .iter()
                .filter(|n| within(dist2(raw, [n.x, n.y, n.z])))
                .min_by(|a, b| dist2(raw, [a.x, a.y, a.z]).total_cmp(&dist2(raw, [b.x, b.y, b.z])))
                .map(|Node { x, y, z, .. }| Snap {
                    mode: SnapMode::Node,
                    point: [*x, *y, *z],
                    cue: SnapCue::NodeSquare,
                    label: "Node".to_owned(),
                }),
            SnapMode::Endpoint | SnapMode::Midpoint | SnapMode::Extension => {
                let mut best: Option<(f64, [f64; 3], &str)> = None;
                for beam in &self.structure.beams {
                    let (Ok(a), Ok(b)) =
                        (self.structure.node(beam.n1), self.structure.node(beam.n2))
                    else {
                        continue;
                    };
                    let pa = [a.x, a.y, a.z];
                    let pb = [b.x, b.y, b.z];
                    if mode == SnapMode::Extension {
                        // Extension: capture when the cursor is close to
                        // the ray continuing the member beyond `pb`; the
                        // snapped point is the projection on that ray.
                        let Some(dir) = unit_dir(pa, pb) else {
                            continue;
                        };
                        let rel = [raw[0] - pb[0], raw[1] - pb[1], raw[2] - pb[2]];
                        let t = crate::geom::dot(rel, dir);
                        if t <= 1e-9 {
                            continue;
                        }
                        let cand = [pb[0] + t * dir[0], pb[1] + t * dir[1], pb[2] + t * dir[2]];
                        let d2 = dist2(raw, cand);
                        if within(d2) && best.is_none_or(|(bd, _, _)| d2 < bd) {
                            best = Some((d2, cand, "Extension"));
                        }
                    } else {
                        // Endpoint / midpoint capture.
                        let candidates: [([f64; 3], &str); 3] = [
                            (pa, "Endpoint"),
                            (pb, "Endpoint"),
                            (
                                [
                                    pa[0].midpoint(pb[0]),
                                    pa[1].midpoint(pb[1]),
                                    pa[2].midpoint(pb[2]),
                                ],
                                "Midpoint",
                            ),
                        ];
                        for (point, kind) in candidates {
                            let d2 = dist2(raw, point);
                            let kind_matches = match mode {
                                SnapMode::Endpoint => kind == "Endpoint",
                                SnapMode::Midpoint => kind == "Midpoint",
                                _ => false,
                            };
                            if kind_matches && within(d2) && best.is_none_or(|(bd, _, _)| d2 < bd) {
                                best = Some((d2, point, kind));
                            }
                        }
                    }
                }
                best.map(|(_, point, kind)| Snap {
                    mode,
                    point,
                    cue: if kind == "Midpoint" {
                        SnapCue::MidTriangle
                    } else {
                        SnapCue::NodeSquare
                    },
                    label: kind.to_owned(),
                })
            }
            SnapMode::Intersection => {
                let mut best: Option<(f64, [f64; 3], u32, u32)> = None;
                let beams = &self.structure.beams;
                for (i, b1) in beams.iter().enumerate() {
                    let (Ok(a1), Ok(a2)) = (self.structure.node(b1.n1), self.structure.node(b1.n2))
                    else {
                        continue;
                    };
                    let p1 = [a1.x, a1.y, a1.z];
                    let p2 = [a2.x, a2.y, a2.z];
                    let Some(d1) = unit_dir(p1, p2) else {
                        continue;
                    };
                    for b2 in beams.iter().skip(i + 1) {
                        let (Ok(c1), Ok(c2)) =
                            (self.structure.node(b2.n1), self.structure.node(b2.n2))
                        else {
                            continue;
                        };
                        let q1 = [c1.x, c1.y, c1.z];
                        let q2 = [c2.x, c2.y, c2.z];
                        let Some(d2dir) = unit_dir(q1, q2) else {
                            continue;
                        };
                        let Some((t, s)) = line_line_params(p1, d1, q1, d2dir) else {
                            continue;
                        };
                        let x1 = [p1[0] + t * d1[0], p1[1] + t * d1[1], p1[2] + t * d1[2]];
                        let x2 = [
                            q1[0] + s * d2dir[0],
                            q1[1] + s * d2dir[1],
                            q1[2] + s * d2dir[2],
                        ];
                        let crossing = |pt: [f64; 3], a: [f64; 3], b: [f64; 3]| {
                            let (ta, _) = project_on_segment(pt, a, b);
                            dist2(
                                pt,
                                [
                                    a[0] + ta * (b[0] - a[0]),
                                    a[1] + ta * (b[1] - a[1]),
                                    a[2] + ta * (b[2] - a[2]),
                                ],
                            ) < 1e-10
                        };
                        if !crossing(x1, p1, p2) || !crossing(x2, q1, q2) {
                            continue;
                        }
                        let d2 = dist2(raw, x1);
                        if within(d2) && best.is_none_or(|(bd, _, _, _)| d2 < bd) {
                            best = Some((d2, x1, b1.id, b2.id));
                        }
                    }
                }
                best.map(|(_, point, m1, m2)| Snap {
                    mode: SnapMode::Intersection,
                    point,
                    cue: SnapCue::Crosshair,
                    label: format!("Intersection {m1}×{m2}"),
                })
            }
            SnapMode::Center => {
                // Center of the closed member loop containing the raw
                // point's nearest member (loop = walk of shared endpoints).
                let (_, nearest) = self.nearest_member(raw)?;
                let loop_points = self.closed_loop_points(nearest.id)?;
                let n = f64::from(loop_points.len() as u32);
                let center = loop_points.iter().fold([0.0; 3], |acc, p| {
                    [acc[0] + p[0] / n, acc[1] + p[1] / n, acc[2] + p[2] / n]
                });
                if within(dist2(raw, center)) {
                    Some(Snap {
                        mode: SnapMode::Center,
                        point: center,
                        cue: SnapCue::DerivedRing,
                        label: "Center".to_owned(),
                    })
                } else {
                    None
                }
            }
            SnapMode::Perpendicular => {
                let (dir, point) = context.reference_dir.zip(context.reference_point)?;
                // Capture when the cursor is close to the reference line;
                // the snapped point is the foot of the perpendicular.
                let rel = [raw[0] - point[0], raw[1] - point[1], raw[2] - point[2]];
                let t = crate::geom::dot(rel, dir);
                let foot = [
                    point[0] + t * dir[0],
                    point[1] + t * dir[1],
                    point[2] + t * dir[2],
                ];
                if within(dist2(raw, foot)) {
                    Some(Snap {
                        mode: SnapMode::Perpendicular,
                        point: foot,
                        cue: SnapCue::DerivedRing,
                        label: "Perpendicular".to_owned(),
                    })
                } else {
                    None
                }
            }
            SnapMode::Parallel => {
                let (dir, point) = context.reference_dir.zip(context.reference_point)?;
                // Snap to the line through the raw point parallel to the
                // reference direction: project the raw point on the
                // parallel line through the *base* point so the drawn
                // segment stays parallel.
                let base = context.base.unwrap_or(point);
                let rel = [raw[0] - base[0], raw[1] - base[1], raw[2] - base[2]];
                let t = crate::geom::dot(rel, dir);
                let cand = [
                    base[0] + t * dir[0],
                    base[1] + t * dir[1],
                    base[2] + t * dir[2],
                ];
                if within(dist2(raw, cand)) {
                    Some(Snap {
                        mode: SnapMode::Parallel,
                        point: cand,
                        cue: SnapCue::DerivedRing,
                        label: "Parallel".to_owned(),
                    })
                } else {
                    None
                }
            }
            SnapMode::Grid => {
                let step = self.settings.grid_step_m;
                let snapped = [
                    (raw[0] / step).round() * step,
                    (raw[1] / step).round() * step,
                    (raw[2] / step).round() * step,
                ];
                if within(dist2(raw, snapped)) {
                    Some(Snap {
                        mode: SnapMode::Grid,
                        point: snapped,
                        cue: SnapCue::Crosshair,
                        label: "Grid".to_owned(),
                    })
                } else {
                    None
                }
            }
            SnapMode::Polar => {
                let base = context.base?;
                let rel = [raw[0] - base[0], raw[1] - base[1], raw[2] - base[2]];
                let r = (rel[0] * rel[0] + rel[1] * rel[1]).sqrt();
                let angle = rel[1].atan2(rel[0]);
                let increment = self.settings.polar_increment_rad;
                let snapped_angle = (angle / increment).round() * increment;
                let cand = [
                    base[0] + r * snapped_angle.cos(),
                    base[1] + r * snapped_angle.sin(),
                    base[2] + rel[2],
                ];
                let angle_err = (angle - snapped_angle).abs();
                if angle_err <= increment / 2.0 {
                    Some(Snap {
                        mode: SnapMode::Polar,
                        point: cand,
                        cue: SnapCue::DerivedRing,
                        label: format!("Polar {:.0}°", snapped_angle.to_degrees()),
                    })
                } else {
                    None
                }
            }
            SnapMode::Ortho => {
                let base = context.base?;
                let rel = [raw[0] - base[0], raw[1] - base[1], raw[2] - base[2]];
                // Lock to the dominant axis of the raw displacement.
                let axes = ortho_axes();
                let axis_index = axes
                    .iter()
                    .max_by(|a, b| rel[a.0].abs().total_cmp(&rel[b.0].abs()))
                    .map_or(0, |a| a.0);
                let mut cand = base;
                cand[axis_index] += rel[axis_index];
                // Ortho is a command lock: it always constrains the
                // cursor onto the dominant axis (no capture tolerance).
                Some(Snap {
                    mode: SnapMode::Ortho,
                    point: cand,
                    cue: SnapCue::DerivedRing,
                    label: format!(
                        "Ortho {}",
                        axes.iter().find(|a| a.0 == axis_index).map_or("X", |a| a.1)
                    ),
                })
            }
            SnapMode::Nearest => {
                let (_, nearest) = self.nearest_member(raw)?;
                let (Ok(a), Ok(b)) = (
                    self.structure.node(nearest.n1),
                    self.structure.node(nearest.n2),
                ) else {
                    return None;
                };
                let pa = [a.x, a.y, a.z];
                let pb = [b.x, b.y, b.z];
                let (t, d2) = project_on_segment(raw, pa, pb);
                if within(d2) {
                    let foot = [
                        pa[0] + t * (pb[0] - pa[0]),
                        pa[1] + t * (pb[1] - pa[1]),
                        pa[2] + t * (pb[2] - pa[2]),
                    ];
                    Some(Snap {
                        mode: SnapMode::Nearest,
                        point: foot,
                        cue: SnapCue::Crosshair,
                        label: "Nearest".to_owned(),
                    })
                } else {
                    None
                }
            }
        }
    }

    /// `(distance², beam)` of the member nearest to `raw`.
    fn nearest_member(&self, raw: [f64; 3]) -> Option<(f64, &rdm_model::Beam)> {
        let mut best: Option<(f64, &rdm_model::Beam)> = None;
        for beam in &self.structure.beams {
            let (Ok(a), Ok(b)) = (self.structure.node(beam.n1), self.structure.node(beam.n2))
            else {
                continue;
            };
            let (_, d2) = project_on_segment(raw, [a.x, a.y, a.z], [b.x, b.y, b.z]);
            if best.is_none_or(|(bd, _)| d2 < bd) {
                best = Some((d2, beam));
            }
        }
        best
    }

    /// Vertex ring of the closed member loop through `member_id`
    /// (walks shared endpoints; `None` when the chain is not closed).
    fn closed_loop_points(&self, member_id: u32) -> Option<Vec<[f64; 3]>> {
        let beam = self.structure.beam(member_id).ok()?;
        let start = beam.n1;
        let mut current = beam.n2;
        let mut chain = vec![beam.n1, beam.n2];
        let mut used = vec![member_id];
        for _ in 0..self.structure.beams.len() {
            if current == start {
                break;
            }
            let next = self
                .structure
                .beams
                .iter()
                .find(|b| !used.contains(&b.id) && (b.n1 == current || b.n2 == current))
                .map(|b| {
                    used.push(b.id);
                    if b.n1 == current {
                        b.n2
                    } else {
                        b.n1
                    }
                })?;
            chain.push(next);
            current = next;
        }
        if current != start || chain.len() < 4 {
            return None;
        }
        chain.pop(); // the closing node repeats the start
        let mut points = Vec::with_capacity(chain.len());
        for id in chain {
            let n = self.structure.node(id).ok()?;
            points.push([n.x, n.y, n.z]);
        }
        Some(points)
    }
}

/// Ortho candidate axes in axis-label order.
fn ortho_axes() -> [(usize, &'static str); 3] {
    [(0, "X"), (1, "Y"), (2, "Z")]
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;
    use rdm_model::{Beam, GridAxis, GridDirection};

    /// Square frame 4×4 m in the XY plane at z = 0, plus one diagonal.
    fn frame_structure() -> Structure {
        let mut s = Structure::default();
        let ids = [(1, 0.0, 0.0), (2, 4.0, 0.0), (3, 4.0, 4.0), (4, 0.0, 4.0)];
        for (id, x, y) in ids {
            s.nodes.push(Node::new(id, x, y, 0.0));
        }
        s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s.beams.push(Beam::frame(2, 2, 3, "IPE 200", "S235JR"));
        s.beams.push(Beam::frame(3, 3, 4, "IPE 200", "S235JR"));
        s.beams.push(Beam::frame(4, 4, 1, "IPE 200", "S235JR"));
        s.beams.push(Beam::frame(5, 1, 3, "IPE 140", "S235JR"));
        // A vertical stub crossing the bottom chord at (2, 0): a true
        // T-intersection for the intersection snap.
        s.nodes.push(Node::new(5, 2.0, 0.0, -3.0));
        s.nodes.push(Node::new(6, 2.0, 0.0, 3.0));
        s.beams.push(Beam::frame(6, 5, 6, "IPE 140", "S235JR"));
        s
    }

    const ALL: [SnapMode; 12] = [
        SnapMode::Node,
        SnapMode::Endpoint,
        SnapMode::Midpoint,
        SnapMode::Intersection,
        SnapMode::Center,
        SnapMode::Perpendicular,
        SnapMode::Parallel,
        SnapMode::Extension,
        SnapMode::Grid,
        SnapMode::Polar,
        SnapMode::Ortho,
        SnapMode::Nearest,
    ];

    fn engine(s: &Structure) -> SnapEngine<'_> {
        SnapEngine::new(s, SnapSettings::default())
    }

    fn base_context() -> SnapContext {
        SnapContext {
            base: Some([0.0, 0.0, 0.0]),
            reference_dir: Some([1.0, 0.0, 0.0]),
            reference_point: Some([0.0, 0.0, 0.0]),
        }
    }

    // 1 — grid snap rounds to the metric grid.
    #[test]
    fn config_01_grid() {
        let s = frame_structure();
        let snap = engine(&s)
            .snap([0.97, 2.02, 0.0], &[SnapMode::Grid], &base_context())
            .expect("grid snap");
        assert_eq!(snap.mode, SnapMode::Grid);
        assert_eq!(snap.point, [1.0, 2.0, 0.0]);
        assert_eq!(snap.cue, SnapCue::Crosshair);
    }

    // 2 — endpoint snap captures member ends.
    #[test]
    fn config_02_endpoint() {
        let s = frame_structure();
        let snap = engine(&s)
            .snap([3.96, -0.02, 0.0], &[SnapMode::Endpoint], &base_context())
            .expect("endpoint snap");
        assert_eq!(snap.point, [4.0, 0.0, 0.0]);
        assert_eq!(snap.label, "Endpoint");
    }

    // 3 — midpoint snap captures beam centers.
    #[test]
    fn config_03_midpoint() {
        let s = frame_structure();
        let snap = engine(&s)
            .snap([2.02, 0.03, 0.0], &[SnapMode::Midpoint], &base_context())
            .expect("midpoint snap");
        assert_eq!(snap.mode, SnapMode::Midpoint);
        assert_eq!(snap.point, [2.0, 0.0, 0.0]);
        assert_eq!(snap.cue, SnapCue::MidTriangle);
    }

    // 4 — intersection snap finds diagonal × bottom chord.
    #[test]
    fn config_04_intersection() {
        let s = frame_structure();
        let snap = engine(&s)
            .snap([2.0, 0.04, 0.0], &[SnapMode::Intersection], &base_context())
            .expect("intersection snap");
        assert_eq!(snap.mode, SnapMode::Intersection);
        assert_abs_diff_eq!(snap.point[0], 2.0, epsilon = 1e-9);
        assert_abs_diff_eq!(snap.point[1], 0.0, epsilon = 1e-9);
        assert!(snap.label.contains('×'));
    }

    // 5 — center snap finds the loop center of the nearest member's
    // closed loop.
    #[test]
    fn config_05_center() {
        // Square only (no diagonal) so the nearest member's loop is the
        // 4 m × 4 m frame with center (2, 2).
        let mut s = Structure::default();
        let ids = [(1, 0.0, 0.0), (2, 4.0, 0.0), (3, 4.0, 4.0), (4, 0.0, 4.0)];
        for (id, x, y) in ids {
            s.nodes.push(Node::new(id, x, y, 0.0));
        }
        s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s.beams.push(Beam::frame(2, 2, 3, "IPE 200", "S235JR"));
        s.beams.push(Beam::frame(3, 3, 4, "IPE 200", "S235JR"));
        s.beams.push(Beam::frame(4, 4, 1, "IPE 200", "S235JR"));
        let snap = engine(&s)
            .snap([2.03, 1.98, 0.0], &[SnapMode::Center], &base_context())
            .expect("center snap");
        assert_eq!(snap.mode, SnapMode::Center);
        assert_eq!(snap.point, [2.0, 2.0, 0.0]);
        assert_eq!(snap.cue, SnapCue::DerivedRing);
    }

    // 6 — perpendicular snap drops the foot on the reference line.
    #[test]
    fn config_06_perpendicular() {
        let s = frame_structure();
        let snap = engine(&s)
            .snap(
                [3.0, 0.04, 0.0],
                &[SnapMode::Perpendicular],
                &base_context(),
            )
            .expect("perpendicular snap");
        assert_eq!(snap.point, [3.0, 0.0, 0.0]);
    }

    // 7 — parallel snap keeps the drawn segment parallel to the
    //     reference direction.
    #[test]
    fn config_07_parallel() {
        let s = frame_structure();
        let snap = engine(&s)
            .snap([2.5, 0.04, 0.0], &[SnapMode::Parallel], &base_context())
            .expect("parallel snap");
        // Projected back onto the line through the base along X.
        assert_abs_diff_eq!(snap.point[0], 2.5, epsilon = 1e-9);
        assert_abs_diff_eq!(snap.point[1], 0.0, epsilon = 1e-9);
    }

    // 8 — extension snap continues a member beyond its end.
    #[test]
    fn config_08_extension() {
        let s = frame_structure();
        let snap = engine(&s)
            .snap([5.95, -0.03, 0.0], &[SnapMode::Extension], &base_context())
            .expect("extension snap");
        // The snap follows the cursor along the extended ray.
        assert_eq!(snap.point, [5.95, 0.0, 0.0]);
        assert_eq!(snap.label, "Extension");
    }

    // 9 — node snap wins over everything near a node.
    #[test]
    fn config_09_node_priority() {
        let s = frame_structure();
        let snap = engine(&s)
            .snap([0.02, 0.01, 0.0], &ALL, &base_context())
            .expect("node snap");
        assert_eq!(snap.mode, SnapMode::Node);
        assert_eq!(snap.cue, SnapCue::NodeSquare);
    }

    // 10 — polar snap locks to the angular increment.
    #[test]
    fn config_10_polar() {
        let s = frame_structure();
        // 30° off axis at r ≈ 3: rounds to the 30° increment exactly.
        let raw = [
            3.0 * (30f64.to_radians()).cos(),
            3.0 * (30f64.to_radians()).sin(),
            0.0,
        ];
        let snap = engine(&s)
            .snap(raw, &[SnapMode::Polar], &base_context())
            .expect("polar snap");
        assert_eq!(snap.mode, SnapMode::Polar);
        assert!(snap.label.contains("30°"));
        assert_abs_diff_eq!(
            snap.point[1] / snap.point[0],
            (30f64).to_radians().tan(),
            epsilon = 1e-6
        );
    }

    // 11 — ortho snap locks to the dominant axis.
    #[test]
    fn config_11_ortho() {
        let s = frame_structure();
        let snap = engine(&s)
            .snap([3.1, 0.4, 0.0], &[SnapMode::Ortho], &base_context())
            .expect("ortho snap");
        assert_eq!(snap.point, [3.1, 0.0, 0.0]);
        assert!(snap.label.contains('X'));
    }

    // 12 — nearest snap falls back to the closest point on a member.
    #[test]
    fn config_12_nearest() {
        let s = frame_structure();
        let snap = engine(&s)
            .snap([1.0, 0.04, 0.0], &[SnapMode::Nearest], &base_context())
            .expect("nearest snap");
        assert_eq!(snap.mode, SnapMode::Nearest);
        assert_abs_diff_eq!(snap.point[0], 1.0, epsilon = 1e-9);
        assert_abs_diff_eq!(snap.point[1], 0.0, epsilon = 1e-9);
    }

    // Out-of-tolerance points produce no capture snap (the polar /
    // ortho LOCKS always constrain, so they stay out of this list).
    #[test]
    fn no_candidate_outside_tolerance() {
        let s = frame_structure();
        let captures = [
            SnapMode::Node,
            SnapMode::Endpoint,
            SnapMode::Midpoint,
            SnapMode::Intersection,
            SnapMode::Center,
            SnapMode::Perpendicular,
            SnapMode::Parallel,
            SnapMode::Extension,
            SnapMode::Grid,
            SnapMode::Nearest,
        ];
        // (10.5, 10.5) would sit exactly on the diagonal's extension ray;
        // (10.4, 10.5) clears every capture source.
        assert!(engine(&s)
            .snap([10.4, 10.5, 0.0], &captures, &base_context())
            .is_none());
    }

    // Structural grid axes participate in the grid snap via the same
    // settings (the UI overlays them on the metric grid).
    #[test]
    fn grid_axes_overlay_metric_grid() {
        let mut s = frame_structure();
        s.grids.push(GridAxis {
            id: 1,
            label: "A".to_owned(),
            direction: GridDirection::AlongX,
            position_m: 2.0,
            kind: rdm_model::GridKind::Letter,
        });
        // The engine stays metric: the UI highlights axis intersections.
        let snap = engine(&s)
            .snap([1.98, 2.01, 0.0], &[SnapMode::Grid], &base_context())
            .expect("grid snap");
        assert_eq!(snap.point, [2.0, 2.0, 0.0]);
    }
}
