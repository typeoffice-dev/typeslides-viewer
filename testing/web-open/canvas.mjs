// Checks that the web viewer's canvas fills the page at the right scale, in headless Chrome driven
// by Playwright with the page served as ../web-first-paint serves it. At a device pixel ratio of
// 1 and of 2 the page is loaded, reloaded and resized, and its ratio is changed from 1 to 2 while
// it runs; each time:
//
// - the canvas's box equals the viewport;
// - its backing store is the box times the ratio;
// - the status bar is drawn across the whole width, as high as its token (27 points, one CSS
//   pixel a point), so the UI is neither half nor twice its size.
//
//   npm ci && node canvas.mjs --dist <page folder> --fonts <font folder>
//                             [--chrome <binary>] [--shot <png>]

import { writeFileSync } from "node:fs";

import { chromium } from "playwright-core";

import { decodePng, DEFAULT_CHROME, RENDER_ARGS, serve } from "../web-first-paint/page.mjs";

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, arg, i, all) => {
    if (arg.startsWith("--")) pairs.push([arg.slice(2), all[i + 1]]);
    return pairs;
  }, []),
);
for (const required of ["dist", "fonts"]) {
  if (!args[required]) throw new Error(`--${required} is required`);
}

/** The status bar's height in points: slideglance-look `tokens::window::STATUS_BAR_HEIGHT`. */
const STATUS_BAR = 27;

/** Waits until the page has drawn a frame after the last change. */
const settle = (page) =>
  page.evaluate(
    () =>
      new Promise((done) => {
        let left = 6;
        const step = () => (--left ? requestAnimationFrame(step) : setTimeout(done, 300));
        requestAnimationFrame(step);
      }),
  );

/** What is wrong with the page at `step`, if anything. */
async function measure(page, step) {
  // The first frame after a change can still be drawn at the size before it.
  for (let attempt = 0; attempt < 20; attempt++) {
    await settle(page);
    const problems = await check(page);
    if (problems.length === 0) return [];
    if (attempt === 19) return problems.map((p) => `${step}: ${p}`);
  }
  return [];
}

async function check(page) {
  const problems = [];
  const state = await page.evaluate(() => {
    const canvas = document.querySelector("canvas");
    const box = canvas.getBoundingClientRect();
    return {
      ratio: devicePixelRatio,
      viewport: [innerWidth, innerHeight],
      box: [box.left, box.top, box.width, box.height],
      store: [canvas.width, canvas.height],
    };
  });
  const [w, h] = state.viewport;
  const [left, top, width, height] = state.box;
  if (left !== 0 || top !== 0 || width !== w || height !== h) {
    problems.push(`the canvas box is ${state.box} for a ${w}x${h} viewport`);
  }
  const wanted = [Math.round(width * state.ratio), Math.round(height * state.ratio)];
  if (state.store[0] !== wanted[0] || state.store[1] !== wanted[1]) {
    problems.push(`the backing store is ${state.store}, not ${wanted} at ratio ${state.ratio}`);
  }
  const shot = decodePng(await page.screenshot({ scale: "css" }));
  const at = (x, y) => {
    const i = (y * shot.width + x) * 4;
    return shot.pixels.subarray(i, i + 3).join(",");
  };
  // The status bar's colour at the right edge, and how far it reaches up from the bottom.
  const x = shot.width - 3;
  const bar = at(x, shot.height - 2);
  let rise = 0;
  while (rise < shot.height && at(x, shot.height - 1 - rise) === bar) rise++;
  if (Math.abs(rise - STATUS_BAR) > 2) {
    problems.push(`the status bar at the right edge is ${rise} px high, not ${STATUS_BAR}`);
  }
  if (at(2, shot.height - 2) !== bar) {
    problems.push("the status bar does not reach from the left edge to the right one");
  }
  return problems;
}

const server = await serve(args.dist, args.fonts);
const origin = `http://127.0.0.1:${server.address().port}`;
let browser;
const problems = [];
try {
  browser = await chromium.launch({
    executablePath: args.chrome ?? DEFAULT_CHROME,
    args: RENDER_ARGS,
  });
  for (const ratio of [1, 2]) {
    const context = await browser.newContext({
      viewport: { width: 1280, height: 800 },
      deviceScaleFactor: ratio,
    });
    const page = await context.newPage();
    await page.goto(`${origin}/index.html`);
    await page.waitForSelector("canvas", { timeout: 180_000 });
    problems.push(...(await measure(page, `ratio ${ratio}, loaded`)));
    await page.reload();
    await page.waitForSelector("canvas", { timeout: 180_000 });
    problems.push(...(await measure(page, `ratio ${ratio}, reloaded`)));
    await page.setViewportSize({ width: 1000, height: 700 });
    problems.push(...(await measure(page, `ratio ${ratio}, resized`)));
    if (ratio === 1) {
      // The ratio changes under the running page, as on moving to another display.
      const cdp = await context.newCDPSession(page);
      await cdp.send("Emulation.setDeviceMetricsOverride", {
        width: 1000,
        height: 700,
        deviceScaleFactor: 2,
        mobile: false,
      });
      problems.push(...(await measure(page, "ratio 1 then 2")));
    }
    if (args.shot) writeFileSync(args.shot.replace(/\.png$/, `-${ratio}.png`), await page.screenshot());
    await context.close();
  }
  console.log(JSON.stringify({ ok: problems.length === 0, problems }, null, 2));
  if (problems.length) process.exitCode = 1;
} catch (e) {
  console.error(e.message);
  process.exitCode = 1;
} finally {
  await browser?.close();
  server.close();
}
