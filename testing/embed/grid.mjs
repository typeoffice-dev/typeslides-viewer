// Checks the embedding's grid layout in headless Chrome driven by Playwright, with the page
// served as ../web-first-paint serves it (build.sh builds it; the deck it opens needs 16:9 slides
// and at least 24 of them). At a device pixel ratio of 1 and of 2:
//
// - one canvas switches between the slide and grid layouts back and forth, and draws previews in
//   the grid each time;
// - a preview is the slide's picture at the preview's size: its pixels equal the slide layout's
//   pixels of the same slide at the same size, within TOLERANCE of a colour channel;
// - the grid draws the rows on screen and a screenful past them, not the deck: a scroll adds
//   only the pictures of the rows it reaches (counted through `cacheWork`);
// - a press on a preview sends `pick` with its index and, by default, returns to the slide
//   layout showing it; with `pickReturnsToSlide` off the grid stays;
// - arrows, End and Return move the mark and pick it while the canvas has the focus, and the
//   page does not scroll by them;
// - hovering a preview sends `gridhover`;
// - a finger dragging the grid scrolls it and picks nothing.
//
//   npm ci && node grid.mjs --dist <page folder> --fonts <font folder> [--chrome <binary>]
//                           [--port <n>]

import { chromium } from "playwright-core";

import { decodePng, DEFAULT_CHROME, RENDER_ARGS, serve } from "../web-first-paint/page.mjs";

const TOLERANCE = 2;

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, arg, i, all) => {
    if (arg.startsWith("--")) pairs.push([arg.slice(2), all[i + 1]]);
    return pairs;
  }, []),
);
for (const required of ["dist", "fonts"]) {
  if (!args[required]) throw new Error(`--${required} is required`);
}

const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

/** Waits until the canvas `id` has drawn nothing new for `quiet` ms; resolves to its counts. */
async function settled(page, id, quiet = 1500) {
  let last = -1;
  let since = Date.now();
  for (let i = 0; i < 400; i++) {
    const work = await page.evaluate((id) => window.embed.views[id].cacheWork(), id);
    if (work.rastered !== last) {
      last = work.rastered;
      since = Date.now();
    } else if (Date.now() - since >= quiet) {
      return work;
    }
    await sleep(100);
  }
  throw new Error(`#${id} kept drawing`);
}

/** A preview wholly inside the canvas of height `height`: the first row can be cut off at the top. */
const whole = (list, height) => list.find((c) => c.y >= 0 && c.y + c.height <= height);

/** Waits until the previews on screen of canvas `id` have stood where they are for `quiet` ms:
 * a grid scrolling to a slide, or still drawing, is not yet where a finger would find it. */
async function stood(page, id, quiet = 700) {
  let last = "";
  let since = Date.now();
  for (let i = 0; i < 300; i++) {
    const now = JSON.stringify(await page.evaluate((id) => window.embed.views[id].gridCells(), id));
    if (now !== last) {
      last = now;
      since = Date.now();
    } else if (Date.now() - since >= quiet) return;
    await sleep(80);
  }
  throw new Error(`#${id} kept moving`);
}

const cells = (page, id) => page.evaluate((id) => window.embed.views[id].gridCells(), id);
const layout = (page, id) => page.evaluate((id) => window.embed.views[id].getLayout(), id);
const events = (page, type) =>
  page.evaluate((type) => window.embedEvents.filter((e) => e.type === type), type);

/** The distinct colours in a rectangle of an RGBA picture, capped. */
function colours({ width, pixels }, x, y, w, h) {
  const seen = new Set();
  for (let j = y; j < y + h && seen.size < 50; j++) {
    for (let i = x; i < x + w && seen.size < 50; i += 3) {
      const at = (j * width + i) * 4;
      seen.add((pixels[at] << 16) | (pixels[at + 1] << 8) | pixels[at + 2]);
    }
  }
  return seen.size;
}

async function shot(page, id) {
  return decodePng(await page.locator(`#${id}`).screenshot());
}

