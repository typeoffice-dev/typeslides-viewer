// Ink on the web page (viewer.md 「잉크 저장」, 「잉크 편집」, 「펜 보조 기능」, 「쇼 도구 막대와 잉크 도구
// 막대」): in the show of the feature deck's PPTX file, the ink bar closed and opened again from its
// key and the show tools bar from its key, a stroke drawn with the pen, undone and redone, a
// straight line, a rough box recognised as a rectangle and a pencil stroke drawn from the ink
// bar's buttons, the
// part eraser across the first stroke, a lasso picking the line, copied, pasted and deleted, and
// the ink kept at the prompt into the page's memory (its bar says so). The page publishes no tree,
// so each check reads the screen's pixels: the pen's red where it draws, gone where it was taken.

import { readFileSync } from "node:fs";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { readPng } from "../lib/png.mjs";
import { VIEWPORT, WebPage, usingPage } from "./page.mjs";

/// The pen's red, #D13438, and how near a pixel stands to it to count.
const RED = [0xd1, 0x34, 0x38];

/// The share of the capture's pixels near `rgb`.
function share(image, rgb, tolerance = 24) {
  const { data, width, height } = image;
  let hits = 0;
  for (let i = 0; i < width * height; i++) {
    const j = i * 4;
    if (Math.abs(data[j] - rgb[0]) <= tolerance && Math.abs(data[j + 1] - rgb[1]) <= tolerance && Math.abs(data[j + 2] - rgb[2]) <= tolerance) hits++;
  }
  return hits / (width * height);
}

/// The ink bar's buttons from its top along the left edge, at the place the settings start it
/// with a pointer (viewer.md 「치수」 도구 막대 크기, 보통): 8 points from the edge, centred on the
/// screen's height, padding 6, grip 14, buttons 38 and rules 1, 3 apart.
function inkBar(screen) {
  const items = ["pen", "pencil", "highlighter", "eraser", "part-eraser", "segment-eraser", "ink-select", "|", "dot", "|", "straight-line", "ruler", "shape-recognition", "|", "ink-replay", "undo-ink", "redo-ink", "clear-ink"];
  const [margin, padding, grip, button, gap] = [8, 6, 14, 38, 3];
  const buttons = items.filter((i) => i !== "|").length;
  const rules = items.length - buttons;
  const length = grip + buttons * button + rules + items.length * gap + 2 * padding;
  const top = margin + 0.5 * (screen.height - 2 * margin - length);
  const out = {};
  let y = top + padding + grip + gap;
  for (const item of items) {
    const size = item === "|" ? 1 : button;
    if (item !== "|") out[item] = { x: margin + padding + button / 2, y: y + size / 2 };
    y += size + gap;
  }
  return out;
}

/// The screen point at the shares (x, y) of the show's slide, fitted 16:9 and centred.
function onSlide(screen, x, y) {
  const h = Math.min(screen.height, (screen.width * 9) / 16);
  const w = (h * 16) / 9;
  return { x: (screen.width - w) / 2 + x * w, y: (screen.height - h) / 2 + y * h };
}

async function path(page, screen, points) {
  const at = points.map(([x, y]) => onSlide(screen, x, y));
  await page.mouse.move(at[0].x, at[0].y);
  await page.mouse.down();
  for (const p of at.slice(1)) {
    await page.mouse.move(p.x, p.y, { steps: 3 });
  }
  await page.mouse.up();
  await sleep(500);
}

