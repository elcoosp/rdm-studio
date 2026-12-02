//! M21.16 — purlins, wall rails and sag rods; M21.17 — bracing
//! generators (St Andrew crosses, K-bracing, tension-only flag) with
//! bay selection.
//!
//! Secondary steel rides the roof / wall slopes: purlins sit along the
//! ridge direction at a spacing measured along the rafter, sag rods tie
//! purlins at mid-span of the frames, rails run horizontally on walls.
//! Counts and spans are pinned by hand-calculated tests.

use rdm_model::{MemberRole, Node, Structure};

/// Secondary steel generation errors.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SecondaryError {
    /// A spacing / extent parameter is not physically valid.
    #[error("invalid secondary steel parameter: {0}")]
    InvalidParameter(String),
    /// The requested bay / member does not exist.
    #[error("unknown bay or member: {0}")]
    UnknownTarget(String),
}

/// One generated secondary member payload.
#[derive(Debug, Clone, PartialEq)]
pub struct SecondaryMember {
    /// Member id in the structure.
    pub member_id: u32,
    /// Role assigned (`Purlin`, `Rail`, `SagRod`).
    pub role: MemberRole,
    /// Span between supports (m) — the frame spacing for purlins.
    pub span_m: f64,
}

/// Purlin layout computed along one rafter slope.
#[derive(Debug, Clone, PartialEq)]
pub struct PurlinLayout {
    /// Positions along the rafter (m, from the eaves).
    pub stations_m: Vec<f64>,
    /// Horizontal X of each purlin (m).
    pub x_m: Vec<f64>,
    /// Elevation Z of each purlin (m).
    pub z_m: Vec<f64>,
    /// Span between frames (m) = the purlin's structural span.
    pub span_m: f64,
}

/// Computes the purlin layout of one slope: purlins at `spacing_m`
/// (measured ALONG the rafter) from the eaves to the ridge; the last
/// purlin lands exactly on the ridge.
///
/// `horizontal_span` is the rafter's horizontal projection (m),
/// `slope_rad` the roof pitch, `frame_spacing_m` the frame spacing.
///
/// # Errors
///
/// Returns [`SecondaryError::InvalidParameter`] for non-positive
/// spacing / span or a slope outside `(0, 90°)`.
pub fn purlin_layout(
    horizontal_span: f64,
    slope_rad: f64,
    spacing_m: f64,
    frame_spacing_m: f64,
) -> Result<PurlinLayout, SecondaryError> {
    if !(horizontal_span.is_finite() && horizontal_span > 0.0) {
        return Err(SecondaryError::InvalidParameter(
            "horizontal_span must be positive".to_owned(),
        ));
    }
    if !(spacing_m.is_finite() && spacing_m > 0.0) {
        return Err(SecondaryError::InvalidParameter(
            "spacing must be positive".to_owned(),
        ));
    }
    if !(frame_spacing_m.is_finite() && frame_spacing_m > 0.0) {
        return Err(SecondaryError::InvalidParameter(
            "frame spacing must be positive".to_owned(),
        ));
    }
    if !(slope_rad > 0.0 && slope_rad < std::f64::consts::FRAC_PI_2) {
        return Err(SecondaryError::InvalidParameter(
            "slope must lie in (0°, 90°)".to_owned(),
        ));
    }
    let rafter_length = horizontal_span / slope_rad.cos();
    let n_steps = (rafter_length / spacing_m).ceil().max(1.0);
    let actual_spacing = rafter_length / n_steps;
    let mut stations = Vec::with_capacity(n_steps as usize + 1);
    let mut xs = Vec::with_capacity(n_steps as usize + 1);
    let mut zs = Vec::with_capacity(n_steps as usize + 1);
    for step in 0..=n_steps as u32 {
        let t = f64::from(step) * actual_spacing;
        stations.push(t);
        xs.push(t * slope_rad.cos());
        zs.push(t * slope_rad.sin());
    }
    Ok(PurlinLayout {
        stations_m: stations,
        x_m: xs,
        z_m: zs,
        span_m: frame_spacing_m,
    })
}

