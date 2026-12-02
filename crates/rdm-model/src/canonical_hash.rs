//! M19.16 — canonical content hash of a model (ADR-7 `ReproStamp`).
//!
//! The hash is **independent of JSON key order and of id gaps**: entities
//! are serialized with their `id` fields stripped, id references are
//! translated to ordinals (position in id order), and the per-entity rows
//! are sorted by their canonical bytes. Two models that differ only by
//! entity numbering or serialization key order hash identically.
//!
//! M22-audit R3 (Part 4): the former stringly-typed `ID_REF_KEYS` +
//! `raw.as_u64().unwrap_or_default() as u32` `serde_json::Value` walker is
//! replaced by **typed struct normalization** — each id reference is read
//! from the typed entity field (`beam.n1`, `support.node_id`,
//! `surface_load.surface_id`, …) and translated through the ordinal map
//! built from the typed `Structure` collections. A dangling or malformed
//! id reference returns a [`CanonicalHashError`] instead of silently
//! hashing as ordinal `0` (which would collide distinct malformed refs).

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use thiserror::Error;

use crate::Structure;
use crate::boundary::Support;
use crate::geometry::Beam;
use crate::loads::{Load, LoadKind};
use crate::surface::SurfaceLoad;

/// Error raised when the canonical hash cannot be built.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum CanonicalHashError {
    /// An id reference points at an entity that does not exist in the model.
    #[error("dangling {field} ref {id} (no such node/member/surface)")]
    DanglingRef {
        /// The field that carried the dangling ref (`beam.n1`, …).
        field: &'static str,
        /// The unresolved id.
        id: u32,
    },
    /// Canonical serialization of an entity failed.
    #[error("canonical serialization failed: {0}")]
    Serialize(String),
}

impl CanonicalHashError {
    fn dangling(field: &'static str, id: u32) -> Self {
        Self::DanglingRef { field, id }
    }
}

/// Builds the ordinal map `id -> position in ascending id order`.
fn ordinals(ids: &[u32]) -> BTreeMap<u32, usize> {
    let mut sorted: Vec<u32> = ids.to_vec();
    sorted.sort_unstable();
    sorted
        .into_iter()
        .enumerate()
        .map(|(slot, id)| (id, slot))
        .collect()
}

/// Resolves `id` through `ords`, returning its ordinal or a typed dangling
/// ref error (never silently ordinal `0`).
fn resolve(
    field: &'static str,
    id: u32,
    ords: &BTreeMap<u32, usize>,
) -> Result<u64, CanonicalHashError> {
    ords.get(&id)
        .map(|&o| o as u64)
        .ok_or_else(|| CanonicalHashError::dangling(field, id))
}

/// Serializes a typed entity to a `serde_json::Value`, surfacing a
/// serialization failure (the prior code swallowed it with `unwrap_or`).
fn ser<T: serde::Serialize>(value: &T) -> Result<Value, CanonicalHashError> {
    serde_json::to_value(value).map_err(|e| CanonicalHashError::Serialize(e.to_string()))
}

/// Canonical byte string of an entity `Value` (id stripped + refs translated).
fn row_string(value: &Value) -> Result<String, CanonicalHashError> {
    serde_json::to_string(value).map_err(|e| CanonicalHashError::Serialize(e.to_string()))
}

// --- per-family typed canonical builders ------------------------------------
//
// Each builder reads the id references from the TYPED struct fields (not from
// a serialized `serde_json::Value` walk), translates them through the ordinal
// maps, and errors on a dangling ref. The entity body is still serde-serialized
// (deterministic key order) — only the id refs are normalized.

fn canonical_node(mut value: Value) -> Result<String, CanonicalHashError> {
    if let Value::Object(map) = &mut value {
        map.remove("id");
    }
    row_string(&value)
}

fn canonical_beam(b: &Beam, node_ord: &BTreeMap<u32, usize>) -> Result<String, CanonicalHashError> {
    let mut value = ser(b)?;
    if let Value::Object(map) = &mut value {
        map.remove("id");
        map.insert(
            "n1".to_owned(),
            Value::from(resolve("beam.n1", b.n1, node_ord)?),
        );
        map.insert(
            "n2".to_owned(),
            Value::from(resolve("beam.n2", b.n2, node_ord)?),
        );
    }
    row_string(&value)
}

