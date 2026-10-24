// Times the web viewer's slide show while it plays: the gaps between the page's animation
// frames (requestAnimationFrame) and the long tasks (PerformanceObserver "longtask") while
// steps and transitions run, in headless Chrome or WebKit, on a PPTX the page opens.
//
//   node measure.mjs (--url <page> | --dist <page folder> --fonts <font folder>) --pptx <file>
//                    [--browser chromium|webkit] [--presses <n>] [--every <ms>] [--back <n>]
//                    [--out <json>]
//
// A frame of the show is the gap between two animation frames; one display frame is 16.7 ms.
// With --back, the show is then pressed back (the left arrow) that many times, `--every` ms
// apart, and the gap that holds each press's first frame is reported apart. Long tasks that
// start more than a second after every press, while the show stands still, are reported apart.

import { writeFileSync } from "node:fs";
import { resolve } from "node:path";

import { chromium, webkit } from "playwright-core";

import { serve } from "../web-first-paint/page.mjs";

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, arg, i, all) => {
    if (arg.startsWith("--")) pairs.push([arg.slice(2), all[i + 1]]);
    return pairs;
  }, []),
);
if (!args.pptx || !(args.url || (args.dist && args.fonts))) {
  throw new Error("--pptx and --url, or --dist and --fonts, are required");
}
const presses = Number(args.presses ?? 12);
const every = Number(args.every ?? 1600);
const backs = Number(args.back ?? 0);
const CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";

const settle = (page, ms) => page.waitForTimeout(ms);

/** Median, 90th percentile and largest of `xs`. */
function spread(xs) {
  const s = [...xs].sort((a, b) => a - b);
  const at = (q) => s[Math.min(s.length - 1, Math.floor(q * s.length))];
  return { n: s.length, median: at(0.5), p90: at(0.9), max: s[s.length - 1] };
}

let server;
let origin = args.url;
if (!origin) {
  server = await serve(args.dist, args.fonts);
  origin = `http://127.0.0.1:${server.address().port}`;
}
const engine = args.browser === "webkit" ? webkit : chromium;
const browser = await engine.launch(
  args.browser === "webkit" ? {} : { executablePath: CHROME, headless: true, args: ["--enable-gpu-rasterization"] },
);
try {
  const context = await browser.newContext({ viewport: { width: Number(args.width ?? 1280), height: Number(args.height ?? 800) }, deviceScaleFactor: Number(args.dpr ?? 1) });
  const page = await context.newPage();
  await page.addInitScript(() => {
    window.__frames = [];
    window.__long = [];
    const tick = (t) => {
      window.__frames.push(t);
      requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
    try {
      new PerformanceObserver((list) => {
        for (const e of list.getEntries()) window.__long.push([e.startTime, e.duration]);
      }).observe({ entryTypes: ["longtask"] });
    } catch {
      // WebKit has no long task timing.
    }
  });
  await page.goto(origin.endsWith(".html") ? origin : `${origin}/index.html`);
  await page.waitForSelector("canvas", { timeout: 180_000 });
  await settle(page, 1500);
  await page.setInputFiles("[data-open=file]", resolve(args.pptx));
  const started = Date.now();
  while (Date.now() - started < 180_000) {
    const marks = await page.evaluate(() => performance.getEntriesByType("mark").map((m) => m.name));
    if (marks.includes("slideglance-deck-drawn")) break;
    await settle(page, 250);
  }
  await settle(page, 1500);
  // 「처음부터」 on the toolbar of a 1280 point page.
  await page.mouse.click(120, 61);
  await settle(page, 2500);
  const from = await page.evaluate(() => performance.now());
  const pressAt = [];
  for (let i = 0; i < presses; i++) {
    pressAt.push(await page.evaluate(() => performance.now()));
    await page.keyboard.press("Space");
    if (i === 1 && args.shot) writeFileSync(args.shot.replace(".png", "-mid.png"), await page.screenshot());
    await settle(page, every);
  }
  const backAt = [];
  for (let i = 0; i < backs; i++) {
    backAt.push(await page.evaluate(() => performance.now()));
    pressAt.push(backAt[backAt.length - 1]);
    await page.keyboard.press("ArrowLeft");
    await settle(page, every);
  }
  const to = await page.evaluate(() => performance.now());
  if (args.shot) writeFileSync(args.shot, await page.screenshot());
  const { frames, long } = await page.evaluate(() => ({ frames: window.__frames, long: window.__long }));
  const inside = frames.filter((t) => t >= from && t <= to);
  const gaps = inside.slice(1).map((t, i) => t - inside[i]);
  const result = {
    browser: args.browser ?? "chromium",
    page: origin,
    seconds: (to - from) / 1000,
    frames: inside.length,
    gaps_ms: spread(gaps),
    over_16_7: gaps.filter((g) => g > 16.7 + 1).length,
    over_33: gaps.filter((g) => g > 33.4).length,
    long_tasks: spread(long.filter(([s]) => s >= from && s <= to).map(([, d]) => d)),
  };
  // A long task that starts more than a second after every press runs while the show stands
  // still: drawing ahead, which should stay within a frame.
  const still = long.filter(
    ([s]) => s >= from && s <= to && pressAt.every((p) => s < p || s - p > 1000),
  );
  result.still_long_tasks = spread(still.map(([, d]) => d));
  if (backAt.length) {
    // The longer of the two gaps after each press: the one it lands in and the frame it draws.
    result.first_frames_back_ms = spread(
      backAt.map((t) => {
        const after = inside.findIndex((f) => f > t);
        if (after < 1) return 0;
        const gap = (i) => (i < inside.length ? inside[i] - inside[i - 1] : 0);
        return Math.max(gap(after), gap(after + 1));
      }),
    );
  }
  console.log(JSON.stringify(result, null, 2));
  // Each still long task: how long after the last press it started, and how long it took.
  const after = still.map(([s, d]) => [Math.round(s - Math.max(...pressAt.filter((p) => p < s))), d]);
  if (args.out) writeFileSync(args.out, JSON.stringify({ ...result, still: after, gaps }, null, 2));
} finally {
  await browser.close();
  server?.close();
}
