//! M20.02 — the legacy `CalcTrace` adapter: pre-M20 `CalcTraceNode` trees
//! (clause / title / LaTeX / substituted / value / limit / unit / passed /
//! children) build into the graph without breaking any consumer or golden
//! snapshot. The node type here is a structural mirror of
//! `rdm_eurocode::interaction::CalcTraceNode`; each consumer crate converts
//! field-by-field (one `From` impl away) — the tree shape and verdict
//! semantics are unchanged.

use crate::{Graph, GraphBuilder, GraphMeta, SourceRef, TraceId};

/// Structural mirror of the legacy `CalcTraceNode` (v1.7.0) tree.
#[derive(Debug, Clone, PartialEq)]
pub struct LegacyTraceNode {
    /// Normative clause (e.g. `EN 1993-1-1 §6.3.3 (6.61)`).
    pub clause: String,
    /// Human title of the step.
    pub title: String,
    /// LaTeX formula of the step.
    pub formula_latex: String,
    /// Substituted numbers (plain text, SI).
    pub substituted: String,
    /// Computed value (utilization / factor).
    pub value: f64,
    /// Limit the computed figure is compared against.
    pub limit: f64,
    /// Unit annotation for the report.
    pub unit: String,
    /// `value <= limit` (inclusive, 1e-6 epsilon).
    pub passed: bool,
    /// Child steps.
    pub children: Vec<LegacyTraceNode>,
}

/// One converted legacy root: the check id plus its clause id.
#[derive(Debug, Clone, PartialEq)]
pub struct AdapterRoot {
    /// The [`crate::Node::Check`] id registered as graph root.
    pub check: TraceId,
    /// The governing [`crate::Node::Clause`] id.
    pub clause: TraceId,
}

/// Builds a graph from legacy trees (M20.02). Every legacy step becomes a
/// check root with the same η / limit / verdict; children are converted
/// depth-first and linked through formula → value → clause chains, so the
/// "Why?" drawer resolves the same path for every displayed number.
///
/// `scope_key` qualifies the per-node keys (e.g. `ec3/member/12`) so two
/// members with identical trees keep distinct, stable ids.
///
/// # Panics
///
/// Never panics (pure registration).
#[allow(clippy::needless_pass_by_value)]
#[must_use]
pub fn graph_from_legacy(
    scope_key: &str,
    meta: GraphMeta,
    source: SourceRef,
    roots: &[LegacyTraceNode],
) -> Graph {
    let mut builder = GraphBuilder::new(meta);
    for (index, node) in roots.iter().enumerate() {
        let root = convert_node(&mut builder, scope_key, &source, node, &[index]);
        builder.add_root(root.check);
    }
    builder.build()
}

