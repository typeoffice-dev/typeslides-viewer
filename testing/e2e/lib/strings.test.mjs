// Every text a scenario names is one the apps ship, in both languages: a text renamed or moved to
// another crate is seen here, without running an app.

import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import { readStrings } from "./strings.mjs";

const E2E = dirname(dirname(fileURLToPath(import.meta.url)));
const ROOT = resolve(E2E, "../..");
const NAMED = [
  /\bt\(\s*"([a-z][a-z0-9.-]*)"/g,
  /\b(?:ko|en)\.get\(\s*"([a-z][a-z0-9.-]*)"/g,
  /\b(?:text|prefix)\(\s*(?:\w+\.)*(?:ko|en|strings)\s*,\s*"([a-z][a-z0-9.-]*)"/g,
];

function* scripts(folder) {
  for (const entry of readdirSync(folder, { withFileTypes: true })) {
    if (entry.name === "node_modules") continue;
    const path = join(folder, entry.name);
    if (entry.isDirectory()) yield* scripts(path);
    else if (entry.name.endsWith(".mjs")) yield path;
  }
}

test("every text a scenario names is shipped", () => {
  const named = new Map();
  for (const script of scripts(E2E)) {
    const source = readFileSync(script, "utf8");
    for (const [, id] of NAMED.flatMap((form) => [...source.matchAll(form)])) {
      named.set(id, (named.get(id) ?? new Set()).add(relative(E2E, script)));
    }
  }
  assert.ok(named.size > 0, "no scenario names a text");
  for (const lang of ["ko", "en"]) {
    const shipped = readStrings(ROOT, lang);
    const missing = [...named].filter(([id]) => !shipped.has(id)).map(([id, where]) => `${id} (${[...where].join(", ")})`);
    assert.deepEqual(missing, [], `texts not in ${lang}`);
  }
});
