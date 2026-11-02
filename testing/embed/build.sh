#!/usr/bin/env bash
# Builds the embedding's test page into one folder:
#
#   testing/embed/build.sh <out folder> <pptx file>
#
# The `slideglance-embed` module for wasm32 (the `release` profile, simd128 as the web viewer
# builds it), wasm-bindgen's web output with its `env` import pointed at apps/web's env.js, this
# folder's index.html and hosted.html, and the deck the page opens as `deck.pptx`. Needs cargo and wasm-bindgen
# (the version Cargo.lock pins) on PATH and the wasm32 C toolchain the viewer's CLAUDE.md names.
set -euo pipefail

out="${1:?usage: testing/embed/build.sh <out folder> <pptx file>}"
deck="${2:?usage: testing/embed/build.sh <out folder> <pptx file>}"
root="$(cd "$(dirname "$0")/../.." && pwd)"
target="${CARGO_TARGET_DIR:-$root/target}"
name="slideglance_embed"

pinned="$(awk '/^name = "wasm-bindgen"$/ { getline; gsub(/version = |"/, ""); print; exit }' "$root/Cargo.lock")"
have="$(wasm-bindgen --version | awk '{ print $2 }')"
if [ "$pinned" != "$have" ]; then
  echo "build: wasm-bindgen $have does not match the $pinned Cargo.lock pins" >&2
  exit 1
fi

(cd "$root" && CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="-C target-feature=+simd128" \
  "${CARGO:-cargo}" build --release --target wasm32-unknown-unknown -p slideglance-embed)
mkdir -p "$out"
wasm-bindgen --target web --no-typescript --out-dir "$out" --out-name "$name" \
  "$target/wasm32-unknown-unknown/release/$name.wasm"
script="$out/$name.js"
if grep -q 'from "env"' "$script"; then
  sed -e 's|from "env"|from "./env.js"|' "$script" > "$script.page"
  mv -- "$script.page" "$script"
fi
cp -- "$root/apps/web/env.js" "$out/"
cp -- "$root/testing/embed/index.html" "$root/testing/embed/hosted.html" "$root/testing/embed/grid.html" "$out/"
cp -- "$deck" "$out/deck.pptx"
