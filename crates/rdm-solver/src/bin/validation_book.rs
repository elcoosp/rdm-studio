//! M17.09 — Validation Book generator: runs the live suite and writes
//! `docs/validation/book.json` plus a static bilingual `index.html` page.
//!
//! Usage: `cargo run -p rdm-solver --release --bin validation_book -- \
//!   [--commit <sha>] [--out <dir>]` (defaults: current `git rev-parse
//! HEAD`, `docs/validation`).

use std::fs;
use std::path::Path;
use std::path::PathBuf;

use rdm_solver::validation_book::{BookEntry, build_book};

fn git_commit() -> String {
    let Ok(out) = std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .output()
    else {
        return "unknown".to_owned();
    };
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn row(entry: &BookEntry, lang: &str) -> String {
    let inputs = if lang == "fr" {
        entry.inputs_fr
    } else {
        entry.inputs_en
    };
    let verdict = if entry.passed { "✓ OK" } else { "✗ FAIL" };
    let badge = if entry.passed {
        "color:#166534"
    } else {
        "color:#b91c1c"
    };
    format!(
        "<tr><td><code>{id}</code></td><td>{title}</td><td>{inputs}</td>\
<td>{expected:e}&nbsp;{unit}</td><td>{computed:e}&nbsp;{unit}</td>\
<td>{error:.2e}</td><td style=\"{badge}\">{verdict}</td>\
<td class=\"src\">{reference}</td></tr>",
        id = escape(entry.id),
        title = escape(entry.title),
        inputs = escape(inputs),
        expected = entry.expected,
        computed = entry.computed,
        unit = escape(entry.unit),
        error = entry.error,
        reference = escape(entry.reference),
    )
}

fn page(book: &rdm_solver::validation_book::ValidationBook) -> String {
    let fr_rows: String = book.entries.iter().map(|e| row(e, "fr")).collect();
    let en_rows: String = book.entries.iter().map(|e| row(e, "en")).collect();
    let passed = book.entries.iter().filter(|e| e.passed).count();
    let n = book.entries.len();
    format!(
        r#"<!DOCTYPE html>
<html lang="fr">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Livre de validation — {brand} / Validation Book</title>
<style>
  :root {{ color-scheme: light; }}
  body {{ font-family: Inter, system-ui, sans-serif; color: #0F172A; background: #F8FAFC; margin: 0; padding: 2rem 1rem; }}
  main {{ max-width: 72rem; margin: 0 auto; }}
  h1 {{ font-size: 1.5rem; }}
  .meta {{ font-size: 0.85rem; color: #475569; }}
  table {{ border-collapse: collapse; width: 100%; background: #FFFFFF; border: 1px solid #E2E8F0; font-size: 0.8rem; }}
  th, td {{ border: 1px solid #E2E8F0; padding: 0.4rem 0.5rem; text-align: left; vertical-align: top; }}
  th {{ background: #F1F5F9; font-weight: 600; }}
  td.src {{ color: #475569; font-size: 0.72rem; }}
  code {{ background: #F1F5F9; padding: 0 0.2rem; }}
  h2 {{ margin-top: 2.5rem; font-size: 1.1rem; }}
  .wrap {{ overflow-x: auto; }}
</style>
</head>
<body>
<main>
<h1>Livre de validation / Validation Book — {brand}</h1>
<p class="meta">{passed}/{n} entrées au seuil · commit <code>{commit}</code> · généré par <code>rdm-solver/src/bin/validation_book.rs</code> · {milestone}</p>

<h2>Français — 41 entrées en forme fermée (exécution live)</h2>
<p>Chaque entrée exécute le benchmark à la génération : la valeur « calculée » vient du solveur tel que publié, la « valeur attendue » de la forme fermée de la source citée.</p>
<div class="wrap"><table>
<thead><tr><th>ID</th><th>Benchmark</th><th>Données d'entrée</th><th>Attendu</th><th>Calculé</th><th>Erreur rel.</th><th>Verdict</th><th>Source</th></tr></thead>
<tbody>
{fr_rows}
</tbody></table></div>

<h2>English — 41 closed-form entries (executed live)</h2>
<p>Every entry runs at generation time: the "computed" value comes from the solver as published, the "expected" value from the cited closed form.</p>
<div class="wrap"><table>
<thead><tr><th>ID</th><th>Benchmark</th><th>Inputs</th><th>Expected</th><th>Computed</th><th>Rel. error</th><th>Verdict</th><th>Source</th></tr></thead>
<tbody>
{en_rows}
</tbody></table></div>

<p class="meta">Familles complémentaires (M13–M16) : benchmarks MacNeal–Harder / Scordelis–Lo / pinched cylinder (<code>crates/rdm-shell/tests/shell_benchmarks.rs</code>, FX-SHELL), RDM6-01…08 (Debard §6.1–6.8, <code>crates/rdm-solver/tests/rdm6_benchmarks.rs</code>), EC7 fondations (FX-EC7), dynamique (Newmark, <code>crates/rdm-dyn</code>) — sources citées dans chaque fichier de test et fixture <code>docs/fixtures/</code>.</p>
</main>
</body>
</html>
"#,
        passed = passed,
        n = n,
        commit = escape(&book.commit),
        milestone = escape(book.milestone),
        fr_rows = fr_rows,
        en_rows = en_rows,
        brand = rdm_model::brand::BRAND_NAME,
    )
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut commit = git_commit();
    let mut out = PathBuf::from("docs/validation");
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--commit" if i + 1 < args.len() => {
                commit.clone_from(&args[i + 1]);
                i += 1;
            }
            "--out" if i + 1 < args.len() => {
                out = PathBuf::from(&args[i + 1]);
                i += 1;
            }
            other => {
                eprintln!("unknown arg {other}");
                std::process::exit(2);
            }
        }
        i += 1;
    }
    let book = build_book(&commit);
    // R5-ratified: CLI tool — fatal dev-tool error on mkdir failure.
    fs::create_dir_all(&out).unwrap_or_else(|e| panic!("mkdir {}: {e}", out.display()));
    // R5-ratified: serialization of a well-formed ValidationBook cannot fail; panic is the dev-tool exit.
    let json = serde_json::to_string_pretty(&book).unwrap_or_else(|e| panic!("json: {e}"));
    write_outputs(&out, &book, &json);
    println!(
        "validation book: {} entries, {} passing -> {}/book.json + index.html",
        book.entries.len(),
        book.entries.iter().filter(|e| e.passed).count(),
        out.display()
    );
}

fn write_outputs(out: &Path, book: &rdm_solver::validation_book::ValidationBook, json: &str) {
    // R5-ratified: CLI tool — fatal dev-tool error on book.json write failure.
    fs::write(out.join("book.json"), json).unwrap_or_else(|e| panic!("write book.json: {e}"));
    // R5-ratified: CLI tool — fatal dev-tool error on index.html write failure.
    fs::write(out.join("index.html"), page(book))
        .unwrap_or_else(|e| panic!("write index.html: {e}"));
}
