#!/usr/bin/env bash
# Builds the desktop viewer as a macOS app bundle:
#
#   scripts/bundle-macos.sh --out <folder> [--fonts <app font set>] [--native | --binary <file>]
#                           [--identity <name>] [--notary-profile <name>] [--zip]
#
# The bundle is `<folder>/SlideGlance Viewer.app`:
#
# 1. Contents/MacOS/slideglance-viewer: the release binary, universal (x86_64 and arm64) unless
#    `--native` builds for this machine only or `--binary` names one already built;
# 2. Contents/Info.plist from apps/desktop/packaging/Info.plist.in: the bundle name, which the
#    app menu and the Dock read, the identifier, the version from Cargo.toml, the commit as the
#    build number, the document types of folders and of PowerPoint files (so the Finder's
#    「다음으로 열기」 and a drop on the icon reach the app), one running app for all windows;
# 3. Contents/Resources/AppIcon.icns, made from the logo (crates/slideglance-viewer/assets);
# 4. Contents/Resources/fonts: the files of the essential groups of the app font set and the
#    license texts, each checked against the SHA-256 the builder's fonts/fonts.lock pins. The
#    set comes from `--fonts` or $SLIDEGLANCE_FONTS (slideglance-builder/scripts/fetch-fonts.py
#    fetches it); the lock is the one of the builder commit Cargo.toml pins;
# 5. the signature. With a "Developer ID Application" identity in the keychain (or `--identity`)
#    the app is signed with the hardened runtime and apps/desktop/packaging/entitlements.plist;
#    with a notarytool keychain profile (`--notary-profile`, or $SLIDEGLANCE_NOTARY_PROFILE) it
#    is then notarized and stapled. Without them the app is signed ad hoc, and the script says
#    what is missing and that the app is not notarized. No credential is ever made up.
#
# `--zip` writes `SlideGlance-Viewer-<commit>-macos-<universal|arch>.zip` beside the bundle.
# Needs cargo with the rust targets x86_64-apple-darwin and aarch64-apple-darwin (universal),
# python 3.11 or newer (tomllib), sips, iconutil, codesign, lipo, plutil and ditto.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
packaging="$root/apps/desktop/packaging"
cargo_bin="${CARGO:-cargo}"
out=""
fonts="${SLIDEGLANCE_FONTS:-}"
binary=""
native=0
identity="${SLIDEGLANCE_SIGN_IDENTITY:-}"
profile="${SLIDEGLANCE_NOTARY_PROFILE:-}"
zip=0

die() {
  echo "bundle-macos: $*" >&2
  exit 1
}

while [ $# -gt 0 ]; do
  case "$1" in
    --out) out="${2:?--out needs a folder}"; shift 2 ;;
    --fonts) fonts="${2:?--fonts needs the app font set folder}"; shift 2 ;;
    --binary) binary="${2:?--binary needs a file}"; shift 2 ;;
    --native) native=1; shift ;;
    --identity) identity="${2:?--identity needs a name}"; shift 2 ;;
    --notary-profile) profile="${2:?--notary-profile needs a keychain profile}"; shift 2 ;;
    --zip) zip=1; shift ;;
    *) die "unknown option $1" ;;
  esac
done

[ "$(uname -s)" = "Darwin" ] || die "an app bundle is built on macOS"
[ -n "$out" ] || die "usage: scripts/bundle-macos.sh --out <folder> [--fonts <app font set>] [--native | --binary <file>] [--identity <name>] [--notary-profile <name>] [--zip]"
[ -d "$packaging" ] || die "no packaging folder at $packaging"
python3 -c 'import tomllib' 2>/dev/null || die "python 3.11 or newer is needed (tomllib)"

version="$(python3 -I - "$root/Cargo.toml" <<'PY'
import sys, tomllib
with open(sys.argv[1], "rb") as f:
    print(tomllib.load(f)["workspace"]["package"]["version"])
PY
)"
build="$(git -C "$root" rev-parse --short HEAD 2>/dev/null || echo unknown)"
if [ -n "$(git -C "$root" status --porcelain --untracked-files=no 2>/dev/null)" ]; then
  build="$build-dirty"
fi

# The binary.
if [ -z "$binary" ]; then
  if [ "$native" = 1 ]; then
    (cd "$root" && "$cargo_bin" build --release --locked -p slideglance-viewer-desktop)
    target_dir="$("$cargo_bin" metadata --format-version 1 --no-deps --manifest-path "$root/Cargo.toml" | python3 -I -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])')"
    binary="$target_dir/release/slideglance-viewer"
    arch_name="$(uname -m)"
  else
    for triple in x86_64-apple-darwin aarch64-apple-darwin; do
      (cd "$root" && "$cargo_bin" build --release --locked -p slideglance-viewer-desktop --target "$triple")
    done
    target_dir="$("$cargo_bin" metadata --format-version 1 --no-deps --manifest-path "$root/Cargo.toml" | python3 -I -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])')"
    binary=""
    arch_name="universal"
  fi
else
  [ -f "$binary" ] || die "no binary at $binary"
  arch_name="$(lipo -archs "$binary" | tr ' ' '\n' | sort | tr '\n' '-' | sed 's/-$//')"
  [ "$arch_name" != "arm64-x86_64" ] || arch_name="universal"
fi

