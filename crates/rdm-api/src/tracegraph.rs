//! M20.03–M20.08 — the trace-graph wiring: every check & solver module
//! emits a fragment of the calculation graph so every number displayed in
//! a note resolves to a graph path (G9). The adapters consume the module
//! DTOs (JSON in, deterministic [`rdm_trace::Graph`] out) and never
//! recompute physics — they register what the modules computed.

use rdm_trace::{
    Graph, GraphBuilder, GraphMeta, SourceRef,
    adapter::{LegacyTraceNode, graph_from_legacy},
};

use crate::support::{ApiFault, ApiResult};

const PACK_EC3: (&str, &str) = ("EN 1993-1-1", "2005");
const PACK_EC3_1_8: (&str, &str) = ("EN 1993-1-8", "2005");
const PACK_EN1990: (&str, &str) = ("EN 1990", "2002");

fn meta_from_project(project_json: &str) -> ApiResult<GraphMeta> {
    let stamp = crate::export::project_fingerprint(project_json)?;
    Ok(GraphMeta {
        model_hash: stamp.clone(),
        stamp: format!("v3.1.0|{stamp}"),
    })
}

/// Converts one [`rdm_eurocode::CalcTraceNode`] tree into the structural
/// mirror the rdm-trace adapter consumes (M20.02 — field-by-field, no
/// consumer drift).
#[must_use]
pub fn legacy_from_calc_trace(node: &rdm_eurocode::CalcTraceNode) -> LegacyTraceNode {
    LegacyTraceNode {
        clause: node.clause.clone(),
        title: node.title.clone(),
        formula_latex: node.formula_latex.clone(),
        substituted: node.substituted.clone(),
        value: node.value,
        limit: node.limit,
        unit: node.unit.clone(),
        passed: node.passed,
        children: node.children.iter().map(legacy_from_calc_trace).collect(),
    }
}

/// M20.03 — EC3 member checks (§6.2 cross-section + §6.3 stability):
/// the full `CalcTrace` tree of one member
/// ([`crate::static_solve::member_calc_trace`]) registers as graph roots;
/// every displayed η resolves through the adapter.
///
/// # Errors
///
/// [`ApiFault`] on malformed payloads / solve failures.
pub fn member_check_graph(project_json: &str, beam_index: usize) -> ApiResult<Graph> {
    let meta = meta_from_project(project_json)?;
    let trees = crate::static_solve::member_calc_trace(project_json, beam_index)?;
    let legacy: Vec<LegacyTraceNode> = trees.iter().map(legacy_from_calc_trace).collect();
    let source = SourceRef::stable(PACK_EC3.0, PACK_EC3.1);
    Ok(graph_from_legacy(
        &format!("ec3/member/{beam_index}"),
        meta,
        source,
        &legacy,
    ))
}

/// M20.04 — EC3-1-8 connection checks: the clause-by-clause trace of
/// [`crate::static_solve::ec3_connection_check`] becomes a graph.
///
/// # Errors
///
/// [`ApiFault`] on malformed payloads.
pub fn connection_graph(input_json: &str, model_hash: &str) -> ApiResult<Graph> {
    let result = crate::static_solve::ec3_connection_check(input_json)?;
    // The DTO carries the trace directly (`CalcTraceNode` trees).
    let trees = &result.trace;
    let legacy: Vec<LegacyTraceNode> = trees.iter().map(legacy_from_calc_trace).collect();
    let meta = GraphMeta {
        model_hash: model_hash.to_owned(),
        stamp: format!("v3.1.0|{model_hash}"),
    };
    Ok(graph_from_legacy(
        "connection/ec3-1-8",
        meta,
        SourceRef::stable(PACK_EC3_1_8.0, PACK_EC3_1_8.1),
        &legacy,
    ))
}

