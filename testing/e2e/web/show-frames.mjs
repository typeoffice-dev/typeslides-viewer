// The web page's show held to its mockup frames at the frames' own size, a 2560 x 1440 screen: the
// page is opened in a viewport that big, so the bars, which stand a fixed distance from the
// screen's edges, are drawn where the frame draws them. The page publishes no accessibility
// tree, so the frames are held by their pixels. 「뷰어 웹 · 슬라이드 쇼」 is the show's tools bar with
// its 「기타 슬라이드 쇼 옵션」 menu open at its button, 「뷰어 웹 · 슬라이드 쇼 · 도구 막대」 the ink
// bar at its first place with the highlighter on beside the tools bar, and 「뷰어 웹 · 슬라이드 쇼
// · 동영상」 the media slide's video playing with its media controls under it.

import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { mediaDecks } from "../desktop/media.mjs";
import { showBar } from "../lib/show-bar.mjs";
import { chord } from "./scenarios.mjs";
import { WebPage, usingPage } from "./page.mjs";

export const SCREEN = { width: 2560, height: 1440 };

const TEXT_REASON =
  "the mockup is HTML in Chrome's text renderer and the page draws Selawik and Noto Sans CJK in egui: glyph shapes and word widths differ";

/// The ink bar's highlighter button at the bar's first place (left edge, centred on the screen's
/// height; viewer.md 「치수」 도구 막대 크기, 보통): padding 6, grip 14, buttons 38, rules 1, 3 apart.
function highlighter(screen) {
  const items = ["pen", "pencil", "highlighter", "eraser", "part-eraser", "segment-eraser", "ink-select", "|", "dot", "|", "straight-line", "ruler", "shape-recognition", "|", "ink-replay", "undo-ink", "redo-ink", "clear-ink"];
  const [margin, padding, grip, button, gap] = [8, 6, 14, 38, 3];
  const buttons = items.filter((i) => i !== "|").length;
  const length = grip + buttons * button + (items.length - buttons) + items.length * gap + 2 * padding;
  let y = margin + 0.5 * (screen.height - 2 * margin - length) + padding + grip + gap;
  for (const item of items) {
    const size = item === "|" ? 1 : button;
    if (item === "highlighter") return { x: margin + padding + button / 2, y: y + size / 2 };
    y += size + gap;
  }
  throw new Error("no highlighter in the ink bar");
}

/// Moves the pointer a little so the show draws its bars (they hide when the pointer rests).
async function stir(web, x, y) {
  await web.page.mouse.move(x, y);
  await web.page.mouse.move(x + 10, y + 8);
  await sleep(300);
}

async function startShow(ctx, web, deck) {
  await web.pickFile(deck);
  await web.waitMark("slideglance-faces-settled");
  await web.press("Home");
  await web.press(chord(ctx, "from-start"));
  await sleep(2500);
}

