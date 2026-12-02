#!/usr/bin/env bash
set -euo pipefail

export RUSTFLAGS="${RUSTFLAGS:-} -C panic=abort -C strip=symbols"

if ! command -v cargo >/dev/null 2>&1; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable --target wasm32-unknown-unknown
fi
export PATH="$HOME/.cargo/bin:$PATH"
rustup target add wasm32-unknown-unknown

if ! command -v wasm-pack >/dev/null 2>&1; then
  curl -sSf https://rustwasm.github.io/wasm-pack/installer/init.sh | sh
fi

# A2-H4: fail with a clear message when the local oxide framework is absent
# instead of silently resolving a broken @oxide-fw/* dependency.
if [ ! -d ../oxide ]; then
  echo "error: ../oxide not found — @oxide-fw/* resolves to the local oxide framework." >&2
  echo "       Clone it next to rdm-studio or publish @oxide-fw/* and drop the link: override." >&2
  exit 1
fi

wasm-pack build bindings/rdm-wasm --target web --out-dir ../../apps/web/src/wasm-pkg
pnpm --filter @rdm-studio/ui build
pnpm --filter web exec tsr generate
pnpm --filter web i18n:compile
pnpm --filter web build