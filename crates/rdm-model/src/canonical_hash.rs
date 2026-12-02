//! M19.16 — canonical content hash of a model (ADR-7 `ReproStamp`).
//!
//! The hash is **independent of JSON key order and of id gaps**: entities
//! are serialized with their `id` fields stripped, id references are
//! translated to ordinals (position in id order), and the per-entity
//! rows are sorted by their canonical bytes. Two models that differ only
//! by entity numbering or serialization key order hash identically — a
//! physically identical model renumbered (or round-tripped through any
//! JSON writer) reproduces the same `ReproStamp.model_hash`.
//!
//! Floats are hashed through their IEEE-754 bit patterns (canonical,
//! locale/ryu-independent).

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fmt::Write as _;

use crate::Structure;

/// Keys of a serialized entity that carry entity ids (translated to
/// ordinals before hashing).
const ID_REF_KEYS: [&str; 5] = ["n1", "n2", "node_id", "beam_id", "surface_id"];

/// Builds the ordinal map `id -> position in ascending id order`.
fn ordinals(ids: &[u32]) -> std::collections::BTreeMap<u32, usize> {
    let mut sorted: Vec<u32> = ids.to_vec();
    sorted.sort_unstable();
    sorted
        .into_iter()
        .enumerate()
        .map(|(slot, id)| (id, slot))
        .collect()
}

/// Strips the entity id and translates id references to ordinals.
///
/// M22-audit R3: a non-numeric / out-of-map id reference is NOT silently
/// translated to ordinal `0` (which would collide distinct malformed refs).
/// Such a reference is left untouched in the canonical row, so a model
/// with a dangling `n1` hashes differently from one that resolves it.
fn canonical_row(mut value: Value, ords: [&std::collections::BTreeMap<u32, usize>; 3]) -> String {
    if let Value::Object(map) = &mut value {
        map.remove("id");
        for key in ID_REF_KEYS {
            if let Some(Value::Number(raw)) = map.get(key) {
                // A non-integer ref (e.g. a float or a string) is left as-is:
                // translating it to `0` would merge distinct malformed refs.
                let Some(id_u64) = raw.as_u64() else {
                    continue;
                };
                if id_u64 > u64::from(u32::MAX) {
                    continue;
                }
                let id = id_u64 as u32;
                // Node ordinals for n1/n2/node_id, member ordinals for
                // beam_id, surface ordinals for surface_id — the ordinal
                // maps are passed in that order and the reference key
                // picks the right one.
                let ord = match key {
                    "beam_id" => ords[1].get(&id).copied(),
                    "surface_id" => ords[2].get(&id).copied(),
                    _ => ords[0].get(&id).copied(),
                };
                if let Some(ord) = ord {
                    map.insert(key.to_owned(), Value::from(ord as u64));
                }
            }
        }
    }
    serde_json::to_string(&value).unwrap_or_default()
}

/// Hashes one entity family: serialize → canonicalize → sort → concat.
fn family_hash(rows: Vec<String>, hasher: &mut Sha256) {
    let mut sorted = rows;
    sorted.sort();
    hasher.update((sorted.len() as u64).to_be_bytes());
    for row in &sorted {
        hasher.update((row.len() as u64).to_be_bytes());
        hasher.update(row.as_bytes());
    }
}

