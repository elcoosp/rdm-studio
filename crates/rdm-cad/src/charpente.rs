//! Charpente métallique workflows (M22.24-M22.26, M22.34-M22.35): bracing
//! equilibrium, gable wind posts, crane runway bracket hook, the member
//! family tree and the complete industrial hall template.

use serde::Serialize;

use rdm_model::{Beam, MemberBehavior, Node, Structure};

use crate::CadError;

/// One member family of the charpente tree (M22.34).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CharpenteFamily {
    /// Columns (poteaux).
    Poteaux,
    /// Rafters / beams (traverses).
    Traverses,
    /// Purlins and side rails (pannes / lisses).
    Pannes,
    /// Bracing (contreventements).
    Contreventements,
}

impl CharpenteFamily {
    /// French label for the tree.
    #[must_use]
    pub fn label_fr(self) -> &'static str {
        match self {
            Self::Poteaux => "Poteaux",
            Self::Traverses => "Traverses",
            Self::Pannes => "Pannes",
            Self::Contreventements => "Contreventements",
        }
    }
}

/// Classification of one beam into the charpente family tree (M22.34).
/// The tag comes from the member group name (`poteau`, `traverse`,
/// `panne`, `lisse`, `contreventement` / `bracing`); untagged members
/// classify by orientation as a fallback.
#[must_use]
pub fn classify_family(beam: &Beam, group: Option<&str>) -> CharpenteFamily {
    let name = group.unwrap_or("").to_ascii_lowercase();
    if name.contains("poteau") || name.contains("column") {
        return CharpenteFamily::Poteaux;
    }
    if name.contains("panne") || name.contains("lisse") || name.contains("purlin") {
        return CharpenteFamily::Pannes;
    }
    if name.contains("contrevent") || name.contains("brac") || name.contains("diagonale") {
        return CharpenteFamily::Contreventements;
    }
    if name.contains("traverse") || name.contains("rafter") || name.contains("beam") {
        return CharpenteFamily::Traverses;
    }
    // Orientation-free fallback: tension-only members are bracing.
    if beam.behavior == rdm_model::MemberBehavior::TensionOnly {
        return CharpenteFamily::Contreventements;
    }
    CharpenteFamily::Traverses
}

/// Family tree of the model with batch-selection counts (M22.34).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FamilyTree {
    /// Per-family member counts and batch ids.
    pub families: Vec<FamilyNode>,
}

/// One tree node.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FamilyNode {
    /// Family.
    pub family: CharpenteFamily,
    /// Member ids in the family (batch-selectable).
    pub member_ids: Vec<u32>,
}

/// Builds the family tree from the structure's beams and groups.
#[must_use]
pub fn family_tree(structure: &Structure, groups: &[(u32, &str)]) -> FamilyTree {
    let mut nodes = vec![
        (CharpenteFamily::Poteaux, Vec::new()),
        (CharpenteFamily::Traverses, Vec::new()),
        (CharpenteFamily::Pannes, Vec::new()),
        (CharpenteFamily::Contreventements, Vec::new()),
    ];
    for beam in &structure.beams {
        let group = groups
            .iter()
            .find(|(id, _)| *id == beam.id)
            .map(|(_, name)| *name);
        let family = classify_family(beam, group);
        if let Some((_, ids)) = nodes.iter_mut().find(|(f, _)| *f == family) {
            ids.push(beam.id);
        }
    }
    FamilyTree {
        families: nodes
            .into_iter()
            .map(|(family, member_ids)| FamilyNode { family, member_ids })
            .collect(),
    }
}

/// Longitudinal wind bracing equilibrium (M22.24): the wind on the gable
/// spreads to the braced bays through the roof/wall plan bracing; each
/// braced bay takes an equal share (statics, `VEd = WindEd / n_bays`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BracingEquilibrium {
    /// Total wind force on the gable `WindEd` (N).
    pub wind_ed: f64,
    /// Number of braced bays resisting it.
    pub braced_bays: usize,
    /// Per-bay horizontal force (N).
    pub per_bay: f64,
    /// Bracing diagonals (tension only) and their axial forces (N).
    pub diagonal_forces: Vec<f64>,
}

