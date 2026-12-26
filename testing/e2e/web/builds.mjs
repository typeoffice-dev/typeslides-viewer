// The builds by paragraph, word and chart series in the page's slide show (lib/builds.mjs).

import { dirname, join } from "node:path";
import { BUILD_CASES, buildDeck, buildFaults, inkOf } from "../lib/builds.mjs";
import { WebPage, usingPage } from "./page.mjs";
import { chord, stillFor } from "./scenarios.mjs";

const VIEW = { width: 1280, height: 720 };

export const buildScenarios = [
  {
    id: "web/show-builds",
    async run(ctx) {
      const faults = [];
      for (const it of BUILD_CASES) {
        await usingPage(await WebPage.open(ctx, { viewport: VIEW }), async (web) => {
          const deck = join(ctx.evidence, `web-builds-${it.name}.pptx`);
          buildDeck(join(dirname(ctx.decks.quarterly), "..", ".."), it, deck);
          await web.pickFile(deck);
          await web.waitMark("typeslides-faces-settled");
          // The show's bars hide once the pointer has rested off them.
          await web.page.mouse.move(VIEW.width / 2, VIEW.height / 2);
          await web.press(chord(ctx, "from-start"));
          const found = [];
          const read = async (step) => {
            await stillFor(web, 4000, `${it.name}, ${step}`);
            const { image } = await web.shot(join(ctx.evidence, `web-builds-${it.name}-${step}.png`));
            found.push(inkOf(image, [0, 0, VIEW.width, VIEW.height], it.stands));
          };
          await read("start");
          for (let n = 1; n <= it.clicks; n++) {
            await web.press(chord(ctx, "next"));
            await read(`press-${n}`);
          }
          await web.press(chord(ctx, "previous"));
          await read("back");
          ctx.rec.notes.push(`${it.name}: ink ${found.map((f) => (f.share * 100).toFixed(2)).join(", ")} %`);
          faults.push(...buildFaults(it, found));
        });
      }
      if (faults.length) throw new Error(faults.join("; "));
    },
  },
];
