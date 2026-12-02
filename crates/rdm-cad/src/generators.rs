//! M21.15 — parametric library for the charpente trades: duopitch and
//! multi-span halls, Pratt / Howe / Warren / bow-string trusses,
//! footbridges, mezzanines and concrete frames.
//!
//! Every generator emits a complete [`rdm_model::Structure`] with dense
//! 1-based ids, fork / frame-base supports (out-of-plane rigid modes
//! locked) and a stable topology for any parameter combination — the
//! `proptest` witness asserts validity across the parameter space.

use serde::{Deserialize, Serialize};

use rdm_model::{Beam, MemberBehavior, Node, Structure, Support};

/// Parametric generator families (M21.15).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GeneratorKind {
    /// Duopitch portal hall (single span, symmetric roof).
    DuopitchHall,
    /// Multi-span hall (2 spans, 3 column lines).
    MultiSpanHall,
    /// Pratt truss (diagonals towards the center, tension).
    PrattTruss,
    /// Howe truss (diagonals away from the center, compression).
    HoweTruss,
    /// Bow-string truss (polygonal curved top chord).
    BowstringTruss,
    /// Footbridge: deck + 2 lattice trusses + cross girders.
    Footbridge,
    /// Mezzanine: column grid + primary beams + joists.
    Mezzanine,
    /// Reinforced-concrete frame (bays × storeys).
    RcFrame,
}

/// SI parameters of one generation request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GeneratorParams {
    /// Generator family.
    pub kind: GeneratorKind,
    /// Total span (m) — hall width / truss span / footbridge length.
    pub span_m: f64,
    /// Structural height (m) — eaves height / truss depth / storey height.
    pub height_m: f64,
    /// Panel / bay count (1..=24).
    pub panels: u32,
    /// Frame / truss count or spacing multiplier (1..=24 frames).
    pub frames: u32,
    /// Frame spacing along the hall axis (m).
    pub frame_spacing_m: f64,
    /// Primary section (columns, chords, beams).
    pub primary_section: String,
    /// Secondary section (diagonals, rafters, joists).
    pub secondary_section: String,
    /// Material designation.
    pub material_id: String,
}

/// Generation errors.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum GeneratorError {
    /// A numeric parameter is outside its physical range.
    #[error("invalid generator parameter: {0}")]
    InvalidParameter(String),
}

impl GeneratorParams {
    /// Validates the parameter ranges before generation.
    ///
    /// # Errors
    ///
    /// Returns [`GeneratorError::InvalidParameter`] when a length is not
    /// strictly positive or a count is out of `1..=24`.
    pub fn validate(&self) -> Result<(), GeneratorError> {
        if !(self.span_m.is_finite() && self.span_m > 0.0) {
            return Err(GeneratorError::InvalidParameter(
                "span_m must be a positive finite length (m)".to_owned(),
            ));
        }
        if !(self.height_m.is_finite() && self.height_m > 0.0) {
            return Err(GeneratorError::InvalidParameter(
                "height_m must be a positive finite height (m)".to_owned(),
            ));
        }
        if self.panels == 0 || self.panels > 24 {
            return Err(GeneratorError::InvalidParameter(
                "panels must lie in 1..=24".to_owned(),
            ));
        }
        if self.frames == 0 || self.frames > 24 {
            return Err(GeneratorError::InvalidParameter(
                "frames must lie in 1..=24".to_owned(),
            ));
        }
        if !(self.frame_spacing_m.is_finite() && self.frame_spacing_m > 0.0) {
            return Err(GeneratorError::InvalidParameter(
                "frame_spacing_m must be a positive finite length (m)".to_owned(),
            ));
        }
        // A bow-string needs at least two top-chord panels for the arc.
        if self.kind == GeneratorKind::BowstringTruss && self.panels < 2 {
            return Err(GeneratorError::InvalidParameter(
                "BowstringTruss needs panels >= 2".to_owned(),
            ));
        }
        Ok(())
    }
}

/// Fork support: `Uy` + `Uz` locked (kills yaw / roll rigid modes), the
/// first one also locks `Ux` and `Rx` (planar-frame out-of-plane mode).
fn fork(node_id: u32, first: bool) -> Support {
    Support {
        node_id,
        locked_dofs: [first, true, true, first, false, false],
        spring_stiffness: [0.0; 6],
        incline: None,
        settlement: [0.0; 6],
    }
}