export const inkWebScenarios = [
  {
    id: "web/show-ink",
    async run(ctx) {
      const web = await WebPage.open(ctx);
      await usingPage(web, async (web) => {
        const page = web.page;
        await web.context.grantPermissions(["clipboard-read", "clipboard-write"], { origin: web.origin });
        await web.pickFile(ctx.copy(ctx.decks.featurePptx, "잉크.pptx"));
        await web.waitMark("slideglance-faces-settled");
        await web.press("Home");
        await web.press("Meta+Shift+Enter");
        await sleep(2500);
        const screen = VIEWPORT;
        const bar = inkBar(screen);
        const red = async (name) => share(readPng((await web.shot(join(ctx.evidence, `web-ink-${name}.png`))).file), RED);
        const stir = async () => {
          await page.mouse.move(screen.width / 2, screen.height / 2);
          await page.mouse.move(screen.width / 2 + 10, screen.height / 2 + 8);
          await sleep(200);
        };
        const press = async (id) => {
          await stir();
          await web.click(bar[id].x, bar[id].y);
          await sleep(300);
        };

        // The ink bar and the show tools bar close and open from their keys.
        await stir();
        const both = await web.shot(join(ctx.evidence, "web-ink-bars.png"));
        await web.press("Meta+Shift+I");
        await stir();
        const closed = await web.shot(join(ctx.evidence, "web-ink-bar-closed.png"));
        if (Buffer.compare(readPng(both.file).data, readPng(closed.file).data) === 0) {
          throw new Error("⇧⌘I left the ink bar where it was");
        }
        await web.press("Meta+Shift+I");
        await web.press("Meta+Shift+T");
        await stir();
        await web.press("Meta+Shift+T");

        // The pen draws; ⌘Z takes the stroke back and ⇧⌘Z draws it again.
        const clean = await red("clean");
        await web.press("Meta+P");
        await path(page, screen, [[0.2, 0.3], [0.3, 0.32], [0.4, 0.3]]);
        const inked = await red("stroke");
        if (!(inked > clean)) throw new Error("the pen drew nothing");
        await web.press("Meta+Z");
        await sleep(400);
        if (!((await red("undone")) < inked)) throw new Error("⌘Z left the stroke");
        await web.press("Meta+Shift+Z");
        await sleep(400);
        if (!((await red("redone")) >= inked * 0.9)) throw new Error("⇧⌘Z did not draw the stroke again");

        // 「직선」 and 「도형 인식」 from the ink bar.
        await press("straight-line");
        await path(page, screen, [[0.2, 0.45], [0.3, 0.47], [0.42, 0.49]]);
        await press("straight-line");
        await press("shape-recognition");
        await path(page, screen, [[0.55, 0.3], [0.75, 0.31], [0.745, 0.55], [0.555, 0.545], [0.554, 0.308]]);
        const shapes = await red("shapes");
        if (!(shapes > inked)) throw new Error("the line and the box drew nothing");

        // 「자」: a ruler lies on the slide, and ⇧⌥→ and ⌥← turn it.
        const unruled = readPng((await web.shot(join(ctx.evidence, "web-ink-before-ruler.png"))).file);
        await press("ruler");
        await web.press("Alt+Shift+ArrowRight");
        await web.press("Alt+ArrowLeft");
        await sleep(400);
        const ruled = readPng((await web.shot(join(ctx.evidence, "web-ink-ruler.png"))).file);
        if (Buffer.compare(unruled.data, ruled.data) === 0) throw new Error("the ruler drew nothing");
        await press("ruler");

        // 「연필」 draws PowerPoint's pencil: the ink colour at the pencil's coverage, so the
        // screen changes where it passes.
        const unpencilled = readPng((await web.shot(join(ctx.evidence, "web-ink-before-pencil.png"))).file);
        await press("pencil");
        await path(page, screen, [[0.2, 0.62], [0.32, 0.6], [0.44, 0.63]]);
        const pencilled = readPng((await web.shot(join(ctx.evidence, "web-ink-pencil.png"))).file);
        if (Buffer.compare(unpencilled.data, pencilled.data) === 0) throw new Error("the pencil drew nothing");
        await press("pen");

        // The part eraser across the first stroke takes ink away.
        await press("part-eraser");
        await path(page, screen, [[0.3, 0.25], [0.3, 0.35]]);
        const erased = await red("erased");
        if (!(erased < shapes)) throw new Error("the part eraser took nothing");

        // A lasso around the line picks it; ⌘C and ⌘V paste a copy, Delete takes the line out.
        await press("ink-select");
        await path(page, screen, [[0.15, 0.42], [0.47, 0.42], [0.47, 0.53], [0.15, 0.53], [0.151, 0.425]]);
        await web.press("Meta+C");
        await web.press("Meta+V");
        await sleep(1500);
        await web.press("Delete");
        await sleep(600);
        const after = await red("pasted");
        ctx.rec.notes.push(`red share: clean ${clean}, stroke ${inked}, shapes ${shapes}, erased ${erased}, after paste and delete ${after}`);

        // The keep prompt: Return on its default 「예」 keeps the ink in the page's memory.
        await web.press("Escape");
        await web.press("Escape");
        await sleep(800);
        await web.shot(join(ctx.evidence, "web-ink-keep-prompt.png"));
        await web.press("Enter");
        await sleep(2500);
        const kept = await red("kept");
        if (!(kept > 0)) throw new Error("the normal view shows none of the kept ink");

        // 「PPTX로 내보내기」 (⇧⌘S) hands the browser the package the page opened with the kept
        // ink written into it, named for the presentation.
        const download = page.waitForEvent("download", { timeout: 120000 });
        await web.press("Meta+Shift+S");
        const exported = await download;
        if (exported.suggestedFilename() !== "잉크.pptx") throw new Error(`the download is named ${exported.suggestedFilename()}`);
        const package_ = readFileSync(await exported.path());
        if (!package_.subarray(0, 2).equals(Buffer.from("PK"))) throw new Error("the download is no ZIP package");
        if (!package_.includes(Buffer.from("ppt/ink/ink"))) throw new Error("the downloaded package holds no ink part");
        await sleep(600);

        // 「잉크 재생」 in a new show of the slide: the saved ink goes and is drawn again.
        await web.press("Home");
        await web.press("Meta+Shift+Enter");
        await sleep(2500);
        const saved = await red("saved-again");
        if (!(saved > 0)) throw new Error("the new show does not draw the saved ink");
        await press("ink-replay");
        const replaying = await red("replay");
        if (!(replaying < saved)) throw new Error("the replay did not take the saved ink off the slide");
        await web.press("Escape");
        await sleep(300);
        await web.press("Escape");
      });
    },
  },
];
