// Drawing in the normal view on the web page (viewer.md 「기본 보기에서 그리기」): the feature deck's
// PPTX file in the normal view, the toolbar's 「그리기」 pressed, a stroke drawn
// across the slide, undone and redone, Escape turning the tool off so that a drag draws nothing,
// the bar's pen button and ⇧⌘I closing the bar, and the view tools bar opened from its key with
// its 「확대」 and 「다음 슬라이드」 pressed. The page publishes no accessibility tree, so each check reads the
// screen's pixels: the pen's red where it draws, the slide's size where the zoom changes it.

import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { readPng } from "../lib/png.mjs";
import { DECK_NAME } from "../desktop/helpers.mjs";
import { VIEWPORT, WebPage, usingPage } from "./page.mjs";
import { slideInArea } from "./normal-view.mjs";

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

/// The buttons of a bar of `items` (viewer.md 「치수」 도구 막대 크기, 보통: padding 6, grip 14,
/// buttons 38, rules 1, 3 apart) whose first item stands at `first`, along `axis`, as points.
function along(first, items, axis) {
  const [padding, grip, button, gap] = [6, 14, 38, 3];
  const out = {};
  let at = first + padding + grip + gap;
  for (const item of items) {
    const size = item === "|" ? 1 : button;
    if (item !== "|") out[item] = at + size / 2;
    at += size + gap;
  }
  return out;
}

/// The ink bar's buttons upright at the left of the area, 8 points from its edge and centred on
/// its height (the place the settings start it at).
function inkBar(area) {
  const items = ["pen", "pencil", "highlighter", "eraser", "part-eraser", "segment-eraser", "ink-select", "|", "dot", "|", "straight-line", "ruler", "shape-recognition", "|", "ink-replay", "undo-ink", "redo-ink", "clear-ink"];
  const [margin, padding, grip, button, gap] = [8, 6, 14, 38, 3];
  const buttons = items.filter((i) => i !== "|").length;
  const length = grip + buttons * button + (items.length - buttons) + items.length * gap + 2 * padding;
  const top = area.top + margin + 0.5 * (area.bottom - area.top - 2 * margin - length);
  const ys = along(top, items, "y");
  const x = area.left + margin + padding + button / 2;
  return Object.fromEntries(Object.entries(ys).map(([id, y]) => [id, { x, y }]));
}

/// The view bar's buttons along the bottom of the area, 8 points from its left and its bottom.
function viewBar(area) {
  const items = ["previous-slide", "next-slide", "|", "zoom-in", "zoom-out", "zoom-fit", "|", "from-current"];
  const [margin, padding, button] = [8, 6, 38];
  const xs = along(area.left + margin, items, "x");
  const y = area.bottom - margin - padding - button / 2;
  return Object.fromEntries(Object.entries(xs).map(([id, x]) => [id, { x, y }]));
}

/// A stroke through the shares `points` of the slide `slide`.
async function path(page, slide, points) {
  const at = points.map(([x, y]) => ({
    x: slide.left + x * (slide.right - slide.left),
    y: slide.top + y * (slide.bottom - slide.top),
  }));
  await page.mouse.move(at[0].x, at[0].y);
  await page.mouse.down();
  for (const p of at.slice(1)) {
    await page.mouse.move(p.x, p.y, { steps: 3 });
  }
  await page.mouse.up();
  await sleep(600);
}

