//! Calculation Graph IR (M20.01) — every number displayed in a BET-grade
//! note de calcul resolves to a node of this graph: an [`Node::Input`]
//! (a model / pack datum), an [`Node::Formula`] (one AST, rendered as
//! MathML in the UI, OMML in `.docx` and text in PDF), a [`Node::Clause`]
//! (normative reference), a [`Node::Value`] (an intermediate quantity with
//! its unit) or a [`Node::Check`] (η against a limit).
//!
//! Ids are **content-addressed**: `sha256(kind ‖ key ‖ payload)` truncated
//! to 32 hex chars, so a rebuild of the same calculation produces the very
//! same ids across runs, processes and machines (golden tests pin this).
//! The graph is serde round-trip stable and deterministic (BTreeMap
//! ordering, no wall-clock, no random).
//!
//! The [`adapter`] module keeps the pre-M20 [`LegacyTraceNode`] trees
//! (the v1.7.0 `CalcTrace`) building into the graph without breaking any
//! consumer or snapshot (M20.02).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub mod adapter;
pub mod math;

pub use math::Math;

/// Opaque content-addressed node id (32 lowercase hex chars).
pub type TraceId = String;

/// Where a normative datum comes from: the standards pack, its version and
/// (when known) its content hash. `draft` marks a pack / annex still in
/// brouillon state — notes must highlight it (M20.22).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceRef {
    /// Pack id (`EN 1993-1-1`, `EN 1990`, `NF EN 1991-1-3/NA`, ...).
    pub pack: String,
    /// Pack edition / version string (`2005`, `NA 2014`, `v2.8.0-data`).
    pub version: String,
    /// National annex or sub-part qualifier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub annex: Option<String>,
    /// SHA-256 of the pack content when the app can compute it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
    /// Draft / non-normative flag (highlighted in the standards chapter).
    #[serde(default)]
    pub draft: bool,
}

impl SourceRef {
    /// Builds a source reference for a stable, non-draft pack.
    #[must_use]
    pub fn stable(pack: &str, version: &str) -> Self {
        Self {
            pack: pack.to_owned(),
            version: version.to_owned(),
            annex: None,
            hash: None,
            draft: false,
        }
    }

    /// Builds a draft source reference (brouillon highlight).
    #[must_use]
    pub fn draft(pack: &str, version: &str) -> Self {
        Self {
            draft: true,
            ..Self::stable(pack, version)
        }
    }
}

/// Kinds of nodes the graph holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Node {
    /// A datum taken as-is from the model or a pack (E, fy, qk, γ…).
    Input {
        id: TraceId,
        key: String,
        label: String,
        value: f64,
        unit: String,
        source: SourceRef,
    },
    /// An intermediate computed quantity (η partial, αcr, Lcr…).
    Value {
        id: TraceId,
        key: String,
        label: String,
        value: f64,
        unit: String,
        /// The formula that produced it, when known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        origin: Option<TraceId>,
    },
    /// One evaluation step: formula (LaTeX + shared AST) with substituted
    /// numbers, producing a [`Node::Value`].
    Formula {
        id: TraceId,
        key: String,
        latex: String,
        /// Shared AST rendered identically as MathML / OMML / text (M20.11).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ast: Option<Math>,
        substituted: String,
        /// The [`Node::Value`] holding the result.
        result: TraceId,
        /// Operand nodes (inputs / values) the formula reads.
        #[serde(default)]
        operands: Vec<TraceId>,
        /// The governing [`Node::Clause`].
        #[serde(default, skip_serializing_if = "Option::is_none")]
        clause: Option<TraceId>,
    },
    /// A normative clause reference.
    Clause {
        id: TraceId,
        reference: String,
        title: String,
        source: SourceRef,
    },
    /// A verification: utilization η against a limit (η ≤ 1,0).
    Check {
        id: TraceId,
        key: String,
        label: String,
        eta: f64,
        limit: f64,
        unit: String,
        /// `eta <= limit + 1e-6` (the legacy epsilon).
        passed: bool,
        /// The formula producing η.
        formula: TraceId,
        /// The governing clause.
        clause: TraceId,
    },
}

