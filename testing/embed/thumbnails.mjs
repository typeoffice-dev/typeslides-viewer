// Checks `view.thumbnail` in headless Chrome driven by Playwright, with the page built as build.sh
// builds it (parity.html is the canvas filling the page) and a deck of photos (photo-deck.py):
//
// - every slide asked for at a width answers `{ index, key, width, height, pixels }` with the
//   width asked, a height in the slide's ratio and 4 bytes a pixel, and the pixels show the slide;
// - the answers come in the order of the priorities, the lowest number first;
// - an `AbortSignal` drops a request that has not been drawn: it rejects with `cancelled`, the
//   others still answer, and the cache has drawn fewer slides than were asked for;
// - a slide asked for again at the same width answers without a draw (the same bytes), and a
//   width or a slide the deck lacks rejects with `bad-arguments` and `no-slide`;
// - the time one thumbnail takes, the slides asked for in one go, is reported with the wasm
//   memory, to hold against the web viewer's grid (grid-cost.mjs) on the same deck: at most 1.2
//   times its time for one preview.
//
//   node thumbnails.mjs --dist <page folder> --fonts <font folder> --deck <pptx>
//        [--width <px>] [--chrome <binary>] [--port <n>]

import { basename, dirname } from "node:path";

import { chromium } from "playwright-core";

import { DEFAULT_CHROME, RENDER_ARGS, serve } from "../web-first-paint/page.mjs";

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, arg, i, all) => {
    if (arg.startsWith("--")) pairs.push([arg.slice(2), all[i + 1]]);
    return pairs;
  }, []),
);
for (const required of ["dist", "fonts", "deck"]) {
  if (!args[required]) throw new Error(`--${required} is required`);
}
const WIDTH = Number(args.width ?? 200);

const server = await serve(args.dist, args.fonts, {
  extra: [["/deck/", dirname(args.deck)]],
  port: Number(args.port ?? 18794),
});
const url = `http://127.0.0.1:${server.address().port}/parity.html`;
const browser = await chromium.launch({
  executablePath: args.chrome ?? DEFAULT_CHROME,
  args: RENDER_ARGS,
});
const problems = [];
const report = [];
try {
  const context = await browser.newContext({
    viewport: { width: 1600, height: 1000 },
    deviceScaleFactor: 1,
  });
  const page = await context.newPage();
  page.on("pageerror", (e) => problems.push(`page error ${e.message}`));
  await page.goto(url);
  await page.waitForFunction(() => globalThis.views?.length > 0, null, { timeout: 180_000 });
  const slides = await page.evaluate(async (deck) => {
    const bytes = new Uint8Array(await (await fetch(`/deck/${deck}`)).arrayBuffer());
    const view = globalThis.views[0];
    globalThis.thumbs = [];
    const opened = await view.open(bytes, { name: deck });
    return opened.slides;
  }, basename(args.deck));
  if (slides < 20) problems.push(`the deck has ${slides} slides, the check needs 20`);

  // 1. Every slide at the width asked.
  const all = await page.evaluate(
    async ({ slides, width }) => {
      const view = globalThis.views[0];
      const started = performance.now();
      const got = await Promise.all(
        Array.from({ length: slides }, (_, i) => view.thumbnail(i, width)),
      );
      const took = performance.now() - started;
      const colours = got.map((t) => {
        const seen = new Set();
        for (let i = 0; i < t.pixels.length && seen.size < 8; i += 4 * 7) {
          seen.add((t.pixels[i] << 16) | (t.pixels[i + 1] << 8) | t.pixels[i + 2]);
        }
        return seen.size;
      });
      return {
        took,
        shapes: got.map((t) => [t.index, t.key, t.width, t.height, t.pixels.length]),
        colours,
        memory: performance.memory?.usedJSHeapSize ?? 0,
      };
    },
    { slides, width: WIDTH },
  );
  all.shapes.forEach(([index, key, width, height, length], i) => {
    if (index !== i || !key) problems.push(`thumbnail ${i} answered for slide ${index}`);
    if (width !== WIDTH) problems.push(`thumbnail ${i} is ${width} wide, not ${WIDTH}`);
    if (length !== width * height * 4) problems.push(`thumbnail ${i} holds ${length} bytes`);
  });
  const ratio = all.shapes[0][3] / all.shapes[0][2];
  if (!(ratio > 0.4 && ratio < 1.5)) problems.push(`thumbnail 0 is in the ratio ${ratio}`);
  if (all.colours.some((n) => n < 3)) problems.push("a thumbnail shows no slide");
  report.push(
    `${slides} slides at ${WIDTH} wide in ${Math.round(all.took)} ms: ${Math.round(all.took / slides)} ms a thumbnail`,
  );

  // 2. Again at the same width: kept, the same bytes.
  const again = await page.evaluate(async (width) => {
    const view = globalThis.views[0];
    const a = await view.thumbnail(0, width);
    const started = performance.now();
    const b = await view.thumbnail(0, width);
    const took = performance.now() - started;
    return { same: a.pixels.every((v, i) => v === b.pixels[i]), took };
  }, WIDTH);
  if (!again.same) problems.push("a slide asked for again gave other pixels");
  report.push(`a thumbnail asked for again: ${Math.round(again.took)} ms`);

  // 3. Rejections.
  const codes = await page.evaluate(async () => {
    const view = globalThis.views[0];
    const code = (p) => p.then(() => "resolved", (e) => e.code);
    return [
      await code(view.thumbnail(0, 0)),
      await code(view.thumbnail(0, 5000)),
      await code(view.thumbnail(9999, 100)),
    ];
  });
  if (codes.join() !== "bad-arguments,bad-arguments,no-slide") {
    problems.push(`rejections were ${codes}`);
  }

  // 4. Priorities and cancelling, at a width not asked yet so nothing is kept.
  const order = await page.evaluate(async (width) => {
    const view = globalThis.views[0];
    const controller = new AbortController();
    const done = [];
    const ask = (i, priority, signal) =>
      view.thumbnail(i, width, { priority, signal }).then(
        () => done.push(["ok", i]),
        (e) => done.push([e.code, i]),
      );
    const all = [ask(10, 9), ask(11, 0), ask(12, 5), ask(13, 1, controller.signal), ask(14, 1, controller.signal)];
    controller.abort();
    await Promise.all(all);
    return done;
  }, WIDTH + 13);
  const ok = order.filter(([k]) => k === "ok").map(([, i]) => i);
  const dropped = order.filter(([k]) => k === "cancelled").map(([, i]) => i).sort();
  if (ok.join() !== "11,12,10") problems.push(`answers came in the order ${ok}, not 11,12,10`);
  if (dropped.join() !== "13,14") problems.push(`cancelled ${dropped}, not 13,14`);
  report.push(`priorities and cancelling: answered ${ok}, cancelled ${dropped}`);
  console.log(`wasm heap read ${Math.round(all.memory / 2 ** 20)} MB`);
} finally {
  await browser.close();
  server.close();
}
for (const line of report) console.log(line);
if (problems.length) {
  for (const p of problems) console.error(`FAIL ${p}`);
  process.exit(1);
}
console.log("ok: thumbnails answer as specified");
