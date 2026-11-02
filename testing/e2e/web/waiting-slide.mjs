// The page's show while the app's own faces are still on their way (viewer.md 「상태와 문구」 웹
// 앱 글꼴 받는 중): the slide waits for them and is not drawn in another face, so the show
// stands the fonts card there on its black, as the desktop's show does. The faces are held back
// by the server; the page publishes no tree, so the card is read from its pixels, the white of
// the slide's place, while the page has not marked its faces settled.

import { setTimeout as sleep } from "node:timers/promises";
import { decodePngBytes } from "../lib/png.mjs";
import { DECK_NAME } from "../desktop/helpers.mjs";
import { WebPage, usingPage, VIEWPORT } from "./page.mjs";
import { chord } from "./scenarios.mjs";
import { whiteShare } from "./failed-slide.mjs";

/// How long the server holds back each face, in ms: the show starts and is read well within it.
const DELAY = 12000;

export const waitingSlideScenarios = [
  {
    id: "web/show-fonts-waiting",
    async run(ctx) {
      const web = await WebPage.open(ctx, { slow: (path) => path.startsWith("/fonts/"), delay: DELAY });
      await usingPage(web, async (web) => {
        await web.pickFolder(ctx.copy(ctx.decks.quarterly, DECK_NAME));
        const began = Date.now();
        // The show starts once the deck is built; its bottom row is the show's black.
        const inShow = async () => {
          const clip = { x: 4, y: VIEWPORT.height - 6, width: 2, height: 2 };
          const shot = decodePngBytes(await web.page.screenshot({ clip }));
          return shot.data[0] < 40 && shot.data[1] < 40 && shot.data[2] < 40;
        };
        while (!(await inShow())) {
          if (Date.now() - began > 120000) throw new Error("the show never started");
          await web.press(chord(ctx, "from-start"));
          await sleep(100);
        }
        const settled = async () => "slideglance-faces-settled" in (await web.marks());
        let card = 0;
        let waiting = 0;
        const end = Date.now() + 20000;
        while (Date.now() < end && !(await settled())) {
          const share = whiteShare(decodePngBytes(await web.page.screenshot()));
          if (!(await settled())) {
            waiting += 1;
            card = Math.max(card, share);
          }
          await sleep(300);
        }
        ctx.rec.notes.push(`${waiting} frames read while the faces were on their way; the white share of the slide's place at most ${card.toFixed(2)}`);
        if (waiting === 0) throw new Error("the faces settled before the show could be read");
        if (card < 0.5) throw new Error("the show stands no card where the slide waits for the app's faces");
      });
    },
  },
];
