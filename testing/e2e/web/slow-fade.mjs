// A fade into a slide that takes longer to draw than the fade lasts, in the page's show: the page has
// no drawing threads, so a slide that was not drawn ahead is drawn in the frame it comes on in, and
// that frame is no time of the show (viewer.md 「상태와 문구」 슬라이드를 그리는 중). The show goes from a
// dark slide over a second one, at once, to a light slide full of blurred shadows. The page
// publishes no tree, so the frames are the page's pixels, streamed while the fade plays (a
// screencast, as line-wipe.mjs reads its effect): a frame neither dark nor light is the fade.

import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { decodePngBytes } from "../lib/png.mjs";
import { DECK_NAME } from "../desktop/helpers.mjs";
import { WebPage, usingPage } from "./page.mjs";
import { chord } from "./scenarios.mjs";

const plain = (name, key, colour, change, more) => `import { Shape, Slide } from "@typeslides/components";

const shadows = Array.from({ length: ${more} }, (_, i) => i);

export default function ${name}() {
  return (
    <Slide layout="title-content" key="${key}" background="${colour}"${change}>
      <Shape key="ground" frame={{ x: "0cm", y: "0cm", width: "33.867cm", height: "19.05cm" }} geometry="rect" fill="${colour}" />
      {shadows.map((n) => (
        <Shape key={\`shadow\${n}\`} geometry="ellipse" fill="#FFFFFF" frame={{ x: \`\${1 + (n % 30)}cm\`, y: "15.5cm", width: "2cm", height: "2cm" }}
               effects={{ outerShdw: { algn: "ctr", blurRad: "40pt", dir: "45deg", dist: "6pt", rotWithShape: false, srgbClr: { alpha: [{ val: "60%" }], val: "000000" } } }} />
      ))}
    </Slide>
  );
}
`;

/// How light the middle of the page is, from 0 to 255.
function light(image) {
  let sum = 0;
  let all = 0;
  const [x0, x1] = [Math.round(image.width * 0.3), Math.round(image.width * 0.7)];
  const [y0, y1] = [Math.round(image.height * 0.3), Math.round(image.height * 0.6)];
  for (let y = y0; y < y1; y += 4) {
    for (let x = x0; x < x1; x += 4) {
      const i = (y * image.width + x) * 4;
      sum += (image.data[i] + image.data[i + 1] + image.data[i + 2]) / 3;
      all += 1;
    }
  }
  return sum / all;
}

export const slowFadeScenarios = [
  {
    id: "web/show-slow-fade",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      const slides = [
        ["Dark", "dark", "#101010", "", 0],
        ["Between", "between", "#202020", "", 0],
        ["Heavy", "heavy", "#F4F4F4", ' transition={{ fade: true, spd: "fast" }}', 300],
      ];
      for (const [name, key, colour, change, more] of slides) writeFileSync(join(deck, "slides", `${key}.tsx`), plain(name, key, colour, change, more));
      const entry = join(deck, "deck.tsx");
      const cover = 'import Cover from "./slides/cover";';
      const source = readFileSync(entry, "utf8")
        .replace(cover, `${slides.map(([name, key]) => `import ${name} from "./slides/${key}";`).join("\n")}\n${cover}`)
        .replace("      <Cover />", `${slides.map(([name]) => `      <${name} />`).join("\n")}\n      <Cover />`);
      writeFileSync(entry, source);
      await usingPage(await WebPage.open(ctx, { viewport: { width: 1280, height: 800 } }), async (web) => {
        await web.pickFolder(deck);
        await web.waitMark("typeslides-deck-drawn");
        await web.waitMark("typeslides-faces-settled");
        await sleep(500);
        await web.press(chord(ctx, "from-start"));
        await sleep(2500);
        const before = light(decodePngBytes(await web.page.screenshot()));
        if (before > 40) throw new Error(`the dark slide does not stand on the screen: ${before.toFixed(0)} of 255`);
        const cdp = await web.context.newCDPSession(web.page);
        const frames = [];
        let arrived = 0;
        cdp.on("Page.screencastFrame", (frame) => {
          arrived = Date.now();
          frames.push({ at: frame.metadata.timestamp * 1000, data: frame.data });
          cdp.send("Page.screencastFrameAck", { sessionId: frame.sessionId }).catch(() => {});
        });
        await cdp.send("Page.startScreencast", { format: "png", everyNthFrame: 1 });
        const pressed = Date.now();
        await web.press(chord(ctx, "next"));
        await web.press(chord(ctx, "next"));
        // Nothing is decoded while pictures arrive: the page sends no more of them while this process
        // is busy.
        const lightness = (frame) => Math.round(light(decodePngBytes(Buffer.from(frame.data, "base64"))));
        let looked = 0;
        for (let on = false; !on && Date.now() < pressed + 30000; ) {
          await sleep(100);
          const last = frames.at(-1);
          if (frames.length > looked && Date.now() - arrived > 700) {
            looked = frames.length;
            on = lightness(last) > 220;
          }
        }
        await cdp.send("Page.stopScreencast");
        const seen = frames.map((frame) => [Math.round(frame.at - pressed), lightness(frame)]);
        ctx.rec.notes.push(`the frames after the presses, ms and how light the middle is: ${seen.map(([at, how]) => `${at} ${how}`).join(", ")}`);
        if (!(seen.at(-1)?.[1] > 220)) throw new Error("the light slide does not come on in 30 s");
        const fading = seen.filter(([, how]) => how > 50 && how < 220).length;
        if (fading === 0) throw new Error("the light slide comes on at once: no frame of its fade is seen");
      });
    },
  },
];
