//! M20.14 / M20.15 — revision indices and the automatic « tableau des
//! évolutions ». Each indice (A, B, C…) freezes the model hash it was
//! produced from; diffing two snapshots lists every changed input, every
//! η shift greater than 1 %, and the mass / support-reaction changes.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One revision index of the note ledger.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RevisionIndex {
    /// Indice letter (`A`, `B`, `C`…).
    pub indice: String,
    /// SHA-256 model fingerprint frozen at index creation.
    pub model_hash: String,
    /// Who produced the index (rédacteur).
    pub author: String,
    /// ISO-8601 date of the index.
    pub date: String,
    /// One-line description of the modification batch.
    #[serde(default)]
    pub description: String,
}

/// The ordered revision ledger of a note reference.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct RevisionLedger {
    /// Indices in creation order (A first).
    pub indices: Vec<RevisionIndex>,
}

impl RevisionLedger {
    /// Creates the ledger with indice `A`.
    #[must_use]
    pub fn initial(model_hash: &str, author: &str, date: &str) -> Self {
        Self {
            indices: vec![RevisionIndex {
                indice: "A".to_owned(),
                model_hash: model_hash.to_owned(),
                author: author.to_owned(),
                date: date.to_owned(),
                description: "Édition initiale".to_owned(),
            }],
        }
    }

    /// The next indice letter: `A → B → … → Z → AA → AB…`.
    #[must_use]
    pub fn next_indice(&self) -> String {
        let Some(last) = self.indices.last() else {
            return "A".to_owned();
        };
        let bytes = last.indice.as_bytes();
        let mut carry = true;
        let mut next: Vec<u8> = bytes.to_vec();
        for byte in next.iter_mut().rev() {
            if carry {
                if *byte == b'Z' {
                    *byte = b'A';
                } else {
                    *byte += 1;
                    carry = false;
                }
            }
        }
        if carry {
            next.insert(0, b'A');
        }
        // R5-ratified: invalid UTF-8 in a revision indice falls back to "A"
        // (first issue) — a parsing default, not physics fabrication.
        String::from_utf8(next).unwrap_or_else(|_| "A".to_owned())
    }

    /// Creates and freezes the next index (the hash is frozen by
    /// construction — the struct has no setter for it afterwards).
    pub fn create_index(
        &mut self,
        model_hash: &str,
        author: &str,
        date: &str,
        description: &str,
    ) -> String {
        let indice = self.next_indice();
        self.indices.push(RevisionIndex {
            indice: indice.clone(),
            model_hash: model_hash.to_owned(),
            author: author.to_owned(),
            date: date.to_owned(),
            description: description.to_owned(),
        });
        indice
    }

    /// Resolves an indice to its frozen hash.
    #[must_use]
    pub fn hash_of(&self, indice: &str) -> Option<&str> {
        self.indices
            .iter()
            .find(|entry| entry.indice == indice)
            .map(|entry| entry.model_hash.as_str())
    }
}

/// One snapshot of a note index: everything the « tableau des
/// évolutions » diffs. Keys are stable trace-scoped paths
/// (`inputs/steel/fy`, `etas/ec3/member/7/mcryd`, `reactions/N1/ELU 1`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct NoteSnapshot {
    /// Scalar inputs of the model (SI values).
    pub inputs: BTreeMap<String, f64>,
    /// Utilizations η per check (the same keys as the graph roots).
    pub etas: BTreeMap<String, f64>,
    /// Total steel mass (kg).
    pub mass_kg: f64,
    /// Support reactions per (support, combination) (N).
    pub reactions: BTreeMap<String, f64>,
}

/// One evolution row of the diff table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Evolution {
    /// An input changed.
    ChangedInput {
        /// Input key.
        key: String,
        /// Previous value.
        from: f64,
        /// New value.
        to: f64,
    },
    /// A utilization shifted by more than 1 % (relative).
    EtaShift {
        /// Check key.
        key: String,
        /// Previous η.
        from: f64,
        /// New η.
        to: f64,
        /// Relative shift (fraction, e.g. 0.042 = +4.2 %).
        shift: f64,
    },
    /// The steel mass changed.
    MassChange {
        /// Previous mass (kg).
        from: f64,
        /// New mass (kg).
        to: f64,
    },
    /// A support reaction changed.
    ReactionChange {
        /// `support/combo` key.
        key: String,
        /// Previous reaction (N).
        from: f64,
        /// New reaction (N).
        to: f64,
    },
}

/// Relative shift threshold for the η rows: 1 % (M20.15).
pub const ETA_SHIFT_THRESHOLD: f64 = 0.01;

/// Absolute epsilon under which a scalar change is considered noise.
pub const CHANGE_EPSILON: f64 = 1.0e-9;

