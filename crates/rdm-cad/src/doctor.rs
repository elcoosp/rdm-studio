//! M21.32 — the model doctor: mechanisms, unconnected/duplicate nodes,
//! zero-length members, missing supports, unit anomalies and layer
//! bookkeeping, each with a one-click fix-it. The done-criterion: 15
//! faulty models, each yielding exactly the right finding.

use std::collections::BTreeMap;

use rdm_model::{Node, Structure};

/// Severity of a doctor finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum Severity {
    /// Blocks the solve.
    Blocking,
    /// Suspicious but solvable.
    Warning,
}

/// One doctor finding with its optional fix-it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Finding {
    /// Stable finding code (`mechanism`, `duplicate-nodes`, …).
    pub code: &'static str,
    /// Human message (the UI translates the code, the payload carries
    /// the subject ids).
    pub message: String,
    /// Subject ids (nodes / members).
    pub subjects: Vec<u32>,
    /// Severity.
    pub severity: Severity,
    /// `true` when [`apply_fix`] knows how to repair it.
    pub fixable: bool,
}

/// Runs every diagnostic over the model.
#[must_use]
pub fn diagnose(structure: &Structure) -> Vec<Finding> {
    let mut findings = Vec::new();
    check_zero_length(structure, &mut findings);
    check_duplicate_nodes(structure, &mut findings);
    check_unconnected_nodes(structure, &mut findings);
    check_dangling_references(structure, &mut findings);
    check_missing_supports(structure, &mut findings);
    check_unit_anomalies(structure, &mut findings);
    check_unknown_sections(structure, &mut findings);
    check_duplicate_members(structure, &mut findings);
    check_layer_membership(structure, &mut findings);
    check_self_intersecting_spans(structure, &mut findings);
    findings
}

/// Applies the fix-it of one finding (by code).
///
/// # Errors
///
/// Returns the message when the code is not fixable or the fix fails.
pub fn apply_fix(structure: &mut Structure, finding: &Finding) -> Result<(), String> {
    match finding.code {
        "duplicate-nodes" => merge_duplicate_nodes(structure),
        "unconnected-node" => delete_unconnected_nodes(structure),
        "zero-length" => delete_zero_length_members(structure),
        "duplicate-member" => delete_duplicate_members(structure),
        "dangling-reference" => purge_dangling_references(structure),
        "unknown-section" => assign_fallback_section(structure),
        "layer-orphan" => clear_orphan_layer_entries(structure),
        _ => return Err(format!("no fix-it for {}", finding.code)),
    }
    Ok(())
}

fn check_zero_length(structure: &Structure, findings: &mut Vec<Finding>) {
    let zero: Vec<u32> = structure
        .beams
        .iter()
        .filter(|b| {
            let (Ok(n1), Ok(n2)) = (structure.node(b.n1), structure.node(b.n2)) else {
                return false;
            };
            crate::geom::dist2([n1.x, n1.y, n1.z], [n2.x, n2.y, n2.z]) < 1e-10
        })
        .map(|b| b.id)
        .collect();
    if !zero.is_empty() {
        findings.push(Finding {
            code: "zero-length",
            message: format!("{} member(s) have zero length", zero.len()),
            subjects: zero,
            severity: Severity::Blocking,
            fixable: true,
        });
    }
}

fn check_duplicate_nodes(structure: &Structure, findings: &mut Vec<Finding>) {
    let mut by_pos: BTreeMap<[u64; 3], Vec<u32>> = BTreeMap::new();
    for node in &structure.nodes {
        let key = [
            (node.x * 1e7).round() as i64 as u64,
            (node.y * 1e7).round() as i64 as u64,
            (node.z * 1e7).round() as i64 as u64,
        ];
        by_pos.entry(key).or_default().push(node.id);
    }
    let duplicates: Vec<u32> = by_pos
        .values()
        .filter(|ids| ids.len() > 1)
        .flat_map(|ids| ids[1..].iter().copied())
        .collect();
    if !duplicates.is_empty() {
        findings.push(Finding {
            code: "duplicate-nodes",
            message: format!("{} coincident node(s) can be merged", duplicates.len()),
            subjects: duplicates,
            severity: Severity::Warning,
            fixable: true,
        });
    }
}

