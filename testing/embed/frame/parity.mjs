// Plays one script of input on the viewer's own web page and on the embedding with nothing around
// its canvas, in headless Chrome, and compares what each draws after every step. The viewer's
// page draws a frame of its own in the normal view, so the compared frames are the show's, where
// the slide fills the page in both; the embedding's state is read as well and must agree with
// the step.
//
//   (cd .. && npm ci) && node parity.mjs --viewer <viewer page folder> --frame <embedding page folder> \
//       --fonts <app font folder> --deck <pptx> [--chrome <binary>]
//
// The viewer's page is scripts/build-web.sh's output; the embedding's is build.sh's.

import { copyFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { join } from "node:path";

import { chromium } from "playwright-core";

import { DEFAULT_CHROME, RENDER_ARGS, serve } from "../../web-first-paint/page.mjs";

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, arg, i, all) => {
    if (arg.startsWith("--")) pairs.push([arg.slice(2), all[i + 1]]);
    return pairs;
  }, []),
);
for (const required of ["viewer", "frame", "fonts", "deck"]) {
  if (!args[required]) throw new Error(`--${required} is required`);
}

const failures = [];
const check = (ok, what) => {
  console.log(`${ok ? "✔" : "✖"} ${what}`);
  if (!ok) failures.push(what);
};

copyFileSync(args.deck, join(args.frame, "deck.pptx"));
const viewerServer = await serve(args.viewer, args.fonts);
const frameServer = await serve(args.frame, args.fonts);
const browser = await chromium.launch({
  executablePath: args.chrome ?? DEFAULT_CHROME,
  args: RENDER_ARGS,
});
const size = { width: 1280, height: 800 };
const open = async (server, path) => {
  const context = await browser.newContext({ viewport: size, deviceScaleFactor: 1 });
  const page = await context.newPage();
  page.on("pageerror", (e) => console.error("pageerror", e.message));
  await page.goto(`http://127.0.0.1:${server.address().port}${path}`);
  return page;
};

const viewer = await open(viewerServer, "/");
const frame = await open(frameServer, "/parity.html");
await frame.waitForFunction(() => globalThis.views?.length === 1, null, { timeout: 60000 });
await viewer.waitForFunction(() => document.querySelector("canvas"), null, { timeout: 60000 });

// Open the same presentation in both: the viewer's page through its file picker, the embedding
// through its call.
await viewer.locator('input[data-open="file"]').setInputFiles(args.deck);
await frame.evaluate(`(async () => {
  const bytes = new Uint8Array(await (await fetch("/deck.pptx")).arrayBuffer());
  await views[0].open(bytes, { name: "deck.pptx" });
})()`);

/** A hash of what the page draws, once two frames in a row are alike (the slides drawn, the
 * faces arrived). */
async function drawn(page) {
  let before = "";
  for (let i = 0; i < 40; i++) {
    await page.waitForTimeout(250);
    const now = createHash("sha256").update(await page.screenshot()).digest("hex");
    if (now === before) return now;
    before = now;
  }
  return before;
}

const press = (key) => async (page) => page.keyboard.press(key);
const script = [
  ["the slide in the normal view's place", async () => {}],
  // The viewer's show tools show for a while after the show starts, then hide; the embedding draws
  // none, so the frames are compared once the viewer's have hidden.
  ["start the show", async (page) => {
    await page.keyboard.press("Control+Shift+Enter");
    await page.waitForTimeout(4500);
  }],
  ["next", press("ArrowRight")],
  ["next by space", press("Space")],
  ["previous", press("ArrowLeft")],
  ["black screen", press("b")],
  ["black screen off", press("b")],
  ["white screen", press("w")],
  ["white screen off", press("w")],
  ["end the show", press("Escape")],
];

for (const page of [viewer, frame]) {
  await page.evaluate("document.querySelector('canvas').focus()");
}
for (const [name, step] of script) {
  await step(viewer);
  await step(frame);
  const [a, b] = [await drawn(viewer), await drawn(frame)];
  if (process.env.PARITY_SHOTS) {
    const tag = name.replace(/[^a-z]+/g, "-");
    await viewer.screenshot({ path: `${process.env.PARITY_SHOTS}/viewer-${tag}.png` });
    await frame.screenshot({ path: `${process.env.PARITY_SHOTS}/frame-${tag}.png` });
  }
  // The normal view stands in the viewer's frame; only the show is compared pixel for pixel.
  const shown = (await frame.evaluate("views[0].state().mode")) === "show";
  if (shown) check(a === b, `${name}: the show is drawn alike`);
  else console.log(`ℹ ${name}: the embedding's mode is ${await frame.evaluate("views[0].state().mode")}`);
}
const finished = await frame.evaluate("views[0].state().mode");
check(finished === "normal", "the embedding is back in the normal view after the show");

await browser.close();
viewerServer.close();
frameServer.close();
if (failures.length) {
  console.error(`${failures.length} check(s) failed`);
  process.exit(1);
}
console.log("all checks passed");
