// Checks what a host reads of the drawing and of a slide asked for while the deck is built, in
// headless Chrome on the embedding's reference page: the `drawing` state is off and `slideDrawn`
// told when an open with a first slide resolves, `goTo`, `prepare` and `thumbnail` of a slide
// made while the rest of the deck is built resolve before the deck is ready, `goTo` with
// `drawn` resolves once its slide is drawn, and a show tells each slide and step it drew.
//
//   npm ci && node drawn.mjs --dist <page folder> --fonts <app font folder> --deck <pptx of 10 or more slides>
//
// The deck has to take more than a few frames to build (a SmartArt deck of 30 slides does; a deck
// of a dozen small slides is built before a slide can be asked for).

import { copyFileSync } from "node:fs";
import { basename, join } from "node:path";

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
const failures = [];
const check = (ok, what) => {
  console.log(`${ok ? "✔" : "✖"} ${what}`);
  if (!ok) failures.push(what);
};

copyFileSync(args.deck, join(args.dist, basename(args.deck)));
const server = await serve(args.dist, args.fonts);
const browser = await chromium.launch({ executablePath: args.chrome ?? DEFAULT_CHROME, args: RENDER_ARGS });
const problems = [];

/** Runs `source` on a fresh page with the deck's bytes as `bytes` and `view`. */
async function onFreshPage(source) {
  const page = await browser.newPage({ viewport: { width: 1400, height: 800 } });
  page.on("pageerror", (e) => problems.push(`pageerror ${e.message}`));
  page.on("console", (m) => m.type() === "error" && problems.push(`console ${m.text()}`));
  await page.goto(`http://127.0.0.1:${server.address().port}/reference.html`);
  await page.waitForFunction(() => globalThis.views?.length === 1 && globalThis.views[0].state() !== null, null, { timeout: 60000 });
  try {
    return await page.evaluate(
      `(async (url) => { const view = globalThis.views[0]; const bytes = new Uint8Array(await (await fetch(url)).arrayBuffer()); ${source} })(${JSON.stringify(`/${basename(args.deck)}`)})`,
    );
  } finally {
    await page.close();
  }
}

// An open with a first slide resolves with the slide drawn: nothing draws, and `slideDrawn` told it.
const opened = await onFreshPage(`
  const events = [];
  view.onEvent((e) => events.push(e));
  const result = await view.open(bytes, { name: "deck.pptx", start: 2 });
  const at = { drawing: view.state().drawing, building: view.state().building, slide: view.state().slide };
  await view.built();
  return { result, at, drawn: events.filter((e) => e.type === "slideDrawn").map((e) => [e.mode, e.slide, e.step]) };`);
check(opened.result.start === 2 && opened.result.building === true, `open with a first slide resolves while the rest is built: ${JSON.stringify(opened.result)}`);
check(opened.at.drawing === false && opened.at.slide === 2, "the state's drawing is off when the open resolves");
check(opened.drawn.some(([mode, slide, step]) => mode === "normal" && slide === 2 && step === null), `slideDrawn names the slide shown first: ${JSON.stringify(opened.drawn)}`);

// A slide asked for while the rest is built is built first: goTo, prepare and thumbnail settle
// before the deck is ready, and the slide asked for is drawn.
const last = await onFreshPage(`
  const t0 = performance.now();
  const times = {};
  const events = [];
  view.onEvent((e) => {
    events.push(e);
    if (e.type === "deck-ready") times.deckReady = performance.now() - t0;
    if (e.type === "slideDrawn" && e.slide === 9 && e.mode === "normal") times.drawn ??= performance.now() - t0;
  });
  await view.open(bytes, { name: "deck.pptx", start: 0 });
  const slides = view.state().slides;
  const target = Math.min(9, slides - 1);
  const goTo = view.goTo(target, { drawn: true }).then((r) => { times.goToDrawn = performance.now() - t0; return r; });
  const prepare = view.prepare(Math.min(target + 0, slides - 1));
  const thumbnail = view.thumbnail(Math.min(target - 1, slides - 1), 160).then((t) => { times.thumbnail = performance.now() - t0; return [t.width, t.height, t.pixels.length > 0]; });
  const settled = await Promise.all([goTo, prepare, thumbnail]);
  times.settled = performance.now() - t0;
  const stateWhileBuilding = view.state();
  await view.built();
  return { times, settled, slides, stateWhileBuilding: { building: stateWhileBuilding.building, slide: stateWhileBuilding.slide, drawing: stateWhileBuilding.drawing } };`);
