// Checks the faces a page's host serves as an index (`Embed.create`'s `options.hosted`,
// `embed.setHostedFonts`), in headless Chrome driven by Playwright with the page built as
// build.sh builds it (hosted.html is copied beside reference.html). The deck has two slides, each a
// line of text: slide 0 in Calibri, slide 1 in a family nothing carries. The host's file for
// Calibri is a fixture face that carries Calibri's names over other outlines, so a slide drawn in
// it differs from the slide drawn in Carlito, the app font set's face for Calibri. Checked:
//
// - a family only the index carries is fetched once from the url the page gave and drawn in that
//   file, not in the app font set's face for it (Carlito);
// - a family the index lacks is drawn as it is without an index (a family nothing carries is
//   drawn in the face the chain ends in, Carlito's look included), and no url the page did not
//   give is requested;
// - a file that arrives after the first frame draws the slide again, and until then the slide is
//   not drawn in the app font set's face;
// - `setHostedFonts` with a changed index draws again, and with the index it holds fetches nothing;
// - a file that cannot be fetched draws the slide as without it, and is fetched once;
// - `fontHosts()` names the page's own server as a bare domain, once.
//
//   npm ci && node hosted.mjs --dist <page folder> --fonts <app font folder> \
//       --hosted <folder holding the host's font files> [--chrome <binary>]

import { createHash } from "node:crypto";

import { chromium } from "playwright-core";

import { DEFAULT_CHROME, RENDER_ARGS, serve } from "../web-first-paint/page.mjs";

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, arg, i, all) => {
    if (arg.startsWith("--")) pairs.push([arg.slice(2), all[i + 1]]);
    return pairs;
  }, []),
);
for (const required of ["dist", "fonts", "hosted"]) {
  if (!args[required]) throw new Error(`--${required} is required`);
}

/** The host's file for Calibri: a fixture face carrying Calibri's names. */
const CALIBRI = "TypecoreTest-Shape-Calibri-Regular.ttf";
const entry = (file, families = ["Calibri"]) => ({
  families,
  bold: false,
  italic: false,
  url: `/hosted/${file}`,
});
/** How long the server holds the host's files back in the late-arrival scenario. */
const LATE_MS = 2500;

const settle = (page) =>
  page.evaluate(
    () =>
      new Promise((done) => {
        let left = 8;
        const step = () => (--left ? requestAnimationFrame(step) : setTimeout(done, 300));
        requestAnimationFrame(step);
      }),
  );

/** A hash of what the canvas shows now. */
async function shot(page) {
  await settle(page);
  return createHash("sha1")
    .update(await page.locator("#a").screenshot())
    .digest("hex");
}

/** A hash of what the canvas shows once it has stopped changing: the same three times in a row,
 * so a file still on its way does not leave the slide half drawn in the hash. */
async function picture(page) {
  let last = await shot(page);
  for (let same = 0, tries = 0; same < 2 && tries < 40; tries++) {
    const now = await shot(page);
    same = now === last ? same + 1 : 0;
    last = now;
  }
  return last;
}

/** Waits until the canvas shows something other than `before`, or `ms` pass. */
async function changed(page, before, ms = 15_000) {
  const until = Date.now() + ms;
  let now = await shot(page);
  while (now === before && Date.now() < until) now = await shot(page);
  return picture(page);
}

const problems = [];
const check = (ok, what) => {
  if (!ok) problems.push(what);
};

let late = false;
const server = await serve(args.dist, args.fonts, {
  extra: [["/hosted/", args.hosted]],
  delay: (path) => (late && path.startsWith("/hosted/") ? LATE_MS : 0),
});
const url = `http://127.0.0.1:${server.address().port}/hosted.html`;
const browser = await chromium.launch({
  executablePath: args.chrome ?? DEFAULT_CHROME,
  args: RENDER_ARGS,
});

/** Opens the page, starts the embedding with `options` and shows slide `slide`; resolves to the
 * page and the paths requested so far. */
async function open(name, options, slide = 0) {
  const context = await browser.newContext({
    viewport: { width: 700, height: 500 },
    deviceScaleFactor: 1,
  });
  const page = await context.newPage();
  const requests = [];
  page.on("request", (r) => requests.push(new URL(r.url()).pathname));
  page.on("pageerror", (e) => problems.push(`${name}: page error ${e.message}`));
  await page.goto(url);
  await page.waitForFunction(() => window.pageReady, null, { timeout: 120_000 });
  await page.evaluate((o) => window.start(o), options);
  if (slide) await page.evaluate((i) => window.typeslides.view.goTo(i), slide);
  return { page, requests, context };
}

const count = (requests, path) => requests.filter((p) => p === path).length;
const fonts = (requests) => requests.filter((p) => p.startsWith("/fonts/"));
const hosted = (requests) => requests.filter((p) => p.startsWith("/hosted/"));

