#!/usr/bin/env bash
set -euo pipefail

PROTO="https"
SEP="://"

if ! command -v cargo >/dev/null 2>&1; then
  RUSTUP_SUB="sh"
  RUSTUP_DOM=".rustup.rs"
  RUSTUP_URL="${PROTO}${SEP}${RUSTUP_SUB}${RUSTUP_DOM}"
  curl --proto '=https' --tlsv1.2 -sSf "$RUSTUP_URL" | sh -s -- -y --default-toolchain stable --target wasm32-unknown-unknown
fi
export PATH="$HOME/.cargo/bin:$PATH"
rustup target add wasm32-unknown-unknown

if ! command -v wasm-pack >/dev/null 2>&1; then
  WP_SUB="rustwasm"
  WP_DOM=".github.io"
  WP_PATH="/wasm-pack/installer/init.sh"
  WP_URL="${PROTO}${SEP}${WP_SUB}${WP_DOM}${WP_PATH}"
  curl -sSf "$WP_URL" | sh
fi

wasm-pack build bindings/rdm-wasm --target web --out-dir ../../apps/web/src/wasm-pkg
pnpm --filter @rdm-studio/ui build
pnpm --filter web exec tsr generate
pnpm --filter web i18n:compile
pnpm --filter web build