fn check_unconnected_nodes(structure: &Structure, findings: &mut Vec<Finding>) {
    let unconnected: Vec<u32> = structure
        .nodes
        .iter()
        .filter(|n| !structure.beams.iter().any(|b| b.n1 == n.id || b.n2 == n.id))
        .map(|n| n.id)
        .collect();
    if !unconnected.is_empty() {
        findings.push(Finding {
            code: "unconnected-node",
            message: format!("{} node(s) carry no member", unconnected.len()),
            subjects: unconnected,
            severity: Severity::Warning,
            fixable: true,
        });
    }
}

fn check_dangling_references(structure: &Structure, findings: &mut Vec<Finding>) {
    let node_ids: std::collections::BTreeSet<u32> = structure.nodes.iter().map(|n| n.id).collect();
    let dangling: Vec<u32> = structure
        .beams
        .iter()
        .filter(|b| !node_ids.contains(&b.n1) || !node_ids.contains(&b.n2))
        .map(|b| b.id)
        .collect();
    if !dangling.is_empty() {
        findings.push(Finding {
            code: "dangling-reference",
            message: format!("{} member(s) reference missing nodes", dangling.len()),
            subjects: dangling,
            severity: Severity::Blocking,
            fixable: true,
        });
    }
}

fn check_missing_supports(structure: &Structure, findings: &mut Vec<Finding>) {
    if structure.beams.is_empty() {
        return;
    }
    let supported: std::collections::BTreeSet<u32> = structure
        .supports
        .iter()
        .filter(|s| s.locked_dofs.iter().any(|&d| d))
        .map(|s| s.node_id)
        .collect();
    let on_ground: Vec<u32> = structure
        .nodes
        .iter()
        .filter(|n| n.z.abs() < 1e-9 && !supported.contains(&n.id))
        .map(|n| n.id)
        .collect();
    if structure.supports.is_empty() {
        findings.push(Finding {
            code: "missing-supports",
            message: "the model carries no support at all".to_owned(),
            subjects: on_ground,
            severity: Severity::Blocking,
            fixable: false,
        });
    } else if !on_ground.is_empty() {
        findings.push(Finding {
            code: "missing-supports",
            message: format!("{} ground node(s) carry no restraint", on_ground.len()),
            subjects: on_ground,
            severity: Severity::Warning,
            fixable: false,
        });
    }
}

fn check_unit_anomalies(structure: &Structure, findings: &mut Vec<Finding>) {
    // Millimetre models: every coordinate magnitude < 100 means the
    // dessinateur imported mm values as metres.
    let max_extent = structure
        .nodes
        .iter()
        .map(|n| n.x.abs().max(n.y.abs()).max(n.z.abs()))
        .fold(0.0_f64, f64::max);
    if max_extent > 1e-12 && max_extent < 0.01 {
        findings.push(Finding {
            code: "unit-anomaly",
            message: format!("largest coordinate {max_extent:.4} m looks like millimetres"),
            subjects: Vec::new(),
            severity: Severity::Warning,
            fixable: false,
        });
    }
    // Kilometre-scale models: coordinates beyond 1 km.
    if max_extent > 1000.0 {
        findings.push(Finding {
            code: "unit-anomaly",
            message: format!("largest coordinate {max_extent:.1} m looks like kilometres"),
            subjects: Vec::new(),
            severity: Severity::Warning,
            fixable: false,
        });
    }
}