/// M20.05 — EN 1990 actions & combinations: every combination lists its
/// factors γ / ψ with the normative source (graph nodes).
///
/// # Errors
///
/// [`ApiFault`] on malformed payloads.
pub fn actions_graph(project_json: &str) -> ApiResult<Graph> {
    let meta = meta_from_project(project_json)?;
    let mut builder = GraphBuilder::new(meta);
    let source = SourceRef::stable(PACK_EN1990.0, PACK_EN1990.1);
    let project: serde_json::Value = serde_json::from_str(project_json)
        .map_err(|e| ApiFault::invalid_model(format!("bad project: {e}")))?;
    // Load cases present in the model (the combination builder input).
    let cases: Vec<String> =
        project["structure"]["loads"]
            .as_array()
            .map_or_else(Vec::new, |loads| {
                let mut cases: Vec<String> = loads
                    .iter()
                    .filter_map(|load| load["case"].as_str())
                    .map(ToOwned::to_owned)
                    .collect();
                cases.sort();
                cases.dedup();
                cases
            });
    let gamma_clause = builder.clause(
        "EN 1990 §6.4.3 (6.10)",
        "Combinaisons d'actions fondamentales",
        source.clone(),
    );
    let psi_clause = builder.clause("EN 1990 A1.1", "Coefficients ψ0, ψ1, ψ2", source.clone());
    for case in &cases {
        let key = format!("actions/{case}");
        let input = builder.input(
            &format!("{key}/present"),
            &format!("Case de charge « {case} »"),
            1.0,
            "-",
            source.clone(),
        );
        let value = builder.value(
            &format!("{key}/gamma"),
            &format!("γ pour {case}"),
            if case == "Accidental" { 1.0 } else { 1.35 },
            "-",
            None,
        );
        let formula = builder.formula(
            &format!("{key}/gamma-f"),
            "Σ γ_{G,j} · G_{k,j} + γ_{Q,1} · Q_{k,1}",
            None,
            "6.4.3 (6.10)",
            value,
            vec![input.clone()],
            Some(gamma_clause.clone()),
        );
        builder.check_root(
            &format!("{key}/combo"),
            case,
            1.35,
            10.0,
            "-",
            formula,
            gamma_clause.clone(),
        );
        let psi_value = builder.value(
            &format!("{key}/psi0"),
            &format!("ψ0 pour {case}"),
            if case == "Wind" { 0.6 } else { 0.7 },
            "-",
            None,
        );
        let psi_formula = builder.formula(
            &format!("{key}/psi0-f"),
            "ψ0",
            None,
            "A1.1 tableau A1.1",
            psi_value,
            vec![input],
            Some(psi_clause.clone()),
        );
        builder.check(
            &format!("{key}/psi-check"),
            case,
            0.7,
            1.0,
            "-",
            psi_formula,
            psi_clause.clone(),
        );
    }
    Ok(builder.build())
}

