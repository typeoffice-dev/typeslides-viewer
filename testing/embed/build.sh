#!/usr/bin/env bash
# Builds the embedding's reference page into one folder:
#
#   testing/embed/build.sh <out folder> [<font folder>]
#
# The `typeslides-embed` module for wasm32 (`WEB_PROFILE`, the `release` profile by default,
# simd128 as the web viewer builds it), wasm-bindgen's web output with its `env` import pointed
# at apps/web's env.js, the loader (typeslides.js) and the reference host page
# (reference.html) beside it, and `fonts/`: a link to the font folder when one is named (the app
# font set, which slideglance-builder/scripts/fetch-fonts.py fetches). Needs cargo and
# wasm-bindgen (the version Cargo.lock pins) on PATH and the wasm32 C toolchain the viewer's
# CLAUDE.md names.
set -euo pipefail

out="${1:?usage: testing/embed/build.sh <out folder> [<font folder>]}"
fonts="${2:-}"
root="$(cd "$(dirname "$0")/../.." && pwd)"
here="$root/testing/embed"
target="${CARGO_TARGET_DIR:-$root/target}"
profile="${WEB_PROFILE:-release}"
# The module is published under the crate's name.
name="typeslides_embed"
built="$name"
# The names earlier versions published the loader and the module under, written beside them for
# one release so a page that loads them keeps working.
earlier_loader="slideglance.js"
earlier_name="slideglance_embed"

pinned="$(awk '/^name = "wasm-bindgen"$/ { getline; gsub(/version = |"/, ""); print; exit }' "$root/Cargo.lock")"
have="$(wasm-bindgen --version | awk '{ print $2 }')"
if [ "$pinned" != "$have" ]; then
  echo "build: wasm-bindgen $have does not match the $pinned Cargo.lock pins" >&2
  exit 1
fi

(cd "$root" && CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="-C target-feature=+simd128" \
  "${CARGO:-cargo}" build --profile "$profile" --target wasm32-unknown-unknown -p typeslides-embed)
mkdir -p "$out"
wasm-bindgen --target web --no-typescript --out-dir "$out" --out-name "$name" \
  "$target/wasm32-unknown-unknown/$profile/$built.wasm"
script="$out/$name.js"
if grep -q 'from "env"' "$script"; then
  sed -e 's|from "env"|from "./env.js"|' "$script" > "$script.page"
  mv -- "$script.page" "$script"
fi
cp -- "$root/apps/web/env.js" "$out/"
cp -- "$here/typeslides.js" "$here/reference.html" "$here/parity.html" "$here/hosted.html" "$here/show.html" "$out/"
printf '// The loader under its earlier name; it is typeslides.js.\nexport * from "./typeslides.js";\n' > "$out/$earlier_loader"
cp -- "$script" "$out/$earlier_name.js"
cp -- "$out/${name}_bg.wasm" "$out/${earlier_name}_bg.wasm"
if [ -n "$fonts" ]; then
  ln -sfn "$(cd "$fonts" && pwd)" "$out/fonts"
fi
echo "module  $(wc -c < "$out/${name}_bg.wasm" | tr -d ' ') bytes"
