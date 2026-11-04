// Checks the bound on the calls that wait for the embedding's next frame, in headless Chrome:
// more calls than the bound made in one task (no frame between them) are rejected with the code
// `busy` from the call past the bound on, the calls before it settle, and once the frame ended
// the host's calls settle again. The round repeats K times and the answers are the same each time.
//
//   node busy.mjs --dist <page folder> --fonts <font folder> --deck <pptx>
//        [--chrome <binary>] [--bound <calls>] [--rounds <K>]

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
// MAX_CALLS of slideglance-embed's frame/calls.rs.
const BOUND = Number(args.bound ?? 4096);
const ROUNDS = Number(args.rounds ?? 5);

const server = await serve(args.dist, args.fonts, { extra: [["/deck/", dirname(args.deck)]] });
const url = `http://127.0.0.1:${server.address().port}/parity.html`;
const browser = await chromium.launch({ executablePath: args.chrome ?? DEFAULT_CHROME, args: RENDER_ARGS });
let failed = false;
try {
  const page = await (await browser.newContext({ viewport: { width: 1600, height: 1000 } })).newPage();
  await page.goto(url);
  await page.waitForFunction(() => globalThis.views?.length > 0, null, { timeout: 180_000 });
  await page.evaluate(async (deck) => {
    const bytes = new Uint8Array(await (await fetch(`/deck/${deck}`)).arrayBuffer());
    await globalThis.views[0].open(bytes, { name: deck });
  }, basename(args.deck));
  await page.waitForTimeout(5000);
  for (let round = 0; round < ROUNDS; round++) {
    const row = await page.evaluate(async (bound) => {
      const view = globalThis.views[0];
      // One task: the calls reach the queue with no frame between them.
      const calls = Array.from({ length: bound + 500 }, () => view.can("next-slide"));
      const settled = await Promise.allSettled(calls);
      const busyAt = settled.findIndex((s) => s.status === "rejected" && s.reason?.code === "busy");
      const others = settled.filter((s, i) => i < bound && s.status === "rejected").length;
      const busy = settled.filter((s) => s.status === "rejected" && s.reason?.code === "busy").length;
      const after = await view.can("next-slide").then(() => "settled", (e) => e.code);
      return { busyAt, busy, others, after };
    }, BOUND);
    console.log(JSON.stringify({ round, ...row }));
    if (row.busyAt !== BOUND || row.busy !== 500 || row.others !== 0 || row.after !== "settled") failed = true;
  }
} finally {
  await browser.close();
  server.close();
}
if (failed) {
  console.error("busy: the bound did not hold");
  process.exit(1);
}
console.log(`busy: ${ROUNDS} rounds, the call past ${BOUND} rejected with busy each time`);
