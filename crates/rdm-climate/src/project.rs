//! Project member classification for the climatic generator (M14.1):
//! identifies the portal-frame family members (columns, roof members)
//! and the geometry summary (eaves / ridge heights, pitch, depth) the
//! EN 1991 projections need.

use rdm_model::Structure;

/// One roof member (rafter segment or purlin) of the classification.
#[derive(Debug, Clone, PartialEq)]
pub struct RoofMember {
    /// Beam id in the structure.
    pub beam_id: u32,
    /// `true` when the member belongs to the windward slope.
    pub windward_slope: bool,
    /// Rank of the member inside its slope along the wind direction
    /// (0 = eave side on the windward slope, 0 = ridge side on the
    /// leeward slope).
    pub order_in_slope: u32,
}

/// Classification of the model members + the geometry summary.
#[derive(Debug, Clone, PartialEq)]
pub struct MemberClassification {
    /// Column ids on the windward face.
    pub windward_columns: Vec<u32>,
    /// Column ids on the leeward face.
    pub leeward_columns: Vec<u32>,
    /// Column ids on neither face (side frames).
    pub side_columns: Vec<u32>,
    /// Roof members with their slope assignment.
    pub roof_members: Vec<RoofMember>,
    /// Ridge / maximum height (m).
    pub roof_height_m: f64,
    /// Eaves height = minimum roof-member level (m).
    pub eaves_height_m: f64,
    /// Roof pitch angle (degrees, 0 for flat roofs).
    pub roof_pitch_deg: f64,
    /// Building depth along the wind direction (m).
    pub building_depth_m: f64,
    /// Flat roof (`|α| ≤ 5°`).
    pub is_flat_roof: bool,
    /// Single-slope roof.
    pub is_monopitch: bool,
}

impl Default for MemberClassification {
    fn default() -> Self {
        Self {
            windward_columns: Vec::new(),
            leeward_columns: Vec::new(),
            side_columns: Vec::new(),
            roof_members: Vec::new(),
            roof_height_m: 0.0,
            eaves_height_m: 0.0,
            roof_pitch_deg: 0.0,
            building_depth_m: 0.0,
            is_flat_roof: true,
            is_monopitch: false,
        }
    }
}

/// End coordinates + direction of one beam.
struct BeamGeometry {
    beam_id: u32,
    start: [f64; 3],
    end: [f64; 3],
    length: f64,
    vertical: bool,
}

/// Extracts the geometry of every beam (`None` entries for broken
/// connectivity are skipped).
fn beam_geometries(structure: &Structure) -> Vec<BeamGeometry> {
    let node_position = |node_id: u32| -> Option<[f64; 3]> {
        structure
            .nodes
            .iter()
            .find(|n| n.id == node_id)
            .map(|n| [n.x, n.y, n.z])
    };
    let mut out = Vec::with_capacity(structure.beams.len());
    for beam in &structure.beams {
        if let (Some(start), Some(end)) = (node_position(beam.n1), node_position(beam.n2)) {
            let d = [end[0] - start[0], end[1] - start[1], end[2] - start[2]];
            let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if length <= 1.0e-9 {
                continue;
            }
            let vertical = d[2].abs() / length > 0.85;
            out.push(BeamGeometry {
                beam_id: beam.id,
                start,
                end,
                length,
                vertical,
            });
        }
    }
    out
}

