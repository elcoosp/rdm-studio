//! Gate G1 & G6: AST walker enforcing AGENTS.md R1-R4 & R7 via `syn`.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;
use syn::visit::{self, Visit};
use syn::{Attribute, ExprLit, ItemConst, ItemFn, ItemMod, Lit, Meta};
use walkdir::WalkDir;

#[derive(Default)]
struct Audit {
    violations: Vec<String>,
    clauses: HashMap<String, String>,
    unverified: Vec<String>,
    verified: usize,
}

struct FileVisitor<'a> {
    path: String,
    in_test: bool,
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
        let is_test = self.in_test || has_test_attr(&node.attrs);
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
        if !self.in_test
            && !self.path.ends_with("constants.rs")
            && let Lit::Float(lf) = &node.lit
            && !is_allowed_float(lf.base10_digits())
        {
            let line = lf.span().start().line;
            self.audit.violations.push(format!(
                "[R2] Inline magic float `{}` at {}:{}",
                lf.base10_digits(),
                self.path,
                line
            ));
        }
        visit::visit_expr_lit(self, node);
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

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let deny = args.iter().any(|a| a == "--deny");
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
    let roots = if targets.is_empty() {
        vec![PathBuf::from("crates")]
    } else {
        targets
    };
    let mut audit = Audit::default();
    for root in roots {
        for entry in WalkDir::new(&root).into_iter().filter_map(Result::ok) {
            let p = entry.path();
            if p.extension().is_some_and(|e| e == "rs")
                && !p.to_string_lossy().contains("rdm-lint-physics")
            {
                let Ok(src) = fs::read_to_string(p) else {
                    continue;
                };
                let p_str = p.to_string_lossy().to_string();
                check_oracle_comments(&p_str, &src, &mut audit);
                if let Ok(file) = syn::parse_file(&src) {
                    let mut v = FileVisitor {
                        path: p_str,
                        in_test: false,
                        audit: &mut audit,
                    };
                    v.visit_file(&file);
                }
            }
        }
    }
    println!(
        "rdm-lint-physics: verified={} unverified={} violations={}",
        audit.verified,
        audit.unverified.len(),
        audit.violations.len()
    );
    for u in &audit.unverified {
        println!("  [G6-QUARANTINE] {u}");
    }
    for v in &audit.violations {
        println!("  {v}");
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
    if deny && (!audit.violations.is_empty() || !audit.unverified.is_empty()) {
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}
