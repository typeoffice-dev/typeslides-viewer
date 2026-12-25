// The apps' shipped text, read from the same Fluent files the apps compile in, so a scenario
// finds a control by the name the app gives it in the language it runs in and never by a
// sentence written here. Only what the scenarios look up is read: messages and attributes,
// their single-line text, with `{ $name }` placeables filled by `fill`.

import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { crateFolders } from "./workspace.mjs";

/// The `strings/<lang>` folder of every crate the workspace at `root` builds with, those of
/// TypeCORE and the builder included, read into one map: `id` and `id.attribute` → text.
export function readStrings(root, lang) {
  const out = new Map();
  for (const crate of crateFolders(root)) {
    const dir = join(crate, "strings", lang);
    let files;
    try {
      files = readdirSync(dir).filter((f) => f.endsWith(".ftl"));
    } catch {
      continue;
    }
    for (const file of files) {
      if (!statSync(join(dir, file)).isFile()) continue;
      let current = null;
      for (const line of readFileSync(join(dir, file), "utf8").split("\n")) {
        const message = line.match(/^([a-z][a-z0-9-]*)\s*=\s*(.*)$/);
        const attribute = line.match(/^\s+\.([a-z][a-z0-9-]*)\s*=\s*(.*)$/);
        if (message) {
          current = message[1];
          if (message[2]) out.set(current, message[2]);
        } else if (attribute && current) {
          out.set(`${current}.${attribute[1]}`, attribute[2]);
        } else if (!line.startsWith(" ")) {
          current = null;
        }
      }
    }
  }
  return out;
}

/// The text of `id` with its placeables filled from `args` (a placeable with no argument stays
/// as written, so a missing argument is seen in a failure message).
export function text(strings, id, args = {}) {
  const raw = strings.get(id);
  if (raw === undefined) throw new Error(`no text ${id}`);
  return raw
    .replace(/\{\s*\$([a-z_]+)\s*\}/g, (all, name) => (name in args ? String(args[name]) : all))
    .replace(/\{\s*"([^"]*)"\s*\}/g, "$1");
}

/// The part of `id`'s text before its first placeable: what a name that ends in a value
/// (「슬라이드 3/5」) starts with.
export function prefix(strings, id) {
  return text(strings, id).split(/\{/)[0];
}
