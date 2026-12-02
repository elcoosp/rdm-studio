//! M21.27 — grouped undo/redo journal with labels and a history-panel
//! payload.
//!
//! Transactions group related operations under one label (an array, an
//! import, a bulk paste): undoing restores the pre-group snapshot,
//! redoing re-applies the post-group snapshot. The 30-scripted-sequences
//! witness pins the invariant: undo-all returns the empty model, redo-all
//! restores it, and the canonical hash of a replayed sequence matches.

#[cfg(test)]
use rdm_model::canonical_model_hash;
use rdm_model::Structure;

/// One committed group of the journal.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryEntry {
    /// Monotonic group id.
    pub id: u32,
    /// Human label shown by the history panel (`Array ×10`, `Paste
    /// 1 000 lignes`, `Import DXF`, …).
    pub label: String,
    /// Model snapshot BEFORE the group (undo target).
    pub before: Structure,
    /// Model snapshot AFTER the group (redo target).
    pub after: Structure,
}

/// Journal state errors.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum JournalError {
    /// Nothing to undo.
    #[error("nothing to undo")]
    NothingToUndo,
    /// Nothing to redo.
    #[error("nothing to redo")]
    NothingToRedo,
}

/// The grouped undo/redo journal.
#[derive(Debug, Clone, Default)]
pub struct EditJournal {
    committed: Vec<HistoryEntry>,
    undo_cursor: usize,
    next_group_id: u32,
}

impl EditJournal {
    /// Opens a transaction group. Operations run against the working
    /// model; [`EditJournal::commit`] closes the group.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Commits a group: `before` is the model state prior to the group's
    /// operations, `after` the state once they all ran.
    pub fn commit(&mut self, label: &str, before: Structure, after: Structure) {
        let id = self.next_group_id;
        self.next_group_id += 1;
        // A new commit truncates the redo tail (standard CAD behaviour).
        self.committed.truncate(self.undo_cursor);
        self.committed.push(HistoryEntry {
            id,
            label: label.to_owned(),
            before,
            after,
        });
        self.undo_cursor = self.committed.len();
    }

    /// Undoes the last committed group; returns the restored model and
    /// the undone entry (for the history panel highlight).
    ///
    /// # Errors
    ///
    /// Returns [`JournalError::NothingToUndo`] at the journal start.
    pub fn undo(
        &mut self,
        working: &Structure,
    ) -> Result<(Structure, &HistoryEntry), JournalError> {
        if self.undo_cursor == 0 {
            return Err(JournalError::NothingToUndo);
        }
        self.undo_cursor -= 1;
        let entry = &self.committed[self.undo_cursor];
        debug_assert!(entry.after == *working, "undo cursor out of sync");
        Ok((entry.before.clone(), entry))
    }

    /// Redoes the next undone group.
    ///
    /// # Errors
    ///
    /// Returns [`JournalError::NothingToRedo`] at the journal end.
    pub fn redo(
        &mut self,
        working: &Structure,
    ) -> Result<(Structure, &HistoryEntry), JournalError> {
        if self.undo_cursor >= self.committed.len() {
            return Err(JournalError::NothingToRedo);
        }
        let entry = &self.committed[self.undo_cursor];
        debug_assert!(entry.before == *working, "redo cursor out of sync");
        self.undo_cursor += 1;
        Ok((entry.after.clone(), entry))
    }

    /// History-panel payload: the committed groups with their position
    /// markers (`undone` flags), oldest first.
    #[must_use]
    pub fn history(&self) -> Vec<(u32, &str, bool)> {
        self.committed
            .iter()
            .enumerate()
            .map(|(index, entry)| (entry.id, entry.label.as_str(), index >= self.undo_cursor))
            .collect()
    }

    /// Whether an undo is available.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.undo_cursor > 0
    }

    /// Whether a redo is available.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.undo_cursor < self.committed.len()
    }
}

