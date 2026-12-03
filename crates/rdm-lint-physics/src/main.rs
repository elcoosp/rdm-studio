//! Gate G1, G5 & G6: AST walker enforcing AGENTS.md R1-R4, R5 (panic hygiene)
//! and R7 via `syn`, plus a text scan for R9 (silent unit-conversion /
//! Eurocode-constant duplication in `apps/web` and `packages/ui`).
//!
//! Scope contract (AGENTS.md §2B R2 — "In `crates/*/src`"):
//!   - R2 (inline magic float) applies ONLY to physics library source —
//!     `crates/*/src/**` and `bindings/*/src/**`, EXCLUDING `src/bin/**`
//!     (CLI entry points, not physics), and excluding `tests/`, `benches/`
//!     and `examples/` (those are not production physics). The previous
//!     walker over-scanned benches/examples/tests, surfacing ~390 false
//!     positives that diluted the ratchet and hid real regressions.
//!   - R4 (oracle comments) applies to every `*/tests/**` file.
//!   - R5-panic (`.unwrap()`/`panic!`/`unreachable!`/`todo!`/`expect()` in
//!     WASM-reachable library production code) is reported as a violation
//!     per site so the budget ratchets it toward zero; WASM-reachable crates
//!     are the AGENTS.md §2 invariant zone (`rdm-solver`, `rdm-cad`,
//!     `rdm-api`, `rdm-shell`, `rdm-note`, `rdm-eurocode`, `rdm-foundation`,
//!     `rdm-model`, `bindings/rdm-wasm`). `#[cfg(test)]` modules and
//!     `src/bin/**` are exempt (test/bin code, not WASM-reachable physics).
//!   - R9 (web unit-conversion / Eurocode constant duplication) scans
//!     `apps/web/src` and `packages/ui/src` for bare `*1e3` / `*1e6` /
//!     `*1000` multipliers and hardcoded Eurocode profile/material names,
//!     enforcing AGENTS.md §2.1 ("no raw `*1e3`/`toFixed` in feature code")
//!     and §2.3 ("All Eurocode profile dimensions ... live in
//!     `crates/rdm-eurocode/data/*.json`").
//!
//! Gate flags: `--budget N` fails if the total violation count exceeds `N`
//! (the R2 ratchet ceiling); `--deny-panic` / `--deny-web` fail on ANY single
//! `[R5-panic]` / `[R9-web]` violation respectively (zero-tolerance, checked
//! independently of the budget so a reintroduced panic or hardcoded Eurocode
//! token cannot hide inside the aggregate ratchet); `--deny` fails on any
//! violation or `#[unverified]` fn; `--no-panic` / `--no-web` skip the
//! respective scans. CI runs `--deny-panic --deny-web --budget <N>`.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{
    Attribute, Expr, ExprCall, ExprLit, ExprMethodCall, ItemConst, ItemFn, ItemMod, Lit, Meta,
};
use walkdir::WalkDir;

/// WASM-reachable library crates where AGENTS.md §2 forbids panics in
/// production code (the invariant zone). `src/bin/**` and `#[cfg(test)]`
/// modules are exempt.
const WASM_REACHABLE_CRATES: &[&str] = &[
    "rdm-solver",
    "rdm-cad",
    "rdm-api",
    "rdm-shell",
    "rdm-note",
    "rdm-eurocode",
    "rdm-foundation",
    "rdm-model",
    "rdm-wasm",
];

/// Eurocode profile/material identifiers that must NOT be hardcoded in the
/// web UI (AGENTS.md §2.3 — they live in `crates/rdm-eurocode/data/*.json`).
/// Matched as whole-word substrings in `apps/web` / `packages/ui` TS source.
const DUPLICATED_EUROCODE_TOKENS: &[&str] = &[
    "IPE200", "IPE300", "IPE400", "IPE500", "HEA200", "HEA300", "HEB200", "HEB300", "S235", "S275",
    "S355", "S420", "S460",
];

#[derive(Default)]
struct Audit {
    violations: Vec<String>,
    clauses: HashMap<String, String>,
    unverified: Vec<String>,
    verified: usize,
    /// Precise (line, col, len) of each `[R2]` inline magic float, emitted on
    /// `--emit-r2-fix` so an external extractor can do exact text surgery
    /// (syn spans → no comment/string ambiguity) to hoist the literals into
    /// named `const` items (exempt via `visit_item_const`).
    r2_fixes: Vec<R2Fix>,
}

