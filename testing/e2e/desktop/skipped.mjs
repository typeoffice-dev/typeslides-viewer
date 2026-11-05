// A show slide with one element no frame can draw, in the desktop show (the web scenario's twin,
// web/skipped-element.mjs, over the same deck): the click's effects set the middle of three white
// boxes to an opacity no frame can draw while the right box fades in, and the show draws the left
// and right boxes and leaves the middle one out. The window's pixels are read: the slide fitted to
// the window on the show's black.

import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { DECK_NAME, KEY_CODES, check, chords, settle, start, using } from "./helpers.mjs";
import { mediaDecks } from "./media.mjs";
import { waitShown } from "./commands.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));

/// The share of the pixels of the box at `left` (of the slide's width) that are white, in a
/// capture `image` of the whole window with the 16:9 slide fitted to it.
function whiteIn(image, left) {
  const slideHeight = Math.min(image.height, (image.width * 9) / 16);
  const slideWidth = (slideHeight * 16) / 9;
  const x0 = (image.width - slideWidth) / 2 + slideWidth * left + 8;
  const y0 = (image.height - slideHeight) / 2 + slideHeight * 0.3 + 8;
  const [w, h] = [slideWidth * 0.2 - 16, slideHeight * 0.4 - 16];
  let white = 0;
  let all = 0;
  for (let y = Math.round(y0); y < Math.round(y0 + h); y += 4) {
    for (let x = Math.round(x0); x < Math.round(x0 + w); x += 4) {
      const i = (y * image.width + x) * 4;
      if (image.data[i] >= 235 && image.data[i + 1] >= 235 && image.data[i + 2] >= 235) white += 1;
      all += 1;
    }
  }
  return white / all;
}

export const skippedScenarios = [
  {
    id: "desktop/show-skipped-element",
    async run(ctx) {
      if (!ctx.sg) throw new Error(ctx.sgMissing);
      const decks = mediaDecks(ctx);
      const file = join(ctx.folder("skipped-element"), `${DECK_NAME}.pptx`);
      execFileSync("python3", ["-I", join(HERE, "..", "web", "skipped_element_deck.py"), join(decks, "quarterly.pptx"), file], { stdio: "pipe" });
      await using(await start(ctx, { args: [file] }), async (app) => {
        await settle(4000);
        for (const c of chords(ctx, "from-start").slice(0, 1)) await app.key(c.code, c.mods);
        await waitShown(ctx, app, "Show", "the show");
        await settle(2500);
        const before = (await app.capture(join(ctx.evidence, "desktop-skipped-before.png"))).image;
        const b = [0.08, 0.38, 0.68].map((l) => whiteIn(before, l));
        ctx.rec.notes.push(`before the click the boxes' white share: ${b.map((v) => v.toFixed(2)).join(" ")}`);
        check(b[0] > 0.9 && b[1] > 0.9 && b[2] < 0.1, "the slide does not stand as left, middle white and the right box not yet in");
        for (const c of chords(ctx, "next").slice(0, 1)) await app.key(c.code, c.mods);
        await settle(3500);
        const after = (await app.capture(join(ctx.evidence, "desktop-skipped-after.png"))).image;
        const a = [0.08, 0.38, 0.68].map((l) => whiteIn(after, l));
        ctx.rec.notes.push(`after the click: ${a.map((v) => v.toFixed(2)).join(" ")}`);
        check(a[0] > 0.9, "the left box is not drawn");
        check(a[2] > 0.9, "the right box did not fade in: the other effect was not drawn");
        check(a[1] < 0.1, "the middle box, whose effect cannot be drawn, is still drawn");
        await app.key(KEY_CODES.Escape);
      });
    },
  },
];