/// Diffs two snapshots into the ordered « tableau des évolutions » rows:
/// changed inputs (key order), η shifts > 1 %, mass, then reactions
/// (key order). Identical snapshots produce zero rows.
#[must_use]
pub fn diff_snapshots(from: &NoteSnapshot, to: &NoteSnapshot) -> Vec<Evolution> {
    let mut rows = Vec::new();
    for (key, to_value) in &to.inputs {
        match from.inputs.get(key) {
            Some(from_value) if (from_value - to_value).abs() > CHANGE_EPSILON => {
                rows.push(Evolution::ChangedInput {
                    key: key.clone(),
                    from: *from_value,
                    to: *to_value,
                });
            }
            None => rows.push(Evolution::ChangedInput {
                key: key.clone(),
                from: 0.0,
                to: *to_value,
            }),
            _ => {}
        }
    }
    for (key, to_eta) in &to.etas {
        if let Some(from_eta) = from.etas.get(key)
            && from_eta.abs() > CHANGE_EPSILON
        {
            let shift = (to_eta - from_eta) / from_eta.abs();
            if shift.abs() > ETA_SHIFT_THRESHOLD {
                rows.push(Evolution::EtaShift {
                    key: key.clone(),
                    from: *from_eta,
                    to: *to_eta,
                    shift,
                });
            }
        }
    }
    if (from.mass_kg - to.mass_kg).abs() > CHANGE_EPSILON {
        rows.push(Evolution::MassChange {
            from: from.mass_kg,
            to: to.mass_kg,
        });
    }
    for (key, to_reaction) in &to.reactions {
        match from.reactions.get(key) {
            Some(from_reaction) if (from_reaction - to_reaction).abs() > CHANGE_EPSILON => {
                rows.push(Evolution::ReactionChange {
                    key: key.clone(),
                    from: *from_reaction,
                    to: *to_reaction,
                });
            }
            None => rows.push(Evolution::ReactionChange {
                key: key.clone(),
                from: 0.0,
                to: *to_reaction,
            }),
            _ => {}
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    /// M20.14: indices advance A → B → C and freeze their hash.
    #[test]
    fn indices_freeze_model_hash() {
        let mut ledger = RevisionLedger::initial("hash-a", "L. Martin", "2026-11-01");
        assert_eq!(ledger.next_indice(), "B");
        let indice = ledger.create_index("hash-b", "L. Martin", "2026-11-20", "Chargement majoré");
        assert_eq!(indice, "B");
        assert_eq!(ledger.hash_of("A"), Some("hash-a"));
        assert_eq!(ledger.hash_of("B"), Some("hash-b"));
        // Z → AA wrap.
        ledger.indices.push(RevisionIndex {
            indice: "Z".to_owned(),
            model_hash: "hash-z".to_owned(),
            author: String::new(),
            date: String::new(),
            description: String::new(),
        });
        assert_eq!(ledger.next_indice(), "AA");
    }

    fn snapshot_a() -> NoteSnapshot {
        NoteSnapshot {
            inputs: BTreeMap::from([
                ("inputs/steel/fy".to_owned(), 235.0),
                ("inputs/load/qk".to_owned(), 3.0),
            ]),
            etas: BTreeMap::from([
                ("etas/member/1/flexion".to_owned(), 0.80),
                ("etas/member/2/shear".to_owned(), 0.50),
            ]),
            mass_kg: 1200.0,
            reactions: BTreeMap::from([("reactions/N1/ELU 1".to_owned(), 42.0e3)]),
        }
    }

    /// M20.15: five scripted modifications — the four above the 1 % η
    /// threshold list exactly, the +0.4 % η shift is excluded.
    #[test]
    fn five_scripted_modifications_list_exactly_those() {
        let mut to = snapshot_a();
        // 1. input fy changed.
        to.inputs.insert("inputs/steel/fy".to_owned(), 275.0);
        // 2. η flexion shifted +5 % (> 1 %).
        to.etas.insert("etas/member/1/flexion".to_owned(), 0.84);
        // 3. η shear shifted +0.4 % (< 1 %) — must NOT appear.
        to.etas.insert("etas/member/2/shear".to_owned(), 0.502);
        // 4. mass changed.
        to.mass_kg = 1245.0;
        // 5. reaction changed.
        to.reactions.insert("reactions/N1/ELU 1".to_owned(), 45.5e3);

        let rows = diff_snapshots(&snapshot_a(), &to);
        // Five scripted modifications → exactly the rows above the 1 %
        // threshold: the η shear shift (+0.4 %) is intentionally excluded.
        assert_eq!(
            rows.len(),
            4,
            "exactly the scripted rows above threshold: {rows:?}"
        );
        assert!(
            matches!(rows[0], Evolution::ChangedInput { ref key, from, to } if key == "inputs/steel/fy" && (from - 235.0).abs() < 1e-9 && (to - 275.0).abs() < 1e-9)
        );
        assert!(
            matches!(rows[1], Evolution::EtaShift { ref key, shift, .. } if key == "etas/member/1/flexion" && (shift - 0.05).abs() < 1e-9)
        );
        assert!(
            matches!(rows[2], Evolution::MassChange { from, to } if (from - 1200.0).abs() < 1e-9 && (to - 1245.0).abs() < 1e-9)
        );
        assert!(
            matches!(rows[3], Evolution::ReactionChange { ref key, .. } if key == "reactions/N1/ELU 1")
        );
        // Identical snapshots → zero rows.
        assert_eq!(diff_snapshots(&snapshot_a(), &snapshot_a()).len(), 0);
    }

    /// A new input / reaction appearing between indices is listed.
    #[test]
    fn newly_added_values_are_listed() {
        let mut to = snapshot_a();
        to.inputs.insert("inputs/wind/qp".to_owned(), 0.86);
        let rows = diff_snapshots(&snapshot_a(), &to);
        assert!(matches!(
            rows.as_slice(),
            [Evolution::ChangedInput { key, from, .. }] if key == "inputs/wind/qp" && *from == 0.0
        ));
    }
}
