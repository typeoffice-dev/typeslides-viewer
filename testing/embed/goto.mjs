// Times `goTo` made while a presentation opened with a first slide is still being built, in
// headless Chrome on the embedding's reference page: from the `goTo` call to the slide drawn
// (the `slideDrawn` event of that slide, or, on a page whose embedding has none, the first state
// that holds the slide with the build done and nothing drawing), and when the deck was ready.
// The runs of the variants alternate; the median of the runs is printed.
//
//   npm ci && node goto.mjs --fonts <app font folder> --deck <pptx>[,<pptx>...] --to <slide> \
//       [--runs <n>] [--start <slide>] --variant <name>:<page folder> [--variant ...]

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
for (const required of ["fonts", "deck", "to"]) {
  if (!args[required]) throw new Error(`--${required} is required`);
}
const runs = Number(args.runs ?? 7);
const to = Number(args.to);
const start = Number(args.start ?? 0);
const decks = args.deck.split(",");
const variants = process.argv
  .flatMap((arg, i, all) => (arg === "--variant" ? [all[i + 1]] : []))
  .map((text) => {
    const [name, dist] = text.split(":");
    return { name, dist };
  });
if (variants.length === 0) throw new Error("--variant is required");

for (const variant of variants) {
  for (const deck of decks) copyFileSync(deck, join(variant.dist, basename(deck)));
  variant.server = await serve(variant.dist, args.fonts);
  variant.base = `http://127.0.0.1:${variant.server.address().port}`;
}
const browser = await chromium.launch({ executablePath: args.chrome ?? DEFAULT_CHROME, args: RENDER_ARGS });
const median = (values) => [...values].sort((a, b) => a - b)[Math.floor(values.length / 2)];

async function once(variant, deck) {
  const page = await browser.newPage({ viewport: { width: 1400, height: 800 } });
  await page.goto(`${variant.base}/reference.html`);
  await page.waitForFunction(() => globalThis.views?.length === 1 && globalThis.views[0].state() !== null, null, { timeout: 60000 });
  const times = await page.evaluate(
    async ([url, start, to]) => {
      const view = globalThis.views[0];
      const bytes = new Uint8Array(await (await fetch(url)).arrayBuffer());
      const times = {};
      let t0;
      const note = (name) => (times[name] ??= performance.now() - t0);
      view.onEvent((e) => {
        if (e.type === "deck-ready") note("deckReady");
        if (e.type === "slideDrawn" && e.slide === to) note("drawn");
        if (e.type === "state" && e.state.slide === to && !e.state.building && e.state.drawing === false) note("drawnByState");
      });
      t0 = performance.now();
      await view.open(bytes, { name: "deck.pptx", start });
      note("opened");
      const goto = view.goTo(to);
      goto.then(() => note("goToResolved"), () => note("goToRejected"));
      await view.built();
      await new Promise((done) => setTimeout(done, 1500));
      // From the `goTo` call to the slide drawn: what a host waits for.
      times.goToToDrawn = (times.drawn ?? times.drawnByState) - times.opened;
      return times;
    },
    [`/${basename(deck)}`, start, to],
  );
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
    console.log(`${basename(deck)}  ${variant.name}  to ${to}  (median of ${runs})  ${line}`);
  }
}
await browser.close();
for (const variant of variants) variant.server.close();
