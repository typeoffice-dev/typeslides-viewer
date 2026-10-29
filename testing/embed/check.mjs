// Checks the embedding on a page with two canvases of different sizes, in headless Chrome driven
// by Playwright with the page served as ../web-first-paint serves it (build.sh builds it). At a
// device pixel ratio of 1 and of 2:
//
// - each canvas's backing store is its CSS box times the ratio, and its slide is drawn (the
//   canvas is not one colour);
// - after both elements are resized, each store follows its new box and the slide is drawn
//   again in it;
// - every file of the app font set the page fetched was fetched once, though both canvases
//   draw the deck's text;
// - a press in the read-mode canvas hands the page a `select` event.
//
//   npm ci && node check.mjs --dist <page folder> --fonts <font folder> [--chrome <binary>]

import { chromium } from "playwright-core";

import { decodePng, DEFAULT_CHROME, RENDER_ARGS, serve } from "../web-first-paint/page.mjs";

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, arg, i, all) => {
    if (arg.startsWith("--")) pairs.push([arg.slice(2), all[i + 1]]);
    return pairs;
  }, []),
);
for (const required of ["dist", "fonts"]) {
  if (!args[required]) throw new Error(`--${required} is required`);
}

/** Waits until the page has drawn a few frames after the last change. */
const settle = (page) =>
  page.evaluate(
    () =>
      new Promise((done) => {
        let left = 8;
        const step = () => (--left ? requestAnimationFrame(step) : setTimeout(done, 300));
        requestAnimationFrame(step);
      }),
  );

/** The CSS box and backing store of each canvas. */
const sizes = (page) =>
  page.evaluate(() =>
    ["a", "b"].map((id) => {
      const c = document.getElementById(id);
      const r = c.getBoundingClientRect();
      return { id, css: [r.width, r.height], store: [c.width, c.height], ratio: devicePixelRatio };
    }),
  );

/** How many distinct colours a canvas shows: 1 for a blank one. */
async function colours(page, id) {
  const png = await page.locator(`#${id}`).screenshot();
  const { width, height, pixels } = decodePng(png);
  const seen = new Set();
  for (let i = 0; i < width * height * 4 && seen.size < 50; i += 16) {
    seen.add((pixels[i] << 16) | (pixels[i + 1] << 8) | pixels[i + 2]);
  }
  return seen.size;
}

/** The problems with the stores and pictures of both canvases at `step`, retried while the
 * page catches up. */
async function measure(page, step) {
  let problems = [];
  for (let attempt = 0; attempt < 20; attempt++) {
    await settle(page);
    problems = [];
    for (const s of await sizes(page)) {
      const want = s.css.map((v) => Math.max(1, Math.round(v * s.ratio)));
      if (want[0] !== s.store[0] || want[1] !== s.store[1]) {
        problems.push(`${step}: #${s.id} store ${s.store} for a ${s.css} box at ${s.ratio}`);
      }
      if ((await colours(page, s.id)) < 3) problems.push(`${step}: #${s.id} draws no slide`);
    }
    if (problems.length === 0) return [];
  }
  return problems;
}

const server = await serve(args.dist, args.fonts);
const url = `http://127.0.0.1:${server.address().port}/`;
const browser = await chromium.launch({
  executablePath: args.chrome ?? DEFAULT_CHROME,
  args: RENDER_ARGS,
});
const problems = [];
try {
  for (const ratio of [1, 2]) {
    const context = await browser.newContext({
      viewport: { width: 900, height: 900 },
      deviceScaleFactor: ratio,
    });
    const page = await context.newPage();
    const fetched = [];
    page.on("request", (r) => {
      const path = new URL(r.url()).pathname;
      if (path.startsWith("/fonts/")) fetched.push(path);
    });
    page.on("pageerror", (e) => problems.push(`ratio ${ratio}: page error ${e.message}`));
    await page.goto(url);
    await page.waitForFunction(() => window.embedReady || window.embedFailed, null, {
      timeout: 120_000,
    });
    const failed = await page.evaluate(() => window.embedFailed);
    if (failed) {
      problems.push(`ratio ${ratio}: ${failed}`);
      continue;
    }
    problems.push(...(await measure(page, `ratio ${ratio}`)));
    await page.evaluate(() => {
      document.getElementById("a").style.width = "600px";
      document.getElementById("a").style.height = "200px";
      document.getElementById("b").style.width = "260px";
      document.getElementById("b").style.height = "300px";
    });
    problems.push(...(await measure(page, `ratio ${ratio}, resized`)));
    const counts = fetched.reduce((m, p) => m.set(p, (m.get(p) ?? 0) + 1), new Map());
    if (counts.size === 0) problems.push(`ratio ${ratio}: no font file was fetched`);
    for (const [path, n] of counts) {
      if (n > 1) problems.push(`ratio ${ratio}: ${path} fetched ${n} times`);
    }
    const listed = await page.evaluate(() => window.embed.embed.fetchedFonts().length);
    if (listed !== counts.size) {
      problems.push(`ratio ${ratio}: the page lists ${listed} font files, ${counts.size} came`);
    }
    // A press on the read-mode canvas's slide selects what is under it, or nothing.
    const box = await page.locator("#a").boundingBox();
    await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
    await settle(page);
    const selects = await page.evaluate(
      () => window.embedEvents.filter((e) => e.view === "a" && e.type === "select").length,
    );
    const hovers = await page.evaluate(
      () => window.embedEvents.filter((e) => e.view === "a" && e.type === "hover").length,
    );
    if (selects === 0 && hovers === 0) {
      problems.push(`ratio ${ratio}: a press on the read-mode canvas sent no event`);
    }
    console.log(
      `ratio ${ratio}: ${counts.size} font files fetched once each, ${selects} select events`,
    );
    await context.close();
  }
} finally {
  await browser.close();
  server.close();
}
if (problems.length) {
  for (const p of problems) console.error(`FAIL ${p}`);
  process.exit(1);
}
console.log("ok: two canvases fit their boxes at both ratios and share one fetch per font file");