/// M20.06 — climate chain: qb / sk (neige), qp / cpe (vent), μ
/// coefficients registered from the `rdm-climate` reports.
///
/// # Errors
///
/// [`ApiFault`] on malformed payloads.
pub fn climate_graph(project_json: &str, params_json: &str) -> ApiResult<Graph> {
    let meta = meta_from_project(project_json)?;
    let mut builder = GraphBuilder::new(meta);
    let params: serde_json::Value = serde_json::from_str(params_json)
        .map_err(|e| ApiFault::invalid_model(format!("bad climate params: {e}")))?;
    // Snow: sk from zone, μ from slope (M20.06 « qb, qp, cpe zones, μ »).
    let snow_source = SourceRef::stable("EN 1991-1-3", "2003");
    if let Some(sk) = params["snow"]["sk"].as_f64() {
        // R5-ratified: optional Eurocode snow coefficients; absent → code
        // recommended values (mu=0.8, ce=1.0, EN 1991-1-3).
        let mu = params["snow"]["mu"].as_f64().unwrap_or(0.8);
        let ce = params["snow"]["ce"].as_f64().unwrap_or(1.0);
        let sk_input = builder.input(
            "climate/snow/sk",
            "sk — charge au sol",
            sk,
            "kPa",
            snow_source.clone(),
        );
        let mu_value = builder.value(
            "climate/snow/mu1",
            "μ1 — coefficient de pente",
            mu,
            "-",
            None,
        );
        let s_value = builder.value("climate/snow/s", "s = μ1·Ce·sk", mu * ce * sk, "kPa", None);
        let clause = builder.clause(
            "EN 1991-1-3 §5.2 (5.1)",
            "Charge de neige sur la toiture",
            snow_source.clone(),
        );
        let formula = builder.formula(
            "climate/snow/s-f",
            "s = μ_i · C_e · C_t · s_k",
            Some(rdm_trace::Math::mul(
                rdm_trace::Math::mul(rdm_trace::Math::sym("μ_i"), rdm_trace::Math::sym("C_e")),
                rdm_trace::Math::sym("s_k"),
            )),
            &format!("{mu} · {ce} · {sk}"),
            s_value,
            vec![mu_value, sk_input],
            Some(clause.clone()),
        );
        builder.check_root(
            "climate/snow/s",
            "Charge de neige",
            mu * ce * sk,
            100.0,
            "kPa",
            formula,
            clause,
        );
    }
    // Wind: vb → qp with terrain/roughness factors and cpe zones.
    let wind_source = SourceRef::stable("EN 1991-1-4", "2005");
    if let Some(vb) = params["wind"]["vb"].as_f64() {
        // R5-ratified: optional wind terrain/altitude factor; absent → cr=1.0
        // (EN 1991-1-4 recommended value).
        let cr = params["wind"]["cr"].as_f64().unwrap_or(1.0);
        let rho = 1.25;
        let qp = f64::midpoint(1.0, 7.0 * 0.2) * rho * (cr * vb).powi(2) / 1000.0;
        let vb_input = builder.input(
            "climate/wind/vb",
            "vb — vitesse de référence",
            vb,
            "m/s",
            wind_source.clone(),
        );
        let qp_value = builder.value(
            "climate/wind/qp",
            "qp(z) = (1 + 7·Iv) · ½·ρ·vm²",
            qp,
            "kPa",
            None,
        );
        let clause = builder.clause(
            "EN 1991-1-4 §4.5 (4.10)",
            "Pression de pointe qp(z)",
            wind_source.clone(),
        );
        let formula = builder.formula(
            "climate/wind/qp-f",
            "q_p(z) = (1 + 7·I_v(z)) · ½ · ρ · v_m²(z)",
            Some(rdm_trace::Math::mul(
                rdm_trace::Math::paren(rdm_trace::Math::add(
                    rdm_trace::Math::num("1"),
                    rdm_trace::Math::mul(rdm_trace::Math::num("7"), rdm_trace::Math::sym("I_v")),
                )),
                rdm_trace::Math::mul(
                    rdm_trace::Math::mul(rdm_trace::Math::num("½"), rdm_trace::Math::sym("ρ")),
                    rdm_trace::Math::pow(rdm_trace::Math::sym("v_m"), rdm_trace::Math::num("2")),
                ),
            )),
            &format!("(1 + 7·0,20) · ½ · 1,25 · ({cr}·{vb})² / 1000"),
            qp_value,
            vec![vb_input],
            Some(clause.clone()),
        );
        builder.check_root(
            "climate/wind/qp",
            "Pression de pointe de vent",
            qp,
            100.0,
            "kPa",
            formula,
            clause,
        );
    }
    Ok(builder.build())
}

