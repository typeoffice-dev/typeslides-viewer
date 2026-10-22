// Checks the web viewer as an iPad shows it: Playwright's WebKit with the 'iPad Pro 11' device
// descriptor (device pixel ratio 2, touch, iPadOS's Safari user agent), the page served as
// ../web-first-paint serves it.
//
// - the page offers the PPTX file picker only, no folder picker, and the picker takes `.pptx`
//   and the PPTX media type;
// - the PPTX picked opens and its first slide is drawn, at the scale the page's ratio asks for
//   (the backing store twice the canvas's box);
// - a tap on the open button opens the file picker directly, with no menu of one row;
// - typing into the find field through the on-screen keyboard's path (text inserted into the
//   page's text input) enters the text.
//
//   npm ci && node ipad.mjs --dist <page folder> --fonts <font folder> --pptx <file>
//                           [--shot <png>] [--timeout <seconds>]

import { writeFileSync } from "node:fs";
import { resolve } from "node:path";

import { devices, webkit } from "playwright-core";

import { decodePng, serve } from "../web-first-paint/page.mjs";

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, arg, i, all) => {
    if (arg.startsWith("--")) pairs.push([arg.slice(2), all[i + 1]]);
    return pairs;
  }, []),
);
for (const required of ["dist", "fonts", "pptx"]) {
  if (!args[required]) throw new Error(`--${required} is required`);
}
const timeoutMs = Number(args.timeout ?? 180) * 1000;

/** Where the page's controls stand on the iPad Pro 11's 834 x 1194 page, in CSS pixels. */
const OPEN_BUTTON = { x: 60, y: 20 };
const FIND_FIELD = { x: 460, y: 61 };

const marks = (page) =>
  page.evaluate(() => performance.getEntriesByType("mark").map((m) => m.name));

const settle = (page, ms = 400) =>
  page.evaluate(
    (wait) =>
      new Promise((done) => {
        let left = 4;
        const step = () => (--left ? requestAnimationFrame(step) : setTimeout(done, wait));
        requestAnimationFrame(step);
      }),
    ms,
  );

/** The share of the `clip` area's pixels two screenshots of it differ in. */
function changed(before, after) {
  const [a, b] = [decodePng(before), decodePng(after)];
  let differing = 0;
  for (let i = 0; i < a.pixels.length; i += 4) {
    const delta =
      Math.abs(a.pixels[i] - b.pixels[i]) +
      Math.abs(a.pixels[i + 1] - b.pixels[i + 1]) +
      Math.abs(a.pixels[i + 2] - b.pixels[i + 2]);
    if (delta > 24) differing++;
  }
  return differing / (a.width * a.height);
}

const problems = [];
const server = await serve(args.dist, args.fonts);
const origin = `http://127.0.0.1:${server.address().port}`;
const browser = await webkit.launch();
let page;
try {
  const context = await browser.newContext({ ...devices["iPad Pro 11"] });
  page = await context.newPage();
  page.on("pageerror", (e) => problems.push(`page exception: ${e.message}`));
  await page.goto(`${origin}/index.html`);
  await page.waitForSelector("canvas", { timeout: timeoutMs });
  await settle(page, 1500);

  const inputs = await page.evaluate(() =>
    [...document.querySelectorAll("input[type=file]")].map((i) => ({
      open: i.dataset.open,
      accept: i.accept,
    })),
  );
  if (inputs.some((i) => i.open === "folder")) problems.push("the page offers a folder picker");
  const file = inputs.find((i) => i.open === "file");
  if (!file) problems.push("the page offers no file picker");
  for (const wanted of [".pptx", "application/vnd.openxmlformats-officedocument.presentationml.presentation"]) {
    if (!file?.accept.split(",").includes(wanted)) problems.push(`the file picker takes no ${wanted}`);
  }

  // A tap on the open button opens the file picker itself.
  let chooser;
  for (let attempt = 0; attempt < 60 && !chooser; attempt++) {
    const opened = page.waitForEvent("filechooser", { timeout: 1_000 }).catch(() => undefined);
    await page.touchscreen.tap(OPEN_BUTTON.x, OPEN_BUTTON.y);
    chooser = await opened;
  }
  if (!chooser) {
    problems.push("a tap on the open button opened no picker");
  } else {
    const kind = await chooser.element().evaluate((i) => i.dataset.open);
    if (kind !== "file") problems.push(`the open button opened the ${kind} picker`);
    await chooser.setFiles(resolve(args.pptx));
  }

  const started = Date.now();
  while (!(await marks(page)).includes("slideglance-deck-drawn") && Date.now() - started < timeoutMs) {
    await page.waitForTimeout(250);
  }
  if (!(await marks(page)).includes("slideglance-deck-drawn")) problems.push("the slide was never drawn");
  await settle(page, 1000);
  const scale = await page.evaluate(() => {
    const c = document.querySelector("canvas");
    const r = c.getBoundingClientRect();
    return { ratio: devicePixelRatio, store: [c.width, c.height], box: [r.width, r.height], vp: [innerWidth, innerHeight] };
  });
  if (scale.box[0] !== scale.vp[0] || scale.box[1] !== scale.vp[1]) {
    problems.push(`the canvas box ${scale.box} is not the viewport ${scale.vp}`);
  }
  if (scale.store[0] !== scale.box[0] * scale.ratio || scale.store[1] !== scale.box[1] * scale.ratio) {
    problems.push(`the backing store ${scale.store} is not the box ${scale.box} at ratio ${scale.ratio}`);
  }

  // The on-screen keyboard inserts text into the page's text input, without key events.
  await page.touchscreen.tap(FIND_FIELD.x, FIND_FIELD.y);
  await settle(page);
  const focused = await page.evaluate(() => document.activeElement?.tagName === "INPUT");
  if (!focused) problems.push("a tap on the find field gives no text input the keyboard");
  const field = { x: 360, y: 46, width: 200, height: 30 };
  const empty = await page.screenshot({ clip: field });
  await page.keyboard.insertText("Scripts");
  await settle(page);
  if (changed(empty, await page.screenshot({ clip: field })) < 0.02) {
    problems.push("the text typed did not reach the find field");
  }
  await page.keyboard.press("Escape");
  await settle(page);

  if (args.shot) writeFileSync(args.shot, await page.screenshot());
} catch (e) {
  problems.push(e.message);
} finally {
  if (problems.length && args.shot && page) {
    writeFileSync(args.shot, await page.screenshot().catch(() => Buffer.alloc(0)));
  }
  await browser.close();
  server.close();
}
console.log(JSON.stringify({ ok: problems.length === 0, problems }, null, 2));
if (problems.length) process.exitCode = 1;
