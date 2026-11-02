// Measures what the deck as a grid of previews costs a page, in the embedding (`setLayout("grid")`
// on a canvas the size of the web viewer's slide sorter) and in the web viewer's own sorter
// (「여러 슬라이드」, ⌘2), on the same deck, in the same headless Chrome, at the same viewport.
// The two pages must be built with the same cargo profile (testing/embed/build.sh builds the
// embedding with `release`; scripts/build-web.sh takes `WEB_PROFILE=release WEB_OPT=0`).
//
// Per run, from a fresh browser context with the deck open:
//
// - the grid is opened (embedding: `setLayout("grid")`; viewer: ⌘2) and the canvas is read every
//   `POLL` ms until its pixels have not changed for `QUIET` ms: `open` is the time to the last
//   change, `openLongTasks` the main thread's long tasks (over 50 ms) in that time in total,
//   `openSlowFrames` the animation frames over 50 ms and `openSlowest` the longest of them;
// - the grid is scrolled by `STEPS` wheel steps of `STEP` px; `scroll`, `scrollLongTasks`,
//   `scrollSlowFrames` and `scrollSlowest` are the same readings from the first wheel step on;
// - `memoryMB` is the size of the WebAssembly memories of the page at the end.
//
// The median of `--runs` runs is printed per page.
//
//   node grid-cost.mjs --fonts <font folder> --deck <pptx>
//        [--embed <embedding page folder>] [--viewer <web viewer page folder>]
//        [--chrome <binary>] [--runs <n>] [--port <n>]
//
// An embedding page folder is what testing/embed/build.sh makes (grid.html, deck.pptx); the
// viewer's is what scripts/build-web.sh makes.

import { createHash } from "node:crypto";

import { chromium } from "playwright-core";

import { DEFAULT_CHROME, RENDER_ARGS, serve } from "../web-first-paint/page.mjs";
import { WebPage } from "../e2e/web/page.mjs";

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, arg, i, all) => {
    if (arg.startsWith("--")) pairs.push([arg.slice(2), all[i + 1]]);
    return pairs;
  }, []),
);
for (const required of ["fonts", "deck"]) {
  if (!args[required]) throw new Error(`--${required} is required`);
}
if (!args.embed && !args.viewer) throw new Error("--embed or --viewer is required");

const VIEWPORT = { width: 1600, height: 1000 };
/** The viewer's workspace below its toolbar and above its status bar (viewer.md 「치수」). */
const SORTER = { width: 1600, height: 1000 - 137 - 27 };
const POLL = 150;
const QUIET = 2500;
const STEPS = 6;
const STEP = 500;

const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

/** What every page under measurement records: long tasks, slow frames, WebAssembly memories. */
const INIT = () => {
  window.__cost = { longTasks: [], frames: [], memories: [] };
  try {
    new PerformanceObserver((list) => {
      for (const e of list.getEntries()) window.__cost.longTasks.push([e.startTime, e.duration]);
    }).observe({ type: "longtask", buffered: true });
  } catch {
    // Long tasks are not reported by this browser.
  }
  let last = performance.now();
  const frame = (now) => {
    if (now - last > 50) window.__cost.frames.push([last, now - last]);
    last = now;
    requestAnimationFrame(frame);
  };
  requestAnimationFrame(frame);
  // A module made by wasm-bindgen exports its memory: keep each instance's.
  for (const name of ["instantiate", "instantiateStreaming"]) {
    const original = WebAssembly[name];
    WebAssembly[name] = async function (...a) {
      const result = await original.apply(this, a);
      const instance = result.instance ?? result;
      if (instance.exports?.memory) window.__cost.memories.push(instance.exports.memory);
      return result;
    };
  }
};

/** A hash of the canvas `selector`'s pixels as the page shows them. */
async function pixels(page, clip) {
  const png = await page.screenshot({ clip });
  return createHash("sha1").update(png).digest("hex");
}

/** Waits until the pixels in `clip` stop changing for QUIET ms; resolves to when the last change
 * was seen, in ms from `since` (a `performance.now()` of the page). */
async function untilStill(page, clip, since) {
  let hash = await pixels(page, clip);
  let changed = await page.evaluate(() => performance.now());
  for (let i = 0; i < 600; i++) {
    await sleep(POLL);
    const now = await pixels(page, clip);
    const at = await page.evaluate(() => performance.now());
    if (now !== hash) {
      hash = now;
      changed = at;
    } else if (at - changed >= QUIET) {
      return changed - since;
    }
  }
  throw new Error("the page kept changing");
}