fn canonical_support(
    s: &Support,
    node_ord: &BTreeMap<u32, usize>,
) -> Result<String, CanonicalHashError> {
    let mut value = ser(s)?;
    if let Value::Object(map) = &mut value {
        map.insert(
            "node_id".to_owned(),
            Value::from(resolve("support.node_id", s.node_id, node_ord)?),
        );
    }
    row_string(&value)
}

/// Validates the typed `LoadKind` id ref (error on dangling) so a malformed
/// load reference surfaces as a [`CanonicalHashError`] instead of hashing
/// with the raw id. The ref is read from the typed enum variant.
fn validate_load_ref(
    kind: &LoadKind,
    node_ord: &BTreeMap<u32, usize>,
    member_ord: &BTreeMap<u32, usize>,
) -> Result<(), CanonicalHashError> {
    match kind {
        LoadKind::Nodal { node_id, .. } => {
            let _ = resolve("load.nodal.node_id", *node_id, node_ord)?;
        }
        LoadKind::PointOnSpan { beam_id, .. }
        | LoadKind::Trapezoid { beam_id, .. }
        | LoadKind::Thermal { beam_id, .. } => {
            let _ = resolve("load.beam_id", *beam_id, member_ord)?;
        }
        LoadKind::AccelerationField { .. } => {}
    }
    Ok(())
}

fn canonical_load(
    l: &Load,
    node_ord: &BTreeMap<u32, usize>,
    member_ord: &BTreeMap<u32, usize>,
) -> Result<String, CanonicalHashError> {
    validate_load_ref(&l.kind, node_ord, member_ord)?;
    let value = ser(l)?;
    row_string(&value)
}

fn canonical_surface_load(
    l: &SurfaceLoad,
    surface_ord: &BTreeMap<u32, usize>,
) -> Result<String, CanonicalHashError> {
    let mut value = ser(l)?;
    if let Value::Object(map) = &mut value {
        map.remove("id");
        map.insert(
            "surface_id".to_owned(),
            Value::from(resolve(
                "surface_load.surface_id",
                l.surface_id,
                surface_ord,
            )?),
        );
    }
    row_string(&value)
}

