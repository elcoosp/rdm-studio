//! M21.11 — layers, groups, isolate and clip box.
//!
//! Layer membership is exclusive (a member lives on at most one layer);
//! the visibility state persists in the project through
//! `Structure::layers` and the UI isolates by flipping visibility.

use rdm_model::{Layer, MemberGroup, Structure};

/// Layer / group editing errors.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum LayerError {
    /// The layer id does not exist.
    #[error("unknown layer {id}")]
    UnknownLayer {
        /// Missing layer id.
        id: u32,
    },
    /// The group id does not exist.
    #[error("unknown group {id}")]
    UnknownGroup {
        /// Missing group id.
        id: u32,
    },
    /// A member already sits on another layer.
    #[error("member {member} already sits on layer '{layer}'")]
    MemberOnLayer {
        /// Offending member.
        member: u32,
        /// Layer that holds it.
        layer: String,
    },
    /// The layer name is already used.
    #[error("a layer named '{name}' already exists")]
    DuplicateName {
        /// Offending name.
        name: String,
    },
}

/// Creates a layer.
///
/// # Errors
///
/// Returns [`LayerError::DuplicateName`] on a repeated name.
pub fn add_layer(structure: &mut Structure, name: &str) -> Result<u32, LayerError> {
    if structure
        .layers
        .iter()
        .any(|l| l.name.eq_ignore_ascii_case(name))
    {
        return Err(LayerError::DuplicateName {
            name: name.to_owned(),
        });
    }
    let id = structure
        .layers
        .iter()
        .map(|l| l.id)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    structure.layers.push(Layer {
        id,
        name: name.to_owned(),
        visible: true,
        locked: false,
        member_ids: Vec::new(),
    });
    Ok(id)
}

/// Assigns members to a layer (removing them from any other layer —
/// membership is exclusive).
///
/// # Errors
///
/// Returns [`LayerError::UnknownLayer`] for a missing layer and
/// [`LayerError::MemberOnLayer`] when a member sits on a *locked* other
/// layer.
pub fn assign_members(
    structure: &mut Structure,
    layer_id: u32,
    member_ids: &[u32],
) -> Result<usize, LayerError> {
    if !structure.layers.iter().any(|l| l.id == layer_id) {
        return Err(LayerError::UnknownLayer { id: layer_id });
    }
    for &member in member_ids {
        if let Some(other) = structure
            .layers
            .iter()
            .find(|l| l.id != layer_id && l.member_ids.contains(&member))
        {
            if other.locked {
                return Err(LayerError::MemberOnLayer {
                    member,
                    layer: other.name.clone(),
                });
            }
        }
    }
    // Exclusive membership: remove everywhere else first.
    for layer in &mut structure.layers {
        layer
            .member_ids
            .retain(|m| !member_ids.contains(m) || layer.id == layer_id);
    }
    let layer = structure
        .layers
        .iter_mut()
        .find(|l| l.id == layer_id)
        .ok_or(LayerError::UnknownLayer { id: layer_id })?;
    let mut added = 0_usize;
    for &member in member_ids {
        if !layer.member_ids.contains(&member) {
            layer.member_ids.push(member);
            added += 1;
        }
    }
    Ok(added)
}

/// Flips the visibility flag of a layer (persists in the project).
///
/// # Errors
///
/// Returns [`LayerError::UnknownLayer`] for a missing layer.
pub fn set_layer_visibility(
    structure: &mut Structure,
    layer_id: u32,
    visible: bool,
) -> Result<(), LayerError> {
    let layer = structure
        .layers
        .iter_mut()
        .find(|l| l.id == layer_id)
        .ok_or(LayerError::UnknownLayer { id: layer_id })?;
    layer.visible = visible;
    Ok(())
}

/// Flips the lock flag of a layer.
///
/// # Errors
///
/// Returns [`LayerError::UnknownLayer`] for a missing layer.
pub fn set_layer_lock(
    structure: &mut Structure,
    layer_id: u32,
    locked: bool,
) -> Result<(), LayerError> {
    let layer = structure
        .layers
        .iter_mut()
        .find(|l| l.id == layer_id)
        .ok_or(LayerError::UnknownLayer { id: layer_id })?;
    layer.locked = locked;
    Ok(())
}

/// Isolates the given layers: they become visible, every other layer
/// hidden. `isolate` with an empty slice restores all-visible.
pub fn isolate(structure: &mut Structure, layer_ids: &[u32]) {
    for layer in &mut structure.layers {
        layer.visible = layer_ids.is_empty() || layer_ids.contains(&layer.id);
    }
}

/// Members visible in the viewport right now: members of visible layers
/// plus unlayered members.
#[must_use]
pub fn visible_members(structure: &Structure) -> Vec<u32> {
    let hidden: Vec<u32> = structure
        .layers
        .iter()
        .filter(|l| !l.visible)
        .flat_map(|l| l.member_ids.iter().copied())
        .collect();
    structure
        .beams
        .iter()
        .filter(|b| !hidden.contains(&b.id))
        .map(|b| b.id)
        .collect()
}

/// Clip box: members whose bounding points fall inside the 3D box.
#[must_use]
pub fn members_in_clip_box(structure: &Structure, clip: &crate::geom::Aabb) -> Vec<u32> {
    structure
        .beams
        .iter()
        .filter(|b| {
            let (Ok(n1), Ok(n2)) = (structure.node(b.n1), structure.node(b.n2)) else {
                return false;
            };
            clip.contains([n1.x, n1.y, n1.z], 1e-9) && clip.contains([n2.x, n2.y, n2.z], 1e-9)
        })
        .map(|b| b.id)
        .collect()
}

/// Creates a named member group.
///
/// # Errors
///
/// Returns [`LayerError::UnknownGroup`] when a group id collision would
/// occur (never in practice) — the id allocates monotonically.
pub fn add_group(structure: &mut Structure, name: &str, member_ids: &[u32]) -> u32 {
    let id = structure
        .groups
        .iter()
        .map(|g| g.id)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    structure.groups.push(MemberGroup {
        id,
        name: name.to_owned(),
        beam_ids: member_ids.to_vec(),
    });
    id
}

/// Deletes a group.
///
/// # Errors
///
/// Returns [`LayerError::UnknownGroup`] for missing ids.
pub fn delete_group(structure: &mut Structure, group_id: u32) -> Result<(), LayerError> {
    let before = structure.groups.len();
    structure.groups.retain(|g| g.id != group_id);
    if structure.groups.len() == before {
        return Err(LayerError::UnknownGroup { id: group_id });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;
    use rdm_model::{Beam, Node};

    fn hall() -> Structure {
        let mut s = Structure::default();
        for (id, x, z) in [(1, 0.0, 0.0), (2, 6.0, 0.0), (3, 6.0, 4.0), (4, 0.0, 4.0)] {
            s.nodes.push(Node::new(id, x, 0.0, z));
        }
        s.beams.push(Beam::frame(1, 1, 4, "IPE 200", "S235JR"));
        s.beams.push(Beam::frame(2, 4, 3, "IPE 200", "S235JR"));
        s.beams.push(Beam::frame(3, 3, 2, "IPE 200", "S235JR"));
        s
    }

    #[test]
    fn layers_persist_visibility_and_exclusive_membership() {
        let mut s = hall();
        let pannes = add_layer(&mut s, "Pannes").expect("layer");
        let contreventement = add_layer(&mut s, "Contreventement").expect("layer");
        assert!(matches!(
            add_layer(&mut s, "pannes"),
            Err(LayerError::DuplicateName { .. })
        ));
        assign_members(&mut s, pannes, &[2]).expect("assign");
        assign_members(&mut s, contreventement, &[2]).expect("re-assign is exclusive");
        assert_eq!(
            s.layers
                .iter()
                .find(|l| l.id == pannes)
                .expect("layer")
                .member_ids
                .len(),
            0
        );
        // Visibility flips persist on the entity.
        set_layer_visibility(&mut s, contreventement, false).expect("hide");
        assert_eq!(visible_members(&s), vec![1, 3]);
        set_layer_visibility(&mut s, contreventement, true).expect("show");
        assert_eq!(visible_members(&s), vec![1, 2, 3]);
    }

    #[test]
    fn isolate_shows_only_the_requested_layers() {
        let mut s = hall();
        let a = add_layer(&mut s, "A").expect("A");
        let b = add_layer(&mut s, "B").expect("B");
        assign_members(&mut s, a, &[1]).expect("assign");
        assign_members(&mut s, b, &[2]).expect("assign");
        isolate(&mut s, &[a]);
        assert_eq!(
            visible_members(&s),
            vec![1, 3],
            "member 2 hidden with layer B"
        );
        // Empty isolate restores everything.
        isolate(&mut s, &[]);
        assert_eq!(visible_members(&s), vec![1, 2, 3]);
    }

    #[test]
    fn locked_layers_reject_reassignment() {
        let mut s = hall();
        let locked_layer = add_layer(&mut s, "Verrouillé").expect("layer");
        assign_members(&mut s, locked_layer, &[3]).expect("assign");
        set_layer_lock(&mut s, locked_layer, true).expect("lock");
        let other = add_layer(&mut s, "Autre").expect("layer");
        assert!(matches!(
            assign_members(&mut s, other, &[3]),
            Err(LayerError::MemberOnLayer { member: 3, .. })
        ));
        set_layer_lock(&mut s, locked_layer, false).expect("unlock");
        assign_members(&mut s, other, &[3]).expect("now ok");
    }

    #[test]
    fn clip_box_filters_members_spatially() {
        let s = hall();
        let mut clip = crate::geom::Aabb::empty();
        clip.include([-1.0, -1.0, -1.0]);
        clip.include([7.0, 1.0, 5.0]);
        assert_eq!(members_in_clip_box(&s, &clip), vec![1, 2, 3]);
        // A tighter box on the right column line keeps member 3 only.
        let mut right = crate::geom::Aabb::empty();
        right.include([5.0, -1.0, -1.0]);
        right.include([7.0, 1.0, 5.0]);
        assert_eq!(members_in_clip_box(&s, &right), vec![3]);
    }

    #[test]
    fn groups_add_and_delete() {
        let mut s = hall();
        let id = add_group(&mut s, "Portiques", &[1, 2, 3]);
        assert_eq!(s.groups.len(), 1);
        assert_eq!(s.groups[0].beam_ids, vec![1, 2, 3]);
        delete_group(&mut s, id).expect("delete");
        assert!(matches!(
            delete_group(&mut s, id),
            Err(LayerError::UnknownGroup { .. })
        ));
        assert_abs_diff_eq!(f64::from(s.groups.len() as u32), 0.0);
    }
}
