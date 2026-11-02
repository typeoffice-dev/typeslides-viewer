// Plays one script of input on the viewer's own web page and on the embedding with nothing around
// its canvas, in headless Chrome, and compares what each draws after every step. The viewer's
// page draws a frame of its own in the normal view, so the compared frames are the show's, where
// the slide fills the page in both; the embedding's state is read as well and must agree with
// the step.
//
//   npm ci && node parity.mjs --viewer <viewer page folder> --frame <embedding page folder> \
//       --fonts <app font folder> --deck <pptx> [--chrome <binary>]
//
// The viewer's page is scripts/build-web.sh's output; the embedding's is build.sh's.

import { copyFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { join } from "node:path";

import { chromium } from "playwright-core";

import { DEFAULT_CHROME, RENDER_ARGS, serve } from "../web-first-paint/page.mjs";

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

// With `--script show` the deck is show_deck.py's, and the script plays its transitions, click
// steps, link and hidden slide, with the slide and step the embedding must report at each step.
const SLIDE_PX = { width: 1280, height: 720, top: 40 };
const centimetres = (x, y) => [(x * SLIDE_PX.width) / 33.867, SLIDE_PX.top + (y * SLIDE_PX.width) / 33.867];
const click = (x, y) => async (page) => {
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.up();
};
const rested = (step) => async (page) => {
  await step(page);
  // The viewer's show tools show while the pointer moved lately and hide after three seconds.
  await page.waitForTimeout(3600);
};
const showScript = [
  ["the slide in the normal view's place", async () => {}, null],
  ["start the show", rested(press("Control+Shift+Enter")), { slide: 0, step: 0 }],
  ["first click step", press("ArrowRight"), { slide: 0, step: 1 }],
  ["second click step", press("ArrowRight"), { slide: 0, step: 2 }],
  ["push into the second slide", press("ArrowRight"), { slide: 1, step: 0 }],
  ["the second slide's click step", press("ArrowRight"), { slide: 1, step: 1 }],
  ["past the hidden slide", press("ArrowRight"), { slide: 3, step: 0 }],
  ["wipe into the fifth slide", press("ArrowRight"), { slide: 4, step: 0 }],
  ["back over the hidden slide", press("ArrowLeft"), { slide: 3, step: 0 }],
  ["a number goes to a hidden slide", async (page) => {
    await page.keyboard.press("3");
    await page.keyboard.press("Enter");
  }, { slide: 2, step: 0 }],
  ["the first slide by number", async (page) => {
    await page.keyboard.press("1");
    await page.keyboard.press("Enter");
  }, { slide: 0, step: 0 }],
  ["the link shape jumps to the fourth slide", rested(click(...centimetres(6, 14))), { slide: 3, step: 0 }],
  ["black screen", press("b"), { slide: 3, step: 0 }],
  ["a key over black only uncovers", press("ArrowRight"), { slide: 3, step: 0 }],
  ["the grid of all slides", press("g"), { slide: 3, step: 0 }],
  ["the grid closes", press("Escape"), { slide: 3, step: 0 }],
  ["the laser pointer", rested(async (page) => {
    await press("Control+l")(page);
    await page.mouse.move(400, 300);
  }), { slide: 3, step: 0 }],
  ["the laser off", press("Control+l"), { slide: 3, step: 0 }],
  ["end the show", press("Escape"), null],
];
const steps = args.script === "show" ? showScript : script.map(([name, step]) => [name, step, null]);

for (const page of [viewer, frame]) {
  await page.evaluate("document.querySelector('canvas').focus()");
}
for (const [name, step, expected] of steps) {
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
  if (expected) {
    const show = await frame.evaluate("views[0].state().show");
    check(
      show?.slide === expected.slide && show?.step === expected.step,
      `${name}: the embedding stands on slide ${expected.slide}, step ${expected.step} (${JSON.stringify(show && { slide: show.slide, step: show.step })})`,
    );
  }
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