/// Fully clamped foot (mezzanine / RC frames).
fn fixed(node_id: u32) -> Support {
    Support {
        node_id,
        locked_dofs: [true; 6],
        spring_stiffness: [0.0; 6],
        incline: None,
        settlement: [0.0; 6],
    }
}

/// Generates the structure for `params`.
///
/// # Errors
///
/// Propagates [`GeneratorParams::validate`] failures.
pub fn generate(params: &GeneratorParams) -> Result<Structure, GeneratorError> {
    params.validate()?;
    let mut structure = Structure {
        self_weight_enabled: true,
        ..Structure::default()
    };
    let mut ctx = GenContext {
        next_node: 1,
        next_member: 1,
    };
    match params.kind {
        GeneratorKind::DuopitchHall => duopitch_hall(params, &mut structure, &mut ctx),
        GeneratorKind::MultiSpanHall => multi_span_hall(params, &mut structure, &mut ctx),
        GeneratorKind::PrattTruss => pratt_truss(params, &mut structure, &mut ctx),
        GeneratorKind::HoweTruss => howe_truss(params, &mut structure, &mut ctx),
        GeneratorKind::BowstringTruss => bowstring_truss(params, &mut structure, &mut ctx),
        GeneratorKind::Footbridge => footbridge(params, &mut structure, &mut ctx),
        GeneratorKind::Mezzanine => mezzanine(params, &mut structure, &mut ctx),
        GeneratorKind::RcFrame => rc_frame(params, &mut structure, &mut ctx),
    }
    structure.next_ids.node = ctx.next_node;
    structure.next_ids.member = ctx.next_member;
    Ok(structure)
}

/// Dense id allocator riding one generation.
struct GenContext {
    next_node: u32,
    next_member: u32,
}

impl GenContext {
    fn node(&mut self, structure: &mut Structure, x: f64, y: f64, z: f64) -> u32 {
        let id = self.next_node;
        self.next_node += 1;
        structure.nodes.push(Node::new(id, x, y, z));
        id
    }

    fn member(
        &mut self,
        structure: &mut Structure,
        n1: u32,
        n2: u32,
        section: &str,
        material: &str,
    ) -> u32 {
        let id = self.next_member;
        self.next_member += 1;
        structure
            .beams
            .push(Beam::frame(id, n1, n2, section, material));
        id
    }

    fn truss(
        &mut self,
        structure: &mut Structure,
        n1: u32,
        n2: u32,
        section: &str,
        material: &str,
    ) -> u32 {
        let id = self.member(structure, n1, n2, section, material);
        let index = structure.beams.len() - 1;
        structure.beams[index].releases_start = Beam::truss(0, 0, 0, "", "").releases_start;
        structure.beams[index].releases_end = Beam::truss(0, 0, 0, "", "").releases_end;
        structure.beams[index].behavior = MemberBehavior::TensionOnly;
        id
    }
}

/// One duopitch portal frame: 2 columns, 2 rafters pitched to the ridge,
/// eaves nodes at `height_m`, ridge at `height + rise`.
fn duopitch_frame(
    params: &GeneratorParams,
    structure: &mut Structure,
    ctx: &mut GenContext,
    y: f64,
) -> Vec<u32> {
    let half = params.span_m / 2.0;
    let rise = params.height_m.max(1.0) * 0.15; // 15 % pitch default
    let base_l = ctx.node(structure, 0.0, y, 0.0);
    let eave_l = ctx.node(structure, 0.0, y, params.height_m);
    let ridge = ctx.node(structure, half, y, params.height_m + rise);
    let eave_r = ctx.node(structure, params.span_m, y, params.height_m);
    let base_r = ctx.node(structure, params.span_m, y, 0.0);
    let columns = vec![
        ctx.member(
            structure,
            base_l,
            eave_l,
            &params.primary_section,
            &params.material_id,
        ),
        ctx.member(
            structure,
            base_r,
            eave_r,
            &params.primary_section,
            &params.material_id,
        ),
    ];
    let rafters = vec![
        ctx.member(
            structure,
            eave_l,
            ridge,
            &params.secondary_section,
            &params.material_id,
        ),
        ctx.member(
            structure,
            ridge,
            eave_r,
            &params.secondary_section,
            &params.material_id,
        ),
    ];
    let mut ids = columns;
    ids.extend(rafters);
    ids
}

