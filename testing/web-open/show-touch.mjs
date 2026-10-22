// Checks a show on the web viewer as an iPad drives it: Playwright's WebKit with the 'iPad Pro 11'
// device descriptor (touch, device pixel ratio 2), the page served as ../web-first-paint serves
// it, the playback VRT's slide-show deck (testing/vrt/cases/playback-show) picked (viewer.md
// 「터치 제스처」, 「터치」 쇼 도구):
//
// - a tap on the show is 「다음」 (slide 1's click step) and shows the show tools: 「쇼 마침」,
//   「이전」 and 「다음」 in the band below the slide;
// - a finger swiped left is 「다음」 (slide 2) and swiped right is 「이전」 (slide 1 again, its step
//   played), each through the page's touch events;
// - a tap on 「쇼 마침」 ends the show: the toolbar is back.
//
//   npm ci && node show-touch.mjs --dist <page folder> --fonts <font folder> --pptx <deck.pptx>
//                                 [--shot <png>] [--timeout <seconds>]

import { writeFileSync } from "node:fs";
import { resolve } from "node:path";

import { devices, webkit } from "playwright-core";

import { decodePng, serve } from "../web-first-paint/page.mjs";

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, arg, i, all) => {
    if (arg.startsWith("--")) pairs.push([arg.slice(2), all[i + 1]]);
    return pairs;
  }, []),
);
for (const required of ["dist", "fonts", "pptx"]) {
  if (!args[required]) throw new Error(`--${required} is required`);
}
const timeoutMs = Number(args.timeout ?? 180) * 1000;

/** Where the page's controls stand on the iPad Pro 11's 834 x 1194 page, in CSS pixels. */
const OPEN_BUTTON = { x: 60, y: 20 };
const FROM_START = { x: 96, y: 61 };
/** A 16:9 slide fitted to the 834 point width: 469 points high, centred. */
const SLIDE = { x: 0, y: Math.round((1194 - 469) / 2), width: 834, height: 469 };
/** slideglance-look `tokens::show`: the tools bar 16 points from the left in the band below the
 * slide, 60 high (44 buttons and 8 inside), the band holding it centred. */
const BAR_BOTTOM = Math.min(SLIDE.y + SLIDE.height + (1194 - SLIDE.y - SLIDE.height - 60) / 2 + 60, 1194 - 20);
const BAR = { x: 16, y: Math.round(BAR_BOTTOM - 60), height: 60 };
/** 「쇼 마침」, the bar's first button: icon and name. */
const END_SHOW = { x: BAR.x + 8 + 40, y: BAR.y + 30 };

const marks = (page) =>
  page.evaluate(() => performance.getEntriesByType("mark").map((m) => m.name));

const settle = (page, ms = 400) =>
  page.evaluate(
    (wait) =>
      new Promise((done) => {
        let left = 4;
        const step = () => (--left ? requestAnimationFrame(step) : setTimeout(done, wait));
        requestAnimationFrame(step);
      }),
    ms,
  );

/** The share of pixels two screenshots of one area differ in. */
function changed(before, after) {
  const [a, b] = [decodePng(before), decodePng(after)];
  let differing = 0;
  for (let i = 0; i < a.pixels.length; i += 4) {
    const delta =
      Math.abs(a.pixels[i] - b.pixels[i]) +
      Math.abs(a.pixels[i + 1] - b.pixels[i + 1]) +
      Math.abs(a.pixels[i + 2] - b.pixels[i + 2]);
    if (delta > 24) differing++;
  }
  return differing / (a.width * a.height);
}

/** Whether the tools bar is drawn: its fill, lighter than the black band, across its middle. */
async function toolsShown(page) {
  const shot = decodePng(await page.screenshot({ clip: { x: BAR.x + 4, y: BAR.y + 28, width: 4, height: 4 }, scale: "css" }));
  const [r, g, b] = shot.pixels;
  return r + g + b > 30;
}

/** One finger moved from `from` to `to` across the canvas, as the page's touch events. */
async function swipe(page, from, to) {
  const canvas = page.locator("canvas");
  const touch = (p) => ({ identifier: 7, clientX: p.x, clientY: p.y, pageX: p.x, pageY: p.y });
  const mid = { x: (from.x + to.x) / 2, y: (from.y + to.y) / 2 };
  await canvas.dispatchEvent("touchstart", { touches: [touch(from)], changedTouches: [touch(from)] });
  await page.waitForTimeout(40);
  await canvas.dispatchEvent("touchmove", { touches: [touch(mid)], changedTouches: [touch(mid)] });
  await page.waitForTimeout(40);
  await canvas.dispatchEvent("touchmove", { touches: [touch(to)], changedTouches: [touch(to)] });
  await page.waitForTimeout(40);
  await canvas.dispatchEvent("touchend", { touches: [], changedTouches: [touch(to)] });
}

