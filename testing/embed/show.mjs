// What a host needs of the embedding to run a show on a page that is not the whole window
// (embedding.md 「쇼 재생」), in headless Chrome: keys and the page's scrolling, the pointer, the
// events, full screen asked inside a click and refused outside one, the media elements standing
// where the slide's video stands in a stage away from the page's origin and inside the element
// taken into full screen, a play the browser blocks and `resumeMedia`, the camera only when the
// host lets it and off with the view.
//
//   (cd .. && npm ci) && node show.mjs --dist <page folder> --fonts <app font folder> \
//       --deck <show_deck.py's pptx> --cli <builder typeslides binary> --quarterly <builder testing/decks/quarterly> \
//       [--chrome <binary>]

import { execFileSync } from "node:child_process";
import { copyFileSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { chromium } from "playwright-core";

import { DEFAULT_CHROME, RENDER_ARGS, serve } from "../web-first-paint/page.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, arg, i, all) => {
    if (arg.startsWith("--")) pairs.push([arg.slice(2), all[i + 1]]);
    return pairs;
  }, []),
);
for (const required of ["dist", "fonts", "deck", "cli", "quarterly"]) {
  if (!args[required]) throw new Error(`--${required} is required`);
}

const failures = [];
const check = (ok, what) => {
  console.log(`${ok ? "✔" : "✖"} ${what}`);
  if (!ok) failures.push(what);
};
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

// The media decks of the end-to-end lane (testing/e2e/desktop/media_decks.py) are written from the
// quarterly deck exported by the builder's CLI.
const decks = mkdtempSync(join(tmpdir(), "show-media-"));
execFileSync(args.cli, ["export", args.quarterly, join(decks, "quarterly.pptx")], {
  env: { ...process.env, TYPECORE_FONTS: args.fonts },
  stdio: "pipe",
});
execFileSync("python3", ["-I", join(HERE, "../e2e/desktop/media_decks.py"), join(decks, "quarterly.pptx"), decks], {
  stdio: "pipe",
});
copyFileSync(args.deck, join(args.dist, "show.pptx"));
for (const name of ["plain", "transition", "cameo"]) copyFileSync(join(decks, `${name}.pptx`), join(args.dist, `${name}.pptx`));

const server = await serve(args.dist, args.fonts);
const base = `http://127.0.0.1:${server.address().port}`;
const browser = await chromium.launch({
  executablePath: args.chrome ?? DEFAULT_CHROME,
  args: [...RENDER_ARGS, "--autoplay-policy=document-user-activation-required", "--use-fake-ui-for-media-stream", "--use-fake-device-for-media-stream"],
});

/** A page of show.html with the deck `name` open and the problems the page reported. */
async function open(name, query = "") {
  const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
  const page = await context.newPage();
  page.problems = [];
  page.on("pageerror", (e) => page.problems.push(`pageerror ${e.message}`));
  page.on("console", (m) => m.type() === "error" && page.problems.push(`console ${m.text()}`));
  await page.goto(`${base}/show.html${query}`);
  await page.waitForFunction(() => globalThis.view, null, { timeout: 60000 });
  await page.evaluate(
    `(async () => { const bytes = new Uint8Array(await (await fetch("/${name}.pptx")).arrayBuffer()); await view.open(bytes, { name: "${name}.pptx" }); })()`,
  );
  return page;
}
const show = (page) => page.evaluate("view.state().show");
/** Evaluates `expression` the way a host's own code runs, outside any action of a person's:
 * Playwright's evaluate counts as one, which the browser's rules for full screen and sound ask
 * for. Resolves a Promise the expression gives. */
async function inPage(page, expression) {
  page.cdp ??= await page.context().newCDPSession(page);
  const { result, exceptionDetails } = await page.cdp.send("Runtime.evaluate", {
    expression,
    awaitPromise: true,
    returnByValue: true,
    userGesture: false,
  });
  if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
  return result.value;
}
const eventsOf = (page, type) => page.evaluate((t) => events.filter((e) => e.type === t), type);
const until = async (page, what, test, ms = 15000) => {
  const end = Date.now() + ms;
  while (Date.now() < end) {
    if (await page.evaluate(test)) return true;
    await sleep(100);
  }
  check(false, `waited for ${what}`);
  return false;
};

