// The change out of a slide that could not be drawn, in the page's show (viewer.md 「상태와 문구」
// 그리지 못한 슬라이드): slide 1 of the deck (failed_slide_deck.py) cannot be drawn and stands as
// the white card on the show's black; the fade into slide 2, a dark slide, then plays from
// black and never stands on a card of its own. The page publishes no tree, so the frames are
// the page's pixels, streamed while the fade plays (a screencast, as ../../web-open/show.mjs
// reads the opening notice): a frame of the slide's area that is white well after the press is
// the card.

import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { setTimeout as sleep } from "node:timers/promises";
import { decodePngBytes } from "../lib/png.mjs";
import { mediaDecks } from "../desktop/media.mjs";
import { WebPage, usingPage } from "./page.mjs";
import { chord } from "./scenarios.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));

/// A frame this long after the press is past the delay of the page drawing its first frame of
/// the change, and the fade (a second and a half at the least) is still playing at the end of
/// the window.
const WINDOW = [800, 1300];

/// The share of the pixels of the middle of the page that are white, the card's colour.
export function whiteShare(image) {
  let white = 0;
  let all = 0;
  const [x0, x1] = [Math.round(image.width * 0.2), Math.round(image.width * 0.8)];
  const [y0, y1] = [Math.round(image.height * 0.25), Math.round(image.height * 0.75)];
  for (let y = y0; y < y1; y += 4) {
    for (let x = x0; x < x1; x += 4) {
      const i = (y * image.width + x) * 4;
      if (image.data[i] >= 240 && image.data[i + 1] >= 240 && image.data[i + 2] >= 240) white += 1;
      all += 1;
    }
  }
  return white / all;
}

export const failedSlideScenarios = [
  {
    id: "web/show-failed-slide-change",
    async run(ctx) {
      if (!ctx.cli) throw new Error(ctx.cliMissing);
      const decks = mediaDecks(ctx);
      const deck = join(ctx.folder("failed-slide"), "failed.pptx");
      execFileSync("python3", ["-I", join(HERE, "failed_slide_deck.py"), join(decks, "quarterly.pptx"), deck], { stdio: "pipe" });
      await usingPage(await WebPage.open(ctx, { viewport: { width: 1280, height: 800 } }), async (web) => {
        await web.pickFile(deck);
        await web.waitMark("typeslides-deck-drawn");
        await web.waitMark("typeslides-faces-settled");
        await sleep(500);
        await web.press(chord(ctx, "from-start"));
        await sleep(2500);
        // The slide that cannot be drawn stands as the card on the show's black.
        const standing = whiteShare(decodePngBytes(await web.page.screenshot()));
        ctx.rec.notes.push(`the white share of slide 1's area before the press: ${standing.toFixed(2)}`);
        if (standing < 0.5) throw new Error("slide 1 cannot be drawn and the show does not stand its card there");
        const cdp = await web.context.newCDPSession(web.page);
        const frames = [];
        cdp.on("Page.screencastFrame", (frame) => {
          frames.push({ at: frame.metadata.timestamp * 1000, data: frame.data });
          cdp.send("Page.screencastFrameAck", { sessionId: frame.sessionId }).catch(() => {});
        });
        await cdp.send("Page.startScreencast", { format: "png", everyNthFrame: 1 });
        const pressed = Date.now();
        await web.press(chord(ctx, "next"));
        await sleep(3500);
        await cdp.send("Page.stopScreencast");
        const inWindow = frames.filter((f) => f.at - pressed >= WINDOW[0] && f.at - pressed <= WINDOW[1]);
        ctx.rec.notes.push(`${frames.length} frames after the press, ${inWindow.length} of them ${WINDOW[0]} to ${WINDOW[1]} ms after it`);
        if (inWindow.length === 0) throw new Error("no frame of the fade was streamed");
        const shares = inWindow.map((f) => whiteShare(decodePngBytes(Buffer.from(f.data, "base64"))));
        ctx.rec.notes.push(`the white share of the slide's area in them: ${shares.map((s) => s.toFixed(2)).join(" ")}`);
        const card = shares.filter((s) => s > 0.5).length;
        if (card > 0) {
          throw new Error(`${card} of ${shares.length} frames of the fade into slide 2 stand on a white card, though slide 2 can be drawn`);
        }
      });
    },
  },
];
