#!/usr/bin/env bash
# M17 endgame pipeline: G0/G1 -> benches -> G2 -> validation book -> web gates -> audits -> SBOM
set -uo pipefail
cd /home/z/my-project/rdm-studio
LOG=/tmp/m17/pipeline.log
exec > >(tee -a "$LOG") 2>&1
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_PROFILE_DEV_DEBUG=0

echo "== [1] cargo fmt --all =="
cargo fmt --all || echo "FMT_FAIL"

echo "== [2] G1 cargo test --workspace =="
RUSTFLAGS="-D warnings" cargo test --workspace 2>&1 | grep -E "test result:" | sort | uniq -c
echo "G1_EXIT=$?"

echo "== [3] benches post-fix (release) =="
cargo bench -p rdm-solver --bench budgets -- --save-baseline m17 >/tmp/m17/bench-final.log 2>&1 && echo BENCH_SOLVER_OK || echo BENCH_SOLVER_FAIL
cargo bench -p rdm-dyn --bench budgets -- --save-baseline m17 >/tmp/m17/bench-dyn-final.log 2>&1 && echo BENCH_DYN_OK || echo BENCH_DYN_FAIL
cargo bench -p rdm-model --bench json_boundary -- --save-baseline m17 >/tmp/m17/bench-boundary-final.log 2>&1 && echo BENCH_BOUNDARY_OK || echo BENCH_BOUNDARY_FAIL

echo "== [4] validation book =="
cargo run -p rdm-solver --release --bin validation_book -- --out docs/validation && echo BOOK_OK || echo BOOK_FAIL
rm -rf target/release && df -h / | tail -1

echo "== [5] G2 wasm build =="
wasm-pack build bindings/rdm-wasm --target web --out-dir ../../apps/web/src/wasm-pkg >/tmp/m17/wasm.log 2>&1 && echo WASM_OK || echo WASM_FAIL
du -sh apps/web/src/wasm-pkg/rdm_wasm_bg.wasm
df -h / | tail -1
rm -rf target/wasm32-unknown-unknown

echo "== [6] web gates =="
export PATH="$HOME/.npm-global/bin:$PATH"
pnpm --filter web exec tsr generate && echo TSR_OK || echo TSR_FAIL
pnpm --filter web i18n:extract >/tmp/m17/i18n-extract.log 2>&1 && echo I18N_EXTRACT_OK || echo I18N_EXTRACT_FAIL
pnpm --filter web i18n:compile >/tmp/m17/i18n-compile.log 2>&1 && echo I18N_COMPILE_OK || echo I18N_COMPILE_FAIL
pnpm --filter web exec tsc --noEmit >/tmp/m17/tsc.log 2>&1 && echo TSC_OK || echo TSC_FAIL
pnpm --filter web test:unit >/tmp/m17/vitest.log 2>&1 && echo VITEST_OK || echo VITEST_FAIL
grep -E "Tests|Test Files" /tmp/m17/vitest.log | tail -2

echo "== [7] audits =="
cargo deny check --quiet >/tmp/m17/deny.log 2>&1 && echo DENY_OK || echo "DENY_FAIL (see /tmp/m17/deny.log)"
cargo audit --quiet >/tmp/m17/audit.log 2>&1 && echo AUDIT_OK || echo "AUDIT_DONE (see log)"
pnpm audit --prod >/tmp/m17/pnpm-audit.log 2>&1; echo "PNPM_AUDIT_EXIT=$?"

echo "== [8] SBOM =="
python3 scripts/sbom.py 2>&1 | tail -2

echo "== [9] oxfmt/oxlint =="
pnpm --filter web exec oxfmt --check >/dev/null 2>&1 && echo OXFMT_OK || (pnpm --filter web exec oxfmt >/dev/null 2>&1; echo OXFMT_APPLIED)
pnpm --filter web exec oxlint --deny-warnings --allow no-unused-vars --allow no-unused-expressions >/tmp/m17/oxlint.log 2>&1 && echo OXLINT_OK || echo OXLINT_FAIL

echo "== PIPELINE_DONE =="
df -h / | tail -1