export const drawWebScenarios = [
  {
    id: "web/draw-normal",
    async run(ctx) {
      const web = await WebPage.open(ctx);
      await usingPage(web, async (web) => {
        const page = web.page;
        await web.pickFile(ctx.copy(ctx.decks.featurePptx, `${DECK_NAME}.pptx`));
        await web.waitMark("slideglance-faces-settled");
        await web.press("Home");
        await sleep(1500);
        const take = async (name) => readPng((await web.shot(join(ctx.evidence, `web-draw-${name}.png`))).file);
        const clean = await take("clean");
        const scale = clean.width / VIEWPORT.width;
        const { slide, area } = slideInArea(clean, scale);

        // The toolbar's 「그리기」 (the web page's 52-point-high toolbar row under the page bar, after
        // the three views) opens the ink bar with the pen on.
        await web.click(628, 61);
        await sleep(500);
        const barred = await take("ink-bar");
        await ctx.compare(ctx.rec, { image: barred, scale: barred.width / VIEWPORT.width, file: join(ctx.evidence, "web-draw-ink-bar.png") }, "뷰어 웹 · 그리기", {
          shift: [0, -31],
          regions: [[0, 78, VIEWPORT.width, 30]],
          tolerance: 0.1,
          reason: "the mockup is HTML in Chrome's text renderer and the page draws Selawik and Noto Sans CJK in egui: the toolbar row only, read 31 points higher: the frame draws a browser window and a title bar above the page",
        });
        if (Buffer.compare(clean.data, barred.data) === 0) throw new Error("「그리기」 left the ink bar closed");
        const bar = inkBar(area);
        const base = share(barred, RED);

        // A stroke across the slide, ⌘Z and ⇧⌘Z.
        await path(page, slide, [[0.2, 0.3], [0.3, 0.32], [0.4, 0.3]]);
        const inked = share(await take("stroke"), RED);
        if (!(inked > base)) throw new Error("the pen drew nothing in the normal view");
        await web.press("Meta+Z");
        await sleep(1500);
        if (!(share(await take("undone"), RED) < inked)) throw new Error("⌘Z left the stroke");
        await web.press("Meta+Shift+Z");
        await sleep(1500);
        if (!(share(await take("redone"), RED) >= inked * 0.9)) throw new Error("⇧⌘Z did not draw the stroke again");

        // Escape turns the tool off, the bar stays: another drag draws nothing.
        await web.press("Escape");
        await sleep(300);
        const off = share(await take("escaped"), RED);
        await path(page, slide, [[0.2, 0.6], [0.3, 0.62], [0.4, 0.6]]);
        if (share(await take("after-escape"), RED) > off + 0.00005) throw new Error("Escape left the pen on");
        ctx.rec.notes.push(`red share: base ${base}, stroke ${inked}, after escape ${off}`);

        // The segment eraser from the bar: a drag across the stroke's middle leaves it still drawn
        // in part (its crossing-free stretch goes whole), so the red share drops.
        await web.click(bar.pen.x, bar.pen.y);
        await sleep(300);
        await path(page, slide, [[0.2, 0.4], [0.3, 0.42], [0.4, 0.4]]);
        const beforeSegment = share(await take("before-segment"), RED);
        await web.click(bar["segment-eraser"].x, bar["segment-eraser"].y);
        await sleep(300);
        await path(page, slide, [[0.3, 0.3], [0.3, 0.5]]);
        if (!(share(await take("segmented"), RED) < beforeSegment)) throw new Error("the segment eraser took nothing");

        // The bar's pen button turns the pen on again; ⇧⌘I closes the bar and the pen with it.
        await web.click(bar.pen.x, bar.pen.y);
        await sleep(300);
        await web.press("Meta+Shift+I");
        await sleep(500);
        const closed = await take("bar-closed");
        if (Buffer.compare(barred.data, closed.data) === 0) throw new Error("⇧⌘I left the ink bar open");
        const afterClose = share(closed, RED);
        await path(page, slide, [[0.2, 0.75], [0.3, 0.77], [0.4, 0.75]]);
        if (share(await take("after-close"), RED) > afterClose + 0.00005) throw new Error("the pen drew with its bar closed");

        // ⇧⌘T opens the view bar: 「확대」 makes the slide larger, 「다음 슬라이드」 changes it.
        await web.press("Meta+Shift+T");
        await sleep(500);
        const view = viewBar(area);
        const unzoomed = await take("before-zoom");
        await web.click(view["zoom-in"].x, view["zoom-in"].y);
        await sleep(800);
        if (Buffer.compare(unzoomed.data, (await take("zoomed")).data) === 0) throw new Error("「확대」 left the slide as it was");
        await web.click(view["zoom-fit"].x, view["zoom-fit"].y);
        await sleep(800);
        const before = await take("before-next");
        await web.click(view["next-slide"].x, view["next-slide"].y);
        await sleep(1500);
        if (Buffer.compare(before.data, (await take("next")).data) === 0) throw new Error("「다음 슬라이드」 left the slide");
      });
    },
  },
];
