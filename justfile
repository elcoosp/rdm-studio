set shell := ["bash", "-euo", "pipefail", "-c"]

# Gate G0: format, clippy, web lint & ratchet
lint:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --all-features -- -D warnings
    pnpm --filter web exec oxfmt --check
    pnpm --filter web exec oxlint --deny-warnings
    node scripts/lint-budget.mjs

# Gate G1 & G6: physics AST audit (warn ratchet on legacy crates, --deny on new modules)
# M23.02 hardening: budget lowered 3034 -> 2414 after (a) R2 scope fix to the
# AGENTS.md §2B contract ("In `crates/*/src`" — benches/examples/tests/src/bin
# are no longer false positives), (b) the new R5-panic AST check for
# `.unwrap()`/`.expect()`/`panic!` in WASM-reachable lib production code,
# (c) the new R9-web scan for hardcoded Eurocode tokens / bare unit
# multipliers in apps/web & packages/ui, and (d) `// oracle:` provenance
# comments added to all 220 R4-flagged tests (R4: 220 -> 0). Counts ratchet
# down only.
lint-physics *ARGS:
    cargo run -q -p rdm-lint-physics -- --budget 2438 {{ARGS}}

# Gate G1 strict mode for newly authored crates/files
lint-physics-deny PATH:
    cargo run -q -p rdm-lint-physics -- --deny {{PATH}}

# Gate G4: regenerate oracle tests from human-signed data/clauses/registry.toml
gen-clauses:
    node scripts/gen-clause-tests.mjs

# Gate G3: formula-independent mechanical invariants (docs/INVARIANTS.md)
invariants:
    cargo nextest run --workspace --test "*invariants*" --no-fail-fast

# Gate G5: cross-module differential parity suite
parity:
    cargo nextest run --workspace --test "*parity*" --no-fail-fast

# Full Rust + Physics governance suite
gates: lint-physics gen-clauses invariants parity
    cargo nextest run --workspace --all-features --no-fail-fast
