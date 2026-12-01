//! M19.02 — monotonic id arenas (`NodeId`, `MemberId`, `SurfaceId`,
//! `LoadId`) with dense storage and O(1) `id -> index` maps.
//!
//! The `.rdm` v3 schema (M19.03) gives every entity a `u32` id that is
//! **monotonic and never reused**: deleting a node and adding a new one
//! always allocates a strictly greater id, so stored results, report
//! chapters and patch history stay referencable forever. This module is
//! the single implementation of that contract:
//!
//! - [`IdAllocator`]: the monotonic counter (seeded from the v3
//!   `structure.next_ids` counters on load);
//! - [`Arena<T>`]: dense slot storage + a hash map `id -> slot` with O(1)
//!   insert / lookup / remove (swap-remove with slot fixup);
//! - the typed id newtypes shared with the patch vocabulary
//!   (`crates/rdm-api/src/patch.rs`).
//!
//! Insert/remove invariants are pinned by proptests at the bottom of this
//! file: after any sequence of operations, every id maps to the slot whose
//! stored entry carries that id, allocation strictly increases and no id
//! is ever handed out twice.

use hashbrown::HashMap;
use serde::{Deserialize, Serialize};

/// Monotonic, never-reused id allocator.
///
/// `allocate` hands out `next` and immediately bumps it — a removed
/// entity's id can never be reissued (the undo of its deletion restores
/// the *recorded* id, it never re-allocates).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct IdAllocator {
    next: u32,
}

impl IdAllocator {
    /// Starts an allocator whose first id is `next`.
    #[must_use]
    pub const fn starting_at(next: u32) -> Self {
        Self { next }
    }

    /// Allocates the next id (strictly increasing, never reused).
    #[must_use]
    pub fn allocate(&mut self) -> u32 {
        let id = self.next;
        self.next = id.saturating_add(1);
        id
    }

    /// The next id that would be allocated (for the v3 `next_ids` fields
    /// persisted into the `.rdm` payload).
    #[must_use]
    pub const fn peek(&self) -> u32 {
        self.next
    }

    /// Raises `next` to cover `id` (used when importing a legacy payload:
    /// the allocator must never re-issue an id already present in the
    /// file).
    pub fn observe(&mut self, id: u32) {
        if id >= self.next {
            self.next = id.saturating_add(1);
        }
    }
}

/// Typed entity id (wraps the raw `u32` stored in the v3 JSON).
macro_rules! typed_id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
        )]
        #[serde(transparent)]
        pub struct $name(pub u32);

        impl $name {
            /// Raw `u32` value stored in the canonical JSON.
            #[must_use]
            pub const fn raw(self) -> u32 {
                self.0
            }
        }

        impl From<u32> for $name {
            fn from(raw: u32) -> Self {
                Self(raw)
            }
        }
    };
}

typed_id!(
    /// Id of a node of the structure (monotonic, never reused).
    NodeId
);
typed_id!(
    /// Id of a frame member (monotonic, never reused).
    MemberId
);
typed_id!(
    /// Id of a planar surface (monotonic, never reused).
    SurfaceId
);
typed_id!(
    /// Id of an elementary load (monotonic, never reused).
    LoadId
);

/// Dense arena: slot storage + O(1) `id -> slot` map.
///
/// `remove` swap-removes the last slot into the hole and re-points the
/// moved entry in the map, keeping the storage dense (no tombstones) and
/// every lookup O(1). Slot order is an implementation detail — the id is
/// the only stable identity.
#[derive(Debug, Clone, PartialEq)]
pub struct Arena<T> {
    slots: Vec<(u32, T)>,
    index: HashMap<u32, u32>,
    allocator: IdAllocator,
}

impl<T> Default for Arena<T> {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            index: HashMap::new(),
            allocator: IdAllocator::starting_at(1),
        }
    }
}

impl<T> Arena<T> {
    /// New arena whose ids start at `first_id`.
    #[must_use]
    pub fn starting_at(first_id: u32) -> Self {
        Self {
            slots: Vec::new(),
            index: HashMap::new(),
            allocator: IdAllocator::starting_at(first_id),
        }
    }

    /// Inserts `value`, returning the freshly allocated id.
    pub fn insert(&mut self, value: T) -> u32 {
        let id = self.allocator.allocate();
        let slot = self.slots.len() as u32;
        self.slots.push((id, value));
        self.index.insert(id, slot);
        id
    }

    /// Inserts `value` under an externally recorded id (the undo of a
    /// deletion restores the exact recorded id without re-allocating).
    ///
    /// # Errors
    ///
    /// Returns `value` unchanged when `id` is already taken (duplicate
    /// ids would silently corrupt the slot map).
    pub fn insert_with_id(&mut self, id: u32, value: T) -> Result<(), T> {
        if self.index.contains_key(&id) {
            return Err(value);
        }
        let slot = self.slots.len() as u32;
        self.slots.push((id, value));
        self.index.insert(id, slot);
        self.allocator.observe(id);
        Ok(())
    }

