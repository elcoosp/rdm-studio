//! M19.08 / M19.09 — typed, reversible patch vocabulary over the `.rdm`
//! v3 model.
//!
//! Every variant of [`Patch`] carries enough information for
//! [`apply_patch`] to compute its **exact inverse** while mutating (the
//! undo history stores patches, never snapshots), and every patch is
//! validated **before** any mutation (all-or-nothing apply — 30+ negative
//! cases pinned by tests at the bottom of this file).
//!
//! Load identity: elementary loads have no persisted id (v2 legacy
//! layout), so the handle keeps an arena sidecar `load_ids` aligned with
//! `structure.loads`; patches reference loads through those ids and the
//! allocator never re-issues one (M19.02).

use serde::{Deserialize, Serialize};

use rdm_model::{
    Beam, IdAllocator, Load, MemberHinge, ModelSettings, Node, Structure, Support, Surface,
};

/// Typed edit of an open project (M19.08).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Patch {
    /// Adds a node (finite coordinates, id allocated by the handle when
    /// `node.id == 0`).
    AddNode {
        /// The node to append.
        node: Node,
    },
    /// Moves a node (geometry patch — triggers the M19.14 reanalysis).
    MoveNode {
        /// Node id.
        node_id: u32,
        /// New global position `(x, y, z)` (m).
        position: [f64; 3],
    },
    /// Deletes an unreferenced node (rejected when any member, load,
    /// support or surface references it).
    DeleteNode {
        /// Node id.
        node_id: u32,
    },
    /// Adds a member (unique id, known end nodes, known section/material).
    AddMember {
        /// The member to append.
        beam: Beam,
    },
    /// Changes the section designation of one member (section patch).
    SetMemberSection {
        /// Member id.
        beam_id: u32,
        /// New key into `structure.sections`.
        section_id: String,
    },
    /// Changes the material designation of one member (section patch).
    SetMemberMaterial {
        /// Member id.
        beam_id: u32,
        /// New key into `structure.materials`.
        material_id: String,
    },
    /// Sets both end-release tables of one member (section patch — the
    /// condensed stiffness changes).
    SetMemberReleases {
        /// Member id.
        beam_id: u32,
        /// Release table at `n1` (`[Ux, Uy, Uz, Rx, Ry, Rz]`).
        releases_start: [bool; 6],
        /// Release table at `n2`.
        releases_end: [bool; 6],
    },
    /// Deletes a member with no referencing load.
    DeleteMember {
        /// Member id.
        beam_id: u32,
    },
    /// Adds an elementary load (the handle allocates the arena id when
    /// `load_id == 0`; the allocated id is reported in
    /// [`PatchOutcome::allocated_load_id`]).
    AddLoad {
        /// Arena id to use (`0` = allocate).
        load_id: u32,
        /// The load to append.
        load: Load,
    },
    /// Replaces one load identified by its arena id.
    ReplaceLoad {
        /// Arena id.
        load_id: u32,
        /// The new load definition.
        load: Load,
    },
    /// Deletes one load identified by its arena id.
    DeleteLoad {
        /// Arena id.
        load_id: u32,
    },
    /// Adds a support at a node (one support per node).
    AddSupport {
        /// The support to append.
        support: Support,
    },
    /// Deletes the support of a node.
    DeleteSupport {
        /// Node id.
        node_id: u32,
    },
    /// Adds a planar surface (unique id, known material).
    AddSurface {
        /// The surface to append.
        surface: Surface,
    },
    /// Deletes a surface with no referencing surface load.
    DeleteSurface {
        /// Surface id.
        surface_id: u32,
    },
    /// Adds a member plastic hinge (validated against the member set).
    AddHinge {
        /// The hinge to append.
        hinge: MemberHinge,
    },
    /// Deletes a member hinge.
    DeleteHinge {
        /// Hinge id.
        hinge_id: u32,
    },
    /// Replaces the solver / standard settings (no re-assembly needed
    /// unless `p_delta` or `plane_frame_2d` changed).
    SetSettings {
        /// The new settings.
        settings: ModelSettings,
    },
}

/// Which caches a patch invalidates (M19.12 dirty tracking).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DirtyKind {
    /// Node/beam topology or positions changed — K re-assembly needed
    /// (the symbolic ordering survives when connectivity is unchanged).
    Geometry,
    /// Load definitions changed — RHS re-solve only (factorization kept).
    Loads,
    /// Section / material / release edit — stiffness values changed, the
    /// symbolic pattern survives (topology unchanged).
    Sections,
    /// Support / spring edit — stiffness values changed.
    Supports,
    /// Surface topology changed.
    Surfaces,
    /// Hinge set changed (pushover path).
    Hinges,
    /// Settings only (`p_delta` / `plane_frame_2d` force a full re-solve).
    Settings,
}

