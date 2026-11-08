// Times the calls a host makes of the embedding in headless Chrome, and the frames the page draws
// while they wait: a call settles in the frame that takes it (docs/design/embedding.md), so the
// time of a call is the page's frame time plus the time to the next animation frame.
//
// Per run, from a fresh page with the deck open and settled:
//
// - `idleFrames` the gap between animation frames over `--window` ms with no call, and how many
//   frames the page drew (an idle embedding draws none: it asks for a frame when it has
//   something to show);
// - `can` the time of `view.can("next-slide")` called back to back `--calls` times, each after
//   the one before settled, and `canFrames` the frames the page drew meanwhile;
// - `thumbnail` the same for a thumbnail already drawn (`view.thumbnail(0, 200)`), and
//   `thumbnailBatch` what each costs when all are asked for at once, which settle in one frame;
// - `effects`, `tags`, `select`, `play` the same for the animation display's calls on the first
//   slide of the deck that has effects (`effects()` of the slide, `setAnimationTags` toggled,
//   `selectEffect` alternating a shape and null, `playEffects` then `stopEffects` as one pair),
//   0 for a deck with no animation, and `effectsSlide` the slide they ran on (-1 for none);
// - `memoryMB` the size of the page's WebAssembly memories.
//
// The median of `--runs` runs is printed. The frame time is what a call costs when the page draws
// each frame in software (`--use-angle=swiftshader`); `--gpu` leaves the flags out.
//
//   node call-cost.mjs --dist <page folder> --fonts <font folder> --deck <pptx>
//        [--chrome <binary>] [--runs <n>] [--calls <n>] [--window <ms>] [--gpu]

import { basename, dirname } from "node:path";

import { chromium } from "playwright-core";

import { DEFAULT_CHROME, RENDER_ARGS, serve } from "../web-first-paint/page.mjs";

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, arg, i, all) => {
    if (arg.startsWith("--")) pairs.push([arg.slice(2), arg === "--gpu" ? true : all[i + 1]]);
    return pairs;
  }, []),
);
for (const required of ["dist", "fonts", "deck"]) {
  if (!args[required]) throw new Error(`--${required} is required`);
}
const RUNS = Number(args.runs ?? 3);
const CALLS = Number(args.calls ?? 20);
const WINDOW = Number(args.window ?? 3000);

const server = await serve(args.dist, args.fonts, { extra: [["/deck/", dirname(args.deck)]] });
const url = `http://127.0.0.1:${server.address().port}/parity.html`;
const browser = await chromium.launch({
  executablePath: args.chrome ?? DEFAULT_CHROME,
  args: args.gpu ? [] : RENDER_ARGS,
});
const median = (xs) => [...xs].sort((a, b) => a - b)[Math.floor(xs.length / 2)];
const rows = [];
try {
  for (let run = 0; run < RUNS; run++) {
    const context = await browser.newContext({ viewport: { width: 1600, height: 1000 }, deviceScaleFactor: 1 });
    const page = await context.newPage();
    // A module made by wasm-bindgen exports its memory: keep each instance's.
    await page.addInitScript(() => {
      globalThis.__wasmMemories = [];
      for (const name of ["instantiate", "instantiateStreaming"]) {
        const original = WebAssembly[name];
        WebAssembly[name] = async function (...a) {
          const result = await original.apply(this, a);
          const instance = result.instance ?? result;
          if (instance.exports?.memory) globalThis.__wasmMemories.push(instance.exports.memory);
          return result;
        };
      }
    });
    await page.goto(url);
    await page.waitForFunction(() => globalThis.views?.length > 0, null, { timeout: 180_000 });
    await page.evaluate(async (deck) => {
      const bytes = new Uint8Array(await (await fetch(`/deck/${deck}`)).arrayBuffer());
      await globalThis.views[0].open(bytes, { name: deck });
      // Count the animation frames the page draws from now on.
      globalThis.frames = [];
      const tick = (t) => {
        globalThis.frames.push(t);
        requestAnimationFrame(tick);
      };
      requestAnimationFrame(tick);
    }, basename(args.deck));
    // The deck drawn and the faces arrived: the page stands still.
    await page.waitForTimeout(8000);
    const row = await page.evaluate(
      async ({ calls, window }) => {
        const view = globalThis.views[0];
        const gaps = (from) => {
          const f = globalThis.frames.slice(from);
          return f.slice(1).map((t, i) => t - f[i]);
        };
        const stillFrom = globalThis.frames.length;
        await new Promise((r) => setTimeout(r, window));
        const still = gaps(stillFrom);
        const timed = async (body) => {
          const from = globalThis.frames.length;
          const times = [];
          for (let i = 0; i < calls; i++) {
            const t = performance.now();
            await body(i);
            times.push(performance.now() - t);
          }
          return { times, frames: globalThis.frames.length - from, gaps: gaps(from) };
        };
        const can = await timed(() => view.can("next-slide"));
        await view.thumbnail(0, 200);
        const thumb = await timed(() => view.thumbnail(0, 200));
        // The same thumbnail asked for `calls` times at once: they settle in one frame, so each
        // costs a share of it.
        const batchFrom = globalThis.frames.length;
        const batchAt = performance.now();
        await Promise.all(Array.from({ length: calls }, () => view.thumbnail(0, 200)));
        const batch = (performance.now() - batchAt) / calls;
        const batchFrames = globalThis.frames.length - batchFrom;
        const med = (xs) => [...xs].sort((a, b) => a - b)[Math.floor(xs.length / 2)];
        // The animation display's calls, on the first slide that has effects.
        let effectsSlide = -1;
        for (let i = 0; i < view.state().slides && effectsSlide < 0; i++) {
          if ((await view.effects(i)).length > 0) effectsSlide = i;
        }
        const animation = { effects: 0, tags: 0, select: 0, play: 0 };
        if (effectsSlide >= 0) {
          await view.goTo(effectsSlide, { drawn: true });
          const shapes = (await view.effects()).map((r) => r.shape);
          animation.effects = med((await timed(() => view.effects())).times);
          animation.tags = med((await timed((i) => view.setAnimationTags(i % 2 === 0))).times);
          await view.setAnimationTags(false);
          animation.select = med((await timed((i) => view.selectEffect(i % 2 === 0 ? shapes[0] : null))).times);
          await view.selectEffect(null);
          animation.play = med(
            (
              await timed(async () => {
                await view.playEffects();
                await view.stopEffects();
              })
            ).times,
          );
        }
        return {
          idleFrames: still.length + 1,
          can: med(can.times),
          canFrames: can.frames,
          canFrameGap: med(can.gaps),
          thumbnail: med(thumb.times),
          thumbnailFrames: thumb.frames,
          thumbnailBatch: batch,
          batchFrames,
          ...animation,
          effectsSlide,
          memoryMB: 0,
        };
      },
      { calls: CALLS, window: WINDOW },
    );
    row.memoryMB = await page.evaluate(() => {
      let bytes = 0;
      for (const m of globalThis.__wasmMemories ?? []) bytes += m.buffer.byteLength;
      return bytes / 1048576;
    });
    rows.push(row);
    console.log(JSON.stringify(row));
    await context.close();
  }
} finally {
  await browser.close();
  server.close();
}
const keys = Object.keys(rows[0]);
console.log(
  `median of ${RUNS}: ${keys.map((k) => `${k} ${median(rows.map((r) => r[k])).toFixed(1)}`).join(", ")}`,
);
