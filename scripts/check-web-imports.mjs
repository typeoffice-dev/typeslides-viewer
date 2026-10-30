// Checks a built web page (scripts/build-web.sh) against what its module imports:
//
//   node scripts/check-web-imports.mjs <page folder>
//
// The module's imports (WebAssembly.Module.imports) come from two places: wasm-bindgen's glue
// script beside it (`./slideglance-viewer-web_bg.js`, which the generated script fills in) and
// the page's env.js (the `env` module, which build-web.sh rewrites to "./env.js"). Every `env`
// import must be a function env.js exports, and env.js must export nothing the module does not
// import; a module with any other import source would not start in the page. Prints each
// source with its import count and exits 1 on the first mismatch it reports. Node 20 or later.

import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const NAME = "slideglance-viewer-web";

const folder = process.argv[2];
if (!folder) {
  console.error("usage: node scripts/check-web-imports.mjs <page folder>");
  process.exit(2);
}
const dist = resolve(folder);
const module = new WebAssembly.Module(readFileSync(join(dist, `${NAME}_bg.wasm`)));
const imports = WebAssembly.Module.imports(module);

const bySource = new Map();
for (const entry of imports) {
  if (!bySource.has(entry.module)) bySource.set(entry.module, []);
  bySource.get(entry.module).push(entry);
}

const problems = [];
const glue = `./${NAME}_bg.js`;
for (const [source, entries] of bySource) {
  console.log(`${source}: ${entries.length} imports`);
  if (source !== glue && source !== "env") {
    problems.push(`the module imports from ${source}, which the page does not provide`);
  }
}

// The generated script must reach env.js by the relative path build-web.sh writes.
const script = readFileSync(join(dist, `${NAME}.js`), "utf8");
if (bySource.has("env") && !script.includes('from "./env.js"')) {
  problems.push(`${NAME}.js does not import "./env.js"`);
}

// The glue script names every import it fills in.
for (const entry of bySource.get(glue) ?? []) {
  if (!script.includes(entry.name)) problems.push(`${NAME}.js does not provide ${glue} ${entry.name}`);
}

const env = await import(pathToFileURL(join(dist, "env.js")).href);
const provided = new Set(Object.keys(env));
const wanted = new Set((bySource.get("env") ?? []).map((e) => e.name));
for (const entry of bySource.get("env") ?? []) {
  if (entry.kind !== "function") {
    problems.push(`env.${entry.name} is imported as a ${entry.kind}; env.js provides functions only`);
  } else if (typeof env[entry.name] !== "function") {
    problems.push(`env.${entry.name} is imported and env.js does not export it as a function`);
  }
}
for (const name of provided) {
  if (!wanted.has(name)) problems.push(`env.js exports ${name}, which the module does not import`);
}
console.log(`env.js: ${provided.size} exports, ${wanted.size} imported`);

if (problems.length) {
  for (const p of problems) console.error(`✖ ${p}`);
  process.exit(1);
}
console.log("✔ the module's imports are the page's");
