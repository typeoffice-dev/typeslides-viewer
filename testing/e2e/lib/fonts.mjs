// The app font set as a packaged app ships it: its essential groups alone, so that a presentation
// that needs another group has the app ask for it. The lanes of the viewer and the editor start
// their apps over such a folder.

import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, symlinkSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../../..");

/// `fonts.lock` of the TypeCORE checkout this one builds against, as cargo resolves it.
function fontLock() {
  const cargo = process.env.CARGO ?? "cargo";
  const args = ["metadata", "--format-version", "1"];
  const metadata = JSON.parse(execFileSync(cargo, args, { cwd: ROOT, encoding: "utf8", maxBuffer: 1 << 28 }));
  const found = metadata.packages.find((p) => p.name === "typecore-font");
  if (!found) throw new Error(`cargo metadata resolves no package typecore-font for ${ROOT}`);
  return resolve(dirname(found.manifest_path), "../..", "fonts", "fonts.lock");
}

/// The files of the font set's groups as the text of `fonts.lock` lists them: file name →
/// { group, essential }.
export function lockGroups(lock) {
  const files = {};
  for (const entry of lock.split("[[file]]").slice(1)) {
    const value = (key) => entry.match(new RegExp(`^${key}\\s*=\\s*"?([^"\\n]*)"?\\s*$`, "m"))?.[1];
    if (value("file") && value("group")) files[value("file")] = { group: value("group"), essential: value("essential") === "true" };
  }
  return files;
}

/// A folder in `dir` holding the essential groups of the app font set in `fonts`, linked.
export function shippedFonts(fonts, dir) {
  const shipped = join(dir, "shipped-fonts");
  mkdirSync(shipped, { recursive: true });
  for (const [file, { essential }] of Object.entries(lockGroups(readFileSync(fontLock(), "utf8")))) {
    if (essential) symlinkSync(join(fonts, file), join(shipped, file));
  }
  return shipped;
}
