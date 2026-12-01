#!/usr/bin/env bash
# Builds the web viewer's static page into one folder:
#
#   scripts/build-web.sh <out folder> [<font folder>]
#
# `WEB_PROFILE` names another cargo profile (`release` builds in minutes, for checks; the
# page served takes the default, `web-release`); `WEB_OPT=0` leaves out wasm-opt and the
# compressed copies, which take most of a check build's time.
#
# 1. the module, with the `web-release` profile (fat LTO, one codegen unit, opt-level "z",
#    no debug data, symbols stripped, panics abort) and simd128, which the raster engine runs at
#    on wasm32 (slideglance-builder's Cargo.toml, the `vello_cpu` note);
# 2. wasm-bindgen's web output, without the name and producers sections;
# 3. wasm-opt -Oz over the module (binaryen 133), with the module's target features;
# 4. the page: index.html and env.js, the generated script's `env` import rewritten to the
#    relative "./env.js" so the page needs no import map; into index.html go the text it shows
#    before the viewer runs (scripts/page-text.py: the viewer's `viewer-web-loading-*` and
#    `viewer-web-startup-*` resources in every language), the module's size, which its
#    loading bar divides the downloaded bytes by when they come compressed, and the SlideGlance
#    mark it assembles (typecore-look's assets/slideglance-mark.svg);
# 5. `<module>.br` and `<module>.gz` beside the module, which scripts/serve-web.py hands to a
#    browser that accepts them;
# 6. `fonts/`: a link to the font folder when one is named (the app font set, which
#    slideglance-builder/scripts/fetch-fonts.py fetches).
#
# The size of the module after each step is printed in bytes. Needs cargo, wasm-bindgen (the
# version Cargo.lock pins), wasm-opt, brotli and gzip on PATH; the wasm32 C build takes a clang
# with the wasm32 target in CC_wasm32_unknown_unknown and AR_wasm32_unknown_unknown (the
# workspace CLAUDE.md). Runs on macOS and Linux.
set -euo pipefail

out="${1:?usage: scripts/build-web.sh <out folder> [<font folder>]}"
fonts="${2:-}"
root="$(cd "$(dirname "$0")/.." && pwd)"
target="${CARGO_TARGET_DIR:-$root/target}"
name="slideglance-viewer-web"
profile="${WEB_PROFILE:-web-release}"
optimise="${WEB_OPT:-1}"
cargo_bin="${CARGO:-cargo}"

for tool in wasm-bindgen $([ "${WEB_OPT:-1}" = 1 ] && echo wasm-opt brotli gzip); do
  command -v "$tool" >/dev/null || { echo "build-web: $tool is not on PATH" >&2; exit 1; }
done
pinned="$(awk '/^name = "wasm-bindgen"$/ { getline; gsub(/version = |"/, ""); print; exit }' "$root/Cargo.lock")"
have="$(wasm-bindgen --version | awk '{ print $2 }')"
if [ "$pinned" != "$have" ]; then
  echo "build-web: wasm-bindgen $have does not match the $pinned Cargo.lock pins" >&2
  exit 1
fi

size() { wc -c < "$1" | tr -d ' '; }

(cd "$root" && CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="-C target-feature=+simd128" \
  "$cargo_bin" build --profile "$profile" --target wasm32-unknown-unknown -p "$name")
built="$target/wasm32-unknown-unknown/$profile/$name.wasm"
echo "cargo ($profile)     $(size "$built")"

mkdir -p "$out"
wasm-bindgen --target web --no-typescript --remove-name-section --remove-producers-section \
  --out-dir "$out" --out-name "$name" "$built"
module="$out/${name}_bg.wasm"
echo "wasm-bindgen            $(size "$module")"

# The features the module is built with (rustc's wasm32 defaults and simd128), named since the stripped
# module carries no target-features section for wasm-opt to read; viewer.md 「웹」 states the
# browsers that have them all.
features=(--enable-simd --enable-reference-types --enable-bulk-memory --enable-bulk-memory-opt
  --enable-multivalue --enable-sign-ext --enable-nontrapping-float-to-int --enable-mutable-globals)
if [ "$optimise" = 1 ]; then
  wasm-opt -Oz "${features[@]}" --strip-debug --strip-producers "$module" -o "$module.opt"
  mv -- "$module.opt" "$module"
  echo "wasm-opt -Oz            $(size "$module")"
fi

script="$out/$name.js"
grep -q 'from "env"' "$script" || { echo "build-web: $script imports no \"env\"" >&2; exit 1; }
sed -e 's|from "env"|from "./env.js"|' "$script" > "$script.page"
mv -- "$script.page" "$script"
cp -- "$root/apps/web/env.js" "$out/"
# The TypeCORE commit Cargo.toml pins, found through the manifest of one of its crates (a sibling
# checkout when the folder's cargo config patches it).
typecore_root="$(cd "$root" && "$cargo_bin" metadata --format-version 1 | python3 -I -c '
import json, os, sys
for package in json.load(sys.stdin)["packages"]:
    if package["name"] == "typecore-l10n":
        print(os.path.dirname(os.path.dirname(os.path.dirname(package["manifest_path"]))))
        break
')"
[ -d "$typecore_root/crates/typecore-l10n" ] || { echo "build-web: no TypeCORE checkout found" >&2; exit 1; }
text="$(python3 -I "$root/scripts/page-text.py" "$root/crates/slideglance-viewer/strings" \
  "$typecore_root/crates/typecore-l10n/src/lib.rs" viewer-web-loading- viewer-web-startup-)"
PAGE_TEXT="$text" MODULE_BYTES="$(size "$module")" python3 -I -c '
import os, sys
page = open(sys.argv[1], encoding="utf-8").read()
mark = open(sys.argv[3], encoding="utf-8").read().strip()
for name, value in (("__PAGE_TEXT__", os.environ["PAGE_TEXT"].replace("</", "<\\/")),
                    ("__MODULE_BYTES__", os.environ["MODULE_BYTES"]),
                    ("__MARK__", mark)):
    if page.count(name) != 1:
        sys.exit(f"build-web: index.html holds {page.count(name)} {name}, not one")
    page = page.replace(name, value)
open(sys.argv[2], "w", encoding="utf-8").write(page)
' "$root/apps/web/index.html" "$out/index.html" \
  "$typecore_root/crates/typecore-look/assets/slideglance-mark.svg"

rm -f -- "$module.br" "$module.gz"
if [ "$optimise" = 1 ]; then
  brotli --best --force --output="$module.br" "$module"
  gzip -9 --keep --force "$module"
  echo "brotli                  $(size "$module.br")"
  echo "gzip -9                 $(size "$module.gz")"
fi

if [ -n "$fonts" ]; then
  rm -f -- "$out/fonts"
  ln -s "$(cd "$fonts" && pwd)" "$out/fonts"
fi