export const showFrameScenarios = [
  {
    id: "web/show-frames",
    async run(ctx) {
      const bar = showBar(SCREEN);
      await usingPage(await WebPage.open(ctx, { viewport: SCREEN }), async (web) => {
        await startShow(ctx, web, ctx.copy(ctx.decks.featurePptx, "쇼.pptx"));
        // The tools bar with its 「기타 슬라이드 쇼 옵션」 menu open: the pointer stays on the button.
        await stir(web, SCREEN.width / 2, SCREEN.height / 2);
        const more = bar.button(6);
        await web.click(more.x, more.y);
        await sleep(500);
        const menu = await web.shot(join(ctx.evidence, "web-show-menu.png"));
        await ctx.compare(ctx.rec, menu, "뷰어 웹 · 슬라이드 쇼", {
          size: [SCREEN.width, SCREEN.height],
          drawnWidth: 1600,
          regions: [[282, 1248, 190, 136], [40, 1386, 218, 46]],
          cell: 16,
          reason: `${TEXT_REASON}; the tools bar and its menu only, inside their edges, in blocks of 16 points: the glyph edges of the two text renderers differ, and the bar's left 40 points are left out, the frame's slide having a dark stripe under it where the feature deck has white`,
        });
        await web.press("Escape");
        await sleep(300);
        // The ink bar at its first place with the highlighter on, beside the tools bar.
        await stir(web, SCREEN.width / 2, SCREEN.height / 2);
        // Two strokes drawn and the last one undone, so replay, undo, redo and clear are all
        // enabled, as the frame draws them.
        await web.press("Meta+P");
        for (const y of [300, 360]) {
          await web.page.mouse.move(900, y);
          await web.page.mouse.down();
          await web.page.mouse.move(1100, y + 20, { steps: 4 });
          await web.page.mouse.move(1300, y, { steps: 4 });
          await web.page.mouse.up();
          await sleep(300);
        }
        await web.press("Meta+Z");
        await sleep(300);
        await stir(web, SCREEN.width / 2, SCREEN.height / 2);
        const pen = highlighter(SCREEN);
        await web.click(pen.x, pen.y);
        await stir(web, SCREEN.width / 2, SCREEN.height / 2);
        const bars = await web.shot(join(ctx.evidence, "web-show-bars.png"));
        await ctx.compare(ctx.rec, bars, "뷰어 웹 · 슬라이드 쇼 · 도구 막대", {
          size: [SCREEN.width, SCREEN.height],
          drawnWidth: 1600,
          regions: [[32, 400, 24, 650], [40, 1386, 218, 46]],
          cell: 16,
          reason: `${TEXT_REASON}; the two bars only, inside their edges, in blocks of 16 points (glyph edges); the ink bar's left 32 points and the tools bar's left 40 are left out, the frame's slide having a dark stripe under them where the feature deck has white`,
        });
      });
      // The media slide's video playing, the pointer over it.
      await usingPage(await WebPage.open(ctx, { viewport: SCREEN }), async (web) => {
        await startShow(ctx, web, join(mediaDecks(ctx), "frame-captions.pptx"));
        await web.page.keyboard.press("4");
        await web.page.keyboard.press("Enter");
        await sleep(1500);
        const video = { x: 640, y: 360, w: 1280, h: 720 };
        await web.click(video.x + video.w / 2, video.y + video.h / 2);
        const end = Date.now() + 15000;
        while (Date.now() < end && !(await web.page.evaluate(() => [...document.querySelectorAll("video")].some((v) => !v.paused)))) await sleep(100);
        await stir(web, video.x + video.w / 2, video.y + video.h / 2);
        const playing = await web.shot(join(ctx.evidence, "web-show-video.png"));
        await ctx.compare(ctx.rec, playing, "뷰어 웹 · 슬라이드 쇼 · 동영상", {
          size: [SCREEN.width, SCREEN.height],
          drawnWidth: 1600,
          regions: [[160, 100, 440, 130], [640, 1084, 1280, 36]],
          mask: [[740, 1084, 1090, 36], [1830, 1084, 90, 36]],
          cell: 16,
          reason: `${TEXT_REASON}; the title and the media controls' buttons only, in blocks of 16 points (glyph edges): the video's picture is the clip's, the play position and time are the clip's moment`,
        });
      });
      // The cameo: the browser's fake camera in a video element over the placeholder's place.
      await usingPage(await WebPage.open(ctx, { viewport: SCREEN }), async (web) => {
        await startShow(ctx, web, join(mediaDecks(ctx), "frame-cameo.pptx"));
        await web.page.keyboard.press("4");
        await web.page.keyboard.press("Enter");
        const rect = async () =>
          web.page.evaluate(() => {
            const v = [...document.querySelectorAll("video")].find((m) => m.srcObject && getComputedStyle(m).display !== "none");
            if (!v) return null;
            const r = v.getBoundingClientRect();
            return [r.x, r.y, r.width, r.height];
          });
        const end = Date.now() + 15000;
        while (Date.now() < end && !(await rect())) await sleep(100);
        const at = await rect();
        if (!at) throw new Error("the cameo's camera did not show");
        const off = Math.max(...at.map((v, i) => Math.abs(v - [1880, 880, 480, 480][i])));
        if (off > 3) throw new Error(`the cameo stands ${off.toFixed(1)} points off the frame's place: ${at}`);
        await sleep(500);
        const shot = await web.shot(join(ctx.evidence, "web-show-cameo.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 슬라이드 쇼 · 카메오", {
          size: [SCREEN.width, SCREEN.height],
          drawnWidth: 1600,
          regions: [[160, 100, 1560, 430]],
          reason: `${TEXT_REASON}; the title and the bullets only: the cameo's place is held by the camera element's rectangle, its picture being the camera's`,
        });
      });
    },
  },
];
