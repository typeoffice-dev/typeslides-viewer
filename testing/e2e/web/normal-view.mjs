// The normal view on the web page: frame times while the slide list of the feature deck
// (203 slides) scrolls cold, the margin a fitted slide keeps against the mockup frame, and a
// finger on an iPad: a swipe across the slide area moves to the next or previous slide, a
// drag down the slide list scrolls it. eframe's web runner publishes no accessibility tree,
// so each scenario reads what the page publishes: its frame timestamps
// (`requestAnimationFrame`), its pixels and its performance marks.

import { createHash } from "node:crypto";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { devices, webkit } from "playwright-core";
import { readPng } from "../lib/png.mjs";
import { serve } from "../lib/serve.mjs";
import { StepError } from "../desktop/app.mjs";
import { DECK_NAME, attempts, check } from "../desktop/helpers.mjs";
import { VIEWPORT, WebPage, usingPage } from "./page.mjs";
import { chord } from "./scenarios.mjs";

/// The slowest frame the page may take while its list scrolls cold, at the 95th percentile and
/// at most: a frame at 60 Hz is 16.7 ms, and the page draws no slide in a frame that scrolls. The
/// most binds the frames the page itself holds up, those a task of its main thread overlaps (the
/// browser's long tasks and long animation frames with blocking time). The browser also takes
/// stalls of its own, 100 to 270 ms and 6 to 16 frames, at places that move from run to run, and
/// more of them the more loaded the machine is. Measured here (headless Chrome 157, a minute of
/// scrolling): a blank page that only draws a canvas each frame, with no product code, took them
/// in all 4 runs (up to 250 ms, no long task, no blocking time); the preview.19 page (5 runs) and
/// this page (5 runs) took 42 stalls in all, none with a main-thread task under it. They are
/// noted and left out of the maximum; the 95th percentile of all frames stays.
const P95_BOUND_MS = 34;
const MAX_BOUND_MS = 100;

/// The margin viewer.md 「치수」 창 · 슬라이드 영역 gives a fitted slide, in points.
const FIT_MARGIN = 28;

/// The slide list's width (viewer.md 「치수」 창 · 슬라이드 목록).
const LIST_WIDTH = 252;

/// Waits for the page's mark `name`, moving the pointer over the page meanwhile as a person
/// does: a page built from viewer int/p4-wave-2 opens a picked folder on its next input event
/// (int/p4-e2e fixes it), and the moves change nothing the scenarios read.
async function markWhileMoving(page, name, ms) {
  const end = Date.now() + ms;
  for (let i = 0; Date.now() < end; i++) {
    const marked = await page.evaluate((n) => performance.getEntriesByType("mark").some((m) => m.name === n), name);
    if (marked) return;
    await page.mouse.move(VIEWPORT.width / 2 + (i % 2), VIEWPORT.height - 120);
    await sleep(250);
  }
  throw new Error(`the page never marked ${name}`);
}

/// How far two colours are apart: the largest of their channels' differences.
function apart(image, x, y, colour) {
  const at = (Math.round(y) * image.width + Math.round(x)) * 4;
  return Math.max(
    Math.abs(image.data[at] - colour[0]),
    Math.abs(image.data[at + 1] - colour[1]),
    Math.abs(image.data[at + 2] - colour[2]),
  );
}

function colourAt(image, x, y) {
  const at = (Math.round(y) * image.width + Math.round(x)) * 4;
  return [image.data[at], image.data[at + 1], image.data[at + 2]];
}