/** Opens the check page in a fresh context at `ratio` and waits for it; `touch` makes the
 * context a touch screen's. Resolves to { context, page } or { failure }. */
async function openPage(browser, url, ratio, touch, problems) {
  const tag = `ratio ${ratio}${touch ? " touch" : ""}`;
  const context = await browser.newContext({
    viewport: { width: 900, height: 1300 },
    deviceScaleFactor: ratio,
    hasTouch: touch,
  });
  const page = await context.newPage();
  page.on("pageerror", (e) => problems.push(`${tag}: page error ${e.message}`));
  // eframe asks the browser to hold back a touch move its listener on the document gets as a
  // passive one; the canvas's `touch-action: none` is what keeps the page still.
  page.on(
    "console",
    (m) =>
      m.type() === "error" &&
      !/^Failed to load resource|passive event listener/.test(m.text()) &&
      problems.push(`${tag}: ${m.text()}`),
  );
  await page.goto(url);
  await page.waitForFunction(() => window.embedReady || window.embedFailed, null, {
    timeout: 180_000,
  });
  const failed = await page.evaluate(() => window.embedFailed);
  if (failed) {
    problems.push(`${tag}: ${failed}`);
    return { failure: true, context };
  }
  return { context, page };
}

const server = await serve(args.dist, args.fonts, { port: Number(args.port ?? 18790) });
const url = `http://127.0.0.1:${server.address().port}/grid.html`;
const browser = await chromium.launch({
  executablePath: args.chrome ?? DEFAULT_CHROME,
  args: RENDER_ARGS,
});
const problems = [];
const report = [];
try {
  for (const ratio of [1, 2]) {
    const tag = `ratio ${ratio}`;
    const { context, page, failure } = await openPage(browser, url, ratio, false, problems);
    if (failure) {
      await context.close();
      continue;
    }
    const slides = await page.evaluate(() => window.embed.slides);
    if (slides < 24) {
      problems.push(`${tag}: the deck has ${slides} slides, the check needs 24`);
      continue;
    }
    const g = await page.locator("#g").boundingBox();

    // Layouts back and forth on one canvas.
    for (let round = 1; round <= 3; round++) {
      await page.evaluate(() => window.embed.views.g.setLayout("grid"));
      await settled(page, "g", 800);
      if ((await layout(page, "g")) !== "grid") problems.push(`${tag}: round ${round} not grid`);
      const shown = await cells(page, "g");
      const png = await shot(page, "g");
      if (shown.length === 0) problems.push(`${tag}: round ${round} the grid shows no preview`);
      for (const c of shown) {
        const n = colours(
          png,
          Math.round((c.x + 4) * ratio),
          Math.round((c.y + 4) * ratio),
          Math.round((c.width - 8) * ratio),
          Math.round((c.height - 8) * ratio),
        );
        if (n < 3) problems.push(`${tag}: round ${round} preview ${c.index} draws no slide`);
      }
      await page.evaluate(() => window.embed.views.g.setLayout("slide"));
      await settled(page, "g", 400);
      if ((await layout(page, "g")) !== "slide") problems.push(`${tag}: round ${round} not slide`);
      const slidePng = await shot(page, "g");
      if (colours(slidePng, 0, 0, slidePng.width, slidePng.height) < 3) {
        problems.push(`${tag}: round ${round} the slide layout draws no slide`);
      }
    }
    const told = (await events(page, "layout")).map((e) => e.layout).join(",");
    if (told !== "grid,slide,grid,slide,grid,slide") {
      problems.push(`${tag}: layout events were ${told}`);
    }

    // A preview is the slide at the preview's size.
    await page.evaluate(() => {
      const { p, s } = window.embed.views;
      p.setGridSize("large");
      p.setLayout("grid");
      s.goTo(0);
    });
    await settled(page, "p", 800);
    await settled(page, "s", 800);
    const first = (await cells(page, "p")).find((c) => c.index === 0);
    const gridPng = await shot(page, "p");
    const slidePng = await shot(page, "s");
    if (!first || first.width !== 320 || Math.abs(first.height - 180) > 0.01) {
      problems.push(`${tag}: preview 0 is ${JSON.stringify(first)}, not 320 by 180`);
    } else {
      let worst = 0;
      const inset = 3 * ratio;
      const w = 320 * ratio;
      const h = 180 * ratio;
      for (let y = inset; y < h - inset; y++) {
        for (let x = inset; x < w - inset; x++) {
          const a = ((Math.round(first.y * ratio) + y) * gridPng.width + Math.round(first.x * ratio) + x) * 4;
          const b = (y * slidePng.width + x) * 4;
          for (let c = 0; c < 3; c++) {
            worst = Math.max(worst, Math.abs(gridPng.pixels[a + c] - slidePng.pixels[b + c]));
          }
        }
      }
      report.push(`${tag}: preview against slide, largest channel difference ${worst}`);
      if (worst > TOLERANCE) {
        problems.push(`${tag}: preview 0 differs from the slide by ${worst} (limit ${TOLERANCE})`);
      }
    }

    // Scrolling draws the rows it reaches, not the deck.
    await page.evaluate(() => window.embed.views.g.setLayout("grid"));
    await settled(page, "g", 800);
    const before = await page.evaluate(() => window.embed.views.g.cacheWork());
    const visible = (await cells(page, "g")).length;
    await page.mouse.move(g.x + g.width / 2, g.y + g.height / 2);
    await page.mouse.wheel(0, 700);
    const after = await settled(page, "g", 1500);
    const scrolled = await cells(page, "g");
    if (!(scrolled[0].index > 0)) problems.push(`${tag}: a wheel did not scroll the grid`);
    const added = after.rastered - before.rastered;
    report.push(
      `${tag}: ${visible} previews on screen, ${before.rastered} pictures before and ${added} added by one scroll of ${slides} slides`,
    );
    if (added <= 0) problems.push(`${tag}: the scroll drew no new row`);
    if (after.rastered >= slides + visible) {
      problems.push(`${tag}: ${after.rastered} pictures for ${slides} slides after one scroll`);
    }

    // Hover and press.
    const target = whole(scrolled, g.height);
    await page.mouse.move(g.x + target.x + target.width / 2, g.y + target.y + target.height / 2);
    await sleep(300);
    const hovers = await events(page, "gridhover");
    if (!hovers.some((e) => e.slide === target.index)) {
      problems.push(`${tag}: hovering preview ${target.index} sent no gridhover`);
    }
    const mark = (await events(page, "pick")).length;
    await page.mouse.click(g.x + target.x + target.width / 2, g.y + target.y + target.height / 2);
    await sleep(500);
    const picks = await events(page, "pick");
    if (picks.length !== mark + 1 || picks.at(-1).slide !== target.index) {
      problems.push(`${tag}: a press on preview ${target.index} sent ${JSON.stringify(picks.slice(mark))}`);
    }
    if ((await layout(page, "g")) !== "slide") problems.push(`${tag}: a pick did not return to the slide`);
    const shownSlide = await page.evaluate(() => window.embed.views.g.slide());
    if (shownSlide !== target.index) problems.push(`${tag}: after the pick the slide is ${shownSlide}`);

    // Stay in the grid when asked to.
    await page.evaluate(() => {
      const v = window.embed.views.g;
      v.setGridOptions({ pickReturnsToSlide: false });
      v.setLayout("grid");
    });
    await settled(page, "g", 800);
    const stay = whole(await cells(page, "g"), g.height);
    await page.mouse.click(g.x + stay.x + stay.width / 2, g.y + stay.y + stay.height / 2);
    await sleep(500);
    if ((await layout(page, "g")) !== "grid") problems.push(`${tag}: the grid did not stay`);
    if ((await events(page, "pick")).at(-1).slide !== stay.index) {
      problems.push(
        `${tag}: staying in the grid, preview ${stay.index} sent no pick: ${JSON.stringify((await events(page, "pick")).slice(-3))}`,
      );
    }

    // Keys.
    await page.focus("#g");
    const scrollY = await page.evaluate(() => window.scrollY);
    const marks = (await events(page, "mark")).length;
    await page.keyboard.press("ArrowRight");
    await sleep(300);
    await page.keyboard.press("End");
    await sleep(500);
    const moved = (await events(page, "mark")).slice(marks).map((e) => e.slide);
    if (moved.at(-1) !== slides - 1) {
      problems.push(`${tag}: End marked ${moved.at(-1)} of ${slides}, marks ${moved}`);
    }
    await page.keyboard.press("PageUp");
    await sleep(300);
    await page.keyboard.press("PageDown");
    await sleep(300);
    await page.keyboard.press("End");
    await sleep(300);
    if ((await page.evaluate(() => window.scrollY)) !== scrollY) {
      problems.push(`${tag}: Page Up, Page Down or End scrolled the page`);
    }
    const picked = (await events(page, "pick")).length;
    await page.keyboard.press("Enter");
    await sleep(500);
    const keyed = await events(page, "pick");
    if (keyed.length !== picked + 1 || keyed.at(-1).slide !== slides - 1) {
      problems.push(`${tag}: Return picked ${JSON.stringify(keyed.slice(picked))}`);
    }

    await context.close();

    // A finger drags the grid and picks nothing. A touch screen has no mouse over the canvas: a
    // pointer that hovered a preview before the first touch keeps egui from taking that first
    // drag as a scroll, so this runs on a page of its own.
    const touched = await openPage(browser, url, ratio, true, problems);
    if (touched.failure) {
      await touched.context.close();
      continue;
    }
    {
      const { context, page } = touched;
      const g = await page.locator("#g").boundingBox();
      await page.evaluate(() => {
        const v = window.embed.views.g;
        v.setGridOptions({ pickReturnsToSlide: false });
        v.setLayout("grid");
        v.goTo(0);
      });
      await settled(page, "g", 800);
      await stood(page, "g");
      const firstBefore = (await cells(page, "g"))[0].index;
      const picksBefore = (await events(page, "pick")).length;
      const session = await context.newCDPSession(page);
      const box = await page.locator("#g").boundingBox();
      const from = { x: box.x + 150, y: box.y + 400 };
      const touch = (type, y) =>
        session.send("Input.dispatchTouchEvent", {
          type,
          touchPoints: type === "touchEnd" ? [] : [{ x: from.x, y }],
        });
      await touch("touchStart", from.y);
      for (let step = 1; step <= 12; step++) {
        await touch("touchMove", from.y - step * 30);
        await sleep(16);
      }
      await touch("touchEnd", from.y - 360);
      await sleep(1200);
      const firstAfter = (await cells(page, "g"))[0].index;
      if (!(firstAfter > firstBefore)) {
        problems.push(
          `${tag}: a finger drag did not scroll the grid (${firstBefore} then ${firstAfter}) at ${JSON.stringify(box)}`,
        );
      }
      if ((await events(page, "pick")).length !== picksBefore) {
        problems.push(`${tag}: a finger drag picked a slide`);
      }
      // And a tap picks.
      const tapAt = whole(await cells(page, "g"), g.height);
      const tapX = box.x + tapAt.x + tapAt.width / 2;
      const tapY = box.y + tapAt.y + tapAt.height / 2;
      await session.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x: tapX, y: tapY }] });
      await session.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
      await sleep(600);
      const taps = (await events(page, "pick")).slice(picksBefore);
      if (taps.length !== 1 || taps[0].slide !== tapAt.index) {
        problems.push(`${tag}: a tap on preview ${tapAt.index} sent ${JSON.stringify(taps)}`);
      }
    }
    await touched.context.close();
    report.push(`${tag}: ${slides} slides, layouts, pixels, scroll, pick, keys and touch checked`);
  }
} finally {
  await browser.close();
  server.close();
}
for (const line of report) console.log(line);
if (problems.length) {
  for (const p of problems) console.error(`FAIL ${p}`);
  process.exit(1);
}
console.log("ok: the grid layout draws, scrolls, picks and moves as specified");