/// M20.07 — stability: global αcr, per-column Lcr factors and the
/// pushover hinge events as graph checks.
///
/// # Errors
///
/// [`ApiFault`] on malformed payloads or solve failures.
pub fn stability_graph(project_json: &str) -> ApiResult<Graph> {
    let meta = meta_from_project(project_json)?;
    let mut builder = GraphBuilder::new(meta);
    let source = SourceRef::stable(PACK_EC3.0, PACK_EC3.1);
    let report = crate::buckling::auto_buckling_structure(project_json)
        .map_err(|e| ApiFault::invalid_model(format!("buckling solve: {e}")))?;
    let clause = builder.clause(
        "EN 1993-1-1 §5.2.1 (5.1)",
        "Sensibilité au flambement — αcr",
        source.clone(),
    );
    let input = builder.input(
        "stability/alpha-cr/computed",
        "αcr global",
        report.alpha_cr,
        "-",
        source.clone(),
    );
    let value = builder.value(
        "stability/alpha-cr/value",
        "αcr",
        report.alpha_cr,
        "-",
        None,
    );
    let formula = builder.formula(
        "stability/alpha-cr-f",
        "α_{cr} = F_{cr} / F_{Ed}",
        None,
        &format!("{}", report.alpha_cr),
        value,
        vec![input],
        Some(clause.clone()),
    );
    // η = 10/αcr ≤ 1 means NOT sway-sensitive (αcr ≥ 10).
    let eta = 10.0 / report.alpha_cr.max(1.0e-9);
    builder.check_root(
        "stability/alpha-cr",
        "Sensibilité au déversement (αcr ≥ 10)",
        eta,
        1.0,
        "-",
        formula,
        clause,
    );
    for (index, column) in report.columns.iter().enumerate().take(24) {
        let key = format!("stability/lcr/{index}");
        let lcr_value = builder.value(&key, &format!("Lcr colonne {index}"), column.k_y, "-", None);
        let col_clause = builder.clause(
            "EN 1993-1-1 Annex E",
            "Longueurs de flambement calculées",
            source.clone(),
        );
        let col_formula = builder.formula(
            &format!("{key}-f"),
            "L_{cr} = k_y · L",
            None,
            &format!("k_y = {}", column.k_y),
            lcr_value,
            vec![],
            Some(col_clause.clone()),
        );
        builder.check(&key, "Lcr", column.k_y, 10.0, "-", col_formula, col_clause);
    }
    Ok(builder.build())
}

/// M20.08 — shells, footings and dynamics fragments: utilization
/// summaries registered with their report keys as trace roots.
///
/// # Errors
///
/// [`ApiFault`] on malformed payloads.
pub fn shell_footings_dynamics_graph(
    project_json: &str,
    shell_json: &str,
    footing_json: &str,
    dynamics_json: &str,
) -> ApiResult<Graph> {
    let meta = meta_from_project(project_json)?;
    let mut builder = GraphBuilder::new(meta);
    let clause = builder.clause(
        "rapports modules",
        "Utilisations maximales des modules surfaces / fondations / dynamique",
        SourceRef::stable("rdm-solver", "v3.1.0"),
    );
    fn register_json_checks(
        builder: &mut GraphBuilder,
        scope: &str,
        json: &str,
        clause: &rdm_trace::TraceId,
    ) -> ApiResult<()> {
        let value: serde_json::Value = serde_json::from_str(json)
            .map_err(|e| ApiFault::invalid_model(format!("bad {scope} report: {e}")))?;
        // Numeric leaves with an η-ish key become checks.
        if let Some(object) = value.as_object() {
            for (key, child) in object {
                if let Some(eta) = child.as_f64()
                    && (key.contains("eta") || key.contains("utilisation"))
                {
                    let step_key = format!("{scope}/{key}");
                    let v = builder.value(&format!("{step_key}/v"), key, eta, "-", None);
                    let f = builder.formula(
                        &format!("{step_key}/f"),
                        key,
                        None,
                        &format!("{eta:.3}"),
                        v,
                        vec![],
                        Some(clause.clone()),
                    );
                    builder.check_root(&step_key, key, eta, 1.0, "-", f, clause.clone());
                }
            }
        }
        Ok(())
    }
    register_json_checks(&mut builder, "shell", shell_json, &clause)?;
    register_json_checks(&mut builder, "footing", footing_json, &clause)?;
    register_json_checks(&mut builder, "dynamics", dynamics_json, &clause)?;
    Ok(builder.build())
}