/// Generates purlins between two frames along a slope: one purlin per
/// layout station, spanning from frame node to frame node (the caller
/// supplies the frame node coordinates at both y stations).
///
/// # Errors
///
/// Propagates [`SecondaryError::InvalidParameter`] for invalid extents
/// and returns [`SecondaryError::UnknownTarget`] when a section /
/// material designation is empty.
pub fn generate_purlins(
    structure: &mut Structure,
    horizontal_span: f64,
    slope_rad: f64,
    spacing_m: f64,
    frame_spacing_m: f64,
    y_start: f64,
    y_end: f64,
    section_id: &str,
    material_id: &str,
) -> Result<Vec<SecondaryMember>, SecondaryError> {
    if section_id.is_empty() || material_id.is_empty() {
        return Err(SecondaryError::UnknownTarget(
            "empty section or material designation".to_owned(),
        ));
    }
    let layout = purlin_layout(horizontal_span, slope_rad, spacing_m, frame_spacing_m)?;
    let mut out = Vec::with_capacity(layout.x_m.len());
    for (x, z) in layout.x_m.iter().zip(&layout.z_m) {
        let n1 = crate::edit_ops::draw_segment(
            structure,
            [*x, y_start, *z],
            [*x, y_end, *z],
            section_id,
            material_id,
            rdm_model::MemberBehavior::Standard,
            1e-6,
        )
        .map_err(|e| SecondaryError::UnknownTarget(e.to_string()))?
        .0;
        structure.member_roles.insert(n1, MemberRole::Purlin);
        out.push(SecondaryMember {
            member_id: n1,
            role: MemberRole::Purlin,
            span_m: layout.span_m,
        });
    }
    Ok(out)
}

/// Generates wall rails between two frames: horizontal members at the
/// given heights, spanning across the wall height at each `z`.
///
/// # Errors
///
/// Propagates draw / designation errors like [`generate_purlins`].
pub fn generate_rails(
    structure: &mut Structure,
    heights_m: &[f64],
    x_start: f64,
    x_end: f64,
    y: f64,
    section_id: &str,
    material_id: &str,
) -> Result<Vec<SecondaryMember>, SecondaryError> {
    if section_id.is_empty() || material_id.is_empty() {
        return Err(SecondaryError::UnknownTarget(
            "empty section or material designation".to_owned(),
        ));
    }
    if heights_m.is_empty() {
        return Err(SecondaryError::InvalidParameter(
            "at least one rail height is required".to_owned(),
        ));
    }
    let mut out = Vec::with_capacity(heights_m.len());
    for z in heights_m {
        let member_id = crate::edit_ops::draw_segment(
            structure,
            [x_start, y, *z],
            [x_end, y, *z],
            section_id,
            material_id,
            rdm_model::MemberBehavior::Standard,
            1e-6,
        )
        .map_err(|e| SecondaryError::UnknownTarget(e.to_string()))?
        .0;
        structure.member_roles.insert(member_id, MemberRole::Rail);
        out.push(SecondaryMember {
            member_id,
            role: MemberRole::Rail,
            span_m: (x_end - x_start).abs(),
        });
    }
    Ok(out)
}

/// Generates sag rods: one per purlin, at the mid-span of each frame
/// bay, connecting the same purlin station on both frames. Sag rods are
/// tension-only (they only stop the purlins' lateral sag).
///
/// # Errors
///
/// Propagates draw errors; requires at least one purlin.
pub fn generate_sag_rods(
    structure: &mut Structure,
    purlin_layout: &PurlinLayout,
    y_start: f64,
    y_mid: f64,
    y_end: f64,
    section_id: &str,
    material_id: &str,
) -> Result<Vec<SecondaryMember>, SecondaryError> {
    if section_id.is_empty() || material_id.is_empty() {
        return Err(SecondaryError::UnknownTarget(
            "empty section or material designation".to_owned(),
        ));
    }
    if purlin_layout.x_m.is_empty() {
        return Err(SecondaryError::InvalidParameter(
            "the purlin layout is empty".to_owned(),
        ));
    }
    let mut out = Vec::new();
    // One sag rod per purlin station in EACH bay (start→mid, mid→end).
    for bay in [(y_start, y_mid), (y_mid, y_end)] {
        for (x, z) in purlin_layout.x_m.iter().zip(&purlin_layout.z_m) {
            let member_id = crate::edit_ops::draw_segment(
                structure,
                [*x, bay.0, *z],
                [*x, bay.1, *z],
                section_id,
                material_id,
                rdm_model::MemberBehavior::TensionOnly,
                1e-6,
            )
            .map_err(|e| SecondaryError::UnknownTarget(e.to_string()))?
            .0;
            structure.member_roles.insert(member_id, MemberRole::SagRod);
            out.push(SecondaryMember {
                member_id,
                role: MemberRole::SagRod,
                span_m: (bay.1 - bay.0).abs(),
            });
        }
    }
    Ok(out)
}