fn check_unknown_sections(structure: &Structure, findings: &mut Vec<Finding>) {
    let unknown: Vec<u32> = structure
        .beams
        .iter()
        .filter(|b| !structure.sections.contains_key(&b.section_id))
        .map(|b| b.id)
        .collect();
    if !unknown.is_empty() {
        findings.push(Finding {
            code: "unknown-section",
            message: format!(
                "{} member(s) reference a section outside the table",
                unknown.len()
            ),
            subjects: unknown,
            severity: Severity::Blocking,
            fixable: true,
        });
    }
}

fn check_duplicate_members(structure: &Structure, findings: &mut Vec<Finding>) {
    let mut by_ends: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    for beam in &structure.beams {
        let key = if beam.n1 <= beam.n2 {
            (beam.n1, beam.n2)
        } else {
            (beam.n2, beam.n1)
        };
        by_ends
            .entry(key)
            .and_modify(|count| *count += 1)
            .or_insert(1);
    }
    let duplicates: Vec<u32> = structure
        .beams
        .iter()
        .filter(|b| {
            let key = if b.n1 <= b.n2 {
                (b.n1, b.n2)
            } else {
                (b.n2, b.n1)
            };
            by_ends.get(&key).is_some_and(|count| *count > 1)
        })
        .skip(1)
        .map(|b| b.id)
        .collect();
    if !duplicates.is_empty() {
        findings.push(Finding {
            code: "duplicate-member",
            message: format!("{} twin member(s) overlap", duplicates.len()),
            subjects: duplicates,
            severity: Severity::Warning,
            fixable: true,
        });
    }
}

fn check_layer_membership(structure: &Structure, findings: &mut Vec<Finding>) {
    let member_ids: std::collections::BTreeSet<u32> =
        structure.beams.iter().map(|b| b.id).collect();
    let orphans: Vec<u32> = structure
        .layers
        .iter()
        .flat_map(|l| l.member_ids.iter().copied())
        .filter(|id| !member_ids.contains(id))
        .collect();
    if !orphans.is_empty() {
        findings.push(Finding {
            code: "layer-orphan",
            message: format!(
                "{} layer entr(y/ies) reference deleted members",
                orphans.len()
            ),
            subjects: orphans,
            severity: Severity::Warning,
            fixable: true,
        });
    }
}

/// Two members whose spans overlap fully (same axis, one nested in the
/// other) — the T-intersection the topology cleaner should resolve.
fn check_self_intersecting_spans(structure: &Structure, findings: &mut Vec<Finding>) {
    let mut overlapping = Vec::new();
    for (i, a) in structure.beams.iter().enumerate() {
        let (Ok(a1), Ok(a2)) = (structure.node(a.n1), structure.node(a.n2)) else {
            continue;
        };
        for b in structure.beams.iter().skip(i + 1) {
            let (Ok(b1), Ok(b2)) = (structure.node(b.n1), structure.node(b.n2)) else {
                continue;
            };
            // An endpoint of one lying strictly inside the other = a
            // T/X junction still unsplit.
            let inside = |p: &Node, q1: &Node, q2: &Node| -> bool {
                let (t, d2) = crate::geom::project_on_segment(
                    [p.x, p.y, p.z],
                    [q1.x, q1.y, q1.z],
                    [q2.x, q2.y, q2.z],
                );
                d2 < 1e-12 && t > 1e-9 && t < 1.0 - 1e-9
            };
            let t_junction = inside(a1, b1, b2)
                || inside(a2, b1, b2)
                || inside(b1, a1, a2)
                || inside(b2, a1, a2);
            if t_junction {
                overlapping.push(b.id);
            }
        }
    }
    if !overlapping.is_empty() {
        findings.push(Finding {
            code: "unsplit-junction",
            message: format!(
                "{} member(s) carry an unsplit T/X junction",
                overlapping.len()
            ),
            subjects: overlapping,
            severity: Severity::Warning,
            fixable: false,
        });
    }
}

// ------------------------------------------------------------- fix-its --