// --- keys, the page's scrolling, the pointer, events ------------------------------------------
{
  const page = await open("show");
  await page.evaluate("view.focus()");
  await page.evaluate("view.run('from-start')");
  await until(page, "the show", "view.state().show !== null && view.state().show.transition === false");
  let now = await show(page);
  check(now.slide === 0 && now.step === 0 && now.steps === 3, `the show stands on slide 0, step 0 of 3 steps (${JSON.stringify([now.slide, now.step, now.steps])})`);
  check((await eventsOf(page, "show")).length >= 1, "a show event says where the show stands");
  const pane = await page.evaluate("view.presenterState()");
  check(
    pane?.slide === 0 && pane.steps === 3 && pane.next?.slide === 0 && Array.isArray(pane.notes) && typeof pane.elapsedMs === "number",
    `the presenter pane reads the slide, the next press and the clocks (${JSON.stringify(pane)})`,
  );
  const locked = await page.evaluate("view.setWakeLock(true)");
  check(typeof locked === "boolean", `the wake lock answers whether it is held (${locked})`);
  await page.keyboard.press("Space");
  await until(page, "the click step", "view.state().show.step === 1");
  check((await page.evaluate("scrollY")) === 0, "Space moves the show and does not scroll the page");
  await page.evaluate("globalThis.hostKeys = []; addEventListener('keydown', (e) => hostKeys.push(e.key));");
  await page.evaluate("view.setKeyboard(false)");
  await page.keyboard.press("Space");
  await sleep(500);
  check((await show(page)).step === 1, "with the keyboard handed to the host a key does not move the show");
  check((await page.evaluate("hostKeys.includes(' ')")), "and the key reaches the host's own listener");
  check((await page.evaluate("scrollY")) > 0, "and the browser acts on it: Space scrolls the page");
  await page.evaluate("scrollTo(0, 0)");
  await page.evaluate("view.sendKey({ key: 'ArrowRight' })");
  await until(page, "the key the host sent", "view.state().show.step === 2");
  check(true, "sendKey moves the show with the keyboard handed to the host");
  await page.evaluate("view.setKeyboard(true)");

  await page.evaluate("view.run('black-screen')");
  await until(page, "the black screen", "view.state().show.screen === 'black'");
  await page.evaluate("view.run('black-screen')");
  await page.evaluate("view.run('laser')");
  await until(page, "the laser", "view.state().show.tool === 'laser'");
  await page.evaluate("view.run('laser')");
  await page.evaluate("view.run('all-slides')");
  await until(page, "the grid", "view.state().show.grid === true");
  await page.evaluate("view.run('all-slides')");
  await page.evaluate("view.run('go-to-number', { slide: 4 })");
  await until(page, "slide 4 by number", "view.state().show.slide === 3");

  // The pointer hides after it rests; the host reads that as idle.
  const box = await page.evaluate("(() => { const r = document.querySelector('canvas').getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; })()");
  await page.mouse.move(box[0] + 100, box[1] + 100);
  await page.mouse.move(box[0] + 140, box[1] + 120);
  await until(page, "the pointer to move", "view.state().show.idle === false");
  await sleep(3800);
  check((await show(page)).idle === true, "after three seconds the show is idle");
  check((await page.evaluate("document.querySelector('canvas').style.cursor")) === "none", "and the pointer is hidden over the canvas");
  await page.mouse.move(box[0] + 200, box[1] + 150);
  await until(page, "the pointer to show", "view.state().show.idle === false");
  check((await page.evaluate("document.querySelector('canvas').style.cursor")) !== "none", "a moved pointer shows again");
  await page.evaluate("view.setPointerKept(true)");
  await sleep(3800);
  check((await page.evaluate("document.querySelector('canvas').style.cursor")) !== "none", "a host that keeps the pointer sees it stay");
  await page.evaluate("view.setPointerKept(false)");

  // A press on the slide steps on and says so.
  await page.evaluate("events.length = 0");
  // Away from the shapes of the slide: the one at its middle is a link.
  await page.mouse.click(box[0] + box[2] * 0.08, box[1] + box[3] * 0.92);
  await until(page, "the click told", "events.some((e) => e.type === 'showClicked')");
  const clicked = (await eventsOf(page, "showClicked"))[0];
  check(clicked?.action === "next", `a press on the slide is told as next (${JSON.stringify(clicked)})`);
  // The ways a show ends.
  await page.evaluate("events.length = 0");
  await page.evaluate("view.run('end-show')");
  await until(page, "the end", "events.some((e) => e.type === 'showEnded')");
  check((await eventsOf(page, "showEnded"))[0]?.reason === "api", "end-show ends it for the api");
  await page.evaluate("view.run('from-start')");
  await until(page, "the show", "view.state().show !== null");
  await page.evaluate("events.length = 0");
  await page.keyboard.press("Escape");
  await until(page, "the end", "events.some((e) => e.type === 'showEnded')");
  check((await eventsOf(page, "showEnded"))[0]?.reason === "escape", "Escape ends it for escape");
  check(page.problems.length === 0, `the page reported no problem: ${page.problems.join("; ")}`);
  await page.context().close();
}

