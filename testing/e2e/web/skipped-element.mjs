// A show slide with one element no frame can draw, in the page's show: the click's first effect sets
// the middle of three white boxes so far off that its place in px is no finite number while the right
// box fades in with it (skipped_element_deck.py). The show leaves out the middle box and draws the
// other two, and says what it left out once however many frames repeat it (the page's console, where
// the page logs; viewer.md 「그리지 못한 슬라이드」). The page publishes no tree, so the boxes are read
// from its pixels: the slide fitted to the page, the boxes at 8, 38 and 68 percent of its width.

import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { setTimeout as sleep } from "node:timers/promises";
import { decodePngBytes } from "../lib/png.mjs";
import { mediaDecks } from "../desktop/media.mjs";
import { WebPage, usingPage } from "./page.mjs";
import { chord } from "./scenarios.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));

/// The box of the slide at `left` (of its width) as a share of the page `width` by `height`, the
/// slide 16:9 fitted to the page and centred.
export function boxRect(width, height, left) {
  const slideHeight = Math.min(height, (width * 9) / 16);
  const slideWidth = (slideHeight * 16) / 9;
  const x = (width - slideWidth) / 2 + slideWidth * left;
  const y = (height - slideHeight) / 2 + slideHeight * 0.3;
  return { x: x + 8, y: y + 8, w: slideWidth * 0.2 - 16, h: slideHeight * 0.4 - 16 };
}

/// The share of the pixels of `rect` that are white.
export function whiteIn(image, { x, y, w, h }) {
  let white = 0;
  let all = 0;
  for (let py = Math.round(y); py < Math.round(y + h); py += 4) {
    for (let px = Math.round(x); px < Math.round(x + w); px += 4) {
      const i = (py * image.width + px) * 4;
      if (image.data[i] >= 235 && image.data[i + 1] >= 235 && image.data[i + 2] >= 235) white += 1;
      all += 1;
    }
  }
  return white / all;
}

/// The PPTX deck whose show has one element no frame can draw, made in the scenario's own folder.
export function skippedDeck(ctx) {
  if (!ctx.cli) throw new Error(ctx.cliMissing);
  const decks = mediaDecks(ctx);
  const deck = join(ctx.folder("skipped-element"), "skipped.pptx");
  execFileSync("python3", ["-I", join(HERE, "skipped_element_deck.py"), join(decks, "quarterly.pptx"), deck], { stdio: "pipe" });
  return deck;
}

export const skippedElementScenarios = [
  {
    id: "web/show-skipped-element",
    async run(ctx) {
      const deck = skippedDeck(ctx);
      const [width, height] = [1280, 800];
      await usingPage(await WebPage.open(ctx, { viewport: { width, height } }), async (web) => {
        const told = [];
        web.page.on("console", (m) => {
          if (m.text().includes("left out of the show")) told.push(m.text());
        });
        await web.pickFile(deck);
        await web.waitMark("typeslides-deck-drawn");
        await web.waitMark("typeslides-faces-settled");
        await sleep(500);
        await web.press(chord(ctx, "from-start"));
        await sleep(2500);
        const rects = [0.08, 0.38, 0.68].map((left) => boxRect(width, height, left));
        const before = decodePngBytes(await web.page.screenshot());
        const [a0, b0, c0] = rects.map((r) => whiteIn(before, r));
        ctx.rec.notes.push(`before the click the boxes' white share: ${a0.toFixed(2)} ${b0.toFixed(2)} ${c0.toFixed(2)}`);
        if (!(a0 > 0.9 && b0 > 0.9 && c0 < 0.1)) throw new Error("the slide does not stand as left, middle white and the right box not yet in");
        await web.press(chord(ctx, "next"));
        await sleep(3500);
        const after = decodePngBytes(await web.page.screenshot());
        const [a, b, c] = rects.map((r) => whiteIn(after, r));
        ctx.rec.notes.push(`after the click: ${a.toFixed(2)} ${b.toFixed(2)} ${c.toFixed(2)}; the page told ${told.length} time(s)`);
        if (a < 0.9) throw new Error("the left box is not drawn");
        if (c < 0.9) throw new Error("the right box did not fade in: the other effect was not drawn");
        if (b > 0.1) throw new Error("the middle box, whose effect cannot be drawn, is still drawn");
        if (told.length !== 1) throw new Error(`the page told ${told.length} times what it left out, not once: ${told.join(" | ")}`);
      });
    },
  },
];