impl Node {
    /// The node's content-addressed id.
    #[must_use]
    pub fn id(&self) -> &TraceId {
        match self {
            Node::Input { id, .. }
            | Node::Value { id, .. }
            | Node::Formula { id, .. }
            | Node::Clause { id, .. }
            | Node::Check { id, .. } => id,
        }
    }

    /// The node's stable dedup key (the caller's qualified path).
    #[must_use]
    pub fn key(&self) -> Option<&str> {
        match self {
            Node::Input { key, .. } | Node::Value { key, .. } | Node::Check { key, .. } => {
                Some(key)
            }
            Node::Formula { key, .. } => Some(key),
            Node::Clause { .. } => None,
        }
    }

    /// The η of a check node (None for other kinds).
    #[must_use]
    pub fn eta(&self) -> Option<f64> {
        match self {
            Node::Check { eta, .. } => Some(*eta),
            _ => None,
        }
    }
}

/// Graph metadata: pinned to the model, never to the wall clock, so two
/// runs on the same model produce byte-identical graphs.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct GraphMeta {
    /// Canonical SHA-256 model fingerprint (ADR-7).
    pub model_hash: String,
    /// `ReproStamp { solver_version, pack_hashes, model_hash }` compact
    /// rendering stamped into notes (M19.16 / M20.30).
    pub stamp: String,
}

/// The whole calculation graph of one note / scope.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Graph {
    /// Node registry keyed by id (BTreeMap → deterministic JSON order).
    pub nodes: BTreeMap<TraceId, Node>,
    /// Root ids in presentation order (one check per member / chapter).
    pub roots: Vec<TraceId>,
    /// Model binding.
    pub meta: GraphMeta,
}

impl Graph {
    /// Resolves a node by id.
    #[must_use]
    pub fn get(&self, id: &TraceId) -> Option<&Node> {
        self.nodes.get(id)
    }

    /// Collects the transitive closure of a root (depth-first, children
    /// first), used by the "Why?" drawer and the trace annex (M20.10/23).
    #[must_use]
    pub fn ancestors_of(&self, id: &TraceId) -> Vec<TraceId> {
        let mut seen = Vec::new();
        self.walk(id, &mut seen);
        seen
    }

    fn walk(&self, id: &TraceId, seen: &mut Vec<TraceId>) {
        if seen.contains(id) {
            return;
        }
        seen.push(id.clone());
        let mut linked: Vec<TraceId> = Vec::new();
        match self.nodes.get(id) {
            Some(Node::Value {
                origin: Some(o), ..
            }) => linked.push(o.clone()),
            Some(Node::Formula {
                result,
                operands,
                clause,
                ..
            }) => {
                linked.push(result.clone());
                linked.extend(operands.iter().cloned());
                if let Some(c) = clause {
                    linked.push(c.clone());
                }
            }
            Some(Node::Check {
                formula, clause, ..
            }) => {
                linked.push(formula.clone());
                linked.push(clause.clone());
            }
            _ => {}
        }
        for link in &linked {
            self.walk(link, seen);
        }
    }
}

