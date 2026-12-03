set shell := ["bash", "-euo", "pipefail", "-c"]

# Gate G0: format, clippy, web lint & ratchet
lint:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --all-features -- -D warnings
    pnpm --filter web exec oxfmt --check
    ./apps/web/node_modules/.bin/oxfmt --check packages/ui/src
    pnpm --filter web exec oxlint --deny-warnings
    node scripts/lint-budget.mjs
    node scripts/check-brand.mjs

# Gate G1 & G6: physics AST audit (ratchet at 896, --deny-panic & --deny-web at 0)
lint-physics *ARGS:
    cargo run -q -p rdm-lint-physics -- --deny-panic --deny-web --budget 896 {{ARGS}}

# Gate G1 strict mode for newly authored crates/files
lint-physics-deny PATH:
    cargo run -q -p rdm-lint-physics -- --deny {{PATH}}

# Gate G4: regenerate oracle tests from human-signed data/clauses/registry.toml
gen-clauses:
    node scripts/gen-clause-tests.mjs
    git diff --exit-code crates/rdm-eurocode/tests/integration/generated_clause_oracles.rs

# Gate G3: formula-independent mechanical invariants (docs/INVARIANTS.md)
invariants:
    cargo nextest run --workspace --test "*invariants*" --no-fail-fast

# Gate G5: cross-module differential parity suite
parity:
    cargo nextest run --workspace --test "*parity*" --no-fail-fast

# Full local CI parity check before pushing
ci: lint lint-physics gen-clauses invariants parity
    cargo nextest run --workspace --all-features --no-fail-fast
    pnpm --filter web exec tsc --noEmit
    pnpm --filter web test:unit
    pnpm --filter web build
    pnpm --filter @rdm/docs build
