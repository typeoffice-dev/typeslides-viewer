// What the selection scenarios share (desktop/select.mjs, web/select.mjs): the quarterly deck's
// cover slide, where its title's words and box stand, and the round trip of a copied locator
// through the builder's `typeslides layout --at`.
//
// The cover (`slides/cover.tsx`) draws only its title, 「SlideGlance 2 분기 보고」, in the master's
// title placeholder (1.27 cm, 0.76 cm, 31.33 cm by 3.18 cm: 48 to 1232 px across, 29 to 149
// px down a 1280 by 720 slide). Its first line stands from 58 px to 566 px across, its middle
// 65 px down; the word 「TypeSlides」 ends near 312 px.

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

/// The answer of `typeslides layout <deck> --at <text> --json` for the locator `text`.
function at(ctx, deck, text) {
  if (!ctx.cli) throw new Error(ctx.cliMissing);
  return JSON.parse(
    execFileSync(ctx.cli, ["layout", deck, "--at", text, "--json"], { maxBuffer: 64 << 20 }).toString(),
  );
}

/// The slide number, the element's place (`2` or `2.1`, from 1) and the content hash the locator
/// `text` states: the place is the parenthesis's for an element named by its key
/// (`slides/cover.tsx:3#cover/title  (slide 1, element 1, @85525e49a235)`) and the path's for
/// one named by its place (`slides/cover.tsx:6#cover/1  (slide 1, element 1, @2e526a38906a)`); `null` for a
/// slide locator.
export function stated(text) {
  const m = text.match(/#[^/\s]+(?:\/(\S+))?(?: "[^"]*")?\s+\(slide (\d+)(?:, element ([\d.]+))?, @([0-9a-f]+)\)/);
  if (!m) throw new Error(`the copied location is not a locator: ${JSON.stringify(text)}`);
  const path = m[1] ?? null;
  const element = m[3] ?? (path && /^[\d.]+$/.test(path) ? path : null);
  return { slide: Number(m[2]), path, element, hash: m[4] };
}

/// Checks the locator `text` copied from the cover's title: it reads as the builder's one-line
/// form naming the cover by its key, and `typeslides layout <deck> --at <text> --json` finds the same
/// slide by its key and content hash and the element at the place the locator states, holding
/// the title. Returns the CLI's answer.
export function roundTrip(ctx, deck, text) {
  const s = stated(text);
  if (!/#cover\//.test(text) || s.path === null || s.element === null) throw new Error(`the locator names no element of the cover: ${text}`);
  const out = at(ctx, deck, text);
  if (out.slide_by !== "key-and-hash") throw new Error(`typeslides found the slide by ${out.slide_by}: ${JSON.stringify(out).slice(0, 400)}`);
  if (!out.element_by) throw new Error(`typeslides found no element: ${JSON.stringify(out).slice(0, 400)}`);
  const place = (out.location ?? []).map((i) => i + 1).join(".");
  if (place !== s.element) throw new Error(`typeslides found the element at ${place}, the locator says ${s.element}`);
  if (out.text !== TITLE) throw new Error(`typeslides found the element with the text ${JSON.stringify(out.text)}`);
  return `${out.element_by} ${JSON.stringify(out.location)}`;
}

/// Checks the slide locator `text` copied from slide `number`, whose key is `key`: it names the
/// slide alone, and `typeslides layout <deck> --at <text> --json` finds that slide by its key and content
/// hash and no element. Returns the CLI's answer.
export function roundTripSlide(ctx, deck, text, key, number) {
  const s = stated(text);
  if (!new RegExp(`#${key}(\\s|$)`).test(text) || s.path !== null || s.slide !== number) {
    throw new Error(`the locator does not name slide ${number} (${key}) alone: ${text}`);
  }
  const out = at(ctx, deck, text);
  if (out.slide !== number || out.key !== key) throw new Error(`typeslides found slide ${out.slide} (${out.key})`);
  if (out.slide_by !== "key-and-hash") throw new Error(`typeslides found the slide by ${out.slide_by}`);
  if (out.element_by !== null && out.element_by !== undefined) throw new Error(`typeslides found an element by ${out.element_by}`);
  return `slide ${out.slide} by ${out.slide_by}, element_by ${out.element_by}`;
}

/// `text`, a locator, with its content hash replaced: the slide it names reads as changed
/// since it was copied.
export function changedHash(text) {
  return text.replace(/@[0-9a-f]+\)/, "@000000000000)");
}

/// A locator of a slide no deck has.
export const NOWHERE = "slides/gone.tsx:3#gone/title";

/// A text that is no locator.
export const NOT_A_LOCATOR = "just some words";