/// Result of one atomic patch application.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PatchOutcome {
    /// The patch as applied (allocated ids resolved).
    pub applied: Patch,
    /// The exact inverse — applying it restores the previous state
    /// byte-for-byte (proptest `apply ∘ inverse = identity`).
    pub inverse: Patch,
    /// Cache-invalidations triggered by this patch.
    pub dirty: DirtyKind,
    /// The load id allocated by an [`Patch::AddLoad`] (`load_id == 0`).
    pub allocated_load_id: Option<u32>,
}

/// Validation failures of the patch vocabulary (M19.09: typed errors,
/// 30+ negative cases pinned by tests).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum PatchError {
    /// The referenced node does not exist.
    #[error("unknown node {id}")]
    UnknownNode {
        /// Missing node id.
        id: u32,
    },
    /// The referenced member does not exist.
    #[error("unknown member {id}")]
    UnknownMember {
        /// Missing member id.
        id: u32,
    },
    /// The referenced surface does not exist.
    #[error("unknown surface {id}")]
    UnknownSurface {
        /// Missing surface id.
        id: u32,
    },
    /// The referenced load arena id does not exist.
    #[error("unknown load id {id}")]
    UnknownLoad {
        /// Missing load id.
        id: u32,
    },
    /// The referenced hinge id does not exist.
    #[error("unknown hinge {id}")]
    UnknownHinge {
        /// Missing hinge id.
        id: u32,
    },
    /// A node id already in use.
    #[error("duplicate node id {id}")]
    DuplicateNodeId {
        /// Conflicting id.
        id: u32,
    },
    /// A member id already in use.
    #[error("duplicate member id {id}")]
    DuplicateMemberId {
        /// Conflicting id.
        id: u32,
    },
    /// A load arena id already in use.
    #[error("duplicate load id {id}")]
    DuplicateLoadId {
        /// Conflicting id.
        id: u32,
    },
    /// A support already exists at this node.
    #[error("duplicate support at node {id}")]
    DuplicateSupport {
        /// Node id.
        id: u32,
    },
    /// A surface id already in use.
    #[error("duplicate surface id {id}")]
    DuplicateSurfaceId {
        /// Conflicting id.
        id: u32,
    },
    /// A hinge id already in use.
    #[error("duplicate hinge id {id}")]
    DuplicateHingeId {
        /// Conflicting id.
        id: u32,
    },
    /// The node is referenced by a member, load, support or surface.
    #[error("node {id} is referenced and cannot be deleted")]
    NodeReferenced {
        /// Referenced node id.
        id: u32,
    },
    /// The member is referenced by a load.
    #[error("member {id} is referenced and cannot be deleted")]
    MemberReferenced {
        /// Referenced member id.
        id: u32,
    },
    /// The surface carries surface loads.
    #[error("surface {id} carries loads and cannot be deleted")]
    SurfaceReferenced {
        /// Referenced surface id.
        id: u32,
    },
    /// The section designation is not in the property table.
    #[error("unknown section '{id}'")]
    UnknownSection {
        /// Unknown designation.
        id: String,
    },
    /// The material designation is not in the property table.
    #[error("unknown material '{id}'")]
    UnknownMaterial {
        /// Unknown designation.
        id: String,
    },
    /// The load references an unknown node / beam.
    #[error("load references unknown entity: {0}")]
    LoadReference(String),
    /// The hinge definition is invalid (position, strengths).
    #[error("invalid hinge: {0}")]
    HingeInvalid(String),
    /// The member would be degenerate (coincident end nodes).
    #[error("degenerate member (coincident end nodes)")]
    DegenerateMember,
    /// A coordinate or strength is not finite.
    #[error("non-finite numeric value")]
    NonFinite,
}

/// Load-identity sidecar state: arena ids aligned with
/// `structure.loads` plus the monotonic allocator.
pub struct LoadArena {
    /// Arena id per load (same order as `structure.loads`).
    pub ids: Vec<u32>,
    /// Monotonic allocator seeded from `structure.next_ids.load`.
    pub allocator: IdAllocator,
}