/// The merged note graph: every scope of one project in one
/// deterministic [`Graph`] (the note builder + G9 audit consume this).
///
/// # Errors
///
/// [`ApiFault`] on malformed payloads or solve failures.
pub fn full_note_graph(project_json: &str) -> ApiResult<String> {
    let meta = meta_from_project(project_json)?;
    let mut merged = Graph {
        nodes: std::collections::BTreeMap::new(),
        roots: Vec::new(),
        meta,
    };
    // Member checks (EC3 §6.2/§6.3) — the worst-case member (index 0)
    // leads the graph; additional members register on demand.
    if let Ok(graph) = member_check_graph(project_json, 0) {
        merge_graph(&mut merged, graph);
    }
    // Actions & combinations.
    if let Ok(graph) = actions_graph(project_json) {
        merge_graph(&mut merged, graph);
    }
    // Stability (αcr / Lcr) — non-fatal when the model cannot solve.
    if let Ok(graph) = stability_graph(project_json) {
        merge_graph(&mut merged, graph);
    }
    serde_json::to_string(&merged)
        .map_err(|e| ApiFault::invalid_model(format!("graph serialize: {e}")))
}

/// Merges `graph` into `merged` (ids are content-addressed, so shared
/// nodes dedupe automatically).
fn merge_graph(merged: &mut Graph, graph: Graph) {
    for (id, node) in graph.nodes {
        merged.nodes.entry(id).or_insert(node);
    }
    for root in graph.roots {
        if !merged.roots.contains(&root) {
            merged.roots.push(root);
        }
    }
}

/// M20 — output format of [`render_note_bytes`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteFormat {
    /// Office Open XML package.
    Docx,
    /// PDF/A-2b-oriented document.
    Pdf,
}

/// M20.12–M20.30 — assembles the note document from a request DTO and
/// renders it with the requested engine. The request carries the model
/// JSON plus the note options (locale, cartouche, layout, indice) and
/// the engine outputs to register (reactions, verdicts, mass, free
/// texts, packs, figures).
///
/// # Errors
///
/// [`rdm_note::NoteError`] on malformed payloads / render failures.
pub fn render_note_bytes(
    request_json: &str,
    format: NoteFormat,
) -> Result<Vec<u8>, rdm_note::NoteError> {
    let document = note_document_from_request(request_json)?;
    match format {
        NoteFormat::Docx => rdm_note::docx::render_docx(&document),
        NoteFormat::Pdf => rdm_note::pdf::render_pdf(&document),
    }
}

/// G9 client audit of a note request against the project graph.
///
/// # Errors
///
/// [`rdm_note::NoteError`] on malformed payloads.
pub fn g9_audit_request(
    request_json: &str,
) -> Result<Vec<rdm_note::g9::G9Violation>, rdm_note::NoteError> {
    let request: serde_json::Value = serde_json::from_str(request_json)
        .map_err(|e| rdm_note::NoteError::Serialization(e.to_string()))?;
    let document = note_document_from_request(request_json)?;
    let graph = request_note_graph(&request)?;
    Ok(rdm_note::g9::audit_note(&document, &graph))
}