/// Bracing pattern of one bay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BracingPattern {
    /// St Andrew cross: both diagonals between the 4 corner nodes.
    StAndrewCross,
    /// K-bracing: diagonals meeting at the mid-height of one column
    /// (a new node is created there).
    KBracing,
}

/// One generated bracing bay.
#[derive(Debug, Clone, PartialEq)]
pub struct BracingBay {
    /// Generated member ids (2 for St Andrew, 2 for K).
    pub member_ids: Vec<u32>,
    /// Extra node created at the K meeting point (`None` for St Andrew).
    pub k_node: Option<u32>,
}

/// Generates bracing in a rectangular bay defined by the 4 corner node
/// ids `bl, br, tl, tr` (bottom-left, bottom-right, top-left,
/// top-right). `tension_only` marks the diagonals
/// [`rdm_model::MemberBehavior::TensionOnly`] (the M21.17 flag).
///
/// # Errors
///
/// Returns [`SecondaryError::UnknownTarget`] when a corner node is
/// missing.
pub fn generate_bracing(
    structure: &mut Structure,
    corners: [u32; 4],
    pattern: BracingPattern,
    tension_only: bool,
    section_id: &str,
    material_id: &str,
) -> Result<BracingBay, SecondaryError> {
    let pos = |id: u32| -> Result<[f64; 3], SecondaryError> {
        let n = structure
            .node(id)
            .map_err(|_| SecondaryError::UnknownTarget(format!("node {id}")))?;
        Ok([n.x, n.y, n.z])
    };
    let [bl, br, tl, tr] = corners;
    let p_bl = pos(bl)?;
    let p_br = pos(br)?;
    let p_tl = pos(tl)?;
    let p_tr = pos(tr)?;
    let behavior = if tension_only {
        rdm_model::MemberBehavior::TensionOnly
    } else {
        rdm_model::MemberBehavior::Standard
    };
    match pattern {
        BracingPattern::StAndrewCross => {
            let d1 = crate::edit_ops::draw_segment(
                structure,
                p_bl,
                p_tr,
                section_id,
                material_id,
                behavior,
                1e-6,
            )
            .map_err(|e| SecondaryError::UnknownTarget(e.to_string()))?
            .0;
            let d2 = crate::edit_ops::draw_segment(
                structure,
                p_br,
                p_tl,
                section_id,
                material_id,
                behavior,
                1e-6,
            )
            .map_err(|e| SecondaryError::UnknownTarget(e.to_string()))?
            .0;
            structure.member_roles.insert(d1, MemberRole::Bracing);
            structure.member_roles.insert(d2, MemberRole::Bracing);
            Ok(BracingBay {
                member_ids: vec![d1, d2],
                k_node: None,
            })
        }
        BracingPattern::KBracing => {
            // The K meets at the mid-height of the left column
            // (midpoint of the bl→tl edge).
            let mid = [
                p_bl[0].midpoint(p_tl[0]),
                p_bl[1].midpoint(p_tl[1]),
                p_bl[2].midpoint(p_tl[2]),
            ];
            let k_id = crate::edit_ops::alloc_node(structure)
                .map_err(|e| SecondaryError::UnknownTarget(e.to_string()))?;
            structure
                .nodes
                .push(Node::new(k_id, mid[0], mid[1], mid[2]));
            let d1 = crate::edit_ops::draw_segment(
                structure,
                p_bl,
                mid,
                section_id,
                material_id,
                behavior,
                1e-6,
            )
            .map_err(|e| SecondaryError::UnknownTarget(e.to_string()))?
            .0;
            let d2 = crate::edit_ops::draw_segment(
                structure,
                p_br,
                mid,
                section_id,
                material_id,
                behavior,
                1e-6,
            )
            .map_err(|e| SecondaryError::UnknownTarget(e.to_string()))?
            .0;
            structure.member_roles.insert(d1, MemberRole::Bracing);
            structure.member_roles.insert(d2, MemberRole::Bracing);
            Ok(BracingBay {
                member_ids: vec![d1, d2],
                k_node: Some(k_id),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;
    use rdm_model::{Beam, MemberBehavior};

    fn catalog(s: &mut Structure) {
        use rdm_model::{MaterialProperties, SectionProperties, SectionShape};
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

    #[test]
    fn purlin_layout_matches_the_hand_calculation() {
        // Rafter: horizontal 12 m at 15° → length 12 / cos 15° = 12.4233 m.
        // Purlins every 2 m along the rafter → 7 intervals (ceil(12.4233/2)).
        let layout = purlin_layout(12.0, 15f64.to_radians(), 2.0, 5.0).expect("layout");
        let rafter = 12.0 / 15f64.to_radians().cos();
        let intervals = (rafter / 2.0).ceil();
        assert_eq!(layout.stations_m.len() as f64, intervals + 1.0);
        assert_abs_diff_eq!(layout.stations_m.len() as f64, 8.0, epsilon = 1e-9);
        // Actual spacing closes exactly to the ridge.
        let actual = rafter / intervals;
        for (index, t) in layout.stations_m.iter().enumerate() {
            assert_abs_diff_eq!(*t, f64::from(index as u32) * actual, epsilon = 1e-9);
        }
        // Last station lands on the ridge (x = 12, z = 12·tan 15°).
        assert_abs_diff_eq!(*layout.x_m.last().expect("last"), 12.0, epsilon = 1e-9);
        assert_abs_diff_eq!(
            *layout.z_m.last().expect("last"),
            12.0 * 15f64.to_radians().tan(),
            epsilon = 1e-9
        );
        // Purlin spans equal the frame spacing.
        assert_abs_diff_eq!(layout.span_m, 5.0, epsilon = 1e-12);
    }

    #[test]
    fn purlins_generate_between_frames_with_roles() {
        let mut s = Structure::default();
        catalog(&mut s);
        let members = generate_purlins(
            &mut s,
            12.0,
            15f64.to_radians(),
            2.0,
            5.0,
            0.0,
            5.0,
            "IPE 140",
            "S235JR",
        )
        .expect("purlins");
        assert_eq!(members.len(), 8);
        assert!(s
            .beams
            .iter()
            .all(|b| s.member_roles.get(&b.id) == Some(&MemberRole::Purlin)));
        // Each purlin spans the frame spacing along Y.
        for member in &members {
            let beam = s.beam(member.member_id).expect("beam");
            let (Ok(n1), Ok(n2)) = (s.node(beam.n1), s.node(beam.n2)) else {
                continue;
            };
            assert_abs_diff_eq!(n2.y - n1.y, 5.0, epsilon = 1e-9);
            assert_abs_diff_eq!(n2.x - n1.x, 0.0, epsilon = 1e-12);
        }
        assert!(generate_purlins(
            &mut s,
            12.0,
            15f64.to_radians(),
            2.0,
            5.0,
            0.0,
            5.0,
            "",
            "S235JR"
        )
        .is_err());
    }

    #[test]
    fn rails_run_horizontally_at_each_height() {
        let mut s = Structure::default();
        catalog(&mut s);
        let rails = generate_rails(
            &mut s,
            &[1.0, 2.0, 3.0],
            0.0,
            6.0,
            10.0,
            "IPE 140",
            "S235JR",
        )
        .expect("rails");
        assert_eq!(rails.len(), 3);
        for (index, rail) in rails.iter().enumerate() {
            let beam = s.beam(rail.member_id).expect("beam");
            let (Ok(n1), Ok(n2)) = (s.node(beam.n1), s.node(beam.n2)) else {
                continue;
            };
            assert_abs_diff_eq!(n1.z, f64::from(index as u32 + 1), epsilon = 1e-12);
            assert_abs_diff_eq!(n2.x - n1.x, 6.0, epsilon = 1e-12);
        }
        assert!(generate_rails(&mut s, &[], 0.0, 6.0, 10.0, "IPE 140", "S235JR").is_err());
    }

    #[test]
    fn sag_rods_tie_purlins_at_midspan_tension_only() {
        let mut s = Structure::default();
        catalog(&mut s);
        let layout = purlin_layout(12.0, 15f64.to_radians(), 2.0, 5.0).expect("layout");
        let rods = generate_sag_rods(&mut s, &layout, 0.0, 5.0, 10.0, "IPE 140", "S235JR")
            .expect("sag rods");
        // One rod per purlin per bay (2 bays).
        assert_eq!(rods.len(), layout.x_m.len() * 2);
        assert!(rods.iter().all(|r| r.role == MemberRole::SagRod));
        // Tension-only behaviour (they only hold the purlins' sag).
        assert!(rods
            .iter()
            .all(|r| s.beam(r.member_id).expect("beam").behavior == MemberBehavior::TensionOnly));
    }

    #[test]
    fn st_andrew_cross_fills_the_bay_with_both_diagonals() {
        let mut s = Structure::default();
        catalog(&mut s);
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 5.0, 0.0, 0.0));
        s.nodes.push(Node::new(3, 5.0, 0.0, 4.0));
        s.nodes.push(Node::new(4, 0.0, 0.0, 4.0));
        s.beams.push(Beam::frame(1, 1, 2, "IPE 140", "S235JR"));
        s.beams.push(Beam::frame(2, 2, 3, "IPE 140", "S235JR"));
        s.beams.push(Beam::frame(3, 3, 4, "IPE 140", "S235JR"));
        s.beams.push(Beam::frame(4, 4, 1, "IPE 140", "S235JR"));
        crate::edit_ops::sync_arena(&mut s);
        // Corner order [bl, br, tl, tr] with node 4 the top-left and
        // node 3 the top-right.
        let bay = generate_bracing(
            &mut s,
            [1, 2, 4, 3],
            BracingPattern::StAndrewCross,
            true,
            "IPE 140",
            "S235JR",
        )
        .expect("bracing");
        assert_eq!(bay.member_ids.len(), 2);
        assert!(bay.k_node.is_none());
        let d1 = s.beam(bay.member_ids[0]).expect("d1").clone();
        let d2 = s.beam(bay.member_ids[1]).expect("d2").clone();
        assert_eq!((d1.n1, d1.n2), (1, 3));
        assert_eq!((d2.n1, d2.n2), (2, 4));
        assert_eq!(d1.behavior, MemberBehavior::TensionOnly);
        assert_eq!(d2.behavior, MemberBehavior::TensionOnly);
    }

    #[test]
    fn k_bracing_meets_at_a_new_mid_height_node() {
        let mut s = Structure::default();
        catalog(&mut s);
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 5.0, 0.0, 0.0));
        s.nodes.push(Node::new(3, 5.0, 0.0, 4.0));
        s.nodes.push(Node::new(4, 0.0, 0.0, 4.0));
        s.beams.push(Beam::frame(1, 1, 2, "IPE 140", "S235JR"));
        crate::edit_ops::sync_arena(&mut s);
        let bay = generate_bracing(
            &mut s,
            [1, 2, 4, 3],
            BracingPattern::KBracing,
            false,
            "IPE 140",
            "S235JR",
        )
        .expect("k-bracing");
        let k = bay.k_node.expect("k node");
        let node = s.node(k).expect("node");
        assert_abs_diff_eq!(node.z, 2.0, epsilon = 1e-12);
        assert_eq!(bay.member_ids.len(), 2);
        assert_eq!(
            s.beam(bay.member_ids[0]).expect("d").behavior,
            MemberBehavior::Standard
        );
    }

    #[test]
    fn unknown_corner_nodes_are_rejected() {
        let mut s = Structure::default();
        catalog(&mut s);
        assert!(generate_bracing(
            &mut s,
            [1, 2, 4, 3],
            BracingPattern::StAndrewCross,
            true,
            "IPE 140",
            "S235JR"
        )
        .is_err());
    }
}
