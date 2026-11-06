// Drives the embedding's reference page (build.sh) in headless Chrome through the calls a host
// makes: open, run, state and events, a refused call, a question and its answer, two canvases
// on one page, and a destroyed view.
//
//   npm ci && node check.mjs --dist <page folder> --fonts <app font folder> --deck <pptx> \
//       [--encrypted <pptx> --password <text>] [--folder <deck folder>] [--chrome <binary>]

import { copyFileSync, readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { createHash } from "node:crypto";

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

// The decks stand beside the page, which serves its folder.
copyFileSync(args.deck, join(args.dist, "deck.pptx"));
if (args.encrypted) copyFileSync(args.encrypted, join(args.dist, "encrypted.pptx"));
const server = await serve(args.dist, args.fonts);
const base = `http://127.0.0.1:${server.address().port}`;
const browser = await chromium.launch({
  executablePath: args.chrome ?? DEFAULT_CHROME,
  args: RENDER_ARGS,
});
const page = await browser.newPage({ viewport: { width: 1400, height: 800 } });
const problems = [];
page.on("pageerror", (e) => problems.push(`pageerror ${e.message}`));
page.on("console", (m) => m.type() === "error" && problems.push(`console ${m.text()}`));
const requests = [];
page.on("request", (r) => requests.push(new URL(r.url()).pathname));

await page.goto(`${base}/reference.html`);
await page.waitForFunction(() => globalThis.views?.length === 1, null, { timeout: 60000 });

/** Runs `source` in the page with the deck's bytes as `deck`. */
const inPage = (source, ...rest) =>
  page.evaluate(`(async (...rest) => { ${source} })(...${JSON.stringify(rest)})`);
const loadDeck = (url) => `const bytes = new Uint8Array(await (await fetch("${url}")).arrayBuffer());`;

// The first frame says its state before any presentation is open.
await page.waitForFunction(() => globalThis.views[0].state() !== null, null, { timeout: 60000 });
const empty = await inPage("return views[0].state();");
check(empty.slides === 0, "a view with nothing open says so: 0 slides");

// Open.
const opened = await inPage(`${loadDeck("/deck.pptx")} return await views[0].open(bytes, { name: "deck.pptx" });`);
check(opened.slides > 1, `open resolves with the slide count (${opened.slides})`);
await page.waitForTimeout(500);
const state = await inPage("return views[0].state();");
check(state.slides === opened.slides && state.slide === 0, "the state follows the open");

// Run, and the state it produces is readable once the call settles.
await inPage('await views[0].run("next-slide");');
check((await inPage("return views[0].state().slide;")) === 1, "run next-slide: the state moved");
await inPage("await views[0].goTo(0);");
check((await inPage("return views[0].state().slide;")) === 0, "goTo(0)");
await inPage("await views[0].setZoom(1);");
const zoom = await inPage("return views[0].state().zoom;");
check(!zoom.fit && zoom.scale === 1, "setZoom(1)");
await inPage('await views[0].setZoom("fit");');
check((await inPage("return views[0].state().zoom.fit;")) === true, 'setZoom("fit")');

// Refusals have codes.
const codes = await inPage(`
  const code = async (p) => { try { await p; return "ran"; } catch (e) { return e.code; } };
  return [await code(views[0].run("no-such-command")), await code(views[0].run("settings")),
          await code(views[0].run("go-to-number"))];`);
check(codes[0] === "unknown-command", "an unknown command is refused: unknown-command");
check(codes[1] === "disabled", "a command of the frame is refused: disabled");
check(codes[2] === "disabled" || codes[2] === "bad-arguments", "a show command outside a show is refused");

// The commands come from the viewer's table.
const commands = await inPage("return await views[0].commands();");
check(commands.some((c) => c.id === "next-slide" && c.enabled), "commands() lists next-slide enabled");
check(!commands.some((c) => c.id === "settings"), "commands() leaves out the frame's commands");

// Pixels follow: two slides differ, and the canvas is drawn.
const hash = async () =>
  createHash("sha256").update(await page.locator("canvas").first().screenshot()).digest("hex");
await page.waitForTimeout(800);
const first = await hash();
await inPage('await views[0].run("next-slide");');
await page.waitForTimeout(800);
const second = await hash();
check(first !== second, "the canvas shows the other slide");
await inPage("await views[0].goTo(0);");

// Find, with the viewer's own marks on the slide, and the PDF of the deck.
const found = await inPage('return await views[0].find("Sales");');
check(found.count >= 1 && found.query === "Sales", `find answers the hits (${found.count})`);
check((await inPage("return views[0].state().find.count;")) === found.count, "the state holds the find");
const closed = await inPage('return await views[0].find("");');
check(closed === null, "an empty query closes the find");
const pdf = await inPage('const b = await views[0].exportPdf({}); return [b.length, String.fromCharCode(...b.slice(0, 5))];');
check(pdf[1] === "%PDF-" && pdf[0] > 1000, `exportPdf resolves with a PDF (${pdf[0]} bytes)`);
const diagnostics = await inPage("return await views[0].problems();");
check(Array.isArray(diagnostics) && diagnostics.length === 0, "problems() is empty while the deck builds clean");
const properties = await inPage("return await views[0].properties();");
check(properties === null || typeof properties.title !== "undefined", "properties() answers an object or null");
const bad = await inPage('try { await views[0].setHostedFonts("not an index"); return "ran"; } catch (e) { return e.code; }');
check(bad === "bad-arguments", "a bad hosted index is refused: bad-arguments");
const badLinks = await inPage(`
  const canvas = document.createElement("canvas");
  try { await sg.create(canvas, { fontsUrl: "fonts/", links: "everywhere" }); return "ran"; } catch (e) { return e.code; }`);
check(badLinks === "bad-arguments", "a links option other than host or open is refused: bad-arguments");

// What the deck holds: its facts, the outline, the notes with their runs, and the `deck` event.
const info = await inPage("return await views[0].deckInfo();");
check(info.slides === 3 && info.size.width > info.size.height, "deckInfo: slides and the slide's size");
const slide0 = await inPage("return await views[0].slideInfo(0);");
check(slide0.title === "Quarterly report" && slide0.hasNotes && !slide0.hidden && slide0.layout, `slideInfo(0): ${slide0.title}, notes ${slide0.hasNotes}`);
check((await inPage("return await views[0].slideInfo(9);")) === null, "slideInfo of a slide the deck lacks is null");
const outline = await inPage("return await views[0].outline();");
check(outline.length === 3 && outline[0].notes[0] === "Open with the regions." && outline[2].hidden, "outline lists the slides with their notes and hidden state");
const notes = await inPage("return await views[0].notes(0);");
check(notes.length === 1 && notes[0].runs.map((r) => r.text).join("") === "Open with the regions.", "notes(0) are one paragraph of runs");
const changes = await inPage(`
  const seen = [];
  views[0].onEvent((e) => { if (e.type === "deck") seen.push(e); });
  await views[0].goTo(1);
  await views[0].run("hide-slide");
  const end = Date.now() + 20000;
  while (!seen.length && Date.now() < end) await new Promise((done) => setTimeout(done, 100));
  const hidden = (await views[0].slideInfo(1)).hidden;
  await views[0].run("unhide-slide");
  await views[0].goTo(0);
  return { seen: seen.map((e) => ({ all: e.all, changed: e.changed })), hidden };`);
check(changes.seen[0] && !changes.seen[0].all && JSON.stringify(changes.seen[0].changed) === "[1]" && changes.hidden, `a build names the slide it changed: ${JSON.stringify(changes.seen)}`);

// The PPTX package: a slide hidden in memory is written into the package the deck came from.
const exported = await inPage(`
  await views[0].goTo(1);
  await views[0].run("hide-slide");
  await new Promise((done) => setTimeout(done, 1500));
  const out = await views[0].exportPptx();
  await views[0].run("unhide-slide");
  await views[0].goTo(0);
  return { head: String.fromCharCode(...out.bytes.slice(0, 2)), size: out.bytes.length, name: out.name, warnings: out.warnings };`);
check(exported.head === "PK" && exported.size > 1000 && exported.name === "deck.pptx" && Array.isArray(exported.warnings), `exportPptx resolves with the package (${exported.size} bytes, ${exported.name})`);

// Open with a slide first: the slide asked for is shown before the rest of the deck is built,
// and a call that needs the whole deck waits for it and says so.
const startFirst = await inPage(`${loadDeck("/deck.pptx")}
  const seen = [];
  views[0].onEvent((e) => { if (["opened", "deck-ready", "queued"].includes(e.type)) seen.push(e); });
  const opened = await views[0].open(bytes, { name: "deck.pptx", start: 2 });
  const during = views[0].state();
  const waiting = views[0].run("previous-slide");
  const can = await views[0].can("previous-slide");
  const built = await views[0].built();
  await waiting;
  const again = await views[0].built();
  return { opened, during, can, built, again, after: views[0].state(),
    seen: seen.map((e) => e.type + (e.call ? ":" + e.call : "") + (e.command ? ":" + e.command : "")) };`);
check(startFirst.opened.start === 2 && startFirst.opened.building === true && startFirst.opened.slides > 2, `open with start resolves when that slide is shown: ${JSON.stringify(startFirst.opened)}`);
check(startFirst.during.building === true && startFirst.during.slide === 2, "the state says the rest is being built and holds the slide asked for");
check(startFirst.can === false, "no command is enabled while the rest is built");
check(startFirst.built.slides === startFirst.opened.slides && startFirst.again.slides === startFirst.built.slides, "built() resolves with the slides once the deck is built, and at once after");
check(startFirst.after.building === false && startFirst.after.slide === 1, "the call that waited ran on the whole deck: previous-slide from slide 2");
check(
  JSON.stringify(startFirst.seen) === JSON.stringify(["queued:run:previous-slide", "deck-ready"]) ||
    JSON.stringify(startFirst.seen) === JSON.stringify(["opened", "queued:run:previous-slide", "deck-ready"]),
  `the events tell the call queued, then the deck ready: ${startFirst.seen}`,
);
const badStart = await inPage(`${loadDeck("/deck.pptx")} try { await views[0].open(bytes, { start: -1 }); return "ran"; } catch (e) { return e.code; }`);
check(badStart === "bad-arguments", "a start that is no slide number is refused: bad-arguments");
const past = await inPage(`${loadDeck("/deck.pptx")} const o = await views[0].open(bytes, { name: "deck.pptx", start: 99 }); await views[0].built(); return [o.start, o.slides];`);
check(past[0] === past[1] - 1, "a start past the last slide opens the last");
// The same open made again and again, with each slide first in turn, ends in the deck an open at
// once makes: its slide count, its hidden slides and its drawn slide.
const repeated = await inPage(`${loadDeck("/deck.pptx")}
  await views[0].open(bytes, { name: "deck.pptx" });
  const whole = views[0].state();
  const ends = [];
  for (let k = 0; k < 10; k++) {
    const opened = await views[0].open(bytes, { name: "deck.pptx", start: k % whole.slides });
    await views[0].built();
    const state = views[0].state();
    ends.push({ at: opened.start, slides: state.slides, hidden: state.hidden, slide: state.slide, building: state.building, problems: state.problems });
  }
  return { whole, ends };`);
check(
  repeated.ends.every((e, k) => e.slides === repeated.whole.slides && JSON.stringify(e.hidden) === JSON.stringify(repeated.whole.hidden) && e.slide === e.at && e.at === k % repeated.whole.slides && !e.building && e.problems === repeated.whole.problems),
  "ten opens with each slide first end in the deck an open at once makes",
);
await inPage("await views[0].goTo(0);");

// Two canvases of one page: independent views, one compiled module.
await page.locator("#second").check();
await page.waitForFunction(() => globalThis.views.length === 2, null, { timeout: 60000 });
await inPage(`${loadDeck("/deck.pptx")} await views[1].open(bytes, { name: "deck.pptx" });`);
await inPage('await views[1].run("next-slide");');
const both = await inPage("return [views[0].state().slide, views[1].state().slide];");
check(both[0] === 0 && both[1] === 1, "two canvases hold their own slide");
const fontFiles = requests.filter((p) => p.startsWith("/fonts/"));
check(fontFiles.length > 0, `font files are fetched from the page's folder (${fontFiles.length})`);

// A question and its answer.
if (args.encrypted) {
  const asked = await inPage(`
    const bytes = new Uint8Array(await (await fetch("/encrypted.pptx")).arrayBuffer());
    const prompts = [];
    views[0].onEvent((e) => { if (e.type === "prompt") prompts.push(e); });
    const opening = views[0].open(bytes, { name: "secret.pptx" });
    await new Promise((done) => setTimeout(done, 1500));
    const first = prompts.slice();
    await views[0].run("answer-password", { password: "wrong" });
    await new Promise((done) => setTimeout(done, 1500));
    const second = prompts.slice(first.length);
    await views[0].run("answer-password", { password: ${JSON.stringify(args.password ?? "")} });
    const result = await opening;
    return { first, second, slides: result.slides };`);
  check(asked.first.length === 1 && asked.first[0].kind === "password", "an encrypted open asks for the password");
  check(asked.second[0]?.reason === "wrong-password" && asked.second[0]?.attempt === 2, "a wrong password asks again");
  check(asked.slides > 0, "the right password resolves the open");
}

// A presentation folder: the files below it by their paths, as a picked folder gives them.
if (args.folder) {
  const files = {};
  const walk = (dir, prefix) => {
    for (const name of readdirSync(dir)) {
      const path = join(dir, name);
      if (statSync(path).isDirectory()) walk(path, `${prefix}${name}/`);
      else files[`${prefix}${name}`] = readFileSync(path).toString("base64");
    }
  };
  walk(args.folder, "");
  const folder = await inPage(`
    const files = {};
    for (const [path, b64] of Object.entries(${JSON.stringify(files)})) {
      files[path] = Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
    }
    const opened = await views[0].openFiles(files, { name: "deck" });
    return [opened.slides, views[0].state().slides];`);
  check(folder[0] > 1 && folder[0] === folder[1], `openFiles opens a folder (${folder[0]} slides)`);
  const notDeck = await inPage(`
    try { await views[0].openFiles({ "readme.txt": new Uint8Array([1]) }, { name: "x" }); return "ran"; }
    catch (e) { return e.code; }`);
  const noPackage = await inPage(`try { await views[0].exportPptx(); return "ran"; } catch (e) { return e.code; }`);
  check(noPackage === "no-package", `a folder deck has no package to export: ${noPackage}`);
  check(notDeck === "not-a-presentation-folder", "a folder without the deck module is refused: not-a-presentation-folder");
}

// A destroyed view refuses.
const refusal = await inPage(`
  const view = views.pop();
  view.destroy();
  try { await view.run("next-slide"); return "ran"; } catch (e) { return e.code; }`);
check(refusal === "destroyed", "a destroyed view refuses its calls: destroyed");

check(problems.length === 0, `no console errors or page errors${problems.length ? `: ${problems.join(" | ")}` : ""}`);
await browser.close();
server.close();
if (failures.length) {
  console.error(`${failures.length} check(s) failed`);
  process.exit(1);
}
console.log("all checks passed");