/** The long tasks and the frames over 50 ms starting after `since` (a page time). */
async function busy(page, since) {
  return page.evaluate((since) => {
    const tasks = window.__cost.longTasks.filter(([start]) => start >= since);
    const frames = window.__cost.frames.filter(([start]) => start >= since);
    return {
      busy: tasks.reduce((sum, [, d]) => sum + d, 0),
      longest: tasks.reduce((max, [, d]) => Math.max(max, d), 0),
      slow: frames.length,
      slowest: frames.reduce((max, [, d]) => Math.max(max, d), 0),
    };
  }, since);
}

async function measure(page, clip, openGrid) {
  const t0 = await page.evaluate(() => performance.now());
  await openGrid();
  const open = await untilStill(page, clip, t0);
  const opened = await busy(page, t0);
  const t1 = await page.evaluate(() => performance.now());
  await page.mouse.move(clip.x + clip.width / 2, clip.y + clip.height / 2);
  for (let i = 0; i < STEPS; i++) {
    await page.mouse.wheel(0, STEP);
    await sleep(120);
  }
  const scroll = await untilStill(page, clip, t1);
  const scrolled = await busy(page, t1);
  const memory = await page.evaluate(() =>
    window.__cost.memories.reduce((sum, m) => sum + m.buffer.byteLength, 0),
  );
  return {
    open,
    openLongTasks: opened.busy,
    openSlowFrames: opened.slow,
    openSlowest: opened.slowest,
    scroll,
    scrollLongTasks: scrolled.busy,
    scrollSlowFrames: scrolled.slow,
    scrollSlowest: scrolled.slowest,
    memoryMB: memory / 2 ** 20,
  };
}

async function embedRun(browser, url) {
  const context = await browser.newContext({ viewport: VIEWPORT, deviceScaleFactor: 1 });
  await context.addInitScript(INIT);
  const page = await context.newPage();
  await page.goto(`${url}?only=g&w=${SORTER.width}&h=${SORTER.height}`);
  await page.waitForFunction(() => window.embedReady || window.embedFailed, null, {
    timeout: 300_000,
  });
  const failed = await page.evaluate(() => window.embedFailed);
  if (failed) throw new Error(failed);
  // The canvas is as the viewer's sorter stands below its toolbar.
  const box = await page.locator("#g").boundingBox();
  // The viewer's sorter carries the slides' numbers, which sets its rows 159 apart: the same rows.
  await page.evaluate(() => window.embed.views.g.setGridOptions({ numbers: true }));
  const result = await measure(page, box, () =>
    page.evaluate(() => window.embed.views.g.setLayout("grid")),
  );
  result.slides = await page.evaluate(() => window.embed.slides);
  await context.close();
  return result;
}

async function viewerRun(browser, dist) {
  const web = await WebPage.open(
    { dist, fonts: args.fonts, browser },
    { viewport: VIEWPORT },
  );
  try {
    await web.context.addInitScript(INIT);
    await web.page.reload();
    await web.page.locator("canvas").waitFor({ timeout: 120_000 });
    await web.pickFile(args.deck);
    await web.waitMark("slideglance-deck-drawn", 600_000);
    await sleep(2000);
    const clip = { x: 0, y: 137, width: SORTER.width, height: SORTER.height };
    return await measure(web.page, clip, () => web.press("Meta+2"));
  } finally {
    await web.close();
  }
}

const median = (values) => [...values].sort((a, b) => a - b)[Math.floor(values.length / 2)];

function summary(label, runs) {
  const keys = Object.keys(runs[0]).filter((k) => typeof runs[0][k] === "number");
  const row = Object.fromEntries(keys.map((k) => [k, Math.round(median(runs.map((r) => r[k])) * 10) / 10]));
  console.log(`${label}: ${JSON.stringify(row)}`);
  return row;
}

const server = args.embed ? await serve(args.embed, args.fonts, { port: Number(args.port ?? 18792) }) : null;
const browser = await chromium.launch({
  executablePath: args.chrome ?? DEFAULT_CHROME,
  args: RENDER_ARGS,
});
try {
  const runs = Number(args.runs ?? 3);
  if (args.embed) {
    const results = [];
    for (let i = 0; i < runs; i++) {
      results.push(await embedRun(browser, `http://127.0.0.1:${server.address().port}/grid.html`));
    }
    summary(`embedding grid, ${results[0].slides} slides`, results);
  }
  if (args.viewer) {
    const results = [];
    for (let i = 0; i < runs; i++) results.push(await viewerRun(browser, args.viewer));
    summary("web viewer sorter", results);
  }
} finally {
  await browser.close();
  server?.close();
}