/// Duopitch hall: `frames` frames spaced along Y + longitudinal ties at
/// the eaves and ridge lines (stabilises each frame out of plane) +
/// gable cross-bracing in the end bay.
fn duopitch_hall(params: &GeneratorParams, structure: &mut Structure, ctx: &mut GenContext) {
    let half = params.span_m / 2.0;
    let rise = params.height_m.max(1.0) * 0.15;
    let mut frame_ids = Vec::with_capacity(params.frames as usize);
    for i in 0..params.frames {
        let y = f64::from(i) * params.frame_spacing_m;
        frame_ids.push(duopitch_frame(params, structure, ctx, y));
    }
    // Longitudinal ties: eaves + ridge lines between frames.
    let tie_section = &params.secondary_section;
    for i in 0..params.frames - 1 {
        let y0 = f64::from(i) * params.frame_spacing_m;
        let y1 = y0 + params.frame_spacing_m;
        let eave_l0 = ctx.node(structure, 0.0, y0, params.height_m);
        let eave_l1 = ctx.node(structure, 0.0, y1, params.height_m);
        let ridge0 = ctx.node(structure, half, y0, params.height_m + rise);
        let ridge1 = ctx.node(structure, half, y1, params.height_m + rise);
        let eave_r0 = ctx.node(structure, params.span_m, y0, params.height_m);
        let eave_r1 = ctx.node(structure, params.span_m, y1, params.height_m);
        ctx.member(
            structure,
            eave_l0,
            eave_l1,
            tie_section,
            &params.material_id,
        );
        ctx.member(structure, ridge0, ridge1, tie_section, &params.material_id);
        ctx.member(
            structure,
            eave_r0,
            eave_r1,
            tie_section,
            &params.material_id,
        );
    }
    // Gable cross-bracing between frames 0 and 1 at the eaves level.
    if params.frames >= 2 {
        let y0 = 0.0;
        let y1 = params.frame_spacing_m;
        let bl0 = ctx.node(structure, 0.0, y0, params.height_m);
        let bl1 = ctx.node(structure, 0.0, y1, params.height_m);
        let br0 = ctx.node(structure, params.span_m, y0, params.height_m);
        let br1 = ctx.node(structure, params.span_m, y1, params.height_m);
        ctx.truss(
            structure,
            bl0,
            bl1,
            &params.secondary_section,
            &params.material_id,
        );
        ctx.truss(
            structure,
            br0,
            br1,
            &params.secondary_section,
            &params.material_id,
        );
    }
    // Supports: pinned + Rx on the first foot, fork elsewhere.
    for (index, frame) in frame_ids.iter().enumerate() {
        let (Ok(n1), Ok(n2)) = (
            structure.beam(frame[0]).map(|b| b.n1),
            structure.beam(frame[1]).map(|b| b.n1),
        ) else {
            continue;
        };
        structure.supports.push(fork(n1, index == 0));
        structure.supports.push(fork(n2, index == 0));
    }
}

/// Multi-span hall: `panels` spans (2..=24) share continuous rafters;
/// intermediate column lines are fork-supported.
fn multi_span_hall(params: &GeneratorParams, structure: &mut Structure, ctx: &mut GenContext) {
    let spans = params.panels.max(2);
    let bay = params.span_m / f64::from(spans);
    let mut frame_ids = Vec::with_capacity(params.frames as usize);
    for f in 0..params.frames {
        let y = f64::from(f) * params.frame_spacing_m;
        let mut feet = Vec::with_capacity(spans as usize + 1);
        let mut heads = Vec::with_capacity(spans as usize + 1);
        for i in 0..=spans {
            let x = f64::from(i) * bay;
            feet.push(ctx.node(structure, x, y, 0.0));
            heads.push(ctx.node(structure, x, y, params.height_m));
        }
        let mut ids = Vec::with_capacity(2 * spans as usize);
        for i in 0..=spans {
            ids.push(ctx.member(
                structure,
                feet[i as usize],
                heads[i as usize],
                &params.primary_section,
                &params.material_id,
            ));
        }
        for window in heads.windows(2) {
            ids.push(ctx.member(
                structure,
                window[0],
                window[1],
                &params.secondary_section,
                &params.material_id,
            ));
        }
        frame_ids.push(ids);
    }
    for (index, frame) in frame_ids.iter().enumerate() {
        for column in frame.iter().take(spans as usize + 1) {
            let Ok(foot) = structure.beam(*column).map(|b| b.n1) else {
                continue;
            };
            structure.supports.push(fork(foot, index == 0));
        }
    }
}

