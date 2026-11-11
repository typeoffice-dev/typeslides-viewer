#!/bin/zsh
# Builds the session crate's browser tests for wasm32 in release, drops the module's DWARF
# sections (strip-debug.py: a module linking the whole builder carries hundreds of megabytes of
# them) and runs the tests in Chrome (run.mjs).
# Needs CC_wasm32_unknown_unknown / AR_wasm32_unknown_unknown (a clang with the wasm32 target),
# wasm-bindgen-test-runner at the workspace's wasm-bindgen version, and playwright-core in
# testing/e2e/node_modules (`npm ci` there).
set -euo pipefail
HERE=${0:A:h}
ROOT=${HERE:h:h}
CARGO=${CARGO:-cargo}
wasm=$("$CARGO" test --release --manifest-path "$ROOT/Cargo.toml" -p slideglance-session --test browser \
  --target wasm32-unknown-unknown --no-run --message-format json 2>/dev/null \
  | python3 -c 'import json,sys
for line in sys.stdin:
    m = json.loads(line)
    if m.get("reason") == "compiler-artifact" and m.get("target", {}).get("name") == "browser" and m.get("executable"):
        print(m["executable"])')
[[ -n "$wasm" ]] || { echo "the browser tests did not build" >&2; exit 1; }
stripped="${wasm%.wasm}.stripped.wasm"
python3 -I "$HERE/strip-debug.py" "$wasm" "$stripped"
node "$HERE/run.mjs" "$stripped" "$@"