// --- full screen -----------------------------------------------------------------------------
{
  const page = await open("show");
  // Outside a person's action the browser refuses; the show goes on in its element.
  // The browser lets a page go into full screen for a few seconds after a person's action, and
  // the page was loaded by calls that count as one.
  await sleep(6000);
  const refused = await inPage(page, "view.requestFullscreen({ element: document.getElementById('stage') })");
  check(refused.refused === true && refused.on === false, `full screen asked without a click is refused (${JSON.stringify(refused)})`);
  await page.evaluate("view.run('from-start')");
  await until(page, "the show", "view.state().show !== null");
  check((await eventsOf(page, "fullscreen")).some((e) => e.refused), "the refusal is told as an event");
  check((await show(page)) !== null, "and the show runs");
  await page.evaluate("view.run('end-show')");
  await sleep(300);
  // Inside a click it is granted; the stage is the full screen element; leaving it ends the show.
  await page.click("#start");
  await until(page, "full screen", "document.fullscreenElement && document.fullscreenElement.id === 'stage'");
  check((await page.evaluate("document.fullscreenElement && document.fullscreenElement.id")) === "stage", "a click takes the stage into full screen");
  await until(page, "the show", "view.state().show !== null");
  await page.evaluate("events.length = 0");
  await page.evaluate("document.exitFullscreen()");
  await until(page, "the show to end", "events.some((e) => e.type === 'showEnded')");
  check((await eventsOf(page, "showEnded"))[0]?.reason === "fullscreen", "the browser leaving full screen ends the show for fullscreen");
  check((await eventsOf(page, "fullscreen")).some((e) => e.on === false), "and says the page left it");
  await page.context().close();
}

// --- media -----------------------------------------------------------------------------------
/** Plays the video of slide 4 and checks it stands over its place in the canvas. */
async function videoStandsOver(page, where) {
  await page.evaluate("view.run('go-to-number', { slide: 4 })");
  await until(page, "slide 4", "view.state().show.slide === 3");
  await sleep(1500);
  const geometry = await page.evaluate("(() => { const r = document.querySelector('canvas').getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; })()");
  const scale = Math.min(geometry[2] / 33.867, geometry[3] / 19.05);
  const slide = [geometry[0] + (geometry[2] - 33.867 * scale) / 2, geometry[1] + (geometry[3] - 19.05 * scale) / 2];
  const clip = [9, 10, 8, 4.5];
  const expected = [slide[0] + clip[0] * scale, slide[1] + clip[1] * scale, clip[2] * scale, clip[3] * scale];
  await page.mouse.click(expected[0] + expected[2] / 2, expected[1] + expected[3] / 2);
  await until(page, "the video", "!!document.querySelector('#stage video') && !document.querySelector('#stage video').paused");
  const video = await page.evaluate("(() => { const r = document.querySelector('#stage video').getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; })()");
  const off = Math.max(...video.map((v, i) => Math.abs(v - expected[i])));
  check(off < 3, `${where}: the video stands over its place, ${off.toFixed(1)} px off (${video.map((v) => v.toFixed(0))} for ${expected.map((v) => v.toFixed(0))})`);
  return geometry;
}
{
  const page = await open("plain");
  await page.evaluate("view.focus()");
  await page.evaluate("view.run('from-start')");
  await until(page, "the show", "view.state().show !== null");
  const geometry = await videoStandsOver(page, "in the stage");
  check(geometry[0] > 100, "the stage is away from the page's origin");
  const state = await show(page);
  check(state.media.some((m) => m.kind === "video" && !m.paused), `the state lists the video playing (${JSON.stringify(state.media)})`);
  await page.evaluate("view.run('end-show')");
  await until(page, "the video to go", "!document.querySelector('#stage video')");
  // In full screen the video stays inside the element taken there, over the same place.
  await page.click("#start");
  await until(page, "full screen", "document.fullscreenElement && document.fullscreenElement.id === 'stage'");
  await until(page, "the show", "view.state().show !== null");
  await videoStandsOver(page, "in full screen");
  check(await page.evaluate("document.fullscreenElement.contains(document.querySelector('#stage video'))"), "the video is inside the element taken into full screen");
  await page.context().close();
}
{
  // A sound the show starts by itself, with no action of a person's: the browser blocks it. The
  // page is driven through calls that are no action, and loaded by navigation alone.
  const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
  const page = await context.newPage();
  await page.goto(`${base}/show.html`);
  const waitFor = async (expression, ms = 60000) => {
    const end = Date.now() + ms;
    while (Date.now() < end) {
      if (await inPage(page, expression)) return true;
      await sleep(200);
    }
    return false;
  };
  check(await waitFor("!!globalThis.view"), "the page is up");
  await inPage(page, `(async () => { const bytes = new Uint8Array(await (await fetch("/transition.pptx")).arrayBuffer()); await view.open(bytes, { name: "t.pptx" }); })()`);
  await inPage(page, "view.run('from-start')");
  await waitFor("view.state().show !== null");
  await inPage(page, "view.run('go-to-number', { slide: 5 })");
  check(await waitFor("events.some((e) => e.type === 'media' && e.phase === 'blocked')", 20000), "a play the browser blocks is told as a media event");
  await page.click("#resume");
  check(
    await waitFor("(() => { const a = document.querySelector('#stage audio'); return !!a && !a.paused; })()"),
    "resumeMedia inside a click plays it",
  );
  await context.close();
}

