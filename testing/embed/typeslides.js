// Loads the embedding's WebAssembly once and makes a view for each canvas of a page.
//
//   import { load } from "./typeslides.js";
//   const typeslides = await load({ glue: "./typeslides_embed.js", wasm: "./typeslides_embed_bg.wasm" });
//   const view = await typeslides.create(canvas, { fontsUrl: "fonts/", language: "en" });
//
// One canvas is one instance of the module with a memory of its own; they share the compiled
// module, so a second canvas costs an instantiation and not a compilation. The glue script is
// loaded once for each instance (its state is the instance's), under a query that tells the
// loads apart.

async function compile(url) {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`${url}: ${response.status}`);
  if (typeof WebAssembly.compileStreaming === "function" &&
      response.headers.get("content-type") === "application/wasm") {
    return WebAssembly.compileStreaming(response);
  }
  return WebAssembly.compile(await response.arrayBuffer());
}

export async function load({ glue, wasm }) {
  const module = await compile(wasm);
  let instances = 0;
  return {
    async create(canvas, options = {}) {
      instances += 1;
      const script = new URL(glue, import.meta.url);
      script.searchParams.set("instance", String(instances));
      const instance = await import(script.href);
      await instance.default({ module_or_path: module });
      return instance.createView(canvas, options);
    },
  };
}
