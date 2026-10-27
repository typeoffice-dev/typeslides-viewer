// What the selection scenarios share (desktop/select.mjs, web/select.mjs): the quarterly deck's
// cover slide, where its title's words and box stand, and the round trip of a copied locator
// through the builder's `sg layout --at`.
//
// The cover (`slides/cover.tsx`) draws only its title, 「SlideGlance 2 분기 보고」, in the master's
// title placeholder (1.27 cm, 0.76 cm, 31.33 cm by 3.18 cm: 48 to 1232 px across, 29 to 149
// px down a 1280 by 720 slide). Its first line stands from 58 px to 566 px across, its middle
// 65 px down; the word 「SlideGlance」 ends near 312 px.

import { execFileSync } from "node:child_process";

/// The cover's title, as 「텍스트 복사」 and ⌘C on the selected title copy it.
export const TITLE = "SlideGlance 2 분기 보고";

/// The slide's size in slide px.
const SLIDE = [1280, 720];

/// Points on the cover, in slide px: a point on the first character of the title's line, a point inside its first
/// word, the end of a drag over part of the line, and a point of the title's box under its
/// words.
export const COVER = {
  lineStart: [62, 65],
  inWord: [120, 65],
  dragTo: [250, 65],
  belowWords: [900, 125],
};

/// The point `p` (slide px) on a slide drawn in `rect` ([x, y, width, height]).
export function onSlide(rect, p) {
  const k = rect[2] / SLIDE[0];
  return [rect[0] + p[0] * k, rect[1] + p[1] * k];
}

/// Checks the locator `text` copied from the cover's title: it reads as the builder's one-line
/// form, and `sg layout <deck> --at <text> --json` finds the same slide by its key and content
/// hash and the element at the copied location. Returns the CLI's answer.
export function roundTrip(ctx, deck, text) {
  if (!text.startsWith("sg: ")) throw new Error(`the copied location is not a locator: ${JSON.stringify(text)}`);
  if (!/\bkey=cover\b/.test(text)) throw new Error(`the locator names another slide: ${text}`);
  if (!ctx.sg) throw new Error(ctx.sgMissing);
  const out = JSON.parse(
    execFileSync(ctx.sg, ["layout", deck, "--at", text, "--json"], { maxBuffer: 64 << 20 }).toString(),
  );
  if (out.slide_by !== "key-and-hash") throw new Error(`sg found the slide by ${out.slide_by}: ${JSON.stringify(out).slice(0, 400)}`);
  const at = text.match(/\bat=(\S+)/)?.[1];
  if (at && (out.location ?? []).join(".") !== at) {
    throw new Error(`sg found the element at ${JSON.stringify(out.location)}, the locator says ${at}`);
  }
  if (out.text !== TITLE) throw new Error(`sg found the element with the text ${JSON.stringify(out.text)}`);
  return `${out.element_by} ${JSON.stringify(out.location)}`;
}