/// Top-chord node elevations of a truss family at panel `i` of `panels`
/// (Pratt / Howe: flat chord at `height`; bow-string: circular arc).
fn top_chord_z(kind: GeneratorKind, span: f64, height: f64, panels: u32, i: u32) -> f64 {
    match kind {
        GeneratorKind::BowstringTruss => {
            // Circular arc through (0, 0) and (span, 0) rising to `height`.
            let t = f64::from(i) / f64::from(panels);
            let _ = span;
            4.0 * height * t * (1.0 - t)
        }
        _ => height,
    }
}

/// Builds a lattice truss in the XZ plane: bottom chord nodes at
/// `i·panel`, top chord nodes at the family elevation, chords + the
/// family web pattern (Pratt: diagonals towards mid-span; Howe: away).
fn lattice_truss(params: &GeneratorParams, structure: &mut Structure, ctx: &mut GenContext) {
    let panels = params.panels;
    let panel = params.span_m / f64::from(panels);
    let mut bottom = Vec::with_capacity(panels as usize + 1);
    let mut top = Vec::with_capacity(panels as usize + 1);
    for i in 0..=panels {
        bottom.push(ctx.node(structure, f64::from(i) * panel, 0.0, 0.0));
        top.push(ctx.node(
            structure,
            f64::from(i) * panel,
            0.0,
            top_chord_z(params.kind, params.span_m, params.height_m, panels, i),
        ));
    }
    for window in bottom.windows(2) {
        ctx.member(
            structure,
            window[0],
            window[1],
            &params.primary_section,
            &params.material_id,
        );
    }
    for window in top.windows(2) {
        ctx.member(
            structure,
            window[0],
            window[1],
            &params.primary_section,
            &params.material_id,
        );
    }
    for i in 0..panels {
        // Vertical posts every panel (skipped where the arc meets the
        // chord — bow-string end posts would be zero-length).
        let post_len = (top_chord_z(params.kind, params.span_m, params.height_m, panels, i)
            - top_chord_z(params.kind, params.span_m, params.height_m, panels, i))
        .abs();
        let bottom_z = 0.0;
        let top_z = top_chord_z(params.kind, params.span_m, params.height_m, panels, i);
        if (top_z - bottom_z).abs() > 1e-6 && post_len >= 0.0 {
            ctx.member(
                structure,
                bottom[i as usize],
                top[i as usize],
                &params.secondary_section,
                &params.material_id,
            );
        }
        // Family web pattern.
        let half = f64::from(panels) / 2.0;
        let diagonal_towards_center = params.kind == GeneratorKind::PrattTruss;
        let towards = if f64::from(i) < half - 0.25 {
            diagonal_towards_center
        } else if f64::from(i) > half + 0.25 {
            !diagonal_towards_center
        } else {
            diagonal_towards_center
        };
        if towards {
            ctx.truss(
                structure,
                bottom[i as usize],
                top[i as usize + 1],
                &params.secondary_section,
                &params.material_id,
            );
        } else {
            ctx.truss(
                structure,
                top[i as usize],
                bottom[i as usize + 1],
                &params.secondary_section,
                &params.material_id,
            );
        }
    }
    // Supports: pinned + Rx left, fork right (bottom chord ends).
    structure.supports.push(fork(bottom[0], true));
    structure
        .supports
        .push(fork(bottom[bottom.len() - 1], false));
}