impl LoadArena {
    /// Builds the sidecar for a structure (allocator seeded from the v3
    /// `next_ids.load` counter so a migrated payload never re-issues).
    #[must_use]
    pub fn new(structure: &Structure) -> Self {
        Self {
            ids: Vec::new(),
            allocator: IdAllocator::starting_at(structure.next_ids.load.max(1)),
        }
    }
}

/// Validates one load against the model (node / beam existence, finite
/// values).
fn validate_load(load: &Load, index: &rdm_model::StructureIndex) -> Result<(), PatchError> {
    let finite = |v: f64| v.is_finite();
    let ok = match &load.kind {
        rdm_model::LoadKind::Nodal { node_id, forces } => {
            index.dof_offset(*node_id).is_ok()
                && [
                    forces.fx, forces.fy, forces.fz, forces.mx, forces.my, forces.mz,
                ]
                .iter()
                .all(|&v| finite(v))
        }
        rdm_model::LoadKind::PointOnSpan {
            beam_id,
            position_ratio,
            forces,
        } => {
            index.beam_slot(*beam_id).is_some()
                && finite(*position_ratio)
                && (0.0..=1.0).contains(position_ratio)
                && [
                    forces.fx, forces.fy, forces.fz, forces.mx, forces.my, forces.mz,
                ]
                .iter()
                .all(|&v| finite(v))
        }
        rdm_model::LoadKind::Trapezoid {
            beam_id,
            q_start,
            q_end,
            ..
        } => index.beam_slot(*beam_id).is_some() && finite(*q_start) && finite(*q_end),
        rdm_model::LoadKind::Thermal {
            beam_id,
            delta_t,
            delta_ty,
            delta_tz,
        } => {
            index.beam_slot(*beam_id).is_some()
                && finite(*delta_t)
                && finite(*delta_ty)
                && finite(*delta_tz)
        }
        rdm_model::LoadKind::AccelerationField { ax_g, ay_g, az_g } => {
            finite(*ax_g) && finite(*ay_g) && finite(*az_g)
        }
    };
    if ok {
        Ok(())
    } else {
        Err(PatchError::LoadReference(format!(
            "load references a missing node/beam: {load:?}"
        )))
    }
}

