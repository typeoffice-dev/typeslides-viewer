// Checks the web viewer's page around opening and showing a presentation, in headless Chrome and
// in WebKit with the 'iPad Pro 11' device descriptor (Playwright), the page served as
// ../web-first-paint serves it:
//
// - reading: while a large file picked is read, the slide area shows the opening notice with
//   its progress bar (viewer.md 「여는 중」), before the page answers the file;
// - visible: the status bar is drawn at the bottom of what the browser shows of the page;
// - full screen: 「처음부터」 puts the page in the browser's full screen with no page bar, and
//   leaving full screen ends the show and brings the bar back;
// - no full screen: where the page cannot be put in full screen (its request taken away, as on
//   iPhone Safari), the show fills the page without the bar.
//
//   npm ci && node show.mjs --dist <page folder> --fonts <font folder> --pptx <file>
//                           [--chrome <binary>] [--shot <png>]

import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

import { chromium, devices, webkit } from "playwright-core";

import { decodePng, DEFAULT_CHROME, RENDER_ARGS, serve } from "../web-first-paint/page.mjs";

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, arg, i, all) => {
    if (arg.startsWith("--")) pairs.push([arg.slice(2), all[i + 1]]);
    return pairs;
  }, []),
);
for (const required of ["dist", "fonts", "pptx"]) {
  if (!args[required]) throw new Error(`--${required} is required`);
}

/** typecore-look `tokens::progress`: the notice's progress bar track and fill. */
const TRACK = [0xde, 0xde, 0xde];
const FILL = [0x5c, 0x5c, 0x5c];
/** typecore-look `tokens::STATUS` and `tokens::CHROME`: the status bar and the page bar. */
const STATUS_BAR = 27;

const settle = (page, ms = 300) =>
  page.evaluate(
    (wait) =>
      new Promise((done) => {
        let left = 4;
        const step = () => (--left ? requestAnimationFrame(step) : setTimeout(done, wait));
        requestAnimationFrame(step);
      }),
    ms,
  );

const pixel = (shot, x, y) => {
  const i = (y * shot.width + x) * 4;
  return [shot.pixels[i], shot.pixels[i + 1], shot.pixels[i + 2]];
};
const same = (a, b) => a.every((v, i) => Math.abs(v - b[i]) <= 3);

/** Whether a screenshot shows a progress bar: a row of at least 200 pixels of its fill and track. */
function showsProgress(shot) {
  for (let y = 0; y < shot.height; y++) {
    let fill = 0;
    let track = 0;
    for (let x = 0; x < shot.width; x++) {
      const p = pixel(shot, x, y);
      if (same(p, FILL)) fill++;
      else if (same(p, TRACK)) track++;
    }
    if (fill + track >= 200) return true;
  }
  return false;
}

/** The height of the bar of one colour at the bottom of the page, at its right edge. */
function bottomBar(shot) {
  const x = shot.width - 3;
  const colour = pixel(shot, x, shot.height - 2);
  let rise = 0;
  while (rise < shot.height && same(pixel(shot, x, shot.height - 1 - rise), colour)) rise++;
  return rise;
}

/** Whether the page bar (40 points of the chrome colour across the top) is drawn. */
async function pageBar(page) {
  const shot = decodePng(await page.screenshot({ clip: { x: 0, y: 0, width: 300, height: 40 }, scale: "css" }));
  return same(pixel(shot, 290, 20), [0xe5, 0xe5, 0xe5]);
}

async function marks(page) {
  return page.evaluate(() => performance.getEntriesByType("mark").map((m) => m.name));
}

async function opened(page, file) {
  await page.waitForSelector("canvas", { timeout: 180_000 });
  await settle(page, 1500);
  await page.setInputFiles("[data-open=file]", file);
  const started = Date.now();
  while (!(await marks(page)).includes("typeslides-deck-drawn") && Date.now() - started < 120_000) {
    await page.waitForTimeout(200);
  }
  await settle(page, 800);
}

/** Where 「처음부터」 stands on the toolbar of a page `width` CSS pixels wide. */
const fromStart = (width) => (width >= 1000 ? { x: 120, y: 61 } : { x: 96, y: 61 });

