// The page's log goes to the browser's console, warnings and above only (viewer.md 「상태의
// 소유와 한도」 앱 로그): the line the show writes for the element it leaves out reaches the
// console as a warning, once, and the page writes nothing of a lower level, so a console left
// open on an ordinary session shows only what needs a person's eye.

import { setTimeout as sleep } from "node:timers/promises";
import { check } from "../desktop/helpers.mjs";
import { WebPage, usingPage } from "./page.mjs";
import { chord } from "./scenarios.mjs";
import { skippedDeck } from "./skipped-element.mjs";

export const logConsoleScenarios = [
  {
    id: "web/log-console",
    async run(ctx) {
      const deck = skippedDeck(ctx);
      await usingPage(await WebPage.open(ctx, { viewport: { width: 1280, height: 800 } }), async (web) => {
        const lines = [];
        web.page.on("console", (m) => lines.push({ type: m.type(), text: m.text() }));
        await web.pickFile(deck);
        await web.waitMark("slideglance-deck-drawn");
        await web.waitMark("slideglance-faces-settled");
        await sleep(500);
        await web.press(chord(ctx, "from-start"));
        await sleep(2500);
        await web.press(chord(ctx, "next"));
        await sleep(3500);
        const left = lines.filter((l) => l.text.includes("left out of the show"));
        check(left.length === 1, `the console holds ${left.length} lines for the element left out: ${JSON.stringify(left)}`);
        check(left[0].type === "warning", `the line reached the console as ${left[0].type}, not a warning`);
        const lower = lines.filter((l) => !["warning", "error"].includes(l.type));
        ctx.rec.notes.push(`${lines.length} console lines, ${lower.length} below a warning`);
        check(lower.length === 0, `the page wrote below a warning: ${JSON.stringify(lower)}`);
      });
    },
  },
];