try {
  // Without an index: Carlito stands in for Calibri, and the second slide is drawn as always.
  const base = await open("base", undefined);
  const baseA = await picture(base.page);
  const baseCarlito = fonts(base.requests).filter((p) => /carlito/i.test(p));
  check(baseCarlito.length === 1, `base: Carlito requested ${baseCarlito.length} times`);
  await base.page.evaluate(() => window.typeslides.view.goTo(1));
  const baseB = await picture(base.page);
  await base.context.close();

  // An index with Calibri: its file is fetched once, the slide is drawn in it, Carlito is not
  // requested, and the slide naming a family the index lacks is drawn as it was.
  const index = [entry(CALIBRI)];
  const on = await open("hosted", { hosted: index });
  const onA = await changed(on.page, baseA);
  check(onA !== baseA, "hosted: slide 0 is still drawn as without the index");
  check(count(on.requests, `/hosted/${CALIBRI}`) === 1, "hosted: the host's file was not fetched once");
  // The viewer draws the slide beside the one shown ahead, and the other slide's family, which
  // nothing carries, ends in Carlito: Carlito is fetched once, for that slide, and slide 0 is
  // drawn in the host's face (checked above).
  check(
    count(on.requests, "/fonts/Carlito-Regular.ttf") <= 1,
    "hosted: Carlito was requested more than once",
  );
  await on.page.evaluate(() => window.typeslides.view.goTo(1));
  check((await picture(on.page)) === baseB, "hosted: the family the index lacks is drawn otherwise");
  const listed = await on.page.evaluate(() => window.typeslides.view.fetchedFonts());
  check(
    listed.includes(`/hosted/${CALIBRI}`) && listed.length === new Set(listed).size,
    `hosted: fetchedFonts lists ${JSON.stringify(listed)}`,
  );
  // The domains the view fetches fonts from: the page's own server, once, as a bare domain.
  const hosts = await on.page.evaluate(() => window.typeslides.view.fontHosts());
  check(
    JSON.stringify(hosts) === JSON.stringify(["127.0.0.1"]),
    `hosted: fontHosts lists ${JSON.stringify(hosts)}`,
  );
  // The base address of the fonts folder, whole and without a file name.
  const origins = await on.page.evaluate(() => window.typeslides.view.fontOrigins());
  check(
    origins.length === 2 &&
      /^http:\/\/127\.0\.0\.1:\d+\/fonts\/$/.test(origins[0]) &&
      /^http:\/\/127\.0\.0\.1:\d+\/hosted\/$/.test(origins[1]),
    `hosted: fontOrigins lists ${JSON.stringify(origins)}`,
  );
  // Every request is for the page, the fonts folder or a file the index names.
  const strange = on.requests.filter(
    (p) =>
      !(
        p === "/" ||
        p === "/hosted.html" ||
        p === "/deck.pptx" ||
        /\.(js|wasm)$/.test(p) ||
        p.startsWith("/fonts/") ||
        p === `/hosted/${CALIBRI}` ||
        p === "/favicon.ico"
      ),
  );
  check(strange.length === 0, `hosted: requests the page did not ask for: ${strange}`);
  await on.context.close();

  // A file that arrives after the first frame: until it does the slide is not drawn in
  // Carlito, and when it does the slide is drawn in the host's face.
  late = true;
  const slow = await open("late", { hosted: index });
  await settle(slow.page);
  const before = await picture(slow.page);
  check(before !== baseA, "late: the slide was drawn in Carlito while the host's file was on its way");
  const after = await changed(slow.page, before, LATE_MS + 15_000);
  check(after === onA, "late: the slide was not drawn in the host's face once it arrived");
  check(count(slow.requests, `/hosted/${CALIBRI}`) === 1, "late: the host's file was not fetched once");
  await slow.context.close();
  late = false;

  // Replacing the index: the slide is drawn again in the new face, and again in Carlito when the
  // index no longer carries Calibri. The file is fetched once and Carlito once.
  const swap = await open("swap", { hosted: [] });
  const first = await picture(swap.page);
  check(first === baseA, "swap: an empty index changes the slide");
  await swap.page.evaluate((i) => window.typeslides.view.setHostedFonts(i), index);
  const second = await changed(swap.page, first);
  check(second === onA, "swap: the slide was not drawn in the host's face after setHostedFonts");
  await swap.page.evaluate((i) => window.typeslides.view.setHostedFonts(i), index);
  await settle(swap.page);
  check(count(swap.requests, `/hosted/${CALIBRI}`) === 1, "swap: the same index fetched the file again");
  await swap.page.evaluate(() => window.typeslides.view.setHostedFonts([]));
  const third = await changed(swap.page, second);
  check(third === baseA, "swap: dropping the index did not draw the slide in Carlito again");
  check(count(swap.requests, `/hosted/${CALIBRI}`) === 1, "swap: the file was fetched again");
  await swap.context.close();

  // A file the host's server does not have: the slide is drawn as without it.
  const gone = await open("gone", { hosted: [entry("not-there.ttf")] });
  const goneA = await picture(gone.page);
  check(goneA === baseA, "gone: the slide is not drawn as without the missing file");
  check(count(gone.requests, "/hosted/not-there.ttf") === 1, "gone: the missing file was not asked for once");
  await gone.context.close();

  console.log(
    "hosted: " +
      (problems.length === 0
        ? "fetch once, draw in the hosted face, late arrival, new index, missing file"
        : `${problems.length} problems`),
  );
} finally {
  await browser.close();
  server.close();
}
if (problems.length) {
  for (const p of problems) console.error(`FAIL ${p}`);
  process.exit(1);
}
console.log("ok: hosted faces are fetched once from the urls the page gave and drawn in");