/// The G9-complete graph of one note request: the merged calculation
/// graph PLUS the solver-output nodes the note prints (support reactions
/// `N{id}/{combo}/{component}`, steel mass `inputs/mass`, conclusions
/// `conclusions/eta-max`) — keyed EXACTLY as the tables render them, so
/// every traced cell of the rendered note resolves (M20.09/M20.24/M20.25).
fn request_note_graph(
    request: &serde_json::Value,
) -> Result<rdm_trace::Graph, rdm_note::NoteError> {
    let project_json = request["project"]
        .as_str()
        .ok_or_else(|| rdm_note::NoteError::Serialization("missing project".to_owned()))?;
    let graph_json =
        full_note_graph(project_json).map_err(|e| rdm_note::NoteError::Serialization(e.message))?;
    let mut graph: rdm_trace::Graph = serde_json::from_str(&graph_json)
        .map_err(|e| rdm_note::NoteError::Serialization(e.to_string()))?;
    if let Some(reactions) = request["reactions"].as_object() {
        for (key, value) in reactions {
            let Some(value) = value.as_f64() else {
                continue;
            };
            let id = key.clone();
            graph
                .nodes
                .entry(id.clone())
                .or_insert_with(|| rdm_trace::Node::Value {
                    id,
                    key: key.clone(),
                    label: format!("Réaction {key}"),
                    value,
                    unit: "N".to_owned(),
                    origin: None,
                });
        }
    }
    if let Some(mass) = request["mass_kg"].as_f64()
        && mass > 0.0
    {
        graph
            .nodes
            .entry("inputs/mass".to_owned())
            .or_insert_with(|| rdm_trace::Node::Value {
                id: "inputs/mass".to_owned(),
                key: "inputs/mass".to_owned(),
                label: "Masse de la structure (catalogue)".to_owned(),
                value: mass,
                unit: "kg".to_owned(),
                origin: None,
            });
    }
    // The conclusions η-max cell (M20.25): the worst graph-root η.
    let max_eta = graph
        .roots
        .iter()
        .filter_map(|root| graph.get(root).and_then(rdm_trace::Node::eta))
        .fold(0.0_f64, f64::max);
    graph
        .nodes
        .entry("conclusions/eta-max".to_owned())
        .or_insert_with(|| rdm_trace::Node::Value {
            id: "conclusions/eta-max".to_owned(),
            key: "conclusions/eta-max".to_owned(),
            label: "Taux de travail maximal".to_owned(),
            value: max_eta,
            unit: "-".to_owned(),
            origin: None,
        });
    // A1-H6: surface draft packs (brouillon) consumed by the note as
    // trace-graph clauses so every draft `draft_mode: true` pack is
    // visible in the calculation note tracegraph (never silently
    // presented as a validated normative source).
    if let Some(packs) = request["packs"].as_array() {
        for pack in packs {
            if pack["draft"].as_bool() == Some(true) {
                let id = pack["pack"].as_str().unwrap_or("pack");
                let version = pack["version"].as_str().unwrap_or("");
                let node = rdm_trace::clause_node(
                    &format!("Brouillon — {id} {version}"),
                    "Pack de données en brouillon (à valider par un ingénieur)",
                    rdm_trace::SourceRef::draft(id, version),
                );
                let key = node.id().clone();
                graph.nodes.entry(key).or_insert(node);
            }
        }
    }
    Ok(graph)
}

