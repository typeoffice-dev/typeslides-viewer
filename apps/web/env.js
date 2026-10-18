// The one host function the script engine's wasm build imports (rquickjs-sys's wasm shim):
// microseconds since the Unix epoch, behind the deck scripts' Date.
export function __rquickjs_host_now_us() {
  return Date.now() * 1000;
}