async function check(name, browser, contextOptions, origin, big, problems) {
  const say = (p) => problems.push(`${name}: ${p}`);
  // Reading: a large file shows the opening notice and its bar while it is read.
  {
    const context = await browser.newContext(contextOptions);
    const page = await context.newPage();
    await page.goto(`${origin}/index.html`);
    await page.waitForSelector("canvas", { timeout: 180_000 });
    await settle(page, 1500);
    // A quiet machine reads 100 MB in a fraction of a second. Chromium streams every frame
    // the page draws (a screencast); elsewhere the band of the page the notice stands in is
    // taken again and again.
    const [w, h] = await page.evaluate(() => [innerWidth, innerHeight]);
    const band = { x: 0, y: Math.round(h * 0.4), width: w, height: Math.round(h * 0.25) };
    let seen = false;
    if (name === "chromium") {
      const cdp = await context.newCDPSession(page);
      const frames = [];
      cdp.on("Page.screencastFrame", (frame) => {
        frames.push(frame.data);
        cdp.send("Page.screencastFrameAck", { sessionId: frame.sessionId }).catch(() => {});
      });
      await cdp.send("Page.startScreencast", { format: "png", everyNthFrame: 1 });
      await page.setInputFiles("[data-open=file]", big);
      await page.waitForTimeout(5_000);
      await cdp.send("Page.stopScreencast");
      seen = frames.some((data) => showsProgress(decodePng(Buffer.from(data, "base64"))));
    } else {
      await page.setInputFiles("[data-open=file]", big);
      const started = Date.now();
      while (!seen && Date.now() - started < 30_000) {
        seen = showsProgress(decodePng(await page.screenshot({ clip: band, scale: "css" })));
      }
    }
    if (!seen) say("no opening notice with a progress bar while the file was read");
    await context.close();
  }
  // Visible, full screen and leaving it.
  {
    const context = await browser.newContext(contextOptions);
    const page = await context.newPage();
    await page.goto(`${origin}/index.html`);
    await opened(page, resolve(args.pptx));
    const shot = decodePng(await page.screenshot({ scale: "css" }));
    const visible = await page.evaluate(() => [visualViewport.width, visualViewport.height]);
    if (shot.height !== Math.round(visible[1])) say(`the page shows ${shot.height}, the browser ${visible}`);
    if (Math.abs(bottomBar(shot) - STATUS_BAR) > 2) say(`the status bar at the bottom is ${bottomBar(shot)} px, not ${STATUS_BAR}`);
    if (!(await pageBar(page))) say("the page bar is missing before the show");
    const width = await page.evaluate(() => innerWidth);
    const at = fromStart(width);
    if (contextOptions.hasTouch) await page.touchscreen.tap(at.x, at.y);
    else await page.mouse.click(at.x, at.y);
    await settle(page, 800);
    if (await pageBar(page)) say("the page bar is drawn during the show");
    // An engine with no full screen for an element (Playwright's WebKit, iPhone Safari) is
    // checked by the part below, which takes it away.
    if (await page.evaluate(() => typeof Element.prototype.requestFullscreen === "function")) {
      if (!(await page.evaluate(() => !!document.fullscreenElement))) say("the show did not put the page in full screen");
      await page.evaluate(() => document.exitFullscreen());
      await settle(page, 800);
      if (!(await pageBar(page))) say("leaving full screen did not end the show");
    }
    if (args.shot) writeFileSync(args.shot.replace(/\.png$/, `-${name}.png`), await page.screenshot());
    await context.close();
  }
  // No full screen to be had: the show fills the page.
  {
    const context = await browser.newContext(contextOptions);
    await context.addInitScript(() => {
      delete Element.prototype.requestFullscreen;
      Object.defineProperty(Element.prototype, "requestFullscreen", { value: undefined });
    });
    const page = await context.newPage();
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.goto(`${origin}/index.html`);
    await opened(page, resolve(args.pptx));
    const width = await page.evaluate(() => innerWidth);
    const at = fromStart(width);
    if (contextOptions.hasTouch) await page.touchscreen.tap(at.x, at.y);
    else await page.mouse.click(at.x, at.y);
    await settle(page, 800);
    if (await pageBar(page)) say("without full screen, the page bar is drawn during the show");
    const top = decodePng(await page.screenshot({ clip: { x: 0, y: 0, width: 200, height: 20 }, scale: "css" }));
    if (!same(pixel(top, 100, 10), [0, 0, 0]) && !same(pixel(top, 100, 10), [0xff, 0xff, 0xff])) {
      say(`without full screen, the show does not reach the top of the page: ${pixel(top, 100, 10)}`);
    }
    if (errors.length) say(`without full screen: ${errors.join("; ")}`);
    await context.close();
  }
}

const scratch = mkdtempSync(join(tmpdir(), "typeslides-web-show-"));
const big = join(scratch, "large.pptx");
// 100 MB the page reads in pieces before it finds it is no PPTX package.
writeFileSync(big, Buffer.alloc(100 << 20));
const server = await serve(args.dist, args.fonts);
const origin = `http://127.0.0.1:${server.address().port}`;
const problems = [];
try {
  const chrome = await chromium.launch({ executablePath: args.chrome ?? DEFAULT_CHROME, args: RENDER_ARGS });
  try {
    await check("chromium", chrome, { viewport: { width: 1280, height: 800 } }, origin, big, problems);
  } finally {
    await chrome.close();
  }
  const safari = await webkit.launch();
  try {
    await check("ipad", safari, { ...devices["iPad Pro 11"] }, origin, big, problems);
  } finally {
    await safari.close();
  }
} catch (e) {
  problems.push(e.message);
} finally {
  server.close();
  rmSync(scratch, { recursive: true, force: true });
}
console.log(JSON.stringify({ ok: problems.length === 0, problems }, null, 2));
if (problems.length) process.exitCode = 1;