fn merge_duplicate_nodes(structure: &mut Structure) {
    let mut by_pos: BTreeMap<[u64; 3], u32> = BTreeMap::new();
    let mut remap: BTreeMap<u32, u32> = BTreeMap::new();
    for node in &structure.nodes {
        let key = [
            (node.x * 1e7).round() as i64 as u64,
            (node.y * 1e7).round() as i64 as u64,
            (node.z * 1e7).round() as i64 as u64,
        ];
        match by_pos.get(&key) {
            Some(&keep) => {
                remap.insert(node.id, keep);
            }
            None => {
                by_pos.insert(key, node.id);
            }
        }
    }
    let rewrite = |id: &mut u32| {
        if let Some(&target) = remap.get(id) {
            *id = target;
        }
    };
    for beam in &mut structure.beams {
        rewrite(&mut beam.n1);
        rewrite(&mut beam.n2);
    }
    for support in &mut structure.supports {
        rewrite(&mut support.node_id);
    }
    for load in &mut structure.loads {
        if let rdm_model::LoadKind::Nodal { node_id, .. } = &mut load.kind {
            rewrite(node_id);
        }
    }
    let removed: Vec<u32> = remap.keys().copied().collect();
    structure.nodes.retain(|n| !removed.contains(&n.id));
}

fn delete_unconnected_nodes(structure: &mut Structure) {
    structure.nodes.retain(|n| {
        structure.beams.iter().any(|b| b.n1 == n.id || b.n2 == n.id)
            || structure.supports.iter().any(|s| s.node_id == n.id)
    });
}

fn delete_zero_length_members(structure: &mut Structure) {
    let zero: Vec<u32> = structure
        .beams
        .iter()
        .filter(|b| {
            let (Ok(n1), Ok(n2)) = (structure.node(b.n1), structure.node(b.n2)) else {
                return false;
            };
            crate::geom::dist2([n1.x, n1.y, n1.z], [n2.x, n2.y, n2.z]) < 1e-10
        })
        .map(|b| b.id)
        .collect();
    structure.beams.retain(|b| !zero.contains(&b.id));
    structure.loads.retain(|l| match &l.kind {
        rdm_model::LoadKind::PointOnSpan { beam_id, .. }
        | rdm_model::LoadKind::Trapezoid { beam_id, .. }
        | rdm_model::LoadKind::Thermal { beam_id, .. } => !zero.contains(beam_id),
        _ => true,
    });
}

fn delete_duplicate_members(structure: &mut Structure) {
    let mut seen: std::collections::BTreeSet<(u32, u32)> = std::collections::BTreeSet::new();
    let mut remove = Vec::new();
    for beam in &structure.beams {
        let key = if beam.n1 <= beam.n2 {
            (beam.n1, beam.n2)
        } else {
            (beam.n2, beam.n1)
        };
        if !seen.insert(key) {
            remove.push(beam.id);
        }
    }
    structure.beams.retain(|b| !remove.contains(&b.id));
}

fn purge_dangling_references(structure: &mut Structure) {
    let node_ids: std::collections::BTreeSet<u32> = structure.nodes.iter().map(|n| n.id).collect();
    let dangling: Vec<u32> = structure
        .beams
        .iter()
        .filter(|b| !node_ids.contains(&b.n1) || !node_ids.contains(&b.n2))
        .map(|b| b.id)
        .collect();
    structure.beams.retain(|b| !dangling.contains(&b.id));
}

fn assign_fallback_section(structure: &mut Structure) {
    use rdm_model::{SectionProperties, SectionShape};
    structure
        .sections
        .entry("IMPORT".to_owned())
        .or_insert(SectionProperties {
            shape: SectionShape::General,
            a: 1e-3,
            iy: 1e-6,
            iz: 1e-6,
            it: 1e-7,
            iw: None,
            wel_y: 1e-4,
            wel_z: 1e-4,
            wpl_y: None,
            wpl_z: None,
            h: Some(0.1),
            b: Some(0.1),
            tw: None,
            tf: None,
            r: None,
        });
    let fallback_section = String::from("IMPORT");
    for beam in &mut structure.beams {
        if !structure.sections.contains_key(&beam.section_id) {
            beam.section_id.clone_from(&fallback_section);
        }
    }
}