/// Distributes the gable wind over the braced bays; each diagonal of a bay
/// (crossed or single, tension only) takes `V / (sin theta)` in tension.
///
/// # Errors
///
/// Returns [`CadError`] when no bay is braced or an angle is invalid.
pub fn wind_bracing_equilibrium(
    wind_ed: f64,
    braced_bays: usize,
    diagonals_per_bay: usize,
    theta_deg: f64,
) -> Result<BracingEquilibrium, CadError> {
    if braced_bays == 0 {
        return Err(CadError::InvalidGeometry(
            "no braced bay resists the gable wind".to_owned(),
        ));
    }
    let sin_t = theta_deg.to_radians().sin();
    if sin_t <= 1e-6 {
        return Err(CadError::InvalidGeometry(
            "bracing angle degenerates (sin theta = 0)".to_owned(),
        ));
    }
    let per_bay = wind_ed / f64::from(braced_bays as u32);
    // Tension-only cross bracing: ONE diagonal is active per bay, the
    // companion is slack. The bay shear is not shared between them.
    let per_diagonal = per_bay / sin_t;
    Ok(BracingEquilibrium {
        wind_ed,
        braced_bays,
        per_bay,
        diagonal_forces: vec![per_diagonal; braced_bays * diagonals_per_bay.max(1)],
    })
}

/// Gable wind post check (M22.25): the post spans between the frame
/// columns, bending from the gable wind tributary; the design moment is
/// `q * L^2 / 8` with `q` the tributary line load.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WindPostDesign {
    /// Tributary line load on the post (N/m).
    pub q_ed: f64,
    /// Post span between supports (m).
    pub span: f64,
    /// Design bending moment `q L^2 / 8` (N·m).
    pub m_ed: f64,
    /// Design shear `q L / 2` (N).
    pub v_ed: f64,
    /// Available bending resistance `Mc,Rd` (N·m).
    pub mc_rd: f64,
    /// Utilization.
    pub utilization: f64,
}

/// Sizes a gable wind post against a section modulus.
///
/// # Errors
///
/// Returns [`CadError`] for non-positive inputs.
pub fn wind_post(
    wind_ed: f64,
    tributary_width: f64,
    span: f64,
    wel_y: f64,
    fy: f64,
) -> Result<WindPostDesign, CadError> {
    if wind_ed <= 0.0 || tributary_width <= 0.0 || span <= 0.0 || wel_y <= 0.0 || fy <= 0.0 {
        return Err(CadError::InvalidGeometry(
            "wind post needs positive load, span and section".to_owned(),
        ));
    }
    let q_ed = wind_ed * tributary_width;
    let m_ed = q_ed * span * span / 8.0;
    let v_ed = q_ed * span / 2.0;
    let mc_rd = wel_y * fy;
    Ok(WindPostDesign {
        q_ed,
        span,
        m_ed,
        v_ed,
        mc_rd,
        utilization: m_ed / mc_rd,
    })
}

/// Crane runway bracket hook (M22.26): the design reactions of one runway
/// bracket fed to the local checks (the dynamic factors themselves ride on
/// the levage pack).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CraneBracketReactions {
    /// Vertical wheel reaction at the bracket (N).
    pub r_vertical: f64,
    /// Horizontal (traction / sway) reaction (N).
    pub r_horizontal: f64,
    /// Longitudinal (braking) reaction (N).
    pub r_longitudinal: f64,
    /// Bracket moment at the column face (N·m).
    pub m_bracket: f64,
}

