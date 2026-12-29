// Text read out of a screenshot of the web page, which publishes no accessibility tree: the bars
// the page draws (information, warning, error) are read by the system's text recogniser
// (lib/ocr.swift, compiled once into the lane's cache folder, keyed by its source) so that a
// scenario holds their words, not only their pixels.

import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, renameSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const SOURCE = join(dirname(fileURLToPath(import.meta.url)), "ocr.swift");

/// The compiled recogniser, made on first use.
function tool() {
  const hash = createHash("sha256").update(readFileSync(SOURCE)).digest("hex").slice(0, 12);
  const folder = join(homedir(), "Library", "Caches", "dev.typeoffice.typeslides.e2e");
  const binary = join(folder, `ocr-${hash}`);
  if (!existsSync(binary)) {
    mkdirSync(folder, { recursive: true });
    // Compiled beside its name and moved there whole: runs side by side may ask at once.
    const partial = `${binary}.${process.pid}`;
    execFileSync("swiftc", ["-O", SOURCE, "-o", partial], { stdio: "pipe" });
    renameSync(partial, binary);
  }
  return binary;
}

/// The lines of text in the PNG file `file`, read at `scale` times its size, and where each
/// stands in the image: `{ text, x, y, width, height }` in its pixels.
export function readPlaces(file, scale = 3) {
  return execFileSync(tool(), [file, String(scale)], { encoding: "utf8", timeout: 60000 })
    .split("\n")
    .filter(Boolean)
    .map((line) => {
      const [place, text] = line.split("\t");
      const [x, y, width, height] = place.split(" ").map(Number);
      return { text: text.trim(), x, y, width, height };
    })
    .filter((l) => l.text);
}

/// The lines of text in the PNG file `file`, read at `scale` times its size.
export function readLines(file, scale = 3) {
  return readPlaces(file, scale).map((l) => l.text);
}

/// `text` as two readings of it are compared: without spaces and the page's quotation marks, which
/// the recogniser reads loosely.
export const flat = (text) => text.replace(/[\s「」'"“”‘’]/g, "");

/// Whether the text read from `file` holds every one of `words`, compared `flat`.
export function holds(file, words, scale = 3) {
  const text = flat(readLines(file, scale).join(" "));
  const missing = words.filter((w) => !text.includes(flat(w)));
  return { missing, text };
}