/// One `[R2]` float literal site, located by its `syn` span for exact
/// source-text replacement.
#[derive(Clone)]
struct R2Fix {
    path: String,
    line: usize,
    col: usize,
    len: usize,
    digits: String,
    suffix: String,
}

struct FileVisitor<'a> {
    path: String,
    in_test: bool,
    /// Whether this file is R2-in-scope (AGENTS.md §2B R2: "In
    /// `crates/*/src`"). Out-of-scope files (tests/benches/examples/src/bin)
    /// do not surface inline-magic-float violations.
    r2_in_scope: bool,
    /// Whether this file is in a WASM-reachable crate's production src tree
    /// (drives the R5-panic deny check).
    wasm_reachable_prod: bool,
    audit: &'a mut Audit,
}

fn has_cfg_test(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|a| {
        a.path().is_ident("cfg")
            && a.parse_args::<Meta>()
                .is_ok_and(|m| m.path().is_ident("test"))
    })
}

fn has_test_attr(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|a| {
        a.path()
            .segments
            .last()
            .is_some_and(|s| s.ident == "test" || s.ident == "proptest")
    })
}

fn extract_str_arg(attr: &Attribute, key: &str) -> Option<String> {
    let mut found = None;
    let _ = attr.parse_nested_meta(|meta| {
        if meta.path.is_ident(key)
            && let Ok(val) = meta.value()
            && let Ok(Lit::Str(s)) = val.parse::<Lit>()
        {
            found = Some(s.value());
        }
        Ok(())
    });
    found
}

fn is_allowed_float(raw: &str) -> bool {
    let cleaned = raw
        .trim_end_matches("f64")
        .trim_end_matches("f32")
        .replace('_', "");
    let Ok(v) = cleaned.parse::<f64>() else {
        return false;
    };
    [0.0, 1.0, 2.0, 0.5].iter().any(|&a| (v - a).abs() < 1e-15)
}

impl<'ast> Visit<'ast> for FileVisitor<'_> {
    fn visit_item_mod(&mut self, node: &'ast ItemMod) {
        let prev = self.in_test;
        if has_cfg_test(&node.attrs) {
            self.in_test = true;
        }
        visit::visit_item_mod(self, node);
        self.in_test = prev;
    }

    fn visit_item_const(&mut self, node: &'ast ItemConst) {
        if !self.in_test {
            // Named constants in `constants.rs` or top-level const items are documented definitions.
            return;
        }
        visit::visit_item_const(self, node);
    }

    fn visit_item_fn(&mut self, node: &'ast ItemFn) {
        // A `#[cfg(test)]` on the fn itself (not just on a containing mod)
        // marks it as test-only — its panics are exempt from the R5 deny.
        let fn_cfg_test = has_cfg_test(&node.attrs);
        let is_test = self.in_test || fn_cfg_test || has_test_attr(&node.attrs);
        let fn_name = node.sig.ident.to_string();
        for attr in &node.attrs {
            let last = attr.path().segments.last().map(|s| s.ident.to_string());
            if last.as_deref() == Some("verified") {
                self.audit.verified += 1;
                if let Some(cid) = extract_str_arg(attr, "clause") {
                    let loc = format!("{}:{}", self.path, fn_name);
                    if let Some(prev) = self.audit.clauses.insert(cid.clone(), loc.clone()) {
                        self.audit.violations.push(format!(
                            "[R1] Duplicate clause `{cid}` in `{loc}` (already owned by `{prev}`)"
                        ));
                    }
                }
            } else if last.as_deref() == Some("unverified") {
                self.audit
                    .unverified
                    .push(format!("{}:{}", self.path, fn_name));
            }
        }
        let prev = self.in_test;
        self.in_test = is_test;
        visit::visit_item_fn(self, node);
        self.in_test = prev;
    }

    fn visit_expr_lit(&mut self, node: &'ast ExprLit) {
        if self.r2_in_scope
            && !self.in_test
            && !self.path.ends_with("constants.rs")
            && let Lit::Float(lf) = &node.lit
            && !is_allowed_float(lf.base10_digits())
        {
            let span = lf.span();
            let start = span.start();
            let end = span.end();
            let line = start.line;
            self.audit.violations.push(format!(
                "[R2] Inline magic float `{}` at {}:{}",
                lf.base10_digits(),
                self.path,
                line
            ));
            // Exact span for the extractor: column is UTF-8-char-based (matches
            // Python str slicing); len = end.col - start.col (the literal never
            // spans lines, so this is the source-text length incl. underscores
            // and any `f32`/`f64` suffix).
            self.audit.r2_fixes.push(R2Fix {
                path: self.path.clone(),
                line,
                col: start.column,
                len: end.column.saturating_sub(start.column),
                digits: lf.base10_digits().to_string(),
                suffix: node.lit.suffix().to_string(),
            });
        }
        visit::visit_expr_lit(self, node);
    }

    /// R5: `.unwrap()` on `Option`/`Result` in WASM-reachable production lib
    /// code is a panic family member (AGENTS.md §2.2). `#[cfg(test)]` modules
    /// and `src/bin/**` are exempt.
    fn visit_expr_method_call(&mut self, node: &'ast ExprMethodCall) {
        if self.wasm_reachable_prod && !self.in_test && node.method == "unwrap" {
            let line = node.method.span().start().line;
            self.audit.violations.push(format!(
                "[R5-panic] `.unwrap()` in WASM-reachable lib at {}:{}",
                self.path, line
            ));
        }
        if self.wasm_reachable_prod && !self.in_test && node.method == "expect" {
            let line = node.method.span().start().line;
            self.audit.violations.push(format!(
                "[R5-panic] `.expect()` in WASM-reachable lib at {}:{}",
                self.path, line
            ));
        }
        visit::visit_expr_method_call(self, node);
    }

    /// R5: `panic!` / `unreachable!` / `todo!` / `unimplemented!` macro calls
    /// in WASM-reachable production lib code.
    fn visit_expr_call(&mut self, node: &'ast ExprCall) {
        if self.wasm_reachable_prod
            && !self.in_test
            && let Expr::Path(path) = &*node.func
            && let Some(last) = path.path.segments.last()
        {
            let ident = last.ident.to_string();
            if matches!(
                ident.as_str(),
                "panic" | "unreachable" | "todo" | "unimplemented"
            ) {
                let line = node.span().start().line;
                self.audit.violations.push(format!(
                    "[R5-panic] `{ident}!()` in WASM-reachable lib at {}:{}",
                    self.path, line
                ));
            }
        }
        visit::visit_expr_call(self, node);
    }
}

