// What a slide show draws of a slide whose effects aim at parts of an element (the paragraphs,
// words or letters of a text, the series of a chart): nothing of the part before its click, more of
// it after each press, and the step before again after 「이전」. The pictures are read by their
// pixels: the ink is every pixel of the slide that is none of the colours the slide stands on.

import { execFileSync } from "node:child_process";
import { join } from "node:path";

/// Copies the case's first slide to `target`, without its automatic advance.
export function buildDeck(builder, it, target) {
  execFileSync("python3", [join(import.meta.dirname, "unadvanced.py"), join(builder, "testing", "vrt", "cases", it.deck, "deck.pptx"), target]);
}

/// The cases, each the first slide of one of the builder's playback VRT decks. `stands` is the
/// colours the slide shows at the start of the show (its background and the fill of the text box,
/// whose own build leaves it in place); `lines` says that each click adds one line of text.
export const BUILD_CASES = [
  { name: "paragraphs", deck: "playback-builds", clicks: 3, stands: [[0x30, 0x80, 0xd0], [0x7f, 0x7f, 0x7f]], lines: true },
  { name: "words", deck: "playback-units", clicks: 1, stands: [[0x30, 0x80, 0xd0]], lines: false },
  { name: "chart-series", deck: "playback-graphics", clicks: 4, stands: [[0x30, 0x80, 0xd0]], lines: false },
];

/// The share of the slide left out at each edge: the show's bars stand there.
const MARGIN = 0.04;
/// The channel difference under which a pixel is one of the standing colours.
const NEAR = 30;
/// The ink a slide with nothing on it may read as (the edges of the box are drawn smoothed).
const NOTHING = 0.001;

/// The share of the pixels of `rect` ([x, y, width, height] in pixels of `image`) that are ink,
/// and the number of separate rows of them (the lines of text).
export function inkOf(image, rect, stands) {
  const [rx, ry, rw, rh] = rect;
  const x0 = Math.round(rx + rw * MARGIN);
  const x1 = Math.round(rx + rw * (1 - MARGIN));
  const y0 = Math.round(ry + rh * MARGIN);
  const y1 = Math.round(ry + rh * (1 - MARGIN));
  let ink = 0;
  let lines = 0;
  let inLine = false;
  for (let y = y0; y < y1; y++) {
    let row = 0;
    for (let x = x0; x < x1; x++) {
      const i = (y * image.width + x) * 4;
      if (stands.every((c) => Math.max(...c.map((v, k) => Math.abs(v - image.data[i + k]))) > NEAR)) row++;
    }
    ink += row;
    if (row > 0 && !inLine) lines++;
    inLine = row > 0;
  }
  return { share: ink / ((x1 - x0) * (y1 - y0)), lines };
}

/// What is wrong with the pictures of `found` ([{ share, lines }] at the start, after each press
/// and after 「이전」 from the last), as sentences; empty when the parts come as they should.
export function buildFaults(it, found) {
  const faults = [];
  const [start, ...rest] = found;
  const back = rest.pop();
  if (start.share > NOTHING) faults.push(`${it.name}: at the start ${(start.share * 100).toFixed(2)} % of the slide is drawn that should not be there yet`);
  let last = start;
  rest.forEach((now, i) => {
    if (!(now.share > last.share + NOTHING)) faults.push(`${it.name}: press ${i + 1} added nothing (${(last.share * 100).toFixed(2)} % -> ${(now.share * 100).toFixed(2)} %)`);
    if (it.lines && now.lines !== i + 1) faults.push(`${it.name}: after press ${i + 1} ${now.lines} lines of text stand, not ${i + 1}`);
    last = now;
  });
  const before = rest.length > 1 ? rest[rest.length - 2] : start;
  if (Math.abs(back.share - before.share) > NOTHING) faults.push(`${it.name}: 「이전」 from the last step shows ${(back.share * 100).toFixed(2)} %, the step before showed ${(before.share * 100).toFixed(2)} %`);
  return faults;
}
