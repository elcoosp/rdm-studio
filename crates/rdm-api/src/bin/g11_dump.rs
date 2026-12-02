//! M18.07 — G11 golden dump (native side): runs the shared golden set
//! through the typed API and writes
//! `{ cases: [{ name, fn, args, expected }] }` to stdout (or a file via
//! `g11_dump <path>`). The Node runner (`scripts/g11-compare.mjs`) calls
//! the same engine functions through the compiled WASM module with the
//! identical argument strings and compares the outputs to 1e-9 relative
//! (G11, `docs/ROADMAP.md` §2).
//!
//! Usage: `cargo run --release -p rdm-api --bin g11_dump -- target/g11-native.json`

fn main() {
    let cases = rdm_api::golden::golden_cases();
    let mut out = Vec::with_capacity(cases.len());
    for case in &cases {
        let expected = match rdm_api::golden::run_native(case) {
            Ok(value) => value,
            Err(message) => {
                eprintln!(
                    "g11_dump: case {} ({}) failed: {message}",
                    case.name, case.fn_name
                );
                std::process::exit(1);
            }
        };
        out.push(serde_json::json!({
            "name": case.name,
            "fn": case.fn_name,
            "args": case.args,
            "expected": expected,
        }));
    }
    let payload = serde_json::json!({ "cases": out });
    let rendered = serde_json::to_string_pretty(&payload).expect("serialize");
    match std::env::args().nth(1) {
        Some(path) => {
            // R5-ratified: CLI tool — surface the write error and exit nonzero.
            std::fs::write(&path, rendered).unwrap_or_else(|e| {
                eprintln!("g11_dump: cannot write {path}: {e}");
                std::process::exit(1);
            });
            println!("g11_dump: {} cases → {path}", out.len());
        }
        None => println!("{rendered}"),
    }
}
