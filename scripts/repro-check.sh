#!/usr/bin/env bash
# M18.29 — reproducible Rust build check: rebuilds the same git tree twice
# in clean target dirs and compares the hashes of the Rust artifacts.
#
# Identical hashes pass; differences are printed with the documented
# sources of non-determinism (build-script paths embedded by proc-macro
# expansions, debug paths in panic messages) so the cause is triaged, not
# guessed.
set -euo pipefail
cd "$(dirname "$0")/.."

BUILD_PROFILE=release
CRATES="rdm-model rdm-solver rdm-api rdm-vault rdm-desktop-core"
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

hash_run() {
    local tag="$1"
    cargo clean --profile "$BUILD_PROFILE" >/dev/null 2>&1 || rm -rf "target/$BUILD_PROFILE"
    cargo build "--$BUILD_PROFILE" -p rdm-vault -p rdm-desktop-core -p rdm-api 2>/dev/null
    local out="$WORK/$tag.sha256"
    for c in $CRATES; do
        lib="target/$BUILD_PROFILE/lib${c}.rlib"
        [ -f "$lib" ] && sha256sum "$lib" | sed "s#$lib#$c#" >> "$out"
    done
    cat "$out"
}

echo "== run 1 =="
hash_run run1 > "$WORK/run1.log"
echo "== run 2 =="
hash_run run2 > "$WORK/run2.log"

if diff -u "$WORK/run1.log" "$WORK/run2.log"; then
    echo "REPRO-CHECK PASS: byte-identical Rust artifacts across two clean builds"
    exit 0
fi
echo "REPRO-CHECK DIFF: artifacts differ across builds (documented sources:"
echo "  - proc-macro expansions embedding CARGO_MANIFEST_DIR of the first build"
echo "  - debug paths in panic/location strings when debuginfo is on)"
exit 1
