//! M20 wasm exports — BET note generation, trace graph, visa and
//! revision diff (thin facades over `rdm-api::tracegraph` + `rdm-note`).

use wasm_bindgen::prelude::*;

use crate::to_js;

/// M20 — the full calculation graph of one project (EC3 member checks,
/// EN 1990 actions/ψ, climate, stability) as JSON for the "Why?" drawer
/// and the G9 harness.
///
/// # Errors
///
/// Returns a fault-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn trace_graph_json(project_json: &str) -> Result<JsValue, JsValue> {
    to_js(rdm_api::tracegraph::full_note_graph(project_json))
}

/// M20.03 — the EC3 member-check graph of ONE member (§6.2.x / §6.3.x)
/// as JSON for the "Why?" drawer: clicking any check ratio of beam `n`
/// resolves its transitive chain against this graph.
///
/// # Errors
///
/// Returns a fault-shaped `JsValue` on malformed payloads / solve failures.
#[wasm_bindgen]
pub fn trace_member_graph(project_json: &str, beam_index: usize) -> Result<JsValue, JsValue> {
    // AGENTS.md §2.4: `serde_wasm_bindgen` turns `Graph.nodes` (a BTreeMap)
    // into a JS `Map`, which the worker's JSON transport flattens to `{}`.
    // Serialize the graph to a JSON string so the plain-object shape survives.
    match rdm_api::tracegraph::member_check_graph(project_json, beam_index) {
        Ok(graph) => serde_json::to_string(&graph)
            .map(|json| JsValue::from_str(&json))
            .map_err(|e| JsValue::from_str(&format!("graph serialize: {e}"))),
        Err(fault) => serde_wasm_bindgen::to_value(&fault).map_err(Into::into),
    }
}

/// M20.10 — the "Why?" chain of one trace id: the transitive ancestors
/// (check → formula → value → inputs → clause) as JSON.
///
/// # Errors
///
/// Returns a fault-shaped `JsValue` on malformed payloads / unknown id.
#[wasm_bindgen]
pub fn trace_why_chain(graph_json: &str, trace_id: &str) -> Result<JsValue, JsValue> {
    let graph: rdm_trace::Graph = serde_json::from_str(graph_json)
        .map_err(|e| JsValue::from_str(&format!("bad graph: {e}")))?;
    let chain: Vec<&rdm_trace::Node> = graph
        .ancestors_of(&trace_id.to_owned())
        .iter()
        .filter_map(|id| graph.get(id))
        .collect();
    serde_wasm_bindgen::to_value(&chain).map_err(Into::into)
}

/// M20.21/M20.28 — the chapter registry of one trade preset (or the
/// default layout for any other value): ordered `{id, enabled, format}`
/// entries with the ENGINE-resolved print format (A4/A3, portrait /
/// landscape) — the web layer never re-derives layout rules.
///
/// # Errors
///
/// Never fails; returns the default layout for unknown presets.
#[wasm_bindgen]
pub fn note_layout_json(preset: &str) -> Result<JsValue, JsValue> {
    use rdm_note::chapters::{ChapterId, NoteLayout};
    use rdm_note::presets::TradePreset;
    let layout = match preset {
        "charpente" => TradePreset::Charpente.layout(),
        "levage" => TradePreset::Levage.layout(),
        "naval" => TradePreset::Naval.layout(),
        "genie_civil" => TradePreset::GenieCivil.layout(),
        _ => NoteLayout::default_layout(),
    };
    let chapters: Vec<serde_json::Value> = layout
        .chapters
        .iter()
        .map(|entry| {
            let format = if entry.id == ChapterId::AnnexeTrace {
                "a3-landscape"
            } else if entry.id.prefers_landscape() {
                "a4-landscape"
            } else {
                "a4-portrait"
            };
            serde_json::json!({ "id": entry.id, "enabled": entry.enabled, "format": format })
        })
        .collect();
    to_js(Ok(chapters))
}

/// M20.13–M20.30 — assembles + renders the BET note as `.docx` bytes.
/// `request_json` = `{project, locale, indice, cartouche, layout,
/// packs, reactions, verdicts, mass_kg, free_texts, figures}` (the
/// builder fills every chapter; numbers must ride trace ids — G9 audits
/// client-side via `note_g9_audit`).
///
/// # Errors
///
/// Returns a fault-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn note_generate_docx(request_json: &str) -> Result<Vec<u8>, JsValue> {
    let bytes =
        rdm_api::tracegraph::render_note_bytes(request_json, rdm_api::tracegraph::NoteFormat::Docx)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
    Ok(bytes)
}

/// M20.13–M20.30 — the same note as PDF/A-2b-oriented bytes.
///
/// # Errors
///
/// Returns a fault-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn note_generate_pdf(request_json: &str) -> Result<Vec<u8>, JsValue> {
    let bytes =
        rdm_api::tracegraph::render_note_bytes(request_json, rdm_api::tracegraph::NoteFormat::Pdf)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
    Ok(bytes)
}

/// M20.16 — derives a visa keypair from a 32-byte hex seed.
///
/// # Errors
///
/// Returns a `JsValue` on malformed seeds.
#[wasm_bindgen]
pub fn note_visa_keypair(seed_hex: &str) -> Result<JsValue, JsValue> {
    let seed = seed_bytes(seed_hex)?;
    let (public_hex, secret_hex) = rdm_note::visa::keypair_from_seed(&seed);
    to_js(Ok(
        serde_json::json!({ "publicKey": public_hex, "secretKey": secret_hex }),
    ))
}

/// M20.16 — signs a note identity over the rendered document bytes.
/// `meta_json` = `{reference, indice, model_hash, checker, date}`.
///
/// # Errors
///
/// Returns a `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn note_visa_sign_bytes(
    meta_json: &str,
    document_bytes: &[u8],
    seed_hex: &str,
) -> Result<JsValue, JsValue> {
    let seed = seed_bytes(seed_hex)?;
    let meta: serde_json::Value = serde_json::from_str(meta_json)
        .map_err(|e| JsValue::from_str(&format!("bad meta: {e}")))?;
    // R5-ratified: optional visa metadata fields (reference/indice/
    // model_hash/checker/date); absent → empty string is the documented
    // "unsigned field" contract (rule 2), not physics fabrication.
    let payload = rdm_note::visa::VisaPayload {
        reference: meta["reference"].as_str().unwrap_or_default().to_owned(),
        indice: meta["indice"].as_str().unwrap_or_default().to_owned(),
        model_hash: meta["model_hash"].as_str().unwrap_or_default().to_owned(),
        content_hash: rdm_note::visa::content_hash(document_bytes),
        checker: meta["checker"].as_str().unwrap_or_default().to_owned(),
        date: meta["date"].as_str().unwrap_or_default().to_owned(),
    };
    to_js(Ok(rdm_note::visa::sign(&payload, &seed)))
}

/// M20.16 — verifies a visa against document bytes (`false` ⇒
/// « visa invalide »).
///
/// # Errors
///
/// Returns a `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn note_visa_verify_bytes(visa_json: &str, document_bytes: &[u8]) -> Result<bool, JsValue> {
    let visa: rdm_note::visa::Visa = serde_json::from_str(visa_json)
        .map_err(|e| JsValue::from_str(&format!("bad visa: {e}")))?;
    Ok(rdm_note::visa::verify(&visa, &rdm_note::visa::content_hash(document_bytes)).is_ok())
}

/// M20.30 — « verify note »: matches a rendered docx/pdf against the
/// project's canonical fingerprint.
///
/// # Errors
///
/// Returns a `JsValue` when the document embeds no hash.
#[wasm_bindgen]
pub fn note_verify_bytes(document_bytes: &[u8], project_json: &str) -> Result<bool, JsValue> {
    let hash = rdm_api::export::project_fingerprint(project_json)
        .map_err(|e| JsValue::from_str(&e.message))?;
    rdm_note::integrity::verify_note(document_bytes, &hash)
        .map_err(|e| JsValue::from_str(&e.to_string()))
}

/// M20.15 — « tableau des évolutions » between two note snapshots.
///
/// # Errors
///
/// Returns a `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn note_revision_diff(from_json: &str, to_json: &str) -> Result<JsValue, JsValue> {
    let from: rdm_note::revisions::NoteSnapshot = serde_json::from_str(from_json)
        .map_err(|e| JsValue::from_str(&format!("bad snapshot: {e}")))?;
    let to: rdm_note::revisions::NoteSnapshot = serde_json::from_str(to_json)
        .map_err(|e| JsValue::from_str(&format!("bad snapshot: {e}")))?;
    to_js(Ok(rdm_note::revisions::diff_snapshots(&from, &to)))
}

/// G9 client-side audit: audits a rendered note request against the
/// project graph (empty list = fully traceable).
///
/// # Errors
///
/// Returns a `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn note_g9_audit(request_json: &str) -> Result<JsValue, JsValue> {
    rdm_api::tracegraph::g9_audit_request(request_json)
        .map_err(|e| JsValue::from_str(&e.to_string()))
        .and_then(|violations| to_js(Ok(violations)))
}

fn seed_bytes(seed_hex: &str) -> Result<[u8; 32], JsValue> {
    let text = seed_hex.trim();
    if text.len() != 64 || !text.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(JsValue::from_str("seed must be 64 hex chars (32 bytes)"));
    }
    let mut seed = [0u8; 32];
    for (index, byte) in seed.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[index * 2..index * 2 + 2], 16)
            .map_err(|_| JsValue::from_str("bad seed hex"))?;
    }
    Ok(seed)
}