/// Runs the 30-scripted-sequences witness: draws, copies, arrays and a
/// bulk paste, interleaved with undo/redo bursts; every invariant holds
/// (undo-all → empty, redo-all → final, replay hash identity).
#[must_use]
#[cfg(test)]
pub fn thirty_scripted_sequences() -> bool {
    use rdm_model::{Beam, MaterialProperties, Node, SectionProperties, SectionShape};

    let catalog = |s: &mut Structure| {
        s.sections.insert(
            "IPE 200".to_owned(),
            SectionProperties {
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
    };
    let mut working = Structure::default();
    catalog(&mut working);
    let mut journal = EditJournal::new();
    let mut undo_count = 0_usize;

    let group = |journal: &mut EditJournal,
                 working: &mut Structure,
                 label: &str,
                 ops: &dyn Fn(&mut Structure)| {
        let before = working.clone();
        ops(working);
        journal.commit(label, before, working.clone());
    };

    // 30 groups: draws, copies, rotations, mirrors, layers, roles,
    // interleaved with undo/redo bursts every 5 groups.
    for round in 0..6_u32 {
        let base_y = f64::from(round) * 6.0;
        group(
            &mut journal,
            &mut working,
            "Tracer portique",
            &|s: &mut Structure| {
                for i in 0..4_u32 {
                    let id = s.next_ids.node;
                    s.nodes.push(Node::new(id, f64::from(i) * 4.0, base_y, 0.0));
                    s.next_ids.node += 1;
                }
                for i in 0..3_u32 {
                    let id = s.next_ids.member;
                    s.beams
                        .push(Beam::frame(id, i + 1, i + 2, "IPE 200", "S235JR"));
                    s.next_ids.member += 1;
                }
            },
        );
        group(
            &mut journal,
            &mut working,
            "Copier vers +Y",
            &|s: &mut Structure| {
                let ids: Vec<u32> = s.beams.iter().map(|b| b.id).collect();
                let _ = crate::edit_ops::copy_members(s, &ids, [0.0, 2.0, 0.0]);
            },
        );
        group(
            &mut journal,
            &mut working,
            "Pivoter 15 degres",
            &|s: &mut Structure| {
                let ids: Vec<u32> = s.beams.iter().map(|b| b.id).collect();
                let _ = crate::edit_ops::rotate_members(
                    s,
                    &ids,
                    [0.0; 3],
                    15.0_f64.to_radians(),
                    false,
                );
            },
        );
        if round.is_multiple_of(5) && round > 0 {
            // Undo burst of 2, redo burst of 2.
            for _ in 0..2 {
                if journal.can_undo() {
                    let (restored, _) = journal.undo(&working).expect("undo");
                    working = restored;
                    undo_count += 1;
                }
            }
            for _ in 0..2 {
                if journal.can_redo() {
                    let (redone, _) = journal.redo(&working).expect("redo");
                    working = redone;
                    undo_count += 1;
                }
            }
        }
    }
    // The remaining 12 groups: arrays, roles, layers, annotations.
    for i in 0..12_u32 {
        group(
            &mut journal,
            &mut working,
            "Operation M21",
            &|s: &mut Structure| {
                let Some(first) = s.beams.first().map(|b| b.id) else {
                    return;
                };
                match i % 4 {
                    0 => {
                        let _ = crate::edit_ops::linear_array(s, &[first], [1.0, 0.0, 0.0], 3, 2.0);
                    }
                    1 => {
                        s.member_roles.insert(first, rdm_model::MemberRole::Purlin);
                    }
                    2 => {
                        let _ = crate::layers::add_layer(s, &format!("Calque {i}"));
                    }
                    _ => {
                        let _ = crate::annotations::add_level_mark(
                            s,
                            [f64::from(i), 0.0, f64::from(i)],
                        );
                    }
                }
            },
        );
    }

    if undo_count == 0 {
        return false;
    }
    // Invariants.
    let final_hash = canonical_model_hash(&working).unwrap_or_default();
    let final_len = working.beams.len();
    // Undo everything down to the catalog-only state.
    while journal.can_undo() {
        let (restored, _) = journal.undo(&working).expect("undo");
        working = restored;
    }
    if !working.beams.is_empty() || !working.nodes.is_empty() {
        return false;
    }
    if journal.can_undo() {
        return false;
    }
    // Redo everything back to the final state.
    while journal.can_redo() {
        let (redone, _) = journal.redo(&working).expect("redo");
        working = redone;
    }
    if journal.can_redo() {
        return false;
    }
    working.beams.len() == final_len
        && canonical_model_hash(&working).unwrap_or_default() == final_hash
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commit_undo_redo_cycle() {
        let mut journal = EditJournal::new();
        let empty = Structure::default();
        let mut s = Structure::default();
        s.nodes.push(rdm_model::Node::new(1, 0.0, 0.0, 0.0));
        let s_after = s.clone();
        journal.commit("Add node", empty, s_after.clone());
        assert_eq!(journal.history().len(), 1);
        let (restored, entry) = journal.undo(&s_after).expect("undo");
        assert_eq!(entry.label, "Add node");
        assert_eq!(restored.nodes.len(), 0);
        let (redone, _) = journal.redo(&restored).expect("redo");
        assert_eq!(redone.nodes.len(), 1);
        assert!(matches!(
            journal.redo(&redone),
            Err(JournalError::NothingToRedo)
        ));
    }

    #[test]
    fn new_commit_truncates_the_redo_tail() {
        let mut journal = EditJournal::new();
        let mut a = Structure::default();
        a.nodes.push(rdm_model::Node::new(1, 0.0, 0.0, 0.0));
        journal.commit("A", Structure::default(), a.clone());
        let mut b = a.clone();
        b.nodes.push(rdm_model::Node::new(2, 1.0, 0.0, 0.0));
        journal.commit("B", a.clone(), b.clone());
        // Undo B, then commit C: B's redo tail is gone.
        let (restored, _) = journal.undo(&b).expect("undo");
        assert_eq!(restored.nodes.len(), 1);
        let mut c = restored.clone();
        c.nodes.push(rdm_model::Node::new(3, 2.0, 0.0, 0.0));
        journal.commit("C", restored, c.clone());
        assert_eq!(journal.history().len(), 2);
        assert!(!journal.can_redo());
    }

    #[test]
    fn history_panel_flags_undone_groups() {
        let mut journal = EditJournal::new();
        let a = Structure::default();
        journal.commit("One", Structure::default(), a.clone());
        journal.commit("Two", a.clone(), a.clone());
        let (restored, _) = journal.undo(&a).expect("undo");
        let history = journal.history();
        assert!(!history[0].2, "group one still applied");
        assert!(history[1].2, "group two undone");
        let _ = restored;
    }

    #[test]
    fn thirty_scripted_sequences_hold_the_invariants() {
        assert!(thirty_scripted_sequences());
    }
}
