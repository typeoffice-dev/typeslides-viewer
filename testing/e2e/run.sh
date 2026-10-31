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
# The scenarios that open a presentation protected with a password encrypt their copies with it.
(cd "$ROOT" && "$CARGO" build --release -p slideglance-viewer --example encrypt_pptx)
echo "▶ web page (release, wasm32)"
# The page as scripts/build-web.sh builds it (its `env` import rewritten so the page starts),
# at the quicker release profile and without wasm-opt, which only shrink it.
rm -rf -- "${DIST:?}"
WEB_PROFILE=release WEB_OPT=0 CARGO="$CARGO" CARGO_TARGET_DIR="$TARGET" "$ROOT/scripts/build-web.sh" "$DIST"
built=$(date +%s)
echo "ℹ builds took $((built - started)) s"

# playwright-core is installed once from the lockfile; a later run uses it offline as long as
# the lockfile is the one it was installed from.
LOCK_HASH=$(shasum -a 256 "$HERE/package-lock.json" | cut -d' ' -f1)
if [[ ! -d "$HERE/node_modules/playwright-core" || "$(cat "$HERE/node_modules/.lane-lock" 2>/dev/null)" != "$LOCK_HASH" ]]; then
  (cd "$HERE" && npm ci --no-audit --no-fund --silent)
  print -r -- "$LOCK_HASH" > "$HERE/node_modules/.lane-lock"
fi
node "$HERE/run.mjs" \
  --binary "$TARGET/release/slideglance-viewer" \
  --dist "$DIST" \
  --fonts "$SLIDEGLANCE_FONTS" \
  --out "$OUT" \
  "$@"
echo "ℹ the lane took $(( $(date +%s) - started )) s"