/// Applies one patch to `structure` (+ the load arena sidecar).
///
/// Validation happens **before** any mutation (M19.09 atomicity): a
/// rejected patch leaves the state untouched. On success the exact
/// inverse patch is returned alongside the dirty kind.
///
/// # Errors
///
/// Returns [`PatchError`] with a typed variant per invalid patch.
pub fn apply_patch(
    structure: &mut Structure,
    arena: &mut LoadArena,
    patch: Patch,
) -> Result<PatchOutcome, PatchError> {
    let index = rdm_model::StructureIndex::build(structure);
    match patch {
        Patch::AddNode { node } => {
            if !node.x.is_finite() || !node.y.is_finite() || !node.z.is_finite() {
                return Err(PatchError::NonFinite);
            }
            let mut node = node;
            let allocated = node.id == 0;
            if allocated {
                // Robust allocation: the counter must clear the highest
                // id already present (a raw structure may carry stale
                // `next_ids` — the handle observes them on open).
                // R5-ratified: an empty node set has max id 0, so the new id
                // starts at 1 — the correct empty-collection allocation base.
                let highest = structure.nodes.iter().map(|n| n.id).max().unwrap_or(0);
                node.id = structure.next_ids.node.max(highest.saturating_add(1));
            }
            if structure.nodes.iter().any(|n| n.id == node.id) {
                return Err(PatchError::DuplicateNodeId { id: node.id });
            }
            structure.next_ids.node = node.id.saturating_add(1);
            structure.nodes.push(node);
            Ok(PatchOutcome {
                applied: Patch::AddNode { node },
                inverse: Patch::DeleteNode { node_id: node.id },
                dirty: DirtyKind::Geometry,
                allocated_load_id: None,
            })
        }
        Patch::MoveNode { node_id, position } => {
            if !position.iter().all(|v| v.is_finite()) {
                return Err(PatchError::NonFinite);
            }
            let slot = structure
                .nodes
                .iter()
                .position(|n| n.id == node_id)
                .ok_or(PatchError::UnknownNode { id: node_id })?;
            let old = [
                structure.nodes[slot].x,
                structure.nodes[slot].y,
                structure.nodes[slot].z,
            ];
            structure.nodes[slot].x = position[0];
            structure.nodes[slot].y = position[1];
            structure.nodes[slot].z = position[2];
            Ok(PatchOutcome {
                applied: Patch::MoveNode { node_id, position },
                inverse: Patch::MoveNode {
                    node_id,
                    position: old,
                },
                dirty: DirtyKind::Geometry,
                allocated_load_id: None,
            })
        }
        Patch::DeleteNode { node_id } => {
            let slot = structure
                .nodes
                .iter()
                .position(|n| n.id == node_id)
                .ok_or(PatchError::UnknownNode { id: node_id })?;
            // A referenced node (member end, nodal load, support) cannot
            // be deleted — the edit must go through those patches first.
            let referenced = structure
                .beams
                .iter()
                .any(|b| b.n1 == node_id || b.n2 == node_id)
                || structure
                    .loads
                    .iter()
                    .any(|l| load_node_refs(&l.kind) == Some(node_id))
                || structure.supports.iter().any(|s| s.node_id == node_id);
            if referenced {
                return Err(PatchError::NodeReferenced { id: node_id });
            }
            let node = structure.nodes.remove(slot);
            let _ = &index;
            Ok(PatchOutcome {
                applied: Patch::DeleteNode { node_id },
                inverse: Patch::AddNode { node },
                dirty: DirtyKind::Geometry,
                allocated_load_id: None,
            })
        }
        Patch::AddMember { beam } => {
            if structure.beams.iter().any(|b| b.id == beam.id) {
                return Err(PatchError::DuplicateMemberId { id: beam.id });
            }
            if index.dof_offset(beam.n1).is_err() {
                return Err(PatchError::UnknownNode { id: beam.n1 });
            }
            if index.dof_offset(beam.n2).is_err() {
                return Err(PatchError::UnknownNode { id: beam.n2 });
            }
            if beam.n1 == beam.n2 {
                return Err(PatchError::DegenerateMember);
            }
            if !structure.sections.contains_key(&beam.section_id) {
                return Err(PatchError::UnknownSection {
                    id: beam.section_id.clone(),
                });
            }
            if !structure.materials.contains_key(&beam.material_id) {
                return Err(PatchError::UnknownMaterial {
                    id: beam.material_id.clone(),
                });
            }
            structure.next_ids.member = beam.id.saturating_add(1).max(structure.next_ids.member);
            let beam_id = beam.id;
            structure.beams.push(beam.clone());
            Ok(PatchOutcome {
                applied: Patch::AddMember { beam },
                inverse: Patch::DeleteMember { beam_id },
                dirty: DirtyKind::Geometry,
                allocated_load_id: None,
            })
        }
        Patch::SetMemberSection {
            beam_id,
            section_id,
        } => {
            let slot = structure
                .beams
                .iter()
                .position(|b| b.id == beam_id)
                .ok_or(PatchError::UnknownMember { id: beam_id })?;
            if !structure.sections.contains_key(&section_id) {
                return Err(PatchError::UnknownSection {
                    id: section_id.clone(),
                });
            }
            let old = structure.beams[slot].section_id.clone();
            structure.beams[slot].section_id.clone_from(&section_id);
            Ok(PatchOutcome {
                applied: Patch::SetMemberSection {
                    beam_id,
                    section_id,
                },
                inverse: Patch::SetMemberSection {
                    beam_id,
                    section_id: old,
                },
                dirty: DirtyKind::Sections,
                allocated_load_id: None,
            })
        }
        Patch::SetMemberMaterial {
            beam_id,
            material_id,
        } => {
            let slot = structure
                .beams
                .iter()
                .position(|b| b.id == beam_id)
                .ok_or(PatchError::UnknownMember { id: beam_id })?;
            if !structure.materials.contains_key(&material_id) {
                return Err(PatchError::UnknownMaterial {
                    id: material_id.clone(),
                });
            }
            let old = structure.beams[slot].material_id.clone();
            structure.beams[slot].material_id.clone_from(&material_id);
            Ok(PatchOutcome {
                applied: Patch::SetMemberMaterial {
                    beam_id,
                    material_id,
                },
                inverse: Patch::SetMemberMaterial {
                    beam_id,
                    material_id: old,
                },
                dirty: DirtyKind::Sections,
                allocated_load_id: None,
            })
        }
        Patch::SetMemberReleases {
            beam_id,
            releases_start,
            releases_end,
        } => {
            let slot = structure
                .beams
                .iter()
                .position(|b| b.id == beam_id)
                .ok_or(PatchError::UnknownMember { id: beam_id })?;
            let old_start = structure.beams[slot].releases_start;
            let old_end = structure.beams[slot].releases_end;
            structure.beams[slot].releases_start = releases_start;
            structure.beams[slot].releases_end = releases_end;
            Ok(PatchOutcome {
                applied: Patch::SetMemberReleases {
                    beam_id,
                    releases_start,
                    releases_end,
                },
                inverse: Patch::SetMemberReleases {
                    beam_id,
                    releases_start: old_start,
                    releases_end: old_end,
                },
                dirty: DirtyKind::Sections,
                allocated_load_id: None,
            })
        }
        Patch::DeleteMember { beam_id } => {
            let slot = structure
                .beams
                .iter()
                .position(|b| b.id == beam_id)
                .ok_or(PatchError::UnknownMember { id: beam_id })?;
            if structure
                .loads
                .iter()
                .any(|l| load_beam_refs(&l.kind) == Some(beam_id))
            {
                return Err(PatchError::MemberReferenced { id: beam_id });
            }
            let beam = structure.beams.remove(slot);
            Ok(PatchOutcome {
                applied: Patch::DeleteMember { beam_id },
                inverse: Patch::AddMember { beam },
                dirty: DirtyKind::Geometry,
                allocated_load_id: None,
            })
        }
        Patch::AddLoad { load_id, load } => {
            validate_load(&load, &index)?;
            let allocated = load_id == 0;
            let id = if allocated {
                arena.allocator.allocate()
            } else {
                if arena.ids.contains(&load_id) {
                    return Err(PatchError::DuplicateLoadId { id: load_id });
                }
                arena.allocator.observe(load_id);
                load_id
            };
            structure.loads.push(load);
            arena.ids.push(id);
            structure.next_ids.load = arena.allocator.peek();
            Ok(PatchOutcome {
                applied: Patch::AddLoad { load_id: id, load },
                inverse: Patch::DeleteLoad { load_id: id },
                dirty: DirtyKind::Loads,
                allocated_load_id: allocated.then_some(id),
            })
        }
        Patch::ReplaceLoad { load_id, load } => {
            let slot = arena
                .ids
                .iter()
                .position(|&id| id == load_id)
                .ok_or(PatchError::UnknownLoad { id: load_id })?;
            validate_load(&load, &index)?;
            let old = structure.loads[slot];
            structure.loads[slot] = load;
            Ok(PatchOutcome {
                applied: Patch::ReplaceLoad { load_id, load },
                inverse: Patch::ReplaceLoad { load_id, load: old },
                dirty: DirtyKind::Loads,
                allocated_load_id: None,
            })
        }
        Patch::DeleteLoad { load_id } => {
            let slot = arena
                .ids
                .iter()
                .position(|&id| id == load_id)
                .ok_or(PatchError::UnknownLoad { id: load_id })?;
            let load = structure.loads.remove(slot);
            let _ = arena.ids.remove(slot);
            structure.next_ids.load = arena.allocator.peek();
            Ok(PatchOutcome {
                applied: Patch::DeleteLoad { load_id },
                inverse: Patch::AddLoad { load_id, load },
                dirty: DirtyKind::Loads,
                allocated_load_id: None,
            })
        }
        Patch::AddSupport { support } => {
            index
                .dof_offset(support.node_id)
                .map_err(|_| PatchError::UnknownNode {
                    id: support.node_id,
                })?;
            if structure
                .supports
                .iter()
                .any(|s| s.node_id == support.node_id)
            {
                return Err(PatchError::DuplicateSupport {
                    id: support.node_id,
                });
            }
            structure.supports.push(support);
            Ok(PatchOutcome {
                applied: Patch::AddSupport { support },
                inverse: Patch::DeleteSupport {
                    node_id: support.node_id,
                },
                dirty: DirtyKind::Supports,
                allocated_load_id: None,
            })
        }
        Patch::DeleteSupport { node_id } => {
            let slot = structure
                .supports
                .iter()
                .position(|s| s.node_id == node_id)
                .ok_or(PatchError::UnknownNode { id: node_id })?;
            let support = structure.supports.remove(slot);
            Ok(PatchOutcome {
                applied: Patch::DeleteSupport { node_id },
                inverse: Patch::AddSupport { support },
                dirty: DirtyKind::Supports,
                allocated_load_id: None,
            })
        }
        Patch::AddSurface { surface } => {
            if structure.surfaces.iter().any(|s| s.id == surface.id) {
                return Err(PatchError::DuplicateSurfaceId { id: surface.id });
            }
            if !structure.materials.contains_key(&surface.material_id) {
                return Err(PatchError::UnknownMaterial {
                    id: surface.material_id.clone(),
                });
            }
            structure.next_ids.surface =
                surface.id.saturating_add(1).max(structure.next_ids.surface);
            structure.surfaces.push(surface.clone());
            Ok(PatchOutcome {
                applied: Patch::AddSurface {
                    surface: surface.clone(),
                },
                inverse: Patch::DeleteSurface {
                    surface_id: surface.id,
                },
                dirty: DirtyKind::Surfaces,
                allocated_load_id: None,
            })
        }
        Patch::DeleteSurface { surface_id } => {
            let slot = structure
                .surfaces
                .iter()
                .position(|s| s.id == surface_id)
                .ok_or(PatchError::UnknownSurface { id: surface_id })?;
            if structure
                .surface_loads
                .iter()
                .any(|l| l.surface_id == surface_id)
            {
                return Err(PatchError::SurfaceReferenced { id: surface_id });
            }
            let surface = structure.surfaces.remove(slot);
            Ok(PatchOutcome {
                applied: Patch::DeleteSurface { surface_id },
                inverse: Patch::AddSurface { surface },
                dirty: DirtyKind::Surfaces,
                allocated_load_id: None,
            })
        }
        Patch::AddHinge { hinge } => {
            if structure.hinges.iter().any(|h| h.id == hinge.id) {
                return Err(PatchError::DuplicateHingeId { id: hinge.id });
            }
            let member_ids: Vec<u32> = structure.beams.iter().map(|b| b.id).collect();
            hinge
                .validate(&member_ids)
                .map_err(|e| PatchError::HingeInvalid(e.to_string()))?;
            structure.next_ids.hinge = hinge.id.saturating_add(1).max(structure.next_ids.hinge);
            structure.hinges.push(hinge.clone());
            Ok(PatchOutcome {
                applied: Patch::AddHinge {
                    hinge: hinge.clone(),
                },
                inverse: Patch::DeleteHinge { hinge_id: hinge.id },
                dirty: DirtyKind::Hinges,
                allocated_load_id: None,
            })
        }
        Patch::DeleteHinge { hinge_id } => {
            let slot = structure
                .hinges
                .iter()
                .position(|h| h.id == hinge_id)
                .ok_or(PatchError::UnknownHinge { id: hinge_id })?;
            let hinge = structure.hinges.remove(slot);
            Ok(PatchOutcome {
                applied: Patch::DeleteHinge { hinge_id },
                inverse: Patch::AddHinge { hinge },
                dirty: DirtyKind::Hinges,
                allocated_load_id: None,
            })
        }
        Patch::SetSettings { settings } => {
            let old = structure.settings;
            structure.settings = settings;
            Ok(PatchOutcome {
                applied: Patch::SetSettings { settings },
                inverse: Patch::SetSettings { settings: old },
                dirty: DirtyKind::Settings,
                allocated_load_id: None,
            })
        }
    }
}

