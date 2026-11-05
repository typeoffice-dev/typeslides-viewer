// A straight line with no height wiped in by a click, in the page's show: the flow diagrams of a
// proposal draw their arrows as such lines, and an effect that revealed one through a mask with
// no area failed the whole slide while it played, so the show stood the white failure card over
// the slide for as long as the effect ran. The page publishes no tree, so the frames are the
// page's pixels, streamed while the effect plays (a screencast, as failed-slide.mjs reads the
// fade): the slide is dark, so a frame that is mostly white is the card.

import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { decodePngBytes } from "../lib/png.mjs";
import { DECK_NAME } from "../desktop/helpers.mjs";
import { WebPage, usingPage } from "./page.mjs";
import { chord } from "./scenarios.mjs";
import { whiteShare } from "./failed-slide.mjs";

const SLIDE = `import { Animate, Connector, Shape, Slide, Wipe } from "@slideglance/components";

export default function Line() {
  return (
    <Slide layout="title-content" key="line">
      <Shape key="dark" frame={{ x: "0cm", y: "0cm", width: "33.867cm", height: "19.05cm" }} geometry="rect" fill={{ scheme: "dk1" }} />
      <Connector key="rule" frame={{ x: "4cm", y: "9cm", width: "24cm", height: "0cm" }} geometry="straightConnector1" line={{ width: "3pt", color: { scheme: "accent1" } }} />
      <Animate>
        <Wipe target="rule" from="left" duration={2} />
      </Animate>
    </Slide>
  );
}
`;

export const lineWipeScenarios = [
  {
    id: "web/show-line-wipe",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      writeFileSync(join(deck, "slides", "line.tsx"), SLIDE);
      const entry = join(deck, "deck.tsx");
      const source = readFileSync(entry, "utf8")
        .replace('import Cover from "./slides/cover";', 'import Line from "./slides/line";\nimport Cover from "./slides/cover";')
        .replace("      <Cover />", "      <Line />\n      <Cover />");
      writeFileSync(entry, source);
      await usingPage(await WebPage.open(ctx, { viewport: { width: 1280, height: 800 } }), async (web) => {
        await web.pickFolder(deck);
        await web.waitMark("slideglance-deck-drawn");
        await web.waitMark("slideglance-faces-settled");
        await sleep(500);
        await web.press(chord(ctx, "from-start"));
        await sleep(2500);
        const before = whiteShare(decodePngBytes(await web.page.screenshot()));
        ctx.rec.notes.push(`the white share of the slide's area before the click: ${before.toFixed(2)}`);
        if (before > 0.5) throw new Error("the line's slide stands as a failure card before the effect plays");
        const cdp = await web.context.newCDPSession(web.page);
        const frames = [];
        cdp.on("Page.screencastFrame", (frame) => {
          frames.push(frame.data);
          cdp.send("Page.screencastFrameAck", { sessionId: frame.sessionId }).catch(() => {});
        });
        await cdp.send("Page.startScreencast", { format: "png", everyNthFrame: 1 });
        await web.press(chord(ctx, "next"));
        await sleep(3500);
        await cdp.send("Page.stopScreencast");
        const shares = frames.map((f) => whiteShare(decodePngBytes(Buffer.from(f, "base64"))));
        ctx.rec.notes.push(`${frames.length} frames while the line wipes in, at most ${Math.max(...shares).toFixed(2)} of the slide's area white`);
        if (frames.length === 0) throw new Error("no frame was streamed while the effect played");
        const card = shares.filter((s) => s > 0.5).length;
        if (card > 0) throw new Error(`${card} of ${frames.length} frames stand on a white failure card though the slide can be drawn`);
      });
    },
  },
];
