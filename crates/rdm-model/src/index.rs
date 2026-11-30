//! M19.05 — O(1) id→slot index over the canonical [`Structure`].
//!
//! The solver used to resolve every `node_id` / `beam_id` with a linear
//! `Vec` scan (`Structure::dof_offset` / `.find(...)`): on a 10 k-node
//! lattice that turned assembly into an O(n²) walk (2 scans per beam end
//! × 30 k beams). [`StructureIndex`] builds the dense `id -> slot` hash
//! maps **once** per solve (O(n)); every lookup afterwards is O(1).
//!
//! The index is a transient view — `Structure` stays a plain value type
//! without hidden caches (the edit layer, `rdm_api::handle::ProjectHandle`,
//! owns the long-lived index and rebuilds it on geometry patches).

use std::collections::BTreeMap;

use hashbrown::HashMap;

use crate::Structure;
use crate::geometry::{Beam, Node};

/// Dense id→slot maps over one [`Structure`] snapshot.
#[derive(Debug, Clone, Default)]
pub struct StructureIndex {
    /// Node id → index in `structure.nodes` (the DOF base is `6 × slot`).
    node_slot: HashMap<u32, usize>,
    /// Beam id → index in `structure.beams`.
    beam_slot: HashMap<u32, usize>,
    /// Surface id → index in `structure.surfaces`.
    surface_slot: HashMap<u32, usize>,
    /// Support per restrained node id (one support per node in practice;
    /// the map keeps the first).
    support_node_slot: HashMap<u32, usize>,
    /// Slot maps as sorted B-tree views for deterministic diagnostics.
    pub node_ids: BTreeMap<u32, usize>,
}

/// The `dof_offset` failure payload (the unknown node id) — a typed
/// unit error instead of `Result<_, ()>` (M19 lint hygiene).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnknownNode(
    /// The missing node id.
    pub u32,
);

impl StructureIndex {
    /// Builds the index over `structure` (one O(n) pass).
    #[must_use]
    pub fn build(structure: &Structure) -> Self {
        let mut node_slot: HashMap<u32, usize> = HashMap::with_capacity(structure.nodes.len());
        let mut node_ids = BTreeMap::new();
        for (slot, node) in structure.nodes.iter().enumerate() {
            node_slot.insert(node.id, slot);
            node_ids.insert(node.id, slot);
        }
        let mut beam_slot: HashMap<u32, usize> = HashMap::with_capacity(structure.beams.len());
        for (slot, beam) in structure.beams.iter().enumerate() {
            beam_slot.insert(beam.id, slot);
        }
        let mut surface_slot: HashMap<u32, usize> =
            HashMap::with_capacity(structure.surfaces.len());
        for (slot, surface) in structure.surfaces.iter().enumerate() {
            surface_slot.insert(surface.id, slot);
        }
        let mut support_node_slot: HashMap<u32, usize> =
            HashMap::with_capacity(structure.supports.len());
        for (slot, support) in structure.supports.iter().enumerate() {
            support_node_slot.entry(support.node_id).or_insert(slot);
        }
        Self {
            node_slot,
            beam_slot,
            surface_slot,
            support_node_slot,
            node_ids,
        }
    }

    /// O(1) global DOF base of a node (`6 × slot`).
    ///
    /// # Errors
    ///
    /// Returns [`UnknownNode`] when the node id is unknown.
    pub fn dof_offset(&self, node_id: u32) -> Result<usize, UnknownNode> {
        self.node_slot
            .get(&node_id)
            .map(|&slot| 6 * slot)
            .ok_or(UnknownNode(node_id))
    }

    /// O(1) node lookup.
    #[must_use]
    pub fn node<'a>(&self, structure: &'a Structure, node_id: u32) -> Option<&'a Node> {
        self.node_slot
            .get(&node_id)
            .and_then(|&slot| structure.nodes.get(slot))
    }

    /// O(1) beam lookup.
    #[must_use]
    pub fn beam<'a>(&self, structure: &'a Structure, beam_id: u32) -> Option<&'a Beam> {
        self.beam_slot
            .get(&beam_id)
            .and_then(|&slot| structure.beams.get(slot))
    }

    /// O(1) beam slot (index in `structure.beams`).
    #[must_use]
    pub fn beam_slot(&self, beam_id: u32) -> Option<usize> {
        self.beam_slot.get(&beam_id).copied()
    }

    /// O(1) surface slot (index in `structure.surfaces`).
    #[must_use]
    pub fn surface_slot(&self, surface_id: u32) -> Option<usize> {
        self.surface_slot.get(&surface_id).copied()
    }

    /// O(1) first support of a node.
    #[must_use]
    pub fn support_of_node<'a>(
        &self,
        structure: &'a Structure,
        node_id: u32,
    ) -> Option<&'a crate::Support> {
        self.support_node_slot
            .get(&node_id)
            .and_then(|&slot| structure.supports.get(slot))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Support;
    use crate::geometry::{Beam, Node};

    #[test]
    fn index_lookups_match_linear_scans() {
        let mut s = Structure::default();
        // Deliberately shuffled ids: slot order != id order.
        for id in [50u32, 10, 30, 20, 40] {
            s.nodes.push(Node::new(id, 0.0, 0.0, 1.0 + f64::from(id)));
        }
        s.beams.push(Beam::frame(7, 50, 10, "", ""));
        s.beams.push(Beam::frame(3, 10, 20, "", ""));
        s.supports.push(Support::fixed(30));
        let index = StructureIndex::build(&s);
        assert_eq!(index.dof_offset(30), Ok(6 * 2));
        assert_eq!(index.dof_offset(99), Err(UnknownNode(99)));
        assert_eq!(index.beam(&s, 3).map(|b| b.n1), Some(10));
        assert_eq!(index.beam_slot(7), Some(0));
        assert_eq!(index.support_of_node(&s, 30).map(|s| s.node_id), Some(30));
        assert!(index.support_of_node(&s, 10).is_none());
    }
}