const problems = [];
const server = await serve(args.dist, args.fonts);
const origin = `http://127.0.0.1:${server.address().port}`;
const browser = await webkit.launch();
let page;
try {
  const context = await browser.newContext({ ...devices["iPad Pro 11"] });
  page = await context.newPage();
  page.on("pageerror", (e) => problems.push(`page exception: ${e.message}`));
  await page.goto(`${origin}/index.html`);
  await page.waitForSelector("canvas", { timeout: timeoutMs });
  await settle(page, 1500);
  let chooser;
  for (let attempt = 0; attempt < 60 && !chooser; attempt++) {
    const opened = page.waitForEvent("filechooser", { timeout: 1_000 }).catch(() => undefined);
    await page.touchscreen.tap(OPEN_BUTTON.x, OPEN_BUTTON.y);
    chooser = await opened;
  }
  if (!chooser) throw new Error("a tap on the open button opened no picker");
  await chooser.setFiles(resolve(args.pptx));
  const started = Date.now();
  while (!(await marks(page)).includes("slideglance-deck-drawn") && Date.now() - started < timeoutMs) {
    await page.waitForTimeout(250);
  }
  await settle(page, 1000);

  // 「처음부터」.
  // The tap on 「처음부터」 shows the tools for 3 seconds as every touch does; then they hide.
  await page.touchscreen.tap(FROM_START.x, FROM_START.y);
  await settle(page, 3500);
  const start = await page.screenshot({ clip: SLIDE });
  if (await toolsShown(page)) problems.push("the show tools stand 3 seconds after the last touch");

  // A tap: 「다음」 (the click step) and the tools.
  await page.touchscreen.tap(417, SLIDE.y + 100);
  await settle(page, 300);
  if (!(await toolsShown(page))) problems.push("a tap did not show the show tools");
  await settle(page, 1500);
  const stepped = await page.screenshot({ clip: SLIDE });
  if (changed(start, stepped) < 0.01) problems.push("a tap did not play the slide's click step");

  // Swiped left: slide 2. Swiped right: slide 1 at its last step.
  await swipe(page, { x: 600, y: SLIDE.y + 200 }, { x: 400, y: SLIDE.y + 210 });
  await settle(page, 1500);
  const next = await page.screenshot({ clip: SLIDE });
  if (changed(stepped, next) < 0.2) problems.push("a swipe left did not show slide 2");
  await swipe(page, { x: 300, y: SLIDE.y + 200 }, { x: 500, y: SLIDE.y + 205 });
  await settle(page, 1500);
  const back = await page.screenshot({ clip: SLIDE });
  if (changed(stepped, back) > 0.01) problems.push("a swipe right did not show slide 1 at its step again");
  // A move from the screen's edge is the browser's, not the show's.
  await swipe(page, { x: 4, y: SLIDE.y + 200 }, { x: 300, y: SLIDE.y + 200 });
  await settle(page, 1500);
  if (changed(back, await page.screenshot({ clip: SLIDE })) > 0.01) problems.push("a move from the edge stepped the show");

  // A tap shows the tools; 「쇼 마침」 ends the show.
  await page.touchscreen.tap(417, SLIDE.y + 100);
  await settle(page, 300);
  if (!(await toolsShown(page))) problems.push("the second tap did not show the show tools");
  await page.touchscreen.tap(END_SHOW.x, END_SHOW.y);
  await settle(page, 1500);
  const bar = decodePng(await page.screenshot({ clip: { x: 0, y: 40, width: 834, height: 40 }, scale: "css" }));
  const toolbar = [...bar.pixels].filter((_, i) => i % 4 === 0).filter((v) => v > 200).length / (bar.width * bar.height);
  if (toolbar < 0.5) problems.push("「쇼 마침」 did not bring the toolbar back");

  if (args.shot) writeFileSync(args.shot, await page.screenshot());
} catch (e) {
  problems.push(e.message);
} finally {
  if (problems.length && args.shot && page) {
    writeFileSync(args.shot, await page.screenshot().catch(() => Buffer.alloc(0)));
  }
  await browser.close();
  server.close();
}
console.log(JSON.stringify({ ok: problems.length === 0, problems }, null, 2));
if (problems.length) process.exitCode = 1;