/// The slide and the slide area around it in a capture of the normal view, in points: the
/// workspace colour read just right of the slide list, the slide where that colour stops along
/// the middle row and along a column through the slide, the area where it stops outward.
export function slideInArea(image, scale) {
  const px = (v) => v * scale;
  const mid = image.height / 2;
  const workspace = colourAt(image, px(LIST_WIDTH + 4), mid);
  const same = (x, y) => apart(image, x, y, workspace) <= 8;
  let left = px(LIST_WIDTH + 4);
  while (left < image.width && same(left, mid)) left++;
  let right = image.width - 2;
  while (right > left && same(right, mid)) right--;
  let areaLeft = left - 1;
  while (areaLeft > 0 && same(areaLeft - 1, mid)) areaLeft--;
  const beside = left - 3;
  let areaTop = mid;
  while (areaTop > 0 && same(beside, areaTop - 1)) areaTop--;
  let areaBottom = mid;
  while (areaBottom < image.height - 1 && same(beside, areaBottom + 1)) areaBottom++;
  const through = (left + right) / 2;
  let top = areaTop;
  while (top < areaBottom && same(through, top)) top++;
  let bottom = areaBottom;
  while (bottom > top && same(through, bottom)) bottom--;
  const pt = (v) => v / scale;
  return {
    slide: { left: pt(left), right: pt(right + 1), top: pt(top), bottom: pt(bottom + 1) },
    area: {
      left: pt(areaLeft),
      right: pt(image.width),
      top: pt(areaTop),
      bottom: pt(areaBottom + 1),
    },
  };
}

/// The gaps between a slide and its area: left, right, top, bottom.
function gaps({ slide, area }) {
  return [slide.left - area.left, area.right - slide.right, slide.top - area.top, area.bottom - slide.bottom];
}

/// The same gaps in the mockup frame `name`, read from its slide area (`.vw-area`) and slide
/// (`.vw-host`).
async function frameGaps(ctx, name) {
  const file = await ctx.mockup.pageOf(name);
  const page = await ctx.browser.newPage({ viewport: { width: 1900, height: 1300 } });
  try {
    await page.goto(`file://${file}#s=${encodeURIComponent(name)}`);
    await page.addStyleTag({ content: ".stage .scaler { transform: none !important; }" });
    await page.locator(".stage .scaler > *").first().waitFor();
    return await page.evaluate(() => {
      const win = document.querySelector(".stage .scaler > *");
      const box = (s) => win.querySelector(s).getBoundingClientRect();
      const [a, h] = [box(".vw-area"), box(".vw-host")];
      return [h.left - a.left, a.right - h.right, h.top - a.top, a.bottom - h.bottom];
    });
  } finally {
    await page.close();
  }
}

/// The slide list's right edge in CSS pixels in the capture `file` of `page`: where the
/// workspace's colour starts along a row 60 points above the page's bottom, below the fitted
/// slide and above the status bar, scanning from the right.
async function listEdge(page, file) {
  const image = readPng(file);
  const scale = image.width / page.viewportSize().width;
  const y = image.height - 60 * scale;
  const workspace = colourAt(image, image.width - 4, y);
  let x = image.width - 4;
  while (x > 0 && apart(image, x - 1, y, workspace) <= 8) x--;
  return x / scale;
}

/// The share of the slide list's pixels in a capture of `page` saved to `file` that are one of
/// the pending hatch's two greys (`#F2F2F2`, `#E9E9E9`, viewer.md 「상태와 문구」 빌드하는 중).
async function hatchShare(page, file) {
  await page.screenshot({ path: file, clip: { x: 30, y: 120, width: LIST_WIDTH - 40, height: VIEWPORT.height - 200 } });
  const image = readPng(file);
  let hits = 0;
  const n = image.width * image.height;
  for (let i = 0; i < n; i++) {
    const [r, g, b] = [image.data[i * 4], image.data[i * 4 + 1], image.data[i * 4 + 2]];
    const grey = r === g && g === b;
    if (grey && (r === 0xf2 || r === 0xe9)) hits++;
  }
  return hits / n;
}

/// A digest of the page's pixels inside `clip` (CSS pixels), or all of them.
async function digest(page, clip) {
  const shot = await page.screenshot(clip ? { clip } : {});
  return createHash("sha256").update(shot).digest("hex");
}

