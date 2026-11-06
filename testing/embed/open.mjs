// Times a presentation's open on the embedding's reference page in headless Chrome: from the
// `open` call to the promise it returns (`resolved`) and to the first state that holds a slide
// drawn (`drawn`: slides present and `drawing` false, which is the frame that shows the slide).
// Every run is a page of its own, so the page fetches the font files again as a first open does.
// Prints the median of the runs per deck.
//
//   npm ci && node open.mjs --fonts <app font folder> --deck <pptx>[,<pptx>...] [--runs <n>] \
//       --variant <name>:<page folder>[:<start slide>] [--variant ...] [--chrome <binary>]
//
// Each variant is a page folder (build.sh's output) and, optionally, the slide `open` shows
// first (`options.start`): the times of the events `opened` and `deck-ready` are given too, and
// a run ends when the whole deck is built. The runs of the variants alternate, so a load that
// changes while the check runs falls on all of them alike.

import { copyFileSync } from "node:fs";
import { basename, join } from "node:path";

import { chromium } from "playwright-core";

import { DEFAULT_CHROME, RENDER_ARGS, serve } from "../web-first-paint/page.mjs";

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, arg, i, all) => {
    if (arg.startsWith("--")) pairs.push([arg.slice(2), all[i + 1]]);
    return pairs;
  }, []),
);
for (const required of ["fonts", "deck"]) {
  if (!args[required]) throw new Error(`--${required} is required`);
}
const variants = process.argv
  .flatMap((arg, i, all) => (arg === "--variant" ? [all[i + 1]] : []))
  .map((text) => {
    const [name, dist, start, budget] = text.split(":");
    return {
      name,
      dist,
      start: start === undefined || start === "" ? undefined : Number(start),
      budget: budget === undefined ? undefined : Number(budget),
    };
  });
if (variants.length === 0) throw new Error("--variant is required");
const runs = Number(args.runs ?? 5);
const decks = args.deck.split(",");

for (const variant of variants) {
  for (const deck of decks) copyFileSync(deck, join(variant.dist, basename(deck)));
  variant.server = await serve(variant.dist, args.fonts);
  variant.base = `http://127.0.0.1:${variant.server.address().port}`;
}
const browser = await chromium.launch({ executablePath: args.chrome ?? DEFAULT_CHROME, args: RENDER_ARGS });

const median = (values) => {
  const sorted = [...values].sort((a, b) => a - b);
  return sorted[Math.floor(sorted.length / 2)];
};

/** One open of `deck` on a fresh page: the times in ms from the call. */
async function once(variant, deck) {
  const { base, start, budget } = variant;
  const page = await browser.newPage({ viewport: { width: 1400, height: 800 } });
  await page.goto(`${base}/reference.html`);
  await page.waitForFunction(() => globalThis.views?.length === 1, null, { timeout: 60000 });
  await page.waitForFunction(() => globalThis.views[0].state() !== null, null, { timeout: 60000 });
  await page.evaluate(async (url) => {
    globalThis.bytes = new Uint8Array(await (await fetch(url)).arrayBuffer());
    globalThis.times = {};
    globalThis.events = [];
    globalThis.views[0].onEvent((e) => {
      if (e.type === "state" && globalThis.t0 !== undefined && globalThis.times.drawn === undefined && e.state.slides > 0 && e.state.drawing === false) {
        globalThis.times.drawn = performance.now() - globalThis.t0;
      }
      if (e.type === "opened" || e.type === "deck-ready") globalThis.times[e.type] = performance.now() - globalThis.t0;
    });
  }, `/${basename(deck)}`);
  await page.evaluate(
    ([start, budget]) => {
      if (budget !== undefined) globalThis.__sgBudget = budget;
      globalThis.t0 = performance.now();
      globalThis.frames = [];
      const tick = (now) => {
        globalThis.frames.push(now - globalThis.t0);
        if (!globalThis.stopFrames) requestAnimationFrame(tick);
      };
      requestAnimationFrame(tick);
      globalThis.views[0]
        .open(globalThis.bytes, start === undefined ? { name: "deck.pptx" } : { name: "deck.pptx", start })
        .then(() => (globalThis.times.resolved = performance.now() - globalThis.t0));
    },
    [start, budget],
  );
  await page.waitForFunction(
    (needDeck) => globalThis.times.drawn !== undefined && (!needDeck || globalThis.times["deck-ready"] !== undefined),
    start !== undefined,
    { timeout: 90_000, polling: 20 },
  );
  const times = await page.evaluate(() => {
    globalThis.stopFrames = true;
    const frames = globalThis.frames;
    const end = globalThis.times["deck-ready"] ?? globalThis.times.drawn;
    const upTo = frames.filter((t) => t <= end);
    const gaps = upTo.slice(1).map((t, i) => t - upTo[i]);
    return {
      ...globalThis.times,
      frames: upTo.length,
      frameGapMax: gaps.length ? Math.max(...gaps) : 0,
    };
  });
  await page.close();
  return times;
}

for (const deck of decks) {
  const all = new Map(variants.map((variant) => [variant.name, []]));
  for (let i = 0; i < runs; i++) {
    for (const variant of variants) all.get(variant.name).push(await once(variant, deck));
  }
  for (const variant of variants) {
    const times = all.get(variant.name);
    const keys = [...new Set(times.flatMap((r) => Object.keys(r)))];
    const line = keys
      .map((k) => `${k} ${median(times.map((r) => r[k]).filter((v) => v !== undefined)).toFixed(0)} ms`)
      .join("  ");
    console.log(`${basename(deck)}  ${variant.name}  (median of ${runs})  ${line}`);
  }
}
await browser.close();
for (const variant of variants) variant.server.close();