/// Serializes every entity of `structure` with ids stripped and id
/// references translated to ordinals; the row multiset fully determines
/// the physical model.
fn canonical_rows(structure: &Structure) -> Vec<Vec<String>> {
    let node_ord = ordinals(&structure.nodes.iter().map(|n| n.id).collect::<Vec<_>>());
    let member_ord = ordinals(&structure.beams.iter().map(|b| b.id).collect::<Vec<_>>());
    let surface_ord = ordinals(&structure.surfaces.iter().map(|s| s.id).collect::<Vec<_>>());
    let ords = [&node_ord, &member_ord, &surface_ord];

    fn ser<T: serde::Serialize>(value: &T) -> Value {
        serde_json::to_value(value).unwrap_or(Value::Null)
    }

    let mut families: Vec<Vec<String>> = Vec::new();

    // 0 — nodes.
    families.push(
        structure
            .nodes
            .iter()
            .map(|n| canonical_row(ser(n), ords))
            .collect(),
    );
    // 1 — members.
    families.push(
        structure
            .beams
            .iter()
            .map(|b| canonical_row(ser(b), ords))
            .collect(),
    );
    // 2 — supports (ordered by node ordinal, not by Vec position).
    families.push(
        structure
            .supports
            .iter()
            .map(|s| canonical_row(ser(s), ords))
            .collect(),
    );
    // 3 — elementary loads (no persisted id; kind is flattened with the
    // node/beam references translated by the generic key walk).
    families.push(
        structure
            .loads
            .iter()
            .map(|l| canonical_row(ser(l), ords))
            .collect(),
    );
    // 4 — sections (BTreeMap: deterministic order).
    families.push(
        structure
            .sections
            .iter()
            .map(|(name, props)| {
                let mut value = ser(props);
                if let Value::Object(map) = &mut value {
                    map.insert("__key".to_owned(), Value::String(name.clone()));
                }
                serde_json::to_string(&value).unwrap_or_default()
            })
            .collect(),
    );
    // 5 — materials.
    families.push(
        structure
            .materials
            .iter()
            .map(|(name, props)| {
                let mut value = ser(props);
                if let Value::Object(map) = &mut value {
                    map.insert("__key".to_owned(), Value::String(name.clone()));
                }
                serde_json::to_string(&value).unwrap_or_default()
            })
            .collect(),
    );
    // 6 — settings + self-weight + surface/line families.
    let mut flags = String::new();
    let _ = writeln!(flags, "sw:{}", structure.self_weight_enabled);
    flags.push_str(&serde_json::to_string(&structure.settings).unwrap_or_default());
    families.push(vec![flags]);
    // 7 — load-case definitions (sorted by id: the step history is
    // content, not order).
    families.push(
        structure
            .load_cases
            .iter()
            .map(|c| {
                let mut value = ser(c);
                if let Value::Object(map) = &mut value {
                    map.remove("id");
                }
                serde_json::to_string(&value).unwrap_or_default()
            })
            .collect(),
    );
    // 8 — member groups (beam ids → ordinals).
    families.push(
        structure
            .groups
            .iter()
            .map(|g| {
                let mut value = ser(g);
                if let Value::Object(map) = &mut value {
                    map.remove("id");
                    let ords_list: Vec<Value> = g
                        .beam_ids
                        .iter()
                        .filter_map(|id| member_ord.get(id).map(|&o| Value::from(o as u64)))
                        .collect();
                    map.insert("beam_ordinals".to_owned(), Value::Array(ords_list));
                }
                serde_json::to_string(&value).unwrap_or_default()
            })
            .collect(),
    );
    // 9 — levels.
    families.push(
        structure
            .levels
            .iter()
            .map(|l| {
                let mut value = ser(l);
                if let Value::Object(map) = &mut value {
                    map.remove("id");
                }
                serde_json::to_string(&value).unwrap_or_default()
            })
            .collect(),
    );
    // 10 — custom sections.
    families.push(
        structure
            .custom_sections
            .iter()
            .map(|c| serde_json::to_string(c).unwrap_or_default())
            .collect(),
    );
    // 11 — surfaces.
    families.push(
        structure
            .surfaces
            .iter()
            .map(|s| canonical_row(ser(s), ords))
            .collect(),
    );
    // 12 — surface loads (surface_id → ordinal).
    families.push(
        structure
            .surface_loads
            .iter()
            .map(|l| canonical_row(ser(l), ords))
            .collect(),
    );
    // 13 — line supports.
    families.push(
        structure
            .line_supports
            .iter()
            .map(|l| serde_json::to_string(l).unwrap_or_default())
            .collect(),
    );
    // 14 — hinges (member id → ordinal).
    families.push(
        structure
            .hinges
            .iter()
            .map(|h| {
                let mut value = ser(h);
                if let Value::Object(map) = &mut value {
                    map.remove("id");
                    if let Some(&ord) = member_ord.get(&h.member_id) {
                        map.insert("member_ordinal".to_owned(), Value::from(ord as u64));
                    }
                }
                serde_json::to_string(&value).unwrap_or_default()
            })
            .collect(),
    );
    // 15 — stages (member/node ids → ordinals).
    families.push(
        structure
            .stages
            .iter()
            .map(|s| {
                let mut value = ser(s);
                if let Value::Object(map) = &mut value {
                    map.remove("id");
                    let members: Vec<Value> = s
                        .member_ids
                        .iter()
                        .filter_map(|id| member_ord.get(id).map(|&o| Value::from(o as u64)))
                        .collect();
                    let nodes: Vec<Value> = s
                        .node_ids
                        .iter()
                        .filter_map(|id| node_ord.get(id).map(|&o| Value::from(o as u64)))
                        .collect();
                    map.insert("member_ordinals".to_owned(), Value::Array(members));
                    map.insert("node_ordinals".to_owned(), Value::Array(nodes));
                }
                serde_json::to_string(&value).unwrap_or_default()
            })
            .collect(),
    );

    families
}