/// Waits until the pixels inside `clip` differ from `before` and hold; their digest.
async function changedFrom(page, before, what, clip, ms = 20000) {
  const end = Date.now() + ms;
  let last = null;
  while (Date.now() < end) {
    const now = await digest(page, clip);
    if (now !== before && now === last) return now;
    last = now;
    await sleep(200);
  }
  throw new Error(`the page did not change after ${what}`);
}

/// Waits until the pixels inside `clip` hold still; their digest.
async function settled(page, clip, ms = 120000) {
  const end = Date.now() + ms;
  let last = await digest(page, clip);
  while (Date.now() < end) {
    await sleep(400);
    const now = await digest(page, clip);
    if (now === last) return now;
    last = now;
  }
  throw new Error("the page never held still");
}

/// The page opened in Playwright's WebKit on the iPad Pro 11 descriptor (touch, devicePixelRatio
/// 2), the PPTX file `pptx` picked as an iPad picks one (a tap on the page bar's 「열기」 opens the
/// file picker; iPadOS picks no folders), its first slide drawn.
async function openOnIpad(ctx, pptx) {
  const server = await serve(ctx.dist, ctx.fonts);
  const origin = `http://127.0.0.1:${server.address().port}`;
  const browser = await webkit.launch();
  // Held landscape: the slide list stands at the window's left (upright it is the strip under
  // the slide, which web/touch.mjs covers).
  const context = await browser.newContext({ ...devices["iPad Pro 11 landscape"], locale: "ko-KR" });
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  const close = async () => {
    await browser.close().catch(() => undefined);
    await new Promise((done) => server.close(done));
  };
  try {
    await page.goto(`${origin}/index.html`);
    await page.locator("canvas").waitFor();
    let chooser;
    for (let attempt = 0; attempt < 60 && !chooser; attempt++) {
      const opened = page.waitForEvent("filechooser", { timeout: 1000 }).catch(() => undefined);
      await page.touchscreen.tap(60, 20);
      chooser = await opened;
    }
    if (!chooser) throw new Error("a tap on 「열기」 opened no picker");
    await chooser.setFiles(pptx);
    await markWhileMoving(page, "slideglance-deck-drawn", 300000);
    return { page, errors, close };
  } catch (e) {
    await close();
    throw e;
  }
}

/// One finger touching the canvas at `from` (CSS pixels), moved to `to` in `steps` and
/// lifted, as the page's touch events.
async function fingerDrag(page, from, to, steps = 12) {
  const canvas = page.locator("canvas");
  const touch = (p) => ({ identifier: 7, clientX: p.x, clientY: p.y, pageX: p.x, pageY: p.y });
  await canvas.dispatchEvent("touchstart", { touches: [touch(from)], changedTouches: [touch(from)] });
  for (let i = 1; i <= steps; i++) {
    const p = { x: from.x + ((to.x - from.x) * i) / steps, y: from.y + ((to.y - from.y) * i) / steps };
    await page.waitForTimeout(16);
    await canvas.dispatchEvent("touchmove", { touches: [touch(p)], changedTouches: [touch(p)] });
  }
  await page.waitForTimeout(16);
  await canvas.dispatchEvent("touchend", { touches: [], changedTouches: [touch(to)] });
}