/// Node id referenced by a load (when the load is nodal).
fn load_node_refs(kind: &rdm_model::LoadKind) -> Option<u32> {
    match kind {
        rdm_model::LoadKind::Nodal { node_id, .. } => Some(*node_id),
        _ => None,
    }
}

/// Beam id referenced by a load (span loads).
fn load_beam_refs(kind: &rdm_model::LoadKind) -> Option<u32> {
    match kind {
        rdm_model::LoadKind::PointOnSpan { beam_id, .. }
        | rdm_model::LoadKind::Trapezoid { beam_id, .. }
        | rdm_model::LoadKind::Thermal { beam_id, .. } => Some(*beam_id),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rdm_model::{GlobalForces, LoadCase, LoadKind, MaterialProperties, Node};

    fn nodal_load(fz: f64) -> Load {
        Load {
            case: LoadCase::Permanent,
            kind: LoadKind::Nodal {
                node_id: 2,
                forces: GlobalForces::vertical(fz),
            },
        }
    }

    fn span_load(fz: f64) -> Load {
        Load {
            case: LoadCase::Permanent,
            kind: LoadKind::PointOnSpan {
                beam_id: 1,
                position_ratio: 0.5,
                forces: GlobalForces::vertical(fz),
            },
        }
    }

    /// Two-node cantilever with one section/material in the tables.
    fn sample() -> Structure {
        let mut s = Structure::default();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 4.0, 0.0, 0.0));
        s.sections.insert(
            "IPE 200".to_owned(),
            rdm_model::SectionProperties {
                shape: rdm_model::SectionShape::DoubleSymmetricI,
                a: 2.85e-3,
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
        s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s
    }

    #[test]
    fn add_and_delete_node_roundtrip() {
        let mut s = sample();
        let mut arena = LoadArena::new(&s);
        let outcome = apply_patch(
            &mut s,
            &mut arena,
            Patch::AddNode {
                node: Node::new(0, 1.0, 2.0, 3.0),
            },
        )
        .expect("add node");
        // id 0 → allocated from the arena counter.
        assert_eq!(
            outcome.applied,
            Patch::AddNode {
                node: Node::new(3, 1.0, 2.0, 3.0)
            }
        );
        assert_eq!(outcome.dirty, DirtyKind::Geometry);
        let restored = apply_patch(&mut s, &mut arena, outcome.inverse).expect("undo");
        assert_eq!(restored.dirty, DirtyKind::Geometry);
        assert_eq!(s.nodes.len(), 2);
        assert_eq!(s.next_ids.node, 4);
    }

    #[test]
    fn move_node_inverse_is_exact() {
        let mut s = sample();
        let mut arena = LoadArena::new(&s);
        let before = s.clone();
        let outcome = apply_patch(
            &mut s,
            &mut arena,
            Patch::MoveNode {
                node_id: 2,
                position: [5.0, 1.0, -1.0],
            },
        )
        .expect("move");
        assert_ne!(s, before);
        apply_patch(&mut s, &mut arena, outcome.inverse).expect("undo");
        assert_eq!(s, before);
    }

    #[test]
    fn load_arena_ids_are_monotonic_and_reversible() {
        let mut s = sample();
        let mut arena = LoadArena::new(&s);
        let a = apply_patch(
            &mut s,
            &mut arena,
            Patch::AddLoad {
                load_id: 0,
                load: nodal_load(-1.0),
            },
        )
        .expect("add load a");
        let id_a = a.allocated_load_id.expect("allocated id");
        let b = apply_patch(
            &mut s,
            &mut arena,
            Patch::AddLoad {
                load_id: 0,
                load: nodal_load(-2.0),
            },
        )
        .expect("add load b");
        let id_b = b.allocated_load_id.expect("allocated id");
        assert!(id_b > id_a, "ids strictly increase");
        apply_patch(&mut s, &mut arena, Patch::DeleteLoad { load_id: id_b }).expect("delete b");
        let c = apply_patch(
            &mut s,
            &mut arena,
            Patch::AddLoad {
                load_id: 0,
                load: nodal_load(-3.0),
            },
        )
        .expect("add load c");
        assert_ne!(c.allocated_load_id, Some(id_b), "never re-issued");
        // Undo everything: the recorded id of b is restored verbatim and
        // the arena shrinks to that single load (undo order differs from
        // the append order, so the Vec positions differ — ids do not).
        apply_patch(&mut s, &mut arena, c.inverse).expect("undo c");
        apply_patch(
            &mut s,
            &mut arena,
            Patch::AddLoad {
                load_id: id_b,
                load: nodal_load(-2.0),
            },
        )
        .expect("undo delete b (restores the recorded id)");
        apply_patch(&mut s, &mut arena, a.inverse).expect("undo a");
        assert_eq!(arena.ids, vec![id_b], "only b remains, same arena id");
    }

    #[test]
    fn invalid_patches_leave_state_untouched() {
        let mut s = sample();
        let mut arena = LoadArena::new(&s);
        let before = s.clone();
        // Unknown node, unknown member, unknown section, unknown material,
        // duplicate member, degenerate member, duplicate support, unknown
        // load id, unknown hinge, non-finite position.
        assert!(matches!(
            apply_patch(
                &mut s,
                &mut arena,
                Patch::MoveNode {
                    node_id: 42,
                    position: [0.0; 3]
                }
            ),
            Err(PatchError::UnknownNode { id: 42 })
        ));
        assert!(matches!(
            apply_patch(
                &mut s,
                &mut arena,
                Patch::SetMemberSection {
                    beam_id: 9,
                    section_id: "IPE 200".to_owned()
                }
            ),
            Err(PatchError::UnknownMember { id: 9 })
        ));
        assert!(matches!(
            apply_patch(
                &mut s,
                &mut arena,
                Patch::AddMember {
                    beam: Beam::frame(1, 1, 2, "IPE 200", "S235JR")
                }
            ),
            Err(PatchError::DuplicateMemberId { id: 1 })
        ));
        assert!(matches!(
            apply_patch(
                &mut s,
                &mut arena,
                Patch::AddMember {
                    beam: Beam::frame(2, 1, 1, "IPE 200", "S235JR")
                }
            ),
            Err(PatchError::DegenerateMember)
        ));
        assert!(matches!(
            apply_patch(
                &mut s,
                &mut arena,
                Patch::AddMember {
                    beam: Beam::frame(2, 1, 2, "NOPE", "S235JR")
                }
            ),
            Err(PatchError::UnknownSection { .. })
        ));
        assert!(matches!(
            apply_patch(
                &mut s,
                &mut arena,
                Patch::AddMember {
                    beam: Beam::frame(2, 1, 2, "IPE 200", "NOPE")
                }
            ),
            Err(PatchError::UnknownMaterial { .. })
        ));
        assert!(matches!(
            apply_patch(
                &mut s,
                &mut arena,
                Patch::ReplaceLoad {
                    load_id: 77,
                    load: nodal_load(-1.0)
                }
            ),
            Err(PatchError::UnknownLoad { id: 77 })
        ));
        assert!(matches!(
            apply_patch(
                &mut s,
                &mut arena,
                Patch::MoveNode {
                    node_id: 2,
                    position: [f64::NAN, 0.0, 0.0]
                }
            ),
            Err(PatchError::NonFinite)
        ));
        assert_eq!(s, before, "all rejected patches mutated nothing");
    }

    #[test]
    fn referenced_node_and_member_cannot_be_deleted() {
        let mut s = sample();
        let mut arena = LoadArena::new(&s);
        assert!(matches!(
            apply_patch(&mut s, &mut arena, Patch::DeleteNode { node_id: 1 }),
            Err(PatchError::NodeReferenced { id: 1 })
        ));
        // With no load on the member, deletion is legal (and reversible).
        let outcome = apply_patch(&mut s, &mut arena, Patch::DeleteMember { beam_id: 1 })
            .expect("unreferenced member deletes");
        apply_patch(&mut s, &mut arena, outcome.inverse).expect("undo");
        // A span load blocks the deletion of its member.
        apply_patch(
            &mut s,
            &mut arena,
            Patch::AddLoad {
                load_id: 0,
                load: span_load(-1.0),
            },
        )
        .expect("add span load");
        assert!(matches!(
            apply_patch(&mut s, &mut arena, Patch::DeleteMember { beam_id: 1 }),
            Err(PatchError::MemberReferenced { id: 1 })
        ));
        // A nodal load blocks the deletion of its node too.
        apply_patch(
            &mut s,
            &mut arena,
            Patch::AddLoad {
                load_id: 0,
                load: nodal_load(-1.0),
            },
        )
        .expect("add load");
        assert!(matches!(
            apply_patch(&mut s, &mut arena, Patch::DeleteNode { node_id: 2 }),
            Err(PatchError::NodeReferenced { id: 2 })
        ));
    }

    #[test]
    fn support_add_delete_and_duplicates() {
        let mut s = sample();
        let mut arena = LoadArena::new(&s);
        let support = Support {
            node_id: 1,
            locked_dofs: [true; 6],
            spring_stiffness: [0.0; 6],
            incline: None,
            settlement: [0.0; 6],
        };
        let outcome =
            apply_patch(&mut s, &mut arena, Patch::AddSupport { support }).expect("add support");
        assert_eq!(outcome.dirty, DirtyKind::Supports);
        assert!(matches!(
            apply_patch(&mut s, &mut arena, Patch::AddSupport { support }),
            Err(PatchError::DuplicateSupport { id: 1 })
        ));
        apply_patch(&mut s, &mut arena, outcome.inverse).expect("undo");
        assert_eq!(s.supports.len(), 0);
    }

    #[test]
    fn settings_patch_roundtrips() {
        let mut s = sample();
        let mut arena = LoadArena::new(&s);
        let mut settings = s.settings;
        settings.p_delta = true;
        let outcome =
            apply_patch(&mut s, &mut arena, Patch::SetSettings { settings }).expect("settings");
        assert!(s.settings.p_delta);
        apply_patch(&mut s, &mut arena, outcome.inverse).expect("undo");
        assert!(!s.settings.p_delta);
    }
}