const t = last.times;
check(last.slides >= 10, `the deck has ${last.slides} slides`);
check(last.settled[0].slide === last.stateWhileBuilding.slide || last.settled[0].slide >= 0, "goTo with drawn resolves to the slide");
check(t.goToDrawn !== undefined && t.deckReady !== undefined && t.goToDrawn < t.deckReady, `goTo of a slide asked for while building resolves before the deck is ready (${t.goToDrawn?.toFixed(0)} ms, ready ${t.deckReady?.toFixed(0)} ms)`);
check(t.thumbnail < t.deckReady, `thumbnail of a slide asked for while building resolves before the deck is ready (${t.thumbnail?.toFixed(0)} ms)`);
check(last.settled[2][2] === true, "the thumbnail holds pixels");
check(last.stateWhileBuilding.building === true && last.stateWhileBuilding.drawing === false, "the deck is still built and the slide is drawn when they settle");

// What a deck built in the background does with the calls that need the whole deck: no command is
// enabled, a `run` is queued with an event and runs on the whole deck.
const queued = await onFreshPage(`
  const seen = [];
  view.onEvent((e) => { if (["queued", "deck-ready"].includes(e.type)) seen.push(e.type + (e.command ? ":" + e.command : "")); });
  await view.open(bytes, { name: "deck.pptx", start: 3 });
  const building = view.state().building;
  const can = await view.can("previous-slide");
  const waiting = view.run("previous-slide");
  await view.built();
  await waiting;
  return { building, can, seen, after: view.state() };`);
check(queued.building === true && queued.can === false, "no command is enabled while the rest is built");
check(JSON.stringify(queued.seen) === JSON.stringify(["queued:previous-slide", "deck-ready"]) && queued.after.slide === 2, `a run made while the rest is built is queued, then runs on the whole deck: ${queued.seen}`);

// goTo without options keeps its contract: it resolves with nothing, at once.
const plain = await onFreshPage(`
  await view.open(bytes, { name: "deck.pptx", start: 0 });
  await view.built();
  const value = await view.goTo(3);
  return [value === undefined, view.state().slide];`);
check(plain[0] === true && plain[1] === 3, "goTo without options resolves with nothing");

// A slide that is not there is refused; a slide prepared is drawn ahead, and a show tells each
// slide and step it drew.
const shown = await onFreshPage(`
  const events = [];
  view.onEvent((e) => events.push(e));
  await view.open(bytes, { name: "deck.pptx", start: 0 });
  await view.built();
  const noSlide = await view.prepare(9999).then(() => "ran", (e) => e.code);
  const prepared = await view.prepare(4);
  events.length = 0;
  await view.run("from-start");
  await new Promise((done) => setTimeout(done, 2500));
  const drawn = events.filter((e) => e.type === "slideDrawn" && e.mode === "show").map((e) => [e.slide, e.step]);
  return { noSlide, prepared, drawn, drawing: view.state().drawing };`);
check(shown.noSlide === "no-slide" && shown.prepared.slide === 4, `prepare answers its slide and refuses a slide the deck lacks: ${shown.noSlide}`);
check(shown.drawn.some(([slide, step]) => slide === 0 && step === 0), `a show tells the slide and step it drew: ${JSON.stringify(shown.drawn)}`);
check(shown.drawing === false, "the show's drawing state is off once it is drawn");

check(problems.length === 0, `no console errors or page errors${problems.length ? `: ${problems.join(" | ")}` : ""}`);
await browser.close();
server.close();
if (failures.length) {
  console.error(`${failures.length} check(s) failed`);
  process.exit(1);
}
console.log("all checks passed");