export function normalViewScenarios() {
  return [
    {
      // The show's all-slides grid scrolls past the screen's foot (viewer.md 「보기」 슬라이드 쇼):
      // the builder's feature deck, whose rows run far below the page. The pixels are read left
      // of the scroll bar, so only the grid's own rows moving counts. On the desktop page the
      // wheel scrolls it, End and Home bring the last and the first row with the chosen slide,
      // and Return goes to the last slide; on the iPad a finger drag scrolls it.
      id: "web/show-grid-scroll",
      async run(ctx) {
        const rows = { x: 0, y: 0, width: VIEWPORT.width - 40, height: VIEWPORT.height };
        await usingPage(await WebPage.open(ctx), async (web) => {
          await web.pickFolder(ctx.copy(ctx.decks.featureFolder, "feature-deck"));
          await web.waitMark("slideglance-deck-drawn", 300000);
          await web.press(chord(ctx, "from-start"));
          await settled(web.page);
          await web.press(chord(ctx, "all-slides"));
          const top = await settled(web.page, rows);
          await web.page.screenshot({ path: join(ctx.evidence, "web-show-grid-top.png") });
          await web.page.mouse.move(VIEWPORT.width / 2, VIEWPORT.height / 2);
          for (let i = 0; i < 8; i++) {
            await web.page.mouse.wheel(0, 600);
            await sleep(30);
          }
          const wheeled = await changedFrom(web.page, top, "the wheel over the grid", rows, 60000);
          await web.page.screenshot({ path: join(ctx.evidence, "web-show-grid-wheel.png") });
          await web.press("End");
          const end = await changedFrom(web.page, wheeled, "End over the grid", rows, 60000);
          await web.page.screenshot({ path: join(ctx.evidence, "web-show-grid-end.png") });
          await web.press("Home");
          if ((await settled(web.page, rows)) !== top) throw new Error("Home did not scroll the grid back to its first row");
          // The scroll bar at the page's right edge: its handle dragged to the foot moves the rows.
          const edge = VIEWPORT.width - 3;
          await web.page.mouse.move(edge, 20);
          await web.page.mouse.down();
          await web.page.mouse.move(edge, VIEWPORT.height - 10, { steps: 12 });
          await web.page.mouse.up();
          await changedFrom(web.page, top, "the grid's scroll bar dragged down", rows, 60000);
          await web.page.screenshot({ path: join(ctx.evidence, "web-show-grid-bar.png") });
          await web.press("Home");
          if ((await settled(web.page, rows)) !== top) throw new Error("Home did not scroll the grid back to its first row");
          await web.press("End");
          if ((await settled(web.page, rows)) !== end) throw new Error("End again did not bring the last row back");
          await web.press("Enter");
          await changedFrom(web.page, end, "Return on the last slide", rows, 60000);
          await web.page.screenshot({ path: join(ctx.evidence, "web-show-grid-last.png") });
        });
        const { page, errors, close } = await openOnIpad(ctx, ctx.decks.featurePptx);
        try {
          const size = page.viewportSize();
          const area = { x: 0, y: 0, width: size.width - 40, height: size.height };
          await page.keyboard.press("Meta+Shift+Enter");
          await settled(page);
          await page.keyboard.press("g");
          const top = await settled(page, area);
          // The grid still stands: the margin left of its first column is the grid's #191919,
          // where a step the show took would draw a slide's own screen, its end screen black or
          // the end of the show the normal view.
          const standing = async (what) => {
            const shot = join(ctx.evidence, `web-ipad-show-grid-${what}.png`);
            await page.screenshot({ path: shot });
            const { width, height, data } = readPng(shot);
            const strip = Math.round(width * 0.03);
            let dark = 0;
            for (let y = 0; y < height; y++) {
              for (let x = 0; x < strip; x++) {
                const j = (y * width + x) * 4;
                if (Math.abs(data[j] - 0x19) <= 3 && Math.abs(data[j + 1] - 0x19) <= 3 && Math.abs(data[j + 2] - 0x19) <= 3) dark++;
              }
            }
            if (dark / (strip * height) < 0.95) throw new Error(`the finger drag ${what} left the grid`);
          };
          const mid = { x: size.width / 2, y: size.height / 2 };
          await fingerDrag(page, { x: mid.x, y: size.height - 120 }, { x: mid.x, y: 120 });
          const up = await changedFrom(page, top, "a finger drag up the grid", area, 60000);
          await standing("up");
          // Sideways and slanting, the show's own swipes over its slide, step nothing over the
          // grid and end no show.
          for (const [what, from, to] of [
            ["left", { x: size.width - 120, y: mid.y }, { x: 120, y: mid.y + 20 }],
            ["right", { x: 120, y: mid.y }, { x: size.width - 120, y: mid.y - 20 }],
            ["slant", { x: size.width - 160, y: mid.y + 60 }, { x: 160, y: mid.y - 40 }],
          ]) {
            await fingerDrag(page, from, to);
            await settled(page, area);
            await standing(what);
          }
          // Down: the rows come back to the first.
          await fingerDrag(page, { x: mid.x, y: 120 }, { x: mid.x, y: size.height - 120 });
          await fingerDrag(page, { x: mid.x, y: 120 }, { x: mid.x, y: size.height - 120 });
          const down = await settled(page, area);
          if (down === up) throw new Error("a finger drag down left the grid's rows in place");
          await standing("down");
          if (errors.length) throw new Error(`the page reported: ${errors.join(" | ")}`);
        } finally {
          await close();
        }
      },
    },
    {
      id: "web/normal-list-scroll-frames",
      async run(ctx) {
        // A frame past the bound on a loaded machine can be the machine's: the scroll is measured
        // again, up to three times, and a page that is slow is slow each time.
        await attempts(ctx, "list scroll frames", 3, async () => usingPage(await WebPage.open(ctx), async (web) => {
          const page = web.page;
          const deck = ctx.copy(ctx.decks.featureFolder, "feature-deck");
          await web.pickFolder(deck);
          await markWhileMoving(page, "slideglance-deck-drawn", 300000);
          await settled(page);
          // Every frame's start, from the page's own animation frames.
          await page.evaluate(() => {
            window.sgFrames = [];
            window.sgBusy = [];
            const loop = (t) => {
              window.sgFrames.push(t);
              requestAnimationFrame(loop);
            };
            requestAnimationFrame(loop);
            // The main thread's own work: tasks of 50 ms and more, and the frames that held it up.
            const busy = (e) => window.sgBusy.push([e.startTime, e.startTime + Math.max(e.duration, e.blockingDuration ?? 0)]);
            new PerformanceObserver((l) => l.getEntries().forEach(busy)).observe({ type: "longtask" });
            new PerformanceObserver((l) => l.getEntries().filter((e) => e.blockingDuration > 0).forEach(busy)).observe({ type: "long-animation-frame" });
          });
          await page.mouse.move(120, 500);
          const from = await page.evaluate(() => performance.now());
          // A wheel step every 16 ms, more steps than the list is long: 203 previews of about
          // 150 points.
          let hatched = null;
          // The stretch the capture of the hatch takes: the browser does not run animation frames
          // while it captures, a pause the tool makes and not the page.
          let shot = [0, 0];
          for (let i = 0; i < (203 * 150) / 40 + 60; i++) {
            await page.mouse.wheel(0, 40);
            await sleep(16);
            // Mid-scroll the previews not drawn yet stand hatched (「뷰어 · 슬라이드를 그리는 중」).
            if (i === 200) {
              shot[0] = await page.evaluate(() => performance.now());
              hatched = await hatchShare(page, join(ctx.evidence, "web-normal-list-hatched.png"));
              shot[1] = await page.evaluate(() => performance.now());
            }
          }
          const to = await page.evaluate(() => performance.now());
          const { stamps, busy } = await page.evaluate(([a, b]) => ({
            stamps: window.sgFrames.filter((t) => t >= a && t <= b),
            busy: window.sgBusy.filter(([s, e]) => e >= a && s <= b),
          }), [from, to]);
          const kept = stamps
            .slice(1)
            .map((t, i) => [stamps[i], t])
            .filter(([a, b]) => b < shot[0] || a > shot[1]);
          const gaps = kept.map(([a, b]) => b - a).sort((a, b) => a - b);
          if (gaps.length < 100) throw new Error(`only ${gaps.length} frames while the list scrolled`);
          // A frame the page holds up has a main-thread task over its stretch; one without is the
          // browser's.
          const held = (a, b) => busy.some(([s, e]) => s < b && e > a);
          const own = kept.filter(([a, b]) => held(a, b)).map(([a, b]) => b - a);
          const browser = kept.filter(([a, b]) => !held(a, b) && b - a > MAX_BOUND_MS).map(([a, b]) => b - a);
          const at = (p) => gaps[Math.round((gaps.length - 1) * p)];
          const [p50, p95] = [at(0.5), at(0.95)];
          const max = own.length ? Math.max(...own) : 0;
          ctx.rec.notes.push(
            `${gaps.length} frames in ${Math.round(to - from)} ms: median ${p50.toFixed(1)} ms, 95th ${p95.toFixed(1)} ms (bound ${P95_BOUND_MS} ms); ${busy.length} main-thread tasks of 50 ms or more, the slowest frame under one ${max.toFixed(1)} ms (bound ${MAX_BOUND_MS} ms); the browser's own stalls past ${MAX_BOUND_MS} ms with no task of the page under them: ${browser.length}${browser.length ? ` (${browser.map((v) => v.toFixed(0)).join(", ")} ms)` : ""}`,
          );
          await web.shot(join(ctx.evidence, "web-normal-list-end.png"));
          ctx.rec.notes.push(`mid-scroll, ${(hatched * 100).toFixed(1)}% of the list's pixels are the pending hatch's two greys`);
          if (!(hatched > 0.05)) throw new Error("the previews not drawn yet were not hatched mid-scroll");
          if (max > MAX_BOUND_MS) throw new StepError(`slowest frame under a main-thread task ${max.toFixed(1)} ms`);
          if (p95 > P95_BOUND_MS) throw new StepError(`95th percentile frame ${p95.toFixed(1)} ms`);
          // Once the list stands still the previews it shows are drawn.
          const list = { x: 0, y: 120, width: LIST_WIDTH - 8, height: VIEWPORT.height - 200 };
          await settled(page, list);
        }));
      },
    },
    {
      id: "web/normal-fit-margin",
      async run(ctx) {
        await usingPage(await WebPage.open(ctx), async (web) => {
          const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
          await web.pickFolder(deck);
          await markWhileMoving(web.page, "slideglance-faces-settled", 120000);
          await web.page.mouse.move(VIEWPORT.width / 2, VIEWPORT.height - 120);
          await settled(web.page);
          const shot = await web.shot(join(ctx.evidence, "web-normal-fit.png"));
          const found = slideInArea(shot.image, shot.scale);
          const page = gaps(found);
          const frame = await frameGaps(ctx, "뷰어 · 기본");
          const held = (g) => Math.min(...g);
          ctx.rec.notes.push(
            `page: slide ${JSON.stringify(found.slide)} in ${JSON.stringify(found.area)}, gaps ${page.map((g) => g.toFixed(1))}; frame 「뷰어 · 기본」 gaps ${frame.map((g) => g.toFixed(1))}`,
          );
          // The side that holds the slide leaves the margin at each end, and so does the frame.
          if (Math.abs(held(page) - FIT_MARGIN) > 1) {
            throw new Error(`the fitted slide leaves ${held(page).toFixed(1)} points, not ${FIT_MARGIN}`);
          }
          if (Math.abs(held(frame) - held(page)) > 1) {
            throw new Error(`the frame leaves ${held(frame).toFixed(1)} points around its fitted slide, the page ${held(page).toFixed(1)}`);
          }
        });
      },
    },
    {
      // The show in WebKit (V35), with no stub: the key that starts it asks for the page's full
      // screen, which WebKit declines for this page, so the show fills the page; the page's own
      // bar is not drawn while it runs, and Esc ends the show.
      id: "web/show-full-screen-webkit",
      async run(ctx) {
        const { page, errors, close } = await openOnIpad(ctx, ctx.decks.featurePptx);
        try {
          const first = await settled(page);
          const fullscreen = () => page.evaluate(() => (document.fullscreenElement ?? document.webkitFullscreenElement) != null);
          const offered = await page.evaluate(() => Boolean(document.fullscreenEnabled || document.webkitFullscreenEnabled));
          await page.keyboard.press(chord(ctx, "from-start"));
          await changedFrom(page, first, "「처음부터」");
          await sleep(1500);
          const took = await fullscreen();
          ctx.rec.notes.push(`WebKit offers full screen: ${offered}; the page took it: ${took}`);
          check(took === offered, `WebKit offers full screen ${offered} and the page took it ${took}`);
          const shot = join(ctx.evidence, "web-ipad-show.png");
          await page.screenshot({ path: shot });
          const image = readPng(shot);
          const scale = image.width / page.viewportSize().width;
          // The show fills the page: the corners and the centre of the top edge are the show's black.
          for (const [x, y] of [[4, 4], [page.viewportSize().width / 2, 4], [page.viewportSize().width - 4, page.viewportSize().height - 4]]) {
            const at = colourAt(image, x * scale, y * scale);
            check(Math.max(...at) < 40, `the page is drawn over the show at ${x},${y} (${at})`);
          }
          await page.keyboard.press("Escape");
          const back = await settled(page);
          check(back === first, "Esc did not end the show");
          check(!(await fullscreen()), "the page stayed in full screen after the show");
          if (errors.length) throw new Error(errors.join("; "));
        } finally {
          await close();
        }
      },
    },
    {
      id: "web/normal-touch-swipe",
      async run(ctx) {
        // The feature deck: its list is longer than the screen, so a drag can scroll it.
        const deck = ctx.decks.featurePptx;
        const { page, errors, close } = await openOnIpad(ctx, deck);
        try {
          const size = page.viewportSize();
          ctx.rec.notes.push(`WebKit on the iPad Pro 11 landscape descriptor: ${size.width} x ${size.height} CSS px, touch, devicePixelRatio ${devices["iPad Pro 11 landscape"].deviceScaleFactor}`);
          // The page lays the window out in points of its own; the slide area is the right part
          // of the page past the list, whose right edge is found as the slide list's colour
          // stopping along the middle row.
          await page.screenshot({ path: join(ctx.evidence, "web-ipad-layout.png") });
          const listRight = await listEdge(page, join(ctx.evidence, "web-ipad-layout.png"));
          const slideArea = { x: listRight + 8, y: 160, width: size.width - listRight - 16, height: size.height - 360 };
          const centre = { x: slideArea.x + slideArea.width / 2, y: slideArea.y + slideArea.height / 2 };
          const reach = Math.min(200, slideArea.width / 2 - 4);
          const first = await settled(page);
          await page.screenshot({ path: join(ctx.evidence, "web-ipad-first.png") });
          // Left: the next slide; right: back to the first, pixel for pixel.
          await fingerDrag(page, centre, { x: centre.x - reach, y: centre.y });
          await changedFrom(page, first, "a swipe to the left");
          const second = await settled(page);
          await page.screenshot({ path: join(ctx.evidence, "web-ipad-next.png") });
          await fingerDrag(page, centre, { x: centre.x + reach, y: centre.y });
          const back = await settled(page);
          if (back !== first) throw new Error("a swipe to the right did not come back to the first slide");
          // Up: the next slide too.
          await fingerDrag(page, centre, { x: centre.x, y: centre.y - 200 });
          const up = await settled(page);
          if (up !== second) throw new Error("a swipe up did not show the next slide");
          // Down the list: the list scrolls, the slide area stays.
          const list = { x: 0, y: 160, width: listRight - 8, height: size.height - 360 };
          const listBefore = await digest(page, list);
          const areaBefore = await settled(page, slideArea);
          await fingerDrag(page, { x: listRight / 2, y: size.height - 260 }, { x: listRight / 2, y: 260 });
          await changedFrom(page, listBefore, "a drag up the slide list", list);
          await settled(page);
          await page.screenshot({ path: join(ctx.evidence, "web-ipad-list.png") });
          if ((await settled(page, slideArea)) !== areaBefore) {
            throw new Error("a drag on the slide list changed the slide area");
          }
          if (errors.length) throw new Error(`the page reported: ${errors.join(" | ")}`);
        } finally {
          await close();
        }
      },
    },
  ];
}