/// Content-addressed id: `sha256(kind_tag ‖ key ‖ canonical payload)`
/// truncated to 32 hex chars. Stable across runs, processes and machines.
#[must_use]
pub fn deterministic_id(kind_tag: &str, key: &str, payload: &impl Serialize) -> TraceId {
    let payload_json = serde_json::to_string(payload).unwrap_or_default();
    let mut hasher = Sha256::new();
    hasher.update(kind_tag.as_bytes());
    hasher.update([0]);
    hasher.update(key.as_bytes());
    hasher.update([0]);
    hasher.update(payload_json.as_bytes());
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(32);
    for byte in digest.iter().take(16) {
        use std::fmt::Write as _;
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

/// Incremental builder producing a [`Graph`] with content-addressed ids.
#[derive(Debug, Default)]
pub struct GraphBuilder {
    graph: Graph,
}

impl GraphBuilder {
    /// Starts a builder bound to a model hash / stamp.
    #[must_use]
    pub fn new(meta: GraphMeta) -> Self {
        Self {
            graph: Graph {
                nodes: BTreeMap::new(),
                roots: Vec::new(),
                meta,
            },
        }
    }

    /// Registers a node if its id is new (idempotent) and returns the id.
    fn insert(&mut self, node: Node) -> TraceId {
        let id = node.id().clone();
        self.graph.nodes.entry(id.clone()).or_insert(node);
        id
    }

    /// Adds an input datum.
    pub fn input(
        &mut self,
        key: &str,
        label: &str,
        value: f64,
        unit: &str,
        source: SourceRef,
    ) -> TraceId {
        let node = Node::Input {
            id: String::new(),
            key: key.to_owned(),
            label: label.to_owned(),
            value,
            unit: unit.to_owned(),
            source,
        };
        let id = deterministic_id("input", key, &node_payload(&node));
        self.insert(assign_id(node, id))
    }

    /// Adds an intermediate value.
    pub fn value(
        &mut self,
        key: &str,
        label: &str,
        value: f64,
        unit: &str,
        origin: Option<TraceId>,
    ) -> TraceId {
        let node = Node::Value {
            id: String::new(),
            key: key.to_owned(),
            label: label.to_owned(),
            value,
            unit: unit.to_owned(),
            origin,
        };
        let id = deterministic_id("value", key, &node_payload(&node));
        self.insert(assign_id(node, id))
    }

    /// Adds a formula step producing `result`.
    pub fn formula(
        &mut self,
        key: &str,
        latex: &str,
        ast: Option<Math>,
        substituted: &str,
        result: TraceId,
        operands: Vec<TraceId>,
        clause: Option<TraceId>,
    ) -> TraceId {
        let node = Node::Formula {
            id: String::new(),
            key: key.to_owned(),
            latex: latex.to_owned(),
            ast,
            substituted: substituted.to_owned(),
            result,
            operands,
            clause,
        };
        let id = deterministic_id("formula", key, &node_payload(&node));
        self.insert(assign_id(node, id))
    }

    /// Adds a normative clause.
    pub fn clause(&mut self, reference: &str, title: &str, source: SourceRef) -> TraceId {
        let node = Node::Clause {
            id: String::new(),
            reference: reference.to_owned(),
            title: title.to_owned(),
            source,
        };
        let id = deterministic_id("clause", reference, &node_payload(&node));
        self.insert(assign_id(node, id))
    }

    /// Adds a check (η vs limit) WITHOUT root registration (child steps).
    pub fn check(
        &mut self,
        key: &str,
        label: &str,
        eta: f64,
        limit: f64,
        unit: &str,
        formula: TraceId,
        clause: TraceId,
    ) -> TraceId {
        self.check_with_passed(
            key,
            label,
            eta,
            limit,
            unit,
            eta <= limit + 1.0e-6,
            formula,
            clause,
        )
    }

    /// Adds a check with an EXPLICIT verdict — the legacy `CalcTraceNode`
    /// carries its own `passed` semantics (the value is not always an η),
    /// which the adapter must preserve verbatim (M20.02).
    #[allow(clippy::needless_pass_by_value)]
    pub fn check_with_passed(
        &mut self,
        key: &str,
        label: &str,
        eta: f64,
        limit: f64,
        unit: &str,
        passed: bool,
        formula: TraceId,
        clause: TraceId,
    ) -> TraceId {
        let node = Node::Check {
            id: String::new(),
            key: key.to_owned(),
            label: label.to_owned(),
            eta,
            limit,
            unit: unit.to_owned(),
            passed,
            formula,
            clause: clause.clone(),
        };
        let id = deterministic_id("check", key, &node_payload(&node));
        self.insert(assign_id(node, id))
    }

    /// Adds a check (η vs limit) and registers it as a graph root.
    pub fn check_root(
        &mut self,
        key: &str,
        label: &str,
        eta: f64,
        limit: f64,
        unit: &str,
        formula: TraceId,
        clause: TraceId,
    ) -> TraceId {
        let id = self.check(key, label, eta, limit, unit, formula, clause);
        if !self.graph.roots.contains(&id) {
            self.graph.roots.push(id.clone());
        }
        id
    }

    /// Root-registered check with an explicit legacy verdict.
    pub fn check_root_with_passed(
        &mut self,
        key: &str,
        label: &str,
        eta: f64,
        limit: f64,
        unit: &str,
        passed: bool,
        formula: TraceId,
        clause: TraceId,
    ) -> TraceId {
        let id = self.check_with_passed(key, label, eta, limit, unit, passed, formula, clause);
        if !self.graph.roots.contains(&id) {
            self.graph.roots.push(id.clone());
        }
        id
    }

    /// Registers an existing node id as a root (adapter use).
    pub fn add_root(&mut self, id: TraceId) {
        if !self.graph.roots.contains(&id) {
            self.graph.roots.push(id);
        }
    }

    /// Finishes the builder, returning the deterministic graph.
    #[must_use]
    pub fn build(self) -> Graph {
        self.graph
    }
}

/// Serializes the node payload without the (empty) id — the id must derive
/// from the content only, never from itself.
fn node_payload(node: &Node) -> serde_json::Value {
    let mut value = serde_json::to_value(node).unwrap_or(serde_json::Value::Null);
    if let serde_json::Value::Object(map) = &mut value {
        map.remove("id");
    }
    value
}

/// Replaces the placeholder id by the computed one.
/// Builds a content-addressed [`Node::Clause`] outside a [`GraphBuilder`]
/// (used by the API to register draft-pack warnings into an existing graph).
#[must_use]
pub fn clause_node(reference: &str, title: &str, source: SourceRef) -> Node {
    let node = Node::Clause {
        id: String::new(),
        reference: reference.to_owned(),
        title: title.to_owned(),
        source,
    };
    let id = deterministic_id("clause", reference, &node_payload(&node));
    assign_id(node, id)
}

fn assign_id(mut node: Node, id: TraceId) -> Node {
    match &mut node {
        Node::Input { id: slot, .. }
        | Node::Value { id: slot, .. }
        | Node::Formula { id: slot, .. }
        | Node::Clause { id: slot, .. }
        | Node::Check { id: slot, .. } => *slot = id,
    }
    node
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;

    fn meta() -> GraphMeta {
        GraphMeta {
            model_hash: "deadbeef".to_owned(),
            stamp: "v3.1.0|deadbeef".to_owned(),
        }
    }

    /// M20.01: ids stable across runs and builder order.
    #[test]
    fn ids_are_deterministic_across_runs() {
        let build = || {
            let mut b = GraphBuilder::new(meta());
            let fy = b.input(
                "steel/fy",
                "Limite d'élasticité fy",
                235.0,
                "MPa",
                SourceRef::stable("EN 1993-1-1", "2005"),
            );
            let clause = b.clause(
                "EN 1993-1-1 §6.2.5 (6.5)",
                "Résistance en flexion",
                SourceRef::stable("EN 1993-1-1", "2005"),
            );
            let wel = b.value("member1/wel", "Wpl,y", 486.0e3, "mm³", None);
            let result = b.value("member1/mcryd", "Mc,Rd", 114.2e6, "N·mm", None);
            let formula = b.formula(
                "member1/mcryd-formula",
                "M_{c,Rd} = W_{pl,y} · f_y / γ_{M0}",
                Some(Math::div(
                    Math::mul(Math::sym("W_pl,y"), Math::sym("f_y")),
                    Math::sym("γ_M0"),
                )),
                "486,0e3 · 235,0 / 1,00",
                result,
                vec![wel, fy],
                Some(clause.clone()),
            );
            b.check_root(
                "member1/mcryd",
                "Flexion ELU",
                0.87,
                1.0,
                "-",
                formula,
                clause,
            );
            b.build()
        };
        let g1 = build();
        let g2 = build();
        assert_eq!(g1, g2, "two runs must produce identical graphs");
        assert_eq!(g1.roots.len(), 1);
        // Every id is 32 hex chars.
        for id in g1.nodes.keys() {
            assert_eq!(id.len(), 32);
            assert!(
                id.chars()
                    .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
            );
        }
    }

    /// M20.01: serde round-trip keeps the graph identical.
    #[test]
    fn serde_round_trip_is_lossless() {
        let g1 = {
            let mut b = GraphBuilder::new(meta());
            let src = SourceRef::draft("EN 1991-1-3", "NA");
            let sk = b.input("climate/sk", "sk neige", 0.65, "kPa", src);
            let mu = b.value("climate/mu1", "μ1", 0.8, "-", None);
            let s = b.value("climate/s", "s = μi·Ce·sk", 0.52, "kPa", None);
            let f = b.formula(
                "climate/s-formula",
                "s = μ_i · C_e · C_t · s_k",
                None,
                "0,80 · 1,0 · 1,0 · 0,65",
                s,
                vec![mu, sk],
                None,
            );
            let clause = b.clause(
                "EN 1991-1-3 §5.2",
                "Charge de neige",
                SourceRef::stable("EN 1991-1-3", "2003"),
            );
            b.check_root(
                "climate/s",
                "Charge de neige",
                0.52,
                999.0,
                "kPa",
                f,
                clause,
            );
            b.build()
        };
        let json = serde_json::to_string(&g1).expect("graph serializes");
        let g2: Graph = serde_json::from_str(&json).expect("graph deserializes");
        assert_eq!(g1, g2);
    }

    /// Ancestors walk gives the full "Why?" chain (value → formula → inputs
    /// → clause) without revisiting shared nodes.
    #[test]
    fn ancestors_of_returns_full_chain() {
        let mut b = GraphBuilder::new(meta());
        let fy = b.input(
            "steel/fy",
            "fy",
            235.0,
            "MPa",
            SourceRef::stable("EN 1993-1-1", "2005"),
        );
        let clause = b.clause(
            "EN 1993-1-1 §6.2.5 (6.5)",
            "Flexion",
            SourceRef::stable("EN 1993-1-1", "2005"),
        );
        let result = b.value("m/mcryd", "Mc,Rd", 1.0e6, "N·mm", None);
        let f = b.formula(
            "m/mcryd-f",
            "M=W·f",
            None,
            "…",
            result,
            vec![fy],
            Some(clause.clone()),
        );
        let root = b.check_root("m/mcryd-check", "η", 0.9, 1.0, "-", f, clause);
        let chain = b.build().ancestors_of(&root);
        assert_eq!(chain.len(), 5, "check → formula → clause → value → input");
        assert_eq!(chain[0], root);
    }

    /// Check pass/fail mirrors the legacy 1e-6 epsilon.
    #[test]
    fn check_passed_uses_legacy_epsilon() {
        let mut b = GraphBuilder::new(meta());
        let clause = b.clause("X §1", "t", SourceRef::stable("X", "1"));
        let v = b.value("k", "v", 1.0, "-", None);
        let f = b.formula("k-f", "f", None, "1", v, vec![], Some(clause.clone()));
        let at_limit = b.check_root("k1", "η", 1.0, 1.0, "-", f, clause);
        assert!(b.graph.get(&at_limit).and_then(Node::eta).is_some());
        let graph = b.build();
        match graph.get(&at_limit) {
            Some(Node::Check { passed, .. }) => assert!(*passed),
            other => panic!("expected check node, got {other:?}"),
        }
        let mut b2 = GraphBuilder::new(meta());
        let clause2 = b2.clause("X §1", "t", SourceRef::stable("X", "1"));
        let v2 = b2.value("k", "v", 1.0, "-", None);
        let f2 = b2.formula("k-f", "f", None, "1", v2, vec![], Some(clause2.clone()));
        b2.check_root("k2", "η", 1.000_002, 1.0, "-", f2, clause2);
        let g2 = b2.build();
        for node in g2.nodes.values() {
            if let Node::Check {
                passed, eta, limit, ..
            } = node
            {
                assert_abs_diff_eq!(eta, &(1.000_002_f64));
                assert!(!passed || eta <= limit);
                assert!(!*passed, "1.000002 > 1.0 + 1e-6 must fail");
            }
        }
    }
}