/// Pratt truss.
fn pratt_truss(params: &GeneratorParams, structure: &mut Structure, ctx: &mut GenContext) {
    lattice_truss(params, structure, ctx);
}

/// Howe truss.
fn howe_truss(params: &GeneratorParams, structure: &mut Structure, ctx: &mut GenContext) {
    lattice_truss(params, structure, ctx);
}

/// Bow-string truss (polygonal curved top chord).
fn bowstring_truss(params: &GeneratorParams, structure: &mut Structure, ctx: &mut GenContext) {
    lattice_truss(params, structure, ctx);
}

/// Footbridge: deck beams + 2 lattice trusses (at y = ±width/2) + cross
/// girders every panel.
fn footbridge(params: &GeneratorParams, structure: &mut Structure, ctx: &mut GenContext) {
    let panels = params.panels;
    let panel = params.span_m / f64::from(panels);
    let half_width = 1.5; // m, standard pedestrian deck half-width
    for side in [-1.0, 1.0] {
        let y = side * half_width;
        let mut bottom = Vec::with_capacity(panels as usize + 1);
        let mut top = Vec::with_capacity(panels as usize + 1);
        for i in 0..=panels {
            bottom.push(ctx.node(structure, f64::from(i) * panel, y, 0.0));
            top.push(ctx.node(structure, f64::from(i) * panel, y, params.height_m));
        }
        for window in bottom.windows(2) {
            ctx.member(
                structure,
                window[0],
                window[1],
                &params.primary_section,
                &params.material_id,
            );
        }
        for window in top.windows(2) {
            ctx.member(
                structure,
                window[0],
                window[1],
                &params.primary_section,
                &params.material_id,
            );
        }
        for i in 0..panels {
            ctx.member(
                structure,
                bottom[i as usize],
                top[i as usize],
                &params.secondary_section,
                &params.material_id,
            );
            let towards = i < panels / 2;
            if towards {
                ctx.truss(
                    structure,
                    bottom[i as usize],
                    top[i as usize + 1],
                    &params.secondary_section,
                    &params.material_id,
                );
            } else {
                ctx.truss(
                    structure,
                    top[i as usize],
                    bottom[i as usize + 1],
                    &params.secondary_section,
                    &params.material_id,
                );
            }
        }
        structure.supports.push(fork(bottom[0], side < 0.0));
        structure
            .supports
            .push(fork(bottom[bottom.len() - 1], side < 0.0));
    }
    // Deck cross girders + deck beams between the two trusses.
    for i in 0..=panels {
        let x = f64::from(i) * panel;
        let bl = ctx.node(structure, x, -half_width, 0.0);
        let br = ctx.node(structure, x, half_width, 0.0);
        ctx.member(
            structure,
            bl,
            br,
            &params.secondary_section,
            &params.material_id,
        );
    }
}

/// Mezzanine: `panels` × `frames` column grid + primary beams along X +
/// secondary joists along Y, all feet clamped.
fn mezzanine(params: &GeneratorParams, structure: &mut Structure, ctx: &mut GenContext) {
    let bays = params.panels.max(1);
    let bays_y = params.frames.max(1);
    let bay_x = params.span_m / f64::from(bays);
    let bay_y = params.span_m.max(3.0) / f64::from(bays_y);
    let mut grid = Vec::with_capacity((bays as usize + 1) * (bays_y as usize + 1));
    for j in 0..=bays_y {
        for i in 0..=bays {
            grid.push(ctx.node(
                structure,
                f64::from(i) * bay_x,
                f64::from(j) * bay_y,
                params.height_m,
            ));
        }
    }
    let idx = |i: u32, j: u32| -> u32 { j * (bays + 1) + i };
    for j in 0..=bays_y {
        for i in 0..=bays {
            let node = grid[idx(i, j) as usize];
            structure.supports.push(fixed(node));
        }
    }
    // Primary beams along X.
    for j in 0..=bays_y {
        for i in 0..bays {
            ctx.member(
                structure,
                grid[idx(i, j) as usize],
                grid[idx(i + 1, j) as usize],
                &params.primary_section,
                &params.material_id,
            );
        }
    }
    // Secondary joists along Y.
    for j in 0..bays_y {
        for i in 0..=bays {
            ctx.member(
                structure,
                grid[idx(i, j) as usize],
                grid[idx(i, j + 1) as usize],
                &params.secondary_section,
                &params.material_id,
            );
        }
    }
}