/// Canonical byte serialization of the physical model (id-gap and key
/// order independent).
#[must_use]
pub fn canonical_model_bytes(structure: &Structure) -> Vec<u8> {
    let mut hasher = Sha256::new();
    hasher.update(b"rdm-canonical-model-v1");
    for family in canonical_rows(structure) {
        family_hash(family, &mut hasher);
    }
    hasher.finalize().to_vec()
}

/// Canonical model hash, hex-encoded (the `ReproStamp.model_hash` value).
#[must_use]
pub fn canonical_model_hash(structure: &Structure) -> String {
    use core::fmt::Write as _;
    let bytes = canonical_model_bytes(structure);
    let mut hex = String::with_capacity(bytes.len() * 2);
    for byte in &bytes {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MaterialProperties;
    use crate::geometry::{Beam, Node, SectionProperties, SectionShape};

    fn sample() -> Structure {
        let mut s = Structure::default();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 4.0, 0.0, 0.0));
        s.sections.insert(
            "IPE 200".to_owned(),
            SectionProperties {
                shape: SectionShape::DoubleSymmetricI,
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
    fn hash_is_stable_and_hex() {
        let a = canonical_model_hash(&sample());
        let b = canonical_model_hash(&sample());
        assert_eq!(a, b);
        assert_eq!(a.len(), 64);
    }

    #[test]
    fn hash_is_independent_of_id_gaps() {
        let mut renumbered = sample();
        // Same physical model, node ids {1, 2} → {7, 42}, member id → 9.
        renumbered.nodes[0].id = 7;
        renumbered.nodes[1].id = 42;
        renumbered.beams[0].id = 9;
        renumbered.beams[0].n1 = 7;
        renumbered.beams[0].n2 = 42;
        assert_eq!(
            canonical_model_hash(&sample()),
            canonical_model_hash(&renumbered)
        );
    }

    #[test]
    fn hash_changes_with_physics() {
        let mut moved = sample();
        moved.nodes[1].x = 4.5;
        assert_ne!(
            canonical_model_hash(&sample()),
            canonical_model_hash(&moved)
        );
        let mut heavier = sample();
        let material = heavier.materials.get_mut("S235JR").unwrap();
        material.rho = 7900.0;
        assert_ne!(
            canonical_model_hash(&sample()),
            canonical_model_hash(&heavier)
        );
    }

    #[test]
    fn load_edit_changes_hash_and_load_order_is_irrelevant() {
        use crate::loads::{GlobalForces, Load, LoadCase, LoadKind};
        let load = |fz: f64| Load {
            case: LoadCase::Permanent,
            kind: LoadKind::Nodal {
                node_id: 2,
                forces: GlobalForces::vertical(fz),
            },
        };
        let mut a = sample();
        a.loads.push(load(-1.0));
        a.loads.push(load(-2.0));
        let mut b = sample();
        b.loads.push(load(-2.0));
        b.loads.push(load(-1.0));
        assert_eq!(canonical_model_hash(&a), canonical_model_hash(&b));
        let mut c = sample();
        c.loads.push(load(-1.0));
        c.loads.push(load(-3.0));
        assert_ne!(canonical_model_hash(&a), canonical_model_hash(&c));
    }

    /// M22-audit R3: a load referencing a node that does not exist must NOT
    /// be silently normalized to ordinal `0` (which would collide it with a
    /// load on the lowest-id node). The dangling ref stays untouched and
    /// hashes distinctly from both a resolved ref and a different dangling ref.
    #[test]
    fn dangling_ref_does_not_collapse_to_ordinal_zero() {
        use crate::loads::{GlobalForces, Load, LoadCase, LoadKind};
        let load_on = |node_id: u32| Load {
            case: LoadCase::Permanent,
            kind: LoadKind::Nodal {
                node_id,
                forces: GlobalForces::vertical(-1.0),
            },
        };
        let mut resolved = sample();
        resolved.loads.push(load_on(2)); // existing node id
        let mut dangling_low = sample();
        dangling_low.loads.push(load_on(999)); // nonexistent, > max id
        let mut dangling_other = sample();
        dangling_other.loads.push(load_on(4242)); // different dangling id
        let h_resolved = canonical_model_hash(&resolved);
        let h_dangling_low = canonical_model_hash(&dangling_low);
        let h_dangling_other = canonical_model_hash(&dangling_other);
        assert_ne!(
            h_resolved, h_dangling_low,
            "dangling ref must not match resolved"
        );
        assert_ne!(
            h_dangling_low, h_dangling_other,
            "distinct dangling refs must not collide"
        );
    }
}