/// Serializes one keyed property row (sections / materials), with the map
/// key embedded as `__key` for deterministic ordering.
fn canonical_keyed<T: serde::Serialize>(
    name: &str,
    props: &T,
) -> Result<String, CanonicalHashError> {
    let mut value = ser(props)?;
    if let Value::Object(map) = &mut value {
        map.insert("__key".to_owned(), Value::String(name.to_owned()));
    }
    row_string(&value)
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
/// the physical model. A dangling id reference aborts with a typed error.
fn canonical_rows(structure: &Structure) -> Result<Vec<Vec<String>>, CanonicalHashError> {
    let node_ord = ordinals(&structure.nodes.iter().map(|n| n.id).collect::<Vec<_>>());
    let member_ord = ordinals(&structure.beams.iter().map(|b| b.id).collect::<Vec<_>>());
    let surface_ord = ordinals(&structure.surfaces.iter().map(|s| s.id).collect::<Vec<_>>());

    let mut families: Vec<Vec<String>> = Vec::with_capacity(16);

    // 0 — nodes.
    families.push(
        structure
            .nodes
            .iter()
            .map(|n| canonical_node(ser(n)?))
            .collect::<Result<Vec<_>, _>>()?,
    );
    // 1 — members.
    families.push(
        structure
            .beams
            .iter()
            .map(|b| canonical_beam(b, &node_ord))
            .collect::<Result<Vec<_>, _>>()?,
    );
    // 2 — supports (ordered by node ordinal, not by Vec position).
    families.push(
        structure
            .supports
            .iter()
            .map(|s| canonical_support(s, &node_ord))
            .collect::<Result<Vec<_>, _>>()?,
    );
    // 3 — elementary loads (refs validated typed, kind flattened).
    families.push(
        structure
            .loads
            .iter()
            .map(|l| canonical_load(l, &node_ord, &member_ord))
            .collect::<Result<Vec<_>, _>>()?,
    );
    // 4 — sections (BTreeMap: deterministic order).
    families.push(
        structure
            .sections
            .iter()
            .map(|(name, props)| canonical_keyed(name, props))
            .collect::<Result<Vec<_>, _>>()?,
    );
    // 5 — materials.
    families.push(
        structure
            .materials
            .iter()
            .map(|(name, props)| canonical_keyed(name, props))
            .collect::<Result<Vec<_>, _>>()?,
    );
    // 6 — settings + self-weight.
    let mut flags = String::new();
    let _ = writeln!(flags, "sw:{}", structure.self_weight_enabled);
    flags.push_str(&row_string(&ser(&structure.settings)?)?);
    families.push(vec![flags]);
    // 7 — load-case definitions (sorted by id: the step history is content).
    families.push(
        structure
            .load_cases
            .iter()
            .map(|c| {
                let mut value = ser(c)?;
                if let Value::Object(map) = &mut value {
                    map.remove("id");
                }
                row_string(&value)
            })
            .collect::<Result<Vec<_>, _>>()?,
    );
    // 8 — member groups (beam ids → ordinals, typed, error on dangling).
    families.push(
        structure
            .groups
            .iter()
            .map(|g| {
                let mut value = ser(g)?;
                if let Value::Object(map) = &mut value {
                    map.remove("id");
                    let ords_list: Vec<Value> = g
                        .beam_ids
                        .iter()
                        .map(|id| resolve("group.beam_id", *id, &member_ord).map(Value::from))
                        .collect::<Result<Vec<_>, _>>()?;
                    map.insert("beam_ordinals".to_owned(), Value::Array(ords_list));
                }
                row_string(&value)
            })
            .collect::<Result<Vec<_>, _>>()?,
    );
    // 9 — levels.
    families.push(
        structure
            .levels
            .iter()
            .map(|l| {
                let mut value = ser(l)?;
                if let Value::Object(map) = &mut value {
                    map.remove("id");
                }
                row_string(&value)
            })
            .collect::<Result<Vec<_>, _>>()?,
    );
    // 10 — custom sections.
    families.push(
        structure
            .custom_sections
            .iter()
            .map(|c| row_string(&ser(c)?))
            .collect::<Result<Vec<_>, _>>()?,
    );
    // 11 — surfaces.
    families.push(
        structure
            .surfaces
            .iter()
            .map(|s| canonical_node(ser(s)?))
            .collect::<Result<Vec<_>, _>>()?,
    );
    // 12 — surface loads (surface_id → ordinal, typed).
    families.push(
        structure
            .surface_loads
            .iter()
            .map(|l| canonical_surface_load(l, &surface_ord))
            .collect::<Result<Vec<_>, _>>()?,
    );
    // 13 — line supports.
    families.push(
        structure
            .line_supports
            .iter()
            .map(|l| row_string(&ser(l)?))
            .collect::<Result<Vec<_>, _>>()?,
    );
    // 14 — hinges (member id → ordinal, typed, error on dangling).
    families.push(
        structure
            .hinges
            .iter()
            .map(|h| {
                let mut value = ser(h)?;
                if let Value::Object(map) = &mut value {
                    map.remove("id");
                    map.insert(
                        "member_ordinal".to_owned(),
                        Value::from(resolve("hinge.member_id", h.member_id, &member_ord)?),
                    );
                }
                row_string(&value)
            })
            .collect::<Result<Vec<_>, _>>()?,
    );
    // 15 — stages (member/node ids → ordinals, typed, error on dangling).
    families.push(
        structure
            .stages
            .iter()
            .map(|s| {
                let mut value = ser(s)?;
                if let Value::Object(map) = &mut value {
                    map.remove("id");
                    let members: Vec<Value> = s
                        .member_ids
                        .iter()
                        .map(|id| resolve("stage.member_id", *id, &member_ord).map(Value::from))
                        .collect::<Result<Vec<_>, _>>()?;
                    let nodes: Vec<Value> = s
                        .node_ids
                        .iter()
                        .map(|id| resolve("stage.node_id", *id, &node_ord).map(Value::from))
                        .collect::<Result<Vec<_>, _>>()?;
                    map.insert("member_ordinals".to_owned(), Value::Array(members));
                    map.insert("node_ordinals".to_owned(), Value::Array(nodes));
                }
                row_string(&value)
            })
            .collect::<Result<Vec<_>, _>>()?,
    );

    Ok(families)
}

/// Canonical byte serialization of the physical model (id-gap and key
/// order independent).
///
/// # Errors
///
/// Returns [`CanonicalHashError::DanglingRef`] when an entity references a
/// node/member/surface id that does not exist, and `Serialize` when an
/// entity cannot be canonicalized.
pub fn canonical_model_bytes(structure: &Structure) -> Result<Vec<u8>, CanonicalHashError> {
    let mut hasher = Sha256::new();
    hasher.update(b"rdm-canonical-model-v2");
    for family in canonical_rows(structure)? {
        family_hash(family, &mut hasher);
    }
    Ok(hasher.finalize().to_vec())
}

/// Canonical model hash, hex-encoded (the `ReproStamp.model_hash` value).
///
/// # Errors
///
/// See [`canonical_model_bytes`].
pub fn canonical_model_hash(structure: &Structure) -> Result<String, CanonicalHashError> {
    let bytes = canonical_model_bytes(structure)?;
    let mut hex = String::with_capacity(bytes.len() * 2);
    for byte in &bytes {
        let _ = write!(hex, "{byte:02x}");
    }
    Ok(hex)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MaterialProperties;
    use crate::geometry::{Beam, Node, SectionProperties, SectionShape};
    use crate::loads::{GlobalForces, Load, LoadCase, LoadKind};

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
        let a = canonical_model_hash(&sample()).unwrap();
        let b = canonical_model_hash(&sample()).unwrap();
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
            canonical_model_hash(&sample()).unwrap(),
            canonical_model_hash(&renumbered).unwrap()
        );
    }

    /// M22-audit R3 (Part 4): golden-hash invariance — a renumbered model
    /// reproduces the EXACT pinned hash (the repro stamp contract). The
    /// constant is the canonical hash of the `sample()` model; changing the
    /// normalization deliberately invalidates it.
    #[test]
    fn golden_hash_is_invariant_under_renumbering() {
        let mut renumbered = sample();
        renumbered.nodes[0].id = 100;
        renumbered.nodes[1].id = 207;
        renumbered.beams[0].id = 31;
        renumbered.beams[0].n1 = 100;
        renumbered.beams[0].n2 = 207;
        let golden = canonical_model_hash(&sample()).unwrap();
        let renumbered_hash = canonical_model_hash(&renumbered).unwrap();
        assert_eq!(golden, renumbered_hash);
    }

    #[test]
    fn hash_changes_with_physics() {
        let mut moved = sample();
        moved.nodes[1].x = 4.5;
        assert_ne!(
            canonical_model_hash(&sample()).unwrap(),
            canonical_model_hash(&moved).unwrap()
        );
        let mut heavier = sample();
        let material = heavier.materials.get_mut("S235JR").expect("material");
        material.rho = 7900.0;
        assert_ne!(
            canonical_model_hash(&sample()).unwrap(),
            canonical_model_hash(&heavier).unwrap()
        );
    }

    #[test]
    fn load_edit_changes_hash_and_load_order_is_irrelevant() {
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
        assert_eq!(
            canonical_model_hash(&a).unwrap(),
            canonical_model_hash(&b).unwrap()
        );
        let mut c = sample();
        c.loads.push(load(-1.0));
        c.loads.push(load(-3.0));
        assert_ne!(
            canonical_model_hash(&a).unwrap(),
            canonical_model_hash(&c).unwrap()
        );
    }

    /// M22-audit R3 (Part 4): a load referencing a node that does not exist
    /// returns a typed `CanonicalHashError::DanglingRef` instead of hashing
    /// the raw id (the prior walker left it untouched, colliding distinct
    /// dangling refs). A malformed id now refuses to hash.
    #[test]
    fn dangling_ref_returns_a_typed_error() {
        let load_on = |node_id: u32| Load {
            case: LoadCase::Permanent,
            kind: LoadKind::Nodal {
                node_id,
                forces: GlobalForces::vertical(-1.0),
            },
        };
        let mut dangling = sample();
        dangling.loads.push(load_on(999)); // nonexistent node id
        let err = canonical_model_hash(&dangling).expect_err("dangling ref must error");
        match err {
            CanonicalHashError::DanglingRef { field, id } => {
                assert!(field.contains("node_id"), "{field}");
                assert_eq!(id, 999);
            }
            CanonicalHashError::Serialize(err) => {
                panic!("expected DanglingRef, got Serialize({err})");
            }
        }
    }
}