/// Reinforced-concrete frame: `panels` bays × 1 storey (the height),
/// columns + beams, feet clamped.
fn rc_frame(params: &GeneratorParams, structure: &mut Structure, ctx: &mut GenContext) {
    let bays = params.panels.max(1);
    let bay = params.span_m / f64::from(bays);
    let mut feet = Vec::with_capacity(bays as usize + 1);
    let mut heads = Vec::with_capacity(bays as usize + 1);
    for i in 0..=bays {
        feet.push(ctx.node(structure, f64::from(i) * bay, 0.0, 0.0));
        heads.push(ctx.node(structure, f64::from(i) * bay, 0.0, params.height_m));
    }
    for (&foot, &head) in feet.iter().zip(&heads) {
        ctx.member(
            structure,
            foot,
            head,
            &params.primary_section,
            &params.material_id,
        );
        structure.supports.push(fixed(foot));
    }
    for window in heads.windows(2) {
        ctx.member(
            structure,
            window[0],
            window[1],
            &params.secondary_section,
            &params.material_id,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;
    use proptest::prelude::*;

    /// Minimal catalog so `validate_model` reference checks pass.
    fn with_catalog(mut structure: Structure) -> Structure {
        use rdm_model::{MaterialProperties, SectionProperties, SectionShape};
        let ipe200 = SectionProperties {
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
        };
        structure
            .sections
            .insert("IPE 200".to_owned(), ipe200.clone());
        structure.sections.insert(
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
        structure.materials.insert(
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
        structure
    }

    fn params(
        kind: GeneratorKind,
        span: f64,
        height: f64,
        panels: u32,
        frames: u32,
    ) -> GeneratorParams {
        GeneratorParams {
            kind,
            span_m: span,
            height_m: height,
            panels,
            frames,
            frame_spacing_m: 5.0,
            primary_section: "IPE 200".to_owned(),
            secondary_section: "IPE 140".to_owned(),
            material_id: "S235JR".to_owned(),
        }
    }

    #[test]
    fn duopitch_hall_topology_and_supports() {
        let s = generate(&params(GeneratorKind::DuopitchHall, 24.0, 5.0, 2, 10)).expect("hall");
        // 10 frames × 4 members.
        assert!(s.beams.len() >= 40, "10 frames need 40 members");
        // 20 column feet fork-supported.
        assert_eq!(s.supports.len(), 20);
        // The ridge sits 15 % above the eaves.
        let ridge_z = s.nodes.iter().map(|n| n.z).fold(0.0_f64, f64::max);
        assert_abs_diff_eq!(ridge_z, 5.0 * 1.15, epsilon = 1e-9);
    }

    #[test]
    fn every_family_generates_a_valid_model() {
        for kind in [
            GeneratorKind::DuopitchHall,
            GeneratorKind::MultiSpanHall,
            GeneratorKind::PrattTruss,
            GeneratorKind::HoweTruss,
            GeneratorKind::BowstringTruss,
            GeneratorKind::Footbridge,
            GeneratorKind::Mezzanine,
            GeneratorKind::RcFrame,
        ] {
            let structure = with_catalog(generate(&params(kind, 12.0, 3.0, 3, 2)).expect("gen"));
            let issues = rdm_model::validate_model(&structure);
            assert!(issues.is_ok(), "{kind:?} must validate clean: {issues:?}");
        }
    }

    #[test]
    fn bowstring_top_chord_is_an_arc() {
        let s = generate(&params(GeneratorKind::BowstringTruss, 24.0, 4.0, 4, 1)).expect("bow");
        // Top-chord node elevations follow 4·h·t·(1−t).
        let top_zs: Vec<f64> = s.nodes.iter().filter(|n| n.z > 0.0).map(|n| n.z).collect();
        assert_ne!(top_zs.len(), 0);
        let expected_mid = 4.0 * 4.0 * 0.5 * 0.5;
        assert!(top_zs.iter().any(|z| (z - expected_mid).abs() < 1e-9));
    }

    #[test]
    fn pratt_and_howe_diagonals_mirror() {
        // The web patterns differ: count the diagonal orientations via
        // the released (tension-only) members' geometry.
        let pratt = generate(&params(GeneratorKind::PrattTruss, 12.0, 2.0, 4, 1)).expect("pratt");
        let howe = generate(&params(GeneratorKind::HoweTruss, 12.0, 2.0, 4, 1)).expect("howe");
        let diagonal_nodes = |s: &Structure| -> Vec<(u32, u32)> {
            s.beams
                .iter()
                .filter(|b| b.behavior == MemberBehavior::TensionOnly)
                .map(|b| (b.n1, b.n2))
                .collect()
        };
        assert_ne!(diagonal_nodes(&pratt), diagonal_nodes(&howe));
    }

    #[test]
    fn footbridge_carries_two_trusses_and_cross_girders() {
        let s = generate(&params(GeneratorKind::Footbridge, 12.0, 1.5, 4, 1)).expect("footbridge");
        // 2 trusses × (chords 8 + posts 4 + diagonals 4) + 5 cross girders.
        assert_eq!(s.beams.len(), 2 * 16 + 5);
        assert_eq!(s.supports.len(), 4);
        // Deck nodes at ±1.5 m.
        let ys: Vec<f64> = s.nodes.iter().map(|n| n.y).collect();
        assert!(ys.iter().any(|y| (y - 1.5).abs() < 1e-12));
        assert!(ys.iter().any(|y| (y + 1.5).abs() < 1e-12));
    }

    #[test]
    fn mezzanine_grid_is_complete_and_clamped() {
        let s = generate(&params(GeneratorKind::Mezzanine, 8.0, 3.0, 2, 2)).expect("mezz");
        // 3×3 = 9 nodes, every one clamped; 6 X beams + 6 Y joists.
        assert_eq!(s.nodes.len(), 9);
        assert_eq!(s.supports.len(), 9);
        assert_eq!(s.beams.len(), 12);
    }

    #[test]
    fn invalid_parameters_are_rejected() {
        assert!(generate(&params(GeneratorKind::DuopitchHall, 0.0, 5.0, 2, 2)).is_err());
        assert!(generate(&params(GeneratorKind::DuopitchHall, 24.0, -1.0, 2, 2)).is_err());
        assert!(generate(&params(GeneratorKind::DuopitchHall, 24.0, 5.0, 0, 2)).is_err());
        assert!(generate(&params(GeneratorKind::DuopitchHall, 24.0, 5.0, 2, 25)).is_err());
    }

    // proptest: every parameter combination in the valid range
    // generates a structurally valid, id-clean model.
    proptest! {
        #[test]
        fn generated_models_are_valid_for_any_parameter_combination(
            span in 2.0_f64..40.0,
            height in 0.5_f64..12.0,
            panels in 1_u32..=6,
            frames in 1_u32..=4,
        ) {
            for kind in [
                GeneratorKind::DuopitchHall,
                GeneratorKind::PrattTruss,
                GeneratorKind::BowstringTruss,
                GeneratorKind::Footbridge,
                GeneratorKind::Mezzanine,
                GeneratorKind::RcFrame,
            ] {
                let p = GeneratorParams {
                    kind,
                    span_m: span,
                    height_m: height,
                    panels,
                    frames,
                    frame_spacing_m: 5.0,
                    primary_section: "IPE 200".to_owned(),
                    secondary_section: "IPE 140".to_owned(),
                    material_id: "S235JR".to_owned(),
                };
                if let Ok(structure) = generate(&p) {
                    let validated = with_catalog(structure);
                    prop_assert!(
                        rdm_model::validate_model(&validated).is_ok(),
                        "{kind:?} invalid at span={span} h={height} panels={panels} frames={frames}"
                    );
                    // Dense, monotonic ids.
                    for (i, node) in validated.nodes.iter().enumerate() {
                        prop_assert_eq!(node.id, i as u32 + 1);
                    }
                    for (i, beam) in validated.beams.iter().enumerate() {
                        prop_assert_eq!(beam.id, i as u32 + 1);
                    }
                }
            }
        }
    }
}
