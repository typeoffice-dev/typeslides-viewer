#!/bin/zsh
# The end-to-end lane a wave integration runs: builds the release desktop binary and the web
# page, then runs every scenario (run.mjs). See README.md.
#
#   SLIDEGLANCE_FONTS=<app font set> testing/e2e/run.sh --mockup <ui-mockup.html> [--mockup ...] \
#     --plan <plan.md> [--focus burst|keep] [--only features|desktop|web] [--scenario <prefix>]
#
# The cargo, wasm32 and wasm-bindgen setup is the workspace's: CARGO (default `cargo`),
# CARGO_TARGET_DIR (default <workspace>/target), CC_wasm32_unknown_unknown and
# AR_wasm32_unknown_unknown for the QuickJS build, and a wasm-bindgen CLI of the version
# Cargo.lock pins.
set -euo pipefail

HERE=${0:A:h}
ROOT=${HERE:h:h}
: "${SLIDEGLANCE_FONTS:?SLIDEGLANCE_FONTS names the app font set}"
CARGO=${CARGO:-cargo}
TARGET=${CARGO_TARGET_DIR:-$ROOT/target}
OUT=$TARGET/e2e
DIST=$OUT/dist

started=$(date +%s)
echo "▶ desktop binary (release)"
(cd "$ROOT" && "$CARGO" build --release -p slideglance-viewer-desktop)
echo "▶ web page (release, wasm32)"
(cd "$ROOT" && "$CARGO" build --release --target wasm32-unknown-unknown -p slideglance-viewer-web)
rm -rf -- "${DIST:?}"
mkdir -p "$DIST"
wasm-bindgen --target web --no-typescript --out-dir "$DIST" \
  "$TARGET/wasm32-unknown-unknown/release/slideglance-viewer-web.wasm"
cp "$ROOT/apps/web/index.html" "$ROOT/apps/web/env.js" "$DIST/"
built=$(date +%s)
echo "ℹ builds took $((built - started)) s"

(cd "$HERE" && npm ci --no-audit --no-fund --silent)
node "$HERE/run.mjs" \
  --binary "$TARGET/release/slideglance-viewer" \
  --dist "$DIST" \
  --fonts "$SLIDEGLANCE_FONTS" \
  --out "$OUT" \
  "$@"
echo "ℹ the lane took $(( $(date +%s) - started )) s"