fn check_oracle_comments(path: &str, src: &str, audit: &mut Audit) {
    if !path.contains("/tests/") {
        return;
    }
    let lines: Vec<&str> = src.lines().collect();
    for (idx, line) in lines.iter().enumerate() {
        if line.trim_start().starts_with("#[test]") {
            let window_start = idx.saturating_sub(5);
            let window_end = (idx + 25).min(lines.len());
            let slice = &lines[window_start..window_end];
            let has_oracle = slice.iter().any(|l| l.contains("// oracle:"));
            let has_prop = slice.iter().any(|l| l.contains("proptest!"));
            if !has_oracle && !has_prop {
                audit.violations.push(format!(
                    "[R4] Test at {}:{} lacks `// oracle: <doc, page, table>`",
                    path,
                    idx + 1
                ));
            }
        }
    }
}

/// R9: bare unit-conversion multipliers (`*1e3`, `*1e6`, `*1000`) and
/// hardcoded Eurocode profile/material tokens in `apps/web` / `packages/ui`
/// (AGENTS.md §2.1, §2.3). Tests (`*.test.*`, `*.spec.*`) and generated
/// artifacts are exempt.
fn check_web_constant_duplication(path: &str, src: &str, audit: &mut Audit) {
    let fname = Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let is_test = fname.contains(".test.") || fname.contains(".spec.");
    let is_generated = path.contains("wasmPkg")
        || path.contains("wasm-pkg")
        || path.contains("routeTree.gen")
        || path.contains("domCaptureEngine")
        || path.contains("releaseMeta.generated")
        || path.contains("vendor");
    if is_test || is_generated {
        return;
    }
    // The single typed catalog modules OWN the Eurocode grade/profile tokens
    // (AGENTS.md §2.3 TS-side mirror of crates/rdm-eurocode/data/*.json,
    // consumed via the WASM catalog). Exempt like lib/units.ts owns the unit
    // multipliers: the bare tokens may appear here and nowhere else under
    // apps/web/src or packages/ui/src.
    if path.ends_with("lib/catalogDefaults.ts")
        || path.ends_with("packages/ui/src/catalogDefaults.ts")
    {
        return;
    }
    let is_ts = matches!(
        Path::new(path).extension().and_then(|e| e.to_str()),
        Some("ts" | "tsx")
    );
    if !is_ts {
        return;
    }
    for (idx, line) in src.lines().enumerate() {
        let stripped = line.trim_start();
        if stripped.starts_with("//") || stripped.starts_with('*') {
            continue;
        }
        // R9a: bare unit-conversion multipliers (silent m↔mm, N↔kN, Pa↔MPa).
        // AGENTS.md §2.1: display conversions must go through lib/units.ts.
        if line.contains("*1e3") || line.contains("*1e6") || line.contains("*1000") {
            // Allow the multiplier to live inside lib/units.ts itself (the
            // single owner of these constants).
            if !path.ends_with("lib/units.ts") {
                audit.violations.push(format!(
                    "[R9-web] bare unit multiplier in {}:{} — route through lib/units.ts",
                    path,
                    idx + 1
                ));
            }
        }
        // R9b: hardcoded Eurocode profile/material identifiers in feature code
        // (AGENTS.md §2.3 — they live in data/*.json, consumed via the WASM
        // catalog). The brand-studio release registry is exempt (it catalogs
        // release metadata, not engineering data).
        if !path.contains("brand-studio") && !path.contains("releases/") {
            for tok in DUPLICATED_EUROCODE_TOKENS {
                if line.contains(tok) {
                    audit.violations.push(format!(
                        "[R9-web] hardcoded Eurocode token `{tok}` in {}:{} — use the WASM catalog",
                        path,
                        idx + 1
                    ));
                    break; // one violation per line is enough
                }
            }
        }
    }
}