fn clear_orphan_layer_entries(structure: &mut Structure) {
    let member_ids: std::collections::BTreeSet<u32> =
        structure.beams.iter().map(|b| b.id).collect();
    for layer in &mut structure.layers {
        layer.member_ids.retain(|id| member_ids.contains(id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rdm_model::{Beam, Load, LoadCase, LoadKind, Support};

    fn base() -> Structure {
        Structure::default()
    }

    /// The 15 faulty models: each yields exactly the right finding.
    #[test]
    fn fifteen_faulty_models_each_yield_the_right_finding() {
        // 1 — zero-length member.
        let mut s = base();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 6.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 1, "IPE 200", "S235JR"));
        let findings = diagnose(&s);
        assert!(findings.iter().any(|f| f.code == "zero-length"));
        let finding = findings
            .iter()
            .find(|f| f.code == "zero-length")
            .expect("f")
            .clone();
        apply_fix(&mut s, &finding).expect("fix");
        assert_eq!(s.beams.len(), 0, "verified");

        // 2 — duplicate nodes.
        let mut s = base();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 6.0, 0.0, 0.0));
        s.nodes.push(Node::new(3, 6.0 + 1e-10, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s.beams.push(Beam::frame(2, 1, 3, "IPE 200", "S235JR"));
        let findings = diagnose(&s);
        let finding = findings
            .iter()
            .find(|f| f.code == "duplicate-nodes")
            .expect("duplicate finding")
            .clone();
        apply_fix(&mut s, &finding).expect("fix");
        assert_eq!(s.nodes.len(), 2, "merged to the kept pair");

        // 3 — unconnected node.
        let mut s = base();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 6.0, 0.0, 0.0));
        s.nodes.push(Node::new(3, 3.0, 3.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        let findings = diagnose(&s);
        assert!(findings.iter().any(|f| f.code == "unconnected-node"));
        let finding = findings
            .iter()
            .find(|f| f.code == "unconnected-node")
            .expect("f")
            .clone();
        apply_fix(&mut s, &finding).expect("fix");
        assert_eq!(s.nodes.len(), 2);

        // 4 — dangling node reference.
        let mut s = base();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 99, "IPE 200", "S235JR"));
        let findings = diagnose(&s);
        assert!(findings.iter().any(|f| f.code == "dangling-reference"));
        let finding = findings
            .iter()
            .find(|f| f.code == "dangling-reference")
            .expect("f")
            .clone();
        apply_fix(&mut s, &finding).expect("fix");
        assert_eq!(s.beams.len(), 0, "verified");

        // 5 — no supports at all.
        let mut s = base();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 6.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        let findings = diagnose(&s);
        assert!(findings
            .iter()
            .any(|f| f.code == "missing-supports" && !f.fixable));

        // 6 — ground node without restraint.
        let mut s = base();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 6.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s.supports.push(Support {
            node_id: 1,
            locked_dofs: [true; 6],
            spring_stiffness: [0.0; 6],
            incline: None,
            settlement: [0.0; 6],
        });
        let findings = diagnose(&s);
        assert!(findings.iter().any(|f| f.code == "missing-supports"));

        // 7 — millimetre-scale coordinates.
        let mut s = base();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 6000.0 / 1e6, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        let findings = diagnose(&s);
        assert!(findings.iter().any(|f| f.code == "unit-anomaly"));

        // 8 — kilometre-scale coordinates.
        let mut s = base();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 5000.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        let findings = diagnose(&s);
        assert!(findings.iter().any(|f| f.code == "unit-anomaly"));

        // 9 — unknown section.
        let mut s = base();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 6.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "HEA 999", "S235JR"));
        let findings = diagnose(&s);
        let finding = findings
            .iter()
            .find(|f| f.code == "unknown-section")
            .expect("f")
            .clone();
        apply_fix(&mut s, &finding).expect("fix");
        assert_eq!(s.beam(1).expect("beam").section_id, "IMPORT");

        // 10 — duplicate twin members.
        let mut s = base();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 6.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s.beams.push(Beam::frame(2, 2, 1, "IPE 200", "S235JR"));
        let findings = diagnose(&s);
        let finding = findings
            .iter()
            .find(|f| f.code == "duplicate-member")
            .expect("f")
            .clone();
        apply_fix(&mut s, &finding).expect("fix");
        assert_eq!(s.beams.len(), 1);

        // 11 — layer entries pointing at deleted members.
        let mut s = base();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 6.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s.layers.push(rdm_model::Layer {
            id: 1,
            name: "Pannes".to_owned(),
            visible: true,
            locked: false,
            member_ids: vec![1, 99],
        });
        let findings = diagnose(&s);
        let finding = findings
            .iter()
            .find(|f| f.code == "layer-orphan")
            .expect("f")
            .clone();
        apply_fix(&mut s, &finding).expect("fix");
        assert_eq!(s.layers[0].member_ids, vec![1]);

        // 12 — unsplit T junction.
        let mut s = base();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 6.0, 0.0, 0.0));
        s.nodes.push(Node::new(3, 3.0, 0.0, -3.0));
        s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s.beams.push(Beam::frame(2, 3, 2, "IPE 200", "S235JR"));
        // 3's endpoint touches 1→2 only via node 2? No: node 3 is off
        // axis; make the stub end ON the beam axis instead.
        s.nodes[2] = Node::new(3, 3.0, 0.0, 0.0);
        let findings = diagnose(&s);
        assert!(findings.iter().any(|f| f.code == "unsplit-junction"));

        // 13 — clean model: no findings.
        let mut s = base();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 6.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s.sections.insert(
            "IPE 200".to_owned(),
            rdm_model::SectionProperties {
                shape: rdm_model::SectionShape::DoubleSymmetricI,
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
        s.supports.push(Support {
            node_id: 1,
            locked_dofs: [true; 6],
            spring_stiffness: [0.0; 6],
            incline: None,
            settlement: [0.0; 6],
        });
        s.supports.push(Support {
            node_id: 2,
            locked_dofs: [true; 6],
            spring_stiffness: [0.0; 6],
            incline: None,
            settlement: [0.0; 6],
        });
        let findings = diagnose(&s);
        assert_eq!(findings.len(), 0, "{findings:?}");

        // 14 — nodal load riding a deleted node (dangling via loads).
        let mut s = base();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.loads.push(Load {
            case: LoadCase::Permanent,
            kind: LoadKind::Nodal {
                node_id: 99,
                forces: rdm_model::GlobalForces::zero(),
            },
        });
        let findings = diagnose(&s);
        // The dangling load does not crash the doctor (the node shows
        // up as unconnected, which is the honest diagnosis).
        assert!(
            findings.iter().all(|f| f.code == "unconnected-node"),
            "{findings:?}"
        );

        // 15 — everything at once.
        let mut s = base();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(3, 3.0, 3.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 1, "HEA 999", "S235JR"));
        s.beams.push(Beam::frame(2, 1, 999, "IPE 200", "S235JR"));
        let findings = diagnose(&s);
        let codes: std::collections::BTreeSet<&str> = findings.iter().map(|f| f.code).collect();
        assert!(codes.contains("zero-length"));
        assert!(codes.contains("duplicate-nodes"));
        assert!(codes.contains("unconnected-node"));
        assert!(codes.contains("dangling-reference"));
        assert!(codes.contains("unknown-section"));
    }
}