# The app font set and its lock: the builder commit Cargo.toml pins, found through the
# manifest of one of its crates (a sibling checkout when the folder's cargo config patches it).
[ -n "$fonts" ] || die "the app font set is not named: pass --fonts <folder> or set SLIDEGLANCE_FONTS (slideglance-builder/scripts/fetch-fonts.py fetches it)"
[ -d "$fonts" ] || die "no app font set at $fonts"
builder_root="$(cd "$root" && "$cargo_bin" metadata --format-version 1 | python3 -I -c '
import json, os, sys
for package in json.load(sys.stdin)["packages"]:
    if package["name"] == "slideglance-font":
        print(os.path.dirname(os.path.dirname(os.path.dirname(package["manifest_path"]))))
        break
')"
lock="$builder_root/fonts/fonts.lock"
[ -f "$lock" ] || die "the builder checkout $builder_root holds no fonts/fonts.lock"

app="$out/SlideGlance Viewer.app"
rm -rf "${app:?}"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources/fonts"

if [ -n "$binary" ]; then
  cp "$binary" "$app/Contents/MacOS/slideglance-viewer"
else
  lipo -create \
    "$target_dir/x86_64-apple-darwin/release/slideglance-viewer" \
    "$target_dir/aarch64-apple-darwin/release/slideglance-viewer" \
    -output "$app/Contents/MacOS/slideglance-viewer"
  strip -S "$app/Contents/MacOS/slideglance-viewer"
fi
chmod 755 "$app/Contents/MacOS/slideglance-viewer"

# The Info.plist.
sed -e "s|@VERSION@|$version|g" -e "s|@BUILD@|$build|g" "$packaging/Info.plist.in" >"$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist" >/dev/null || die "the Info.plist does not lint"

# The icon, from the logo's 1024 pixel picture.
logo="$root/crates/slideglance-viewer/assets/slideglance-icon.png"
[ -f "$logo" ] || die "no logo at $logo"
iconset="$(mktemp -d)/AppIcon.iconset"
mkdir -p "$iconset"
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" "$logo" --out "$iconset/icon_${size}x${size}.png" >/dev/null
  sips -z "$((size * 2))" "$((size * 2))" "$logo" --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/AppIcon.icns"
rm -rf "$(dirname "$iconset")"

# The essential font groups and the license texts, each file checked against the lock.
python3 -I - "$lock" "$fonts" "$app/Contents/Resources/fonts" <<'PY' || die "the font set does not match the lock"
import hashlib, os, shutil, sys, tomllib

lock, source, destination = sys.argv[1:4]
with open(lock, "rb") as f:
    entries = tomllib.load(f)["file"]
shipped = [e for e in entries if e.get("essential") or e["file"].startswith("LICENSE-")]
problems = []
for entry in shipped:
    name = entry["file"]
    path = os.path.join(source, name)
    if not os.path.isfile(path):
        problems.append(f"missing {name}")
        continue
    with open(path, "rb") as f:
        digest = hashlib.sha256(f.read()).hexdigest()
    if entry.get("sha256") and digest != entry["sha256"]:
        problems.append(f"SHA-256 of {name} differs from the lock")
        continue
    shutil.copyfile(path, os.path.join(destination, name))
if problems:
    print("; ".join(problems), file=sys.stderr)
    sys.exit(1)
print(f"fonts: {len(shipped)} files, the essential groups and the license texts, checked against fonts.lock")
PY

# The signature.
notarized=0
missing=()
if [ -z "$identity" ]; then
  identity="$(security find-identity -v -p codesigning 2>/dev/null | sed -n 's/.*"\(Developer ID Application:[^"]*\)".*/\1/p' | head -1)"
fi
if [ -n "$identity" ]; then
  codesign --force --deep --timestamp --options runtime \
    --entitlements "$packaging/entitlements.plist" --sign "$identity" "$app"
  signing="signed with \"$identity\" (hardened runtime)"
  if [ -n "$profile" ]; then
    if xcrun notarytool history --keychain-profile "$profile" >/dev/null 2>&1; then
      submit="$(mktemp -d)/notarize.zip"
      ditto -c -k --norsrc --keepParent "$app" "$submit"
      xcrun notarytool submit "$submit" --keychain-profile "$profile" --wait
      xcrun stapler staple "$app"
      spctl --assess --type execute --verbose "$app"
      rm -rf "$(dirname "$submit")"
      notarized=1
      signing="$signing, notarized and stapled"
    else
      missing+=("the notarytool keychain profile \"$profile\" (create it with: xcrun notarytool store-credentials \"$profile\")")
    fi
  else
    missing+=("a notarytool keychain profile (pass --notary-profile <name> after: xcrun notarytool store-credentials <name>)")
  fi
else
  missing+=("a \"Developer ID Application\" signing identity in the keychain (security find-identity -v -p codesigning lists none)")
  missing+=("a notarytool keychain profile (xcrun notarytool store-credentials <name>)")
  codesign --force --deep --sign - "$app"
  signing="signed ad hoc"
fi
codesign --verify --deep --strict "$app" || die "the signature does not verify"

echo "bundle: $app (version $version, build $build, $arch_name)"
echo "signing: $signing"
if [ "$notarized" = 0 ]; then
  echo "not notarized; missing:"
  for item in "${missing[@]}"; do
    echo "  - $item"
  done
fi

if [ "$zip" = 1 ]; then
  archive="$out/SlideGlance-Viewer-${build%-dirty}-macos-$arch_name.zip"
  rm -f "$archive"
  (cd "$out" && ditto -c -k --norsrc --noextattr --keepParent "SlideGlance Viewer.app" "$archive")
  echo "archive: $archive"
fi