/// Converts one legacy node (and its children) into graph nodes.
fn convert_node(
    builder: &mut GraphBuilder,
    scope_key: &str,
    source: &SourceRef,
    node: &LegacyTraceNode,
    path: &[usize],
) -> AdapterRoot {
    let step_key = format!(
        "{scope_key}/{}",
        path.iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(".")
    );
    // Children first (depth-first, matching the legacy presentation).
    let mut child_roots = Vec::new();
    for (child_index, child) in node.children.iter().enumerate() {
        let mut child_path = path.to_vec();
        child_path.push(child_index);
        child_roots.push(convert_node(builder, scope_key, source, child, &child_path));
    }
    let clause = builder.clause(&node.clause, &node.title, source.clone());
    let value = builder.value(
        &format!("{step_key}/value"),
        &node.title,
        node.value,
        &node.unit,
        None,
    );
    let formula = builder.formula(
        &format!("{step_key}/formula"),
        &node.formula_latex,
        None,
        &node.substituted,
        value,
        child_roots.iter().map(|root| root.check.clone()).collect(),
        Some(clause.clone()),
    );
    // The legacy verdict is preserved verbatim (M20.02 — no consumer
    // drift); only top-level legacy steps become graph roots, children
    // stay reachable checks in the "Why?" chain.
    let check = if path.len() == 1 {
        builder.check_root_with_passed(
            &step_key,
            &node.title,
            node.value,
            node.limit,
            &node.unit,
            node.passed,
            formula,
            clause.clone(),
        )
    } else {
        builder.check_with_passed(
            &step_key,
            &node.title,
            node.value,
            node.limit,
            &node.unit,
            node.passed,
            formula,
            clause.clone(),
        )
    };
    AdapterRoot { check, clause }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Node;

    fn meta() -> GraphMeta {
        GraphMeta {
            model_hash: "cafe1234".to_owned(),
            stamp: "v3.1.0|cafe1234".to_owned(),
        }
    }

    fn legacy_tree() -> LegacyTraceNode {
        LegacyTraceNode {
            clause: "EN 1993-1-1 §6.2.5 (6.5)".to_owned(),
            title: "Résistance en flexion".to_owned(),
            formula_latex: "M_{c,Rd} = W_{pl,y} f_y / γ_{M0}".to_owned(),
            substituted: "486,0e3 · 235,0 / 1,00".to_owned(),
            value: 114.2e6,
            limit: 1.0,
            unit: "-".to_owned(),
            passed: true,
            children: vec![LegacyTraceNode {
                clause: "EN 1993-1-1 §6.2.5 (6.5)".to_owned(),
                title: "Classification".to_owned(),
                formula_latex: "ε = sqrt(235 / f_y)".to_owned(),
                substituted: "sqrt(235,0 / 235,0)".to_owned(),
                value: 1.0,
                limit: 1.0,
                unit: "-".to_owned(),
                passed: true,
                children: Vec::new(),
            }],
        }
    }

    /// M20.02: the legacy tree builds a graph whose every root is a check
    /// with the SAME η / limit / verdict — no consumer-visible drift.
    #[test]
    fn legacy_tree_builds_equivalent_graph() {
        let tree = legacy_tree();
        let graph = graph_from_legacy(
            "ec3/member/7",
            meta(),
            SourceRef::stable("EN 1993-1-1", "2005"),
            &[tree],
        );
        assert_eq!(graph.roots.len(), 1, "one legacy root → one graph root");
        let root = graph.get(&graph.roots[0]).expect("root resolves");
        match root {
            Node::Check {
                eta,
                limit,
                passed,
                label,
                ..
            } => {
                assert!((eta - 114.2e6).abs() < 1.0e-6);
                assert!((limit - 1.0).abs() < 1.0e-12);
                assert!(passed);
                assert_eq!(label, "Résistance en flexion");
            }
            other => panic!("expected check root, got {other:?}"),
        }
        // The child step is reachable through the "Why?" chain.
        let chain = graph.ancestors_of(&graph.roots[0]);
        let titles: Vec<String> = chain
            .iter()
            .filter_map(|id| match graph.get(id) {
                Some(Node::Check { label, .. } | Node::Value { label, .. }) => Some(label.clone()),
                _ => None,
            })
            .collect();
        assert!(titles.contains(&"Classification".to_owned()));
    }

    /// Deterministic ids: same tree twice → same graph; different scope →
    /// different ids (two members never collide).
    #[test]
    fn ids_deterministic_and_scope_qualified() {
        let g1 = graph_from_legacy(
            "ec3/member/7",
            meta(),
            SourceRef::stable("EN 1993-1-1", "2005"),
            &[legacy_tree()],
        );
        let g2 = graph_from_legacy(
            "ec3/member/7",
            meta(),
            SourceRef::stable("EN 1993-1-1", "2005"),
            &[legacy_tree()],
        );
        assert_eq!(g1, g2);
        let g3 = graph_from_legacy(
            "ec3/member/8",
            meta(),
            SourceRef::stable("EN 1993-1-1", "2005"),
            &[legacy_tree()],
        );
        assert_ne!(g1.roots, g3.roots, "distinct scopes never share ids");
    }

    /// Verdict semantics survive the adapter: a failing child stays failing.
    #[test]
    fn failing_verdicts_survive_adaptation() {
        let tree = LegacyTraceNode {
            clause: "EN 1993-1-1 §6.3.3 (6.61)".to_owned(),
            title: "Interaction".to_owned(),
            formula_latex: "N/N_{pl} + M/M_{pl} ≤ 1".to_owned(),
            substituted: "0,42 + 0,61".to_owned(),
            value: 1.03,
            limit: 1.0,
            unit: "-".to_owned(),
            passed: false,
            children: Vec::new(),
        };
        let graph = graph_from_legacy(
            "interaction",
            meta(),
            SourceRef::stable("EN 1993-1-1", "2005"),
            &[tree],
        );
        let root = graph.get(&graph.roots[0]).expect("root resolves");
        match root {
            Node::Check { passed, .. } => assert!(!passed),
            other => panic!("expected check root, got {other:?}"),
        }
    }
}