// --- web links -------------------------------------------------------------------------------
/** Shows slide 4 of the show deck, whose shape at (20, 9) cm links to a web address, presses the
 * shape and answers the pages the press opened, each with its `window.opener`. */
async function pressWebLink(links) {
  const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
  // The address is not reachable from here: whatever asks for it gets a page that says so.
  await context.route("https://example.com/**", (route) =>
    route.fulfill({ contentType: "text/html", body: "<title>opened</title><p>opened</p>" }),
  );
  const page = await context.newPage();
  await page.goto(`${base}/show.html${links ? `?links=${links}` : ""}`);
  await page.waitForFunction(() => globalThis.view, null, { timeout: 60000 });
  await page.evaluate(
    `(async () => { const bytes = new Uint8Array(await (await fetch("/show.pptx")).arrayBuffer()); await view.open(bytes, { name: "show.pptx" }); })()`,
  );
  await page.evaluate("view.run('from-start')");
  await until(page, "the show", "view.state().show !== null && view.state().show.transition === false");
  await page.evaluate("view.run('go-to-number', { slide: 4 })");
  await until(page, "slide 4", "view.state().show.slide === 3 && view.state().show.transition === false");
  await sleep(1000);
  const box = await page.evaluate("(() => { const r = document.querySelector('canvas').getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; })()");
  const scale = Math.min(box[2] / 33.867, box[3] / 19.05);
  const origin = [box[0] + (box[2] - 33.867 * scale) / 2, box[1] + (box[3] - 19.05 * scale) / 2];
  const opened = [];
  context.on("page", (tab) => opened.push(tab));
  await page.mouse.click(origin[0] + 20 * scale, origin[1] + 9 * scale);
  await until(page, "the press told", "events.some((e) => e.type === 'link')");
  await sleep(1500);
  const told = await eventsOf(page, "link");
  const openers = [];
  for (const tab of opened) {
    await tab.waitForLoadState("domcontentloaded").catch(() => {});
    openers.push({ url: tab.url(), opener: await tab.evaluate("window.opener === null"), referrer: await tab.evaluate("document.referrer") });
  }
  await context.close();
  return { told, openers };
}
{
  const host = await pressWebLink("");
  check(
    host.told.some((e) => e.kind === "url" && e.target === "https://example.com/opened"),
    `links "host" (the default): a press on a web link is told (${JSON.stringify(host.told)})`,
  );
  check(host.openers.length === 0, `and nothing is opened (${JSON.stringify(host.openers)})`);
  const open = await pressWebLink("open");
  check(open.told.some((e) => e.kind === "url"), `links "open": the host is told as well`);
  check(open.openers.length === 1 && open.openers[0].url.startsWith("https://example.com/opened"), `and a tab opens on the address (${JSON.stringify(open.openers)})`);
  check(open.openers.every((tab) => tab.opener === true), "the opened tab has no window.opener");
  check(open.openers.every((tab) => tab.referrer === ""), "and no referrer");
}

// --- the camera ------------------------------------------------------------------------------
{
  const page = await open("cameo", "?camera");
  await page.evaluate("view.focus()");
  await page.click("#start");
  await until(page, "the show", "view.state().show !== null");
  await page.evaluate("view.run('go-to-number', { slide: 4 })");
  await sleep(2000);
  check((await page.evaluate("tracks.length")) === 0, "no camera is asked for until the host lets it");
  await page.evaluate("view.setCamera(true)");
  await page.evaluate("view.run('go-to-number', { slide: 3 })");
  await page.evaluate("view.run('go-to-number', { slide: 4 })");
  await until(page, "the camera", "tracks.length > 0 && tracks.some((t) => t.readyState === 'live')", 20000);
  check(await page.evaluate("!!document.querySelector('#stage video')"), "the camera feed stands in the stage");
  await page.evaluate("view.destroy()");
  await sleep(500);
  check(await page.evaluate("tracks.every((t) => t.readyState === 'ended')"), "a destroyed view stops every track of the camera");
  check(await page.evaluate("!document.querySelector('#stage video') && !document.querySelector('#stage audio')"), "and leaves no media element in the stage");
  await page.context().close();
}

await browser.close();
server.close();
if (failures.length) {
  console.error(`${failures.length} check(s) failed`);
  process.exit(1);
}
console.log("all checks passed");