/// Classifies the structure members for the climatic projections.
/// Members whose loads are already carried by another mechanism (e.g.
/// elements with explicit surface loads) are NOT filtered here — the
/// caller owns the injection policy.
///
/// `wind_along_y` selects the plan axis the wind blows along: when `true`
/// the bounding depth and the windward / leeward column split are computed
/// on the Y axis instead of the default X axis.
#[must_use]
pub fn classify_members_with_direction(
    structure: &Structure,
    wind_along_y: bool,
) -> MemberClassification {
    let beams = beam_geometries(structure);
    let mut classification = MemberClassification::default();
    if beams.is_empty() {
        return classification;
    }

    // Bounding box of the model.
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for beam in &beams {
        for point in [beam.start, beam.end] {
            for axis in 0..3 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
        }
    }
    // Plan axis the wind travels along (X default, Y when requested).
    let plan = usize::from(wind_along_y);
    let depth = (max[plan] - min[plan]).max(if wind_along_y {
        max[0] - min[0]
    } else {
        max[1] - min[1]
    });
    let height = max[2] - min[2];
    classification.building_depth_m = max[plan] - min[plan];
    classification.roof_height_m = max[2];
    classification.eaves_height_m = max[2] - 0.6 * height;

    // Columns: vertical beams; faces along the bounding wind axis.
    let face_tolerance = (depth * 0.02).max(1.0e-6);
    classification.eaves_height_m = beams
        .iter()
        .filter(|b| !b.vertical)
        .filter(|b| b.start[2].max(b.end[2]) > min[2] + 0.4 * height)
        .map(|b| b.start[2].min(b.end[2]))
        .fold(f64::INFINITY, f64::min);
    if !classification.eaves_height_m.is_finite() {
        classification.eaves_height_m = min[2];
    }
    for beam in beams.iter().filter(|b| b.vertical) {
        let top = beam.start[2].max(beam.end[2]);
        if top < min[2] + 0.4 * height {
            continue; // stubs / base segments
        }
        let near_min = (beam.start[plan] - min[plan]).abs() < face_tolerance
            || (beam.end[plan] - min[plan]).abs() < face_tolerance;
        let near_max = (beam.start[plan] - max[plan]).abs() < face_tolerance
            || (beam.end[plan] - max[plan]).abs() < face_tolerance;
        if near_min {
            classification.windward_columns.push(beam.beam_id);
        } else if near_max {
            classification.leeward_columns.push(beam.beam_id);
        } else {
            classification.side_columns.push(beam.beam_id);
        }
    }

    // Roof members: non-vertical beams in the top 40 % of the height.
    let roof_level_min = min[2] + 0.6 * height;
    let sloped: Vec<&BeamGeometry> = beams
        .iter()
        .filter(|b| !b.vertical && b.start[2].max(b.end[2]) > roof_level_min)
        .collect();
    let flat_tolerance = (5.0_f64).to_radians();
    let mut saw_positive_slope = false;
    let mut saw_negative_slope = false;
    let mut max_slope_abs = 0.0_f64;
    for beam in &sloped {
        let dz = beam.end[2] - beam.start[2];
        let horizontal = (beam.length * beam.length - dz * dz).sqrt().max(1.0e-9);
        max_slope_abs = max_slope_abs.max((dz / horizontal).abs());
        saw_positive_slope |= dz > 1.0e-9;
        saw_negative_slope |= dz < -1.0e-9;
    }
    classification.roof_pitch_deg = max_slope_abs.atan().to_degrees();
    classification.is_flat_roof = max_slope_abs.atan() <= flat_tolerance;
    classification.is_monopitch =
        !(classification.is_flat_roof || (saw_positive_slope && saw_negative_slope));
    let ridge_axis_mid = min[plan].midpoint(max[plan]);

    // Rank the roof members per slope: order 0 at the eave (windward) and
    // order 0 at the ridge (leeward) — matching Figure 7.8's F/G | J/I
    // zone walk direction.
    let mut windward: Vec<&BeamGeometry> = Vec::new();
    let mut leeward: Vec<&BeamGeometry> = Vec::new();
    for beam in &sloped {
        let mid_axis = beam.start[plan].midpoint(beam.end[plan]);
        if mid_axis < ridge_axis_mid {
            windward.push(beam);
        } else {
            leeward.push(beam);
        }
    }
    windward.sort_by(|a, b| {
        a.start[plan]
            .midpoint(a.end[plan])
            .total_cmp(&b.start[plan].midpoint(b.end[plan]))
    });
    leeward.sort_by(|a, b| {
        b.start[plan]
            .midpoint(b.end[plan])
            .total_cmp(&a.start[plan].midpoint(a.end[plan]))
    });
    for (order, beam) in windward.iter().enumerate() {
        classification.roof_members.push(RoofMember {
            beam_id: beam.beam_id,
            windward_slope: true,
            order_in_slope: order as u32,
        });
    }
    for (order, beam) in leeward.iter().enumerate() {
        classification.roof_members.push(RoofMember {
            beam_id: beam.beam_id,
            windward_slope: false,
            order_in_slope: order as u32,
        });
    }
    classification
}

/// Convenience: classifies on the default X wind axis.
#[must_use]
pub fn classify_members(structure: &Structure) -> MemberClassification {
    classify_members_with_direction(structure, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rdm_model::{Beam, Node, Structure};

    #[test]
    fn portal_frame_classifies_columns_and_slopes() {
        let mut s = Structure::default();
        for (id, x, z) in [
            (1u32, 0.0, 0.0),
            (2, 0.0, 5.0),
            (3, 6.0, 0.0),
            (4, 6.0, 5.0),
            (5, 3.0, 6.5),
        ] {
            s.nodes.push(Node::new(id, x, 0.0, z));
        }
        s.beams.push(Beam::frame(1, 1, 2, "IPE", "S235"));
        s.beams.push(Beam::frame(2, 3, 4, "IPE", "S235"));
        s.beams.push(Beam::frame(3, 2, 5, "IPE", "S235"));
        s.beams.push(Beam::frame(4, 5, 4, "IPE", "S235"));
        let c = classify_members(&s);
        assert_eq!(c.windward_columns, vec![1]);
        assert_eq!(c.leeward_columns, vec![2]);
        assert_eq!(c.side_columns.len(), 0);
        assert_eq!(c.roof_members.len(), 2);
        assert!(!c.is_flat_roof);
        assert!(!c.is_monopitch);
        // 1.5 / 3.0 rise-run → 26.57°.
        assert!((c.roof_pitch_deg - 26.570).abs() < 0.01);
        // Windward slope member ordered before the leeward slope.
        assert!(c.roof_members[0].windward_slope);
        assert!(!c.roof_members[1].windward_slope);
    }

    #[test]
    fn flat_beam_deck_classifies_as_flat_roof() {
        let mut s = Structure::default();
        for (id, x, z) in [
            (1u32, 0.0, 0.0),
            (2, 0.0, 4.0),
            (3, 4.0, 0.0),
            (4, 4.0, 4.0),
            (5, 2.0, 4.0),
        ] {
            s.nodes.push(Node::new(id, x, 0.0, z));
        }
        s.beams.push(Beam::frame(1, 1, 2, "IPE", "S235"));
        s.beams.push(Beam::frame(2, 3, 4, "IPE", "S235"));
        s.beams.push(Beam::frame(3, 2, 5, "IPE", "S235"));
        s.beams.push(Beam::frame(4, 5, 4, "IPE", "S235"));
        let c = classify_members(&s);
        assert!(c.is_flat_roof);
        assert_eq!(c.roof_members.len(), 2);
        assert!((c.roof_pitch_deg).abs() < 1.0e-9);
    }
}