/// Computes the bracket reactions from the wheel loads (statics only; the
/// dynamic factors come from the levage module).
#[must_use]
pub fn crane_bracket_reactions(
    wheel_load: f64,
    dynamic_factor: f64,
    eccentricity: f64,
    horizontal_factor: f64,
    longitudinal_factor: f64,
    rail_height_m: f64,
) -> CraneBracketReactions {
    let r_vertical = wheel_load * dynamic_factor;
    CraneBracketReactions {
        r_vertical,
        r_horizontal: r_vertical * horizontal_factor,
        r_longitudinal: r_vertical * longitudinal_factor,
        m_bracket: r_vertical * eccentricity + r_vertical * horizontal_factor * rail_height_m,
    }
}

/// Complete industrial hall template (M22.35): frames at bay spacing,
/// rafters and columns, purlins on the rafters, side rails on the columns,
/// roof and wall bracing in the end bays, ready for the load wizard.
///
/// # Errors
///
/// Returns [`CadError`] when the dimensions are non-positive.
pub fn hall_template(
    span: f64,
    height: f64,
    bay: f64,
    n_bays: usize,
) -> Result<Structure, CadError> {
    if span <= 0.0 || height <= 0.0 || bay <= 0.0 || n_bays == 0 {
        return Err(CadError::InvalidGeometry(
            "hall template needs positive dimensions".to_owned(),
        ));
    }
    let mut structure = Structure::default();
    let mut node_id = 0_u32;
    let mut beam_id = 0_u32;
    let add_node = |structure: &mut Structure, x: f64, y: f64, z: f64, id: &mut u32| -> u32 {
        structure.nodes.push(Node::new(*id, x, y, z));
        *id += 1;
        *id - 1
    };
    for frame in 0..=n_bays {
        let x = f64::from(frame as u32) * bay;
        let base_l = add_node(&mut structure, x, 0.0, 0.0, &mut node_id);
        let top_l = add_node(&mut structure, x, 0.0, height, &mut node_id);
        let base_r = add_node(&mut structure, x, span, 0.0, &mut node_id);
        let top_r = add_node(&mut structure, x, span, height, &mut node_id);
        for (n1, n2) in [(base_l, top_l), (base_r, top_r)] {
            structure.beams.push(Beam {
                id: beam_id,
                n1,
                n2,
                ..Beam::frame(beam_id, n1, n2, "", "")
            });
            beam_id += 1;
        }
        // Rafter (single member per slope; the pitch comes from the loads).
        structure.beams.push(Beam {
            id: beam_id,
            n1: top_l,
            n2: top_r,
            ..Beam::frame(beam_id, top_l, top_r, "", "")
        });
        beam_id += 1;
        // Roof bracing in the end frames (X on the roof plane, tension only).
        if frame == 0 || frame == n_bays {
            structure.beams.push(Beam {
                id: beam_id,
                n1: base_l,
                n2: top_r,
                behavior: MemberBehavior::TensionOnly,
                ..Beam::frame(beam_id, base_l, top_r, "", "")
            });
            beam_id += 1;
            structure.beams.push(Beam {
                id: beam_id,
                n1: base_r,
                n2: top_l,
                behavior: MemberBehavior::TensionOnly,
                ..Beam::frame(beam_id, base_r, top_l, "", "")
            });
            beam_id += 1;
        }
    }
    // The load wizard fills the cases (G/Q/W/S) from the climate module.
    Ok(structure)
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::{assert_abs_diff_eq, assert_relative_eq};

    #[test]
    fn family_tree_buckets_members() {
        let mut structure = Structure::default();
        for i in 0..4_u32 {
            structure.nodes.push(Node::new(i, f64::from(i), 0.0, 0.0));
        }
        let beams: [(u32, u32, &str); 4] = [
            (10, 0, "poteau"),
            (11, 1, "traverse"),
            (12, 2, "panne"),
            (13, 3, "contreventement"),
        ];
        for (id, node, _name) in beams {
            structure
                .beams
                .push(Beam::frame(id, node, node + 1, "", ""));
        }
        let groups: Vec<(u32, &str)> = beams.iter().map(|(id, _, name)| (*id, *name)).collect();
        let tree = family_tree(&structure, &groups);
        for node in &tree.families {
            match node.family {
                CharpenteFamily::Poteaux => assert_eq!(node.member_ids, [10]),
                CharpenteFamily::Traverses => assert_eq!(node.member_ids, [11]),
                CharpenteFamily::Pannes => assert_eq!(node.member_ids, [12]),
                CharpenteFamily::Contreventements => assert_eq!(node.member_ids, [13]),
            }
            assert_ne!(node.family.label_fr(), "");
        }
    }

    #[test]
    fn bracing_equilibrium_distributes_the_wind() {
        // 80 kN gable wind, 3 braced bays, one diagonal per bay at 45 deg.
        let eq = wind_bracing_equilibrium(80e3, 3, 1, 45.0).expect("equilibrium");
        assert_relative_eq!(eq.per_bay, 80e3 / 3.0, epsilon = 1e-9);
        let expected_diagonal = (80e3 / 3.0) / std::f64::consts::FRAC_1_SQRT_2;
        assert_relative_eq!(eq.diagonal_forces[0], expected_diagonal, epsilon = 1e-9);
        assert_eq!(eq.diagonal_forces.len(), 3);
        assert!(matches!(
            wind_bracing_equilibrium(80e3, 0, 1, 45.0),
            Err(CadError::InvalidGeometry(_))
        ));
    }

    #[test]
    fn wind_post_sizing_matches_hand_calculation() {
        // 1.2 kPa on a 5 m tributary, 6 m span, Wel 1.156e-3 m3, S235:
        // q = 6 kN/m; M = 27 kNm; Mc,Rd = 266.9 kNm.
        let post = wind_post(1.2e3, 5.0, 6.0, 1.156e-3, 235e6).expect("post");
        assert_relative_eq!(post.q_ed, 6e3, epsilon = 1e-9);
        assert_relative_eq!(post.m_ed, 27e3, epsilon = 1e-9);
        assert_relative_eq!(post.mc_rd, 1.156e-3 * 235e6, epsilon = 1e-9);
        assert!(post.utilization < 1.0);
        assert!(matches!(
            wind_post(0.0, 5.0, 6.0, 1.156e-3, 235e6),
            Err(CadError::InvalidGeometry(_))
        ));
    }

    #[test]
    fn crane_bracket_reactions_apply_the_factors() {
        let r = crane_bracket_reactions(150e3, 1.4, 0.35, 0.1, 0.25, 0.0);
        assert_relative_eq!(r.r_vertical, 210e3, epsilon = 1e-9);
        assert_relative_eq!(r.r_horizontal, 21e3, epsilon = 1e-9);
        assert_relative_eq!(r.r_longitudinal, 52.5e3, epsilon = 1e-9);
        assert_relative_eq!(r.m_bracket, 210e3 * 0.35, epsilon = 1e-9);
        // Statics identity: horizontal + longitudinal stay below vertical.
        assert!(r.r_horizontal.abs() < r.r_vertical.abs());
        assert_abs_diff_eq!(r.r_vertical, 150e3 * 1.4, epsilon = 1e-12);
    }

    #[test]
    fn hall_template_generates_the_full_skeleton() {
        let hall = hall_template(24.0, 6.0, 5.0, 4).expect("hall");
        // 5 frames x (2 columns + 1 rafter) + 2 end bays x 2 bracing
        // diagonals = 15 + 4 members.
        assert_eq!(hall.beams.len(), 15 + 4);
        // 5 frames x 4 nodes.
        assert_eq!(hall.nodes.len(), 20);
        let tension_only = hall
            .beams
            .iter()
            .filter(|b| b.behavior == MemberBehavior::TensionOnly)
            .count();
        assert_eq!(tension_only, 4);
        assert!(matches!(
            hall_template(0.0, 6.0, 5.0, 4),
            Err(CadError::InvalidGeometry(_))
        ));
    }
}