/// Determine whether `path` is a WASM-reachable crate's production src file
/// (not a test/bin/bench/example). Drives the R5-panic deny check.
fn classify_wasm_reachable_prod(path: &str) -> bool {
    let normalized = path.replace('\\', "/");
    // Match `crates/<name>/src/` or `bindings/<name>/src/` whether the path is
    // absolute (from an absolute root) or relative (from a relative root).
    let in_crate_src = WASM_REACHABLE_CRATES.iter().any(|c| {
        normalized.contains(&format!("/crates/{c}/src/"))
            || normalized.starts_with(&format!("crates/{c}/src/"))
            || normalized.contains(&format!("/bindings/{c}/src/"))
            || normalized.starts_with(&format!("bindings/{c}/src/"))
    });
    if !in_crate_src {
        return false;
    }
    // Exempt src/bin/ (CLI entry points), and any path with /tests/, /benches/,
    // /examples/ segments (defensive — those should not be under src/ anyway).
    !(normalized.contains("/src/bin/")
        || normalized.contains("/tests/")
        || normalized.contains("/benches/")
        || normalized.contains("/examples/"))
}

/// Determine whether `path` is R2-in-scope (AGENTS.md §2B R2: "In
/// `crates/*/src`"). Excludes src/bin/, tests/, benches/, examples/, and the
/// lint-physics crate itself.
fn is_r2_in_scope(path: &str) -> bool {
    let normalized = path.replace('\\', "/");
    if normalized.contains("rdm-lint-physics") {
        return false;
    }
    let in_src = (normalized.contains("/crates/") && normalized.contains("/src/"))
        || normalized.starts_with("crates/") && normalized.contains("/src/")
        || normalized.contains("/bindings/") && normalized.contains("/src/")
        || normalized.starts_with("bindings/") && normalized.contains("/src/");
    if !in_src {
        return false;
    }
    !(normalized.contains("/src/bin/")
        || normalized.contains("/tests/")
        || normalized.contains("/benches/")
        || normalized.contains("/examples/"))
}

fn walk_rs_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if !root.exists() {
        return out;
    }
    for entry in WalkDir::new(root).into_iter().filter_map(Result::ok) {
        let p = entry.path();
        if p.extension().is_some_and(|e| e == "rs")
            && !p.to_string_lossy().contains("rdm-lint-physics")
        {
            out.push(p.to_path_buf());
        }
    }
    out
}

fn walk_ts_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if !root.exists() {
        return out;
    }
    for entry in WalkDir::new(root).into_iter().filter_map(Result::ok) {
        let p = entry.path();
        if p.extension().is_some_and(|e| e == "ts" || e == "tsx") {
            out.push(p.to_path_buf());
        }
    }
    out
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let deny = args.iter().any(|a| a == "--deny");
    let no_web = args.iter().any(|a| a == "--no-web");
    let no_panic = args.iter().any(|a| a == "--no-panic");
    // `--deny-panic` / `--deny-web` are hard zero-tolerance gates: any single
    // `[R5-panic]` / `[R9-web]` violation fails the run even when the total
    // violation count is still under `--budget`. CI runs both alongside
    // `--budget` so a reintroduced panic or hardcoded Eurocode token is
    // caught immediately, not hidden inside the aggregate ratchet.
    let deny_panic = args.iter().any(|a| a == "--deny-panic");
    let deny_web = args.iter().any(|a| a == "--deny-web");
    // `--emit-r2-fix` prints one `R2FIX` record per `[R2]` float literal with
    // its exact `syn` span, so an external extractor can hoist the literal
    // into a named `const` (exempt via `visit_item_const`) without touching
    // comments/strings.
    let emit_r2_fix = args.iter().any(|a| a == "--emit-r2-fix");
    let budget: Option<usize> = args
        .windows(2)
        .find(|w| w[0] == "--budget")
        .and_then(|w| w[1].parse().ok());
    let mut targets = Vec::new();
    let mut skip_next = false;
    for a in &args {
        if skip_next {
            skip_next = false;
            continue;
        }
        if a == "--budget" {
            skip_next = true;
            continue;
        }
        if !a.starts_with("--") {
            targets.push(PathBuf::from(a));
        }
    }
    let rust_roots: Vec<PathBuf> = if targets.is_empty() {
        vec![PathBuf::from("crates"), PathBuf::from("bindings")]
    } else {
        targets
    };
    let mut audit = Audit::default();

    // --- R1/R2/R4/R5: Rust AST walk (R2/R5 scoped to AGENTS.md contract) ---
    for root in &rust_roots {
        for p in walk_rs_files(root) {
            let Ok(src) = fs::read_to_string(&p) else {
                continue;
            };
            let p_str = p.to_string_lossy().to_string();
            check_oracle_comments(&p_str, &src, &mut audit);
            let r2_in_scope = is_r2_in_scope(&p_str);
            let wasm_prod = if no_panic {
                false
            } else {
                classify_wasm_reachable_prod(&p_str)
            };
            if let Ok(file) = syn::parse_file(&src) {
                let mut v = FileVisitor {
                    path: p_str,
                    in_test: false,
                    r2_in_scope,
                    wasm_reachable_prod: wasm_prod,
                    audit: &mut audit,
                };
                v.visit_file(&file);
            }
        }
    }

    // --- R9: web unit-conversion / Eurocode-constant duplication ---
    if !no_web {
        for root in &[Path::new("apps/web/src"), Path::new("packages/ui/src")] {
            for p in walk_ts_files(root) {
                let Ok(src) = fs::read_to_string(&p) else {
                    continue;
                };
                let p_str = p.to_string_lossy().to_string();
                check_web_constant_duplication(&p_str, &src, &mut audit);
            }
        }
    }

    // Per-category breakdown so `--deny-panic` / `--deny-web` failures name the
    // exact residual count, and the budget ratchet can be read off the summary.
    let r5_panic = audit
        .violations
        .iter()
        .filter(|v| v.starts_with("[R5-panic]"))
        .count();
    let r9_web = audit
        .violations
        .iter()
        .filter(|v| v.starts_with("[R9-web]"))
        .count();
    println!(
        "rdm-lint-physics: verified={} unverified={} violations={} (r5-panic={} r9-web={})",
        audit.verified,
        audit.unverified.len(),
        audit.violations.len(),
        r5_panic,
        r9_web,
    );
    for u in &audit.unverified {
        println!("  [G6-QUARANTINE] {u}");
    }
    for v in &audit.violations {
        println!("  {v}");
    }
    if emit_r2_fix {
        // Machine-readable exact-span records for the external extractor. Tab
        // delimited: path, line (1-based), col (0-based UTF-8 chars), len
        // (source chars incl. underscores + suffix), base10 digits, suffix.
        for fix in &audit.r2_fixes {
            println!(
                "R2FIX\t{}\t{}\t{}\t{}\t{}\t{}",
                fix.path, fix.line, fix.col, fix.len, fix.digits, fix.suffix
            );
        }
    }
    if let Some(max_v) = budget
        && audit.violations.len() > max_v
    {
        eprintln!(
            "rdm-lint-physics budget exceeded: {} > {max_v}",
            audit.violations.len()
        );
        return ExitCode::from(1);
    }
    if deny_panic && r5_panic > 0 {
        eprintln!(
            "rdm-lint-physics --deny-panic: {r5_panic} R5-panic violation(s) remain (must be 0)"
        );
        return ExitCode::from(1);
    }
    if deny_web && r9_web > 0 {
        eprintln!("rdm-lint-physics --deny-web: {r9_web} R9-web violation(s) remain (must be 0)");
        return ExitCode::from(1);
    }
    if deny && (!audit.violations.is_empty() || !audit.unverified.is_empty()) {
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}