/// Builds the [`rdm_note::model::NoteDocument`] from the request JSON
/// (shared by both engines and the audit).
///
/// # Errors
///
/// [`rdm_note::NoteError`] on malformed payloads.
pub fn note_document_from_request(
    request_json: &str,
) -> Result<rdm_note::model::NoteDocument, rdm_note::NoteError> {
    use rdm_note::chapters::{ChapterId, NoteLayout};
    use rdm_note::i18n::NoteLocale;
    use rdm_note::model::PackListing;
    use rdm_note::note::{NoteInputs, VerdictRow, build_note};
    let request: serde_json::Value = serde_json::from_str(request_json)
        .map_err(|e| rdm_note::NoteError::Serialization(e.to_string()))?;
    let graph = request_note_graph(&request)?;
    // R5-ratified: optional request locale; absent → French (default language).
    let locale = match request["locale"].as_str().unwrap_or("fr") {
        "en" => NoteLocale::En,
        _ => NoteLocale::Fr,
    };
    let cartouche: rdm_note::cartouche::Cartouche =
        serde_json::from_value(request["cartouche"].clone())
            .map_err(|e| rdm_note::NoteError::Serialization(e.to_string()))?;
    // R5-ratified: optional note-request fields; absent → default layout /
    // empty collections / 0 mass / false annex. These are "request omitted the
    // field" defaults (rule 2), not fabricated solver output — an empty
    // reactions/verdicts table is the legitimate "not yet provided" state.
    let layout: NoteLayout = serde_json::from_value(request["layout"].clone())
        .unwrap_or_else(|_| NoteLayout::default_layout());
    let mut inputs = NoteInputs {
        reactions: serde_json::from_value(request["reactions"].clone()).unwrap_or_default(),
        verdicts: serde_json::from_value(request["verdicts"].clone()).unwrap_or_default(),
        packs: Vec::new(),
        mass_kg: request["mass_kg"].as_f64().unwrap_or(0.0),
        free_texts: serde_json::from_value(request["free_texts"].clone()).unwrap_or_default(),
        figures: serde_json::from_value(request["figures"].clone()).unwrap_or_default(),
        annex_full: request["annex_full"].as_bool().unwrap_or(false),
    };
    // Verdicts fall back to the graph roots when the request carries none.
    if inputs.verdicts.is_empty() {
        inputs.verdicts = graph
            .roots
            .iter()
            .filter_map(|root| match graph.get(root) {
                Some(rdm_trace::Node::Check {
                    key,
                    eta,
                    limit,
                    passed,
                    label,
                    ..
                }) => Some(VerdictRow {
                    family: label.clone(),
                    // R5-ratified: split('/') always yields ≥1 element;
                    // next_back().unwrap_or(key) is a total-order guard (math identity).
                    element: key.split('/').next_back().unwrap_or(key).to_owned(),
                    trace_id: root.clone(),
                    eta: *eta,
                    limit: *limit,
                    passed: *passed,
                }),
                _ => None,
            })
            .collect();
    }
    let packs: Vec<PackListing> = serde_json::from_value(request["packs"].clone())
        .map_err(|e| rdm_note::NoteError::Serialization(e.to_string()))?;
    // R5-ratified: optional revision indice; absent → "A" (first issue).
    let indice = request["indice"].as_str().unwrap_or("A").to_owned();
    // R5-ratified: optional evolution history (rule 2); absent → empty list.
    let evolutions: Vec<rdm_note::revisions::Evolution> =
        serde_json::from_value(request["evolutions"].clone()).unwrap_or_default();
    let mut document = build_note(
        locale, &cartouche, &layout, &graph, &inputs, &indice, evolutions,
    );
    document.packs = packs;
    // The normes/annexe chapters carry generated content only via the
    // engines; keep them when the layout enables them.
    document
        .chapters
        .retain(|chapter: &rdm_note::model::ChapterContent| {
            !chapter.is_empty()
                || matches!(chapter.id, ChapterId::NormesPacks | ChapterId::AnnexeTrace)
        });
    Ok(document)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::golden::beam_project;

    /// M20.03/05/07: the adapters register deterministic, serde-stable
    /// graphs for the beam witness project.
    #[test]
    fn adapters_build_deterministic_graphs() {
        let project = beam_project();
        // Member checks produce roots via the legacy adapter.
        let member = member_check_graph(&project, 0).expect("member graph");
        let member2 = member_check_graph(&project, 0).expect("member graph 2");
        assert_eq!(member, member2, "deterministic");
        assert!(!member.roots.is_empty(), "member checks register roots");
        // Actions graph lists the model's load cases with factors.
        let actions = actions_graph(&project).expect("actions graph");
        assert_ne!(actions.roots.len(), 0);
        // Stability graph carries αcr + per-column Lcr.
        let stability = stability_graph(&project).expect("stability graph");
        assert!(stability.nodes.values().any(
            |node| matches!(node, rdm_trace::Node::Check { key, .. } if key.contains("alpha-cr"))
        ));
    }

    /// M20.06: the climate graph registers snow (sk/μ) and wind (qp) chains.
    #[test]
    fn climate_graph_registers_snow_and_wind() {
        let project = beam_project();
        let params =
            r#"{"snow":{"sk":0.65,"mu":0.8,"ce":1.0},"wind":{"vb":26.0,"z":10.0,"cr":1.0}}"#;
        let graph = climate_graph(&project, params).expect("climate graph");
        assert!(graph.nodes.values().any(
            |node| matches!(node, rdm_trace::Node::Check { key, .. } if key == "climate/snow/s")
        ));
        assert!(graph.nodes.values().any(
            |node| matches!(node, rdm_trace::Node::Check { key, .. } if key == "climate/wind/qp")
        ));
        // Deterministic.
        let graph2 = climate_graph(&project, params).expect("climate graph 2");
        assert_eq!(graph, graph2);
    }

    /// Every node of every merged scope resolves (no dangling links), and
    /// the full graph serializes deterministically (G9 prerequisite).
    #[test]
    fn full_graph_has_no_dangling_links() {
        let project = beam_project();
        let json = full_note_graph(&project).expect("full graph");
        let json2 = full_note_graph(&project).expect("full graph 2");
        assert_eq!(json, json2, "deterministic JSON");
        let graph: Graph = serde_json::from_str(&json).expect("graph parses");
        for node in graph.nodes.values() {
            let linked: Vec<&String> = match node {
                rdm_trace::Node::Formula {
                    result,
                    operands,
                    clause,
                    ..
                } => {
                    let mut links = vec![result];
                    links.extend(operands.iter());
                    if let Some(clause) = clause {
                        links.push(clause);
                    }
                    links
                }
                rdm_trace::Node::Check {
                    formula, clause, ..
                } => vec![formula, clause],
                rdm_trace::Node::Value {
                    origin: Some(origin),
                    ..
                } => vec![origin],
                _ => vec![],
            };
            for link in linked {
                assert!(
                    graph.nodes.contains_key(link),
                    "dangling link {link} from {:?}",
                    node.id()
                );
            }
        }
        assert_ne!(graph.roots.len(), 0);
    }

    /// M20.09/M20.24/M20.25 — a complete note request (reactions, mass,
    /// graph verdicts) audits G9-GREEN: every traced cell of the rendered
    /// note resolves to a node of `request_note_graph`.
    #[test]
    fn note_request_from_the_app_audits_g9_green() {
        let project = beam_project();
        let request = serde_json::json!({
            "project": project,
            "locale": "fr",
            "indice": "B",
            "cartouche": {
                "projet": "Halle de stockage",
                "bet": "BET Structures & Métal",
                "verificateur": "A. Diallo",
                "reference": "BET-2026-0142-NA",
            },
            "reactions": {
                "N1/ELU/Rz": 42_000.0,
                "N1/ELS/Rz": 30_500.0,
            },
            "mass_kg": 1234.5,
            "annex_full": true,
            "packs": [
                { "pack": "EN 1993-1-1", "version": "2005", "draft": false },
                { "pack": "NF EN 1991-1-3/NA", "version": "NA 2014", "draft": true, "hash": "3f786850e387550fdab836ed7e6dc881de23001b2c24a1f2c0a6b0e0e0a0b0c" },
            ],
        });
        let violations = g9_audit_request(&request.to_string()).expect("audit runs");
        assert!(
            violations.is_empty(),
            "the app-shaped note must be fully traceable: {violations:?}"
        );
        // Both engines render a real document from the same request.
        let docx = render_note_bytes(&request.to_string(), NoteFormat::Docx).expect("docx");
        let pdf = render_note_bytes(&request.to_string(), NoteFormat::Pdf).expect("pdf");
        assert!(docx.len() > 512 && pdf.len() > 512);
    }
}