    /// Removes the entry with `id` (swap-remove keeps storage dense).
    ///
    /// Returns `false` when the id is unknown (no-op).
    pub fn remove(&mut self, id: u32) -> bool {
        let Some(&slot) = self.index.get(&id) else {
            return false;
        };
        let last = self.slots.len() - 1;
        if (slot as usize) < last {
            // Swap the last entry into the hole and re-point its map slot.
            let _ = self.slots.swap_remove(slot as usize);
            let moved_id = self.slots[slot as usize].0;
            self.index.insert(moved_id, slot);
        } else {
            self.slots.pop();
        }
        self.index.remove(&id);
        true
    }

    /// Entry lookup by id.
    #[must_use]
    pub fn get(&self, id: u32) -> Option<&T> {
        let slot = *self.index.get(&id)?;
        self.slots.get(slot as usize).map(|(_, v)| v)
    }

    /// Mutable entry lookup by id.
    pub fn get_mut(&mut self, id: u32) -> Option<&mut T> {
        let slot = *self.index.get(&id)?;
        self.slots.get_mut(slot as usize).map(|(_, v)| v)
    }

    /// O(1) `id -> storage slot` (the `dof_offset`-style fast path used by
    /// the solver once per solve).
    #[must_use]
    pub fn slot_of(&self, id: u32) -> Option<usize> {
        self.index.get(&id).map(|&s| s as usize)
    }

    /// Whether the arena holds `id`.
    #[must_use]
    pub fn contains(&self, id: u32) -> bool {
        self.index.contains_key(&id)
    }

    /// Number of live entries (dense storage, no tombstones).
    #[must_use]
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    /// Whether the arena is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// Iterates `(id, &value)` in storage order (dense, not id order).
    pub fn iter(&self) -> impl Iterator<Item = (u32, &T)> {
        self.slots.iter().map(|(id, v)| (*id, v))
    }

    /// The next id this arena would allocate (persists as `next_ids`).
    #[must_use]
    pub const fn next_id(&self) -> u32 {
        self.allocator.peek()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn allocator_is_monotonic_and_never_reuses() {
        let mut alloc = IdAllocator::starting_at(7);
        assert_eq!(alloc.allocate(), 7);
        assert_eq!(alloc.allocate(), 8);
        alloc.observe(100);
        assert_eq!(alloc.allocate(), 101);
        assert_eq!(alloc.peek(), 102);
    }

    #[test]
    fn remove_swaps_and_keeps_lookups_consistent() {
        let mut arena: Arena<&'static str> = Arena::starting_at(1);
        let a = arena.insert("a");
        let b = arena.insert("b");
        let c = arena.insert("c");
        arena.remove(b);
        // `c` moved into b's slot but keeps its id.
        assert_eq!(arena.get(a), Some(&"a"));
        assert_eq!(arena.get(c), Some(&"c"));
        assert_eq!(arena.get(b), None);
        assert_eq!(arena.len(), 2);
        for (id, value) in arena.iter() {
            assert!(matches!((id, *value), (x, _) if arena.get(x) == Some(value)));
        }
    }

    proptest! {
        /// Any interleaving of inserts/removes keeps the id→slot map in
        /// sync with the dense slots and allocation strictly increasing.
        #[test]
        fn arena_invariants_hold_under_random_ops(ops in prop::collection::vec((0..4u8, any::<u32>()), 1..200)) {
            let mut arena: Arena<u64> = Arena::starting_at(1);
            let mut seen: std::collections::BTreeSet<u32> = std::collections::BTreeSet::new();
            let mut last_allocated = 0u32;
            for (op, raw) in ops {
                match op {
                    0..=1 => {
                        let id = arena.insert(u64::from(raw));
                        prop_assert!(id > last_allocated, "ids must strictly increase");
                        last_allocated = id;
                        prop_assert!(seen.insert(id), "id {id} was reused");
                    }
                    2 => {
                        let _ = arena.remove(raw);
                    }
                    _ => {
                        if let Some(slot) = arena.slot_of(raw) {
                            let (stored_id, value) = &arena.slots[slot];
                            prop_assert_eq!(*stored_id, raw);
                            prop_assert_eq!(arena.get(raw), Some(value));
                        }
                    }
                }
                // Dense invariant: every slot maps back through the index.
                for (slot, (id, _)) in arena.iter().enumerate() {
                    prop_assert_eq!(arena.slot_of(id), Some(slot));
                }
            }
        }
    }
}
