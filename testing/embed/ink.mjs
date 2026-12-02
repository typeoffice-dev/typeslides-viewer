// Drives the ink of the embedding's reference page (build.sh) in headless Chrome the way a host
// does: `setInk` turns a tool on, real pointer input draws, and the viewer says what happened
// through the state (`ink`, `dirty`, `canUndo`, `canRedo`) and the events (`ink`, `ink-saved`).
// Checked:
//
// - a stroke drawn with the mouse changes the deck: the canvas differs, the `ink` and `ink-saved`
//   events name the stroke, the state is dirty and can undo;
// - `exportPptx` writes the stroke into the package, and a second view that opens those bytes
//   shows the same slide as the first view does;
// - undo and redo return the canvas to the slide without and with the stroke, and `dirty` says
//   whether the deck differs from what `exportPptx` wrote last;
// - a view of the same deck bytes beside the first is independent: a stroke in one leaves the
//   other's canvas, state and events alone;
// - `inkTarget: "host"` writes nothing: the stroke reaches the host as an `ink` event, the package
//   `exportPptx` gives is the one that was opened, and `inkStrokes` and `setInkStrokes` hand the
//   viewer's strokes out and back;
// - a pen that reports pressure through the page's pointer events gives the stroke its pressures;
// - `setInk(null)` ends the ink, and a refused option has a code.
//
//   npm ci && node ink.mjs --dist <page folder> --fonts <app font folder> --deck <pptx> \
//       [--chrome <binary>] [--shots <folder for a PNG of each canvas the checks compare>]
//
// The deck is the two-slide deck in ink-deck/ (`typeslides export ink-deck <out.pptx>`).

import { copyFileSync, writeFileSync } from "node:fs";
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

copyFileSync(args.deck, join(args.dist, "deck.pptx"));
const server = await serve(args.dist, args.fonts);
const base = `http://127.0.0.1:${server.address().port}`;
const browser = await chromium.launch({
  executablePath: args.chrome ?? DEFAULT_CHROME,
  args: RENDER_ARGS,
});
const page = await browser.newPage({ viewport: { width: 1400, height: 800 } });
const problems = [];
page.on("crash", () => problems.push("page crashed"));
page.on("pageerror", (e) => problems.push(`pageerror ${e.message}`));
page.on("console", (m) => m.type() === "error" && problems.push(`console ${m.text()}`));

await page.goto(`${base}/reference.html`);
await page.waitForFunction(() => globalThis.views?.length === 1, null, { timeout: 60000 });
await page.locator("#second").check();
await page.waitForFunction(() => globalThis.views.length === 2, null, { timeout: 60000 });

/** Runs `source` in the page. */
const inPage = (source, ...rest) =>
  page.evaluate(`(async (...rest) => { ${source} })(...${JSON.stringify(rest)})`);
const settle = (ms = 700) => page.waitForTimeout(ms);
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
let shotNumber = 0;
const canvasHash = async (i) => {
  const png = await page.locator("canvas").nth(i).screenshot();
  if (args.shots) writeFileSync(join(args.shots, `${String(++shotNumber).padStart(2, "0")}-view${i}.png`), png);
  return sha(png);
};

// The events of both views, with a stroke's arrays reduced to what the checks read.
await inPage(`
  globalThis.seen = [];
  views.forEach((view, i) => view.onEvent((e) => {
    if (!e.type.startsWith("ink")) return;
    const row = { view: i, type: e.type, slide: e.slide, saved: e.saved, code: e.code };
    if (e.type === "ink") {
      row.tool = e.tool;
      row.points = e.points.length / 2;
      row.pressure = e.pressure ? Array.from(e.pressure) : null;
    }
    seen.push(row);
  }));
  const bytes = new Uint8Array(await (await fetch("/deck.pptx")).arrayBuffer());
  globalThis.original = bytes;
  await Promise.all(views.map((view) => view.open(bytes, { name: "deck.pptx" })));`);
const opened = await inPage("return views.map((v) => v.state().slides);");
check(opened[0] === 2 && opened[1] === 2, "both views hold the deck (2 slides each)");
await settle(1500);

const state = (i) => inPage(`return views[${i}].state();`);
const events = (i, type) =>
  inPage(`return seen.filter((e) => e.view === ${i} && (${JSON.stringify(type)} === null || e.type === ${JSON.stringify(type)}));`);
const clearEvents = () => inPage("seen.length = 0;");

/** The middle of the slide on the canvas, where the deck's text does not reach. */
const middle = async (i) => {
  const box = await page.locator("canvas").nth(i).boundingBox();
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 + 60 };
};
/** A mouse stroke across the middle of canvas `i`, one pointer position per frame. */
const stroke = async (i, dy = 0) => {
  const { x, y } = await middle(i);
  await page.mouse.move(x - 160, y + dy);
  await page.mouse.down();
  for (let step = 1; step <= 12; step++) {
    await page.mouse.move(x - 160 + step * 26, y + dy + Math.sin(step / 2) * 30);
    await page.waitForTimeout(40);
  }
  await page.mouse.up();
  await settle();
};

// No tool, no ink, nothing to undo.
const idle = await state(0);
check(idle.ink === null && idle.dirty === false && idle.canUndo === false, "a fresh view has no ink tool, is not dirty, has nothing to undo");
const plain = await canvasHash(0);

// A tool on: the state names it.
await inPage('await views[0].setInk({ tool: "pen", color: [255, 0, 0], width: "thick" });');
const tool = (await state(0)).ink;
check(tool?.tool === "pen" && tool.color.join() === "255,0,0" && tool.target === "deck", `setInk turns the pen on: ${JSON.stringify(tool)}`);
const refused = await inPage('try { await views[0].setInk({ width: "huge" }); return "ran"; } catch (e) { return e.code; }');
check(refused === "bad-arguments", `a width the viewer lacks is refused: ${refused}`);
check((await state(0)).ink?.tool === "pen", "a refused option leaves the tool as it was");

// A stroke with the mouse.
await clearEvents();
await stroke(0);
const drawn = await state(0);
const told = await events(0, "ink");
const saved = await events(0, "ink-saved");
check(told.length === 1 && told[0].slide === 0 && told[0].tool === "pen" && told[0].points >= 4, `one ink event names the stroke: ${JSON.stringify(told.map((e) => ({ slide: e.slide, points: e.points })))}`);
check(saved.length >= 1 && saved.every((e) => e.saved === "memory"), `the ink-saved event says the slide's ink is held in memory: ${JSON.stringify(saved)}`);
check(drawn.dirty === true && drawn.canUndo === true && drawn.canRedo === false, "the state is dirty and can undo");
check((await events(1, null)).length === 0, "the other view heard nothing");
await inPage('await views[0].setInk(null);');
check((await state(0)).ink === null, "setInk(null) ends the ink");
await settle();
const inked = await canvasHash(0);
check(inked !== plain, "the canvas shows the stroke");

// Export, and open the bytes in the other view.
const exported = await inPage(`
  const out = await views[0].exportPptx();
  globalThis.exportedBytes = out.bytes;
  return { head: String.fromCharCode(...out.bytes.slice(0, 2)), size: out.bytes.length, name: out.name, warnings: out.warnings,
           hash: Array.from(new Uint8Array(await crypto.subtle.digest("SHA-256", out.bytes))).map((b) => b.toString(16).padStart(2, "0")).join("") };`);
check(exported.head === "PK" && exported.name === "deck.pptx" && Array.isArray(exported.warnings), `exportPptx resolves with the package (${exported.size} bytes)`);
check(exported.hash !== sha(await inPage("return Array.from(original);").then((a) => Buffer.from(a))), "the exported package differs from the opened one");
const before = await canvasHash(1);
check(before === plain, "the other view still shows the slide without the stroke");
await inPage("await views[1].open(exportedBytes, { name: 'exported.pptx' });");
await settle(1500);
const after = await canvasHash(1);
check(after !== before, "the exported package shows the stroke in another view");
if (args.shots) { await page.locator("canvas").nth(0).screenshot({ path: join(args.shots, "live.png") }); await page.locator("canvas").nth(1).screenshot({ path: join(args.shots, "exported.png") }); }
check(after === inked, "the other view draws the slide as the first view does");
check((await state(1)).dirty === false, "a view that opened the exported package is not dirty");

// Undo and redo.
await inPage('await views[0].run("undo-ink");');
await settle();
const undone = await state(0);
check(undone.canUndo === false && undone.canRedo === true && undone.dirty === true, "undo-ink: nothing left to undo, can redo, and the deck differs from the export");
check((await canvasHash(0)) === plain, "undo-ink returns the canvas to the slide without the stroke");
await inPage('await views[0].run("redo-ink");');
await settle();
const redone = await state(0);
check(redone.canUndo === true && redone.canRedo === false && redone.dirty === false, "redo-ink: can undo again and the deck is the one exported");
check((await canvasHash(0)) === inked, "redo-ink returns the canvas to the slide with the stroke");

// Two views of the same bytes are independent.
await inPage("await views[1].open(original, { name: 'deck.pptx' });");
await settle(1500);
const first = await canvasHash(0);
await clearEvents();
await inPage('await views[1].setInk({ tool: "highlighter", color: [255, 200, 0] });');
await stroke(1, -90);
check((await state(1)).dirty === true && (await state(1)).ink?.tool === "highlighter", "a stroke in the second view makes it dirty");
check((await canvasHash(0)) === first, "the first view's canvas is as it was");
check((await events(0, null)).length === 0 && (await events(1, "ink")).length === 1, "only the second view heard its stroke");
check((await state(0)).ink === null && (await state(0)).dirty === false, "the first view keeps its own state");
// A stroke undone in a deck nothing was exported from leaves nothing to export.
await inPage('await views[1].run("undo-ink");');
await settle();
const takenBack = await state(1);
check(takenBack.dirty === false && takenBack.canUndo === false && takenBack.canRedo === true, "undoing the only stroke of a deck never exported leaves it not dirty");
await inPage('await views[1].setInk(null);');

// The host's target: the viewer holds the strokes, the deck is not written.
await inPage("await views[0].open(original, { name: 'deck.pptx' });");
await settle(1500);
await clearEvents();
await inPage('await views[0].setInk({ tool: "pen", color: [0, 0, 255], width: "medium", inkTarget: "host" });');
check((await state(0)).ink?.target === "host", "inkTarget host is in the state");
await stroke(0, 20);
const toHost = await events(0, "ink");
check(toHost.length === 1 && toHost[0].points >= 4, "the stroke reaches the host as an ink event");
check((await events(0, "ink-saved")).length === 0, "nothing is written to the deck");
check((await state(0)).dirty === false, "the deck is not dirty");
await inPage('await views[0].setInk(null);');
const unchanged = await inPage(`
  const out = await views[0].exportPptx();
  return out.bytes.length === original.length && out.bytes.every((b, i) => b === original[i]);`);
check(unchanged === true, "exportPptx gives the package that was opened");
const held = await inPage("const s = await views[0].inkStrokes(0); return s.map((x) => ({ slide: x.slide, tool: x.tool, color: x.color, points: x.points.length / 2 }));");
check(held.length === 1 && held[0].color.join() === "0,0,255", `inkStrokes(0) hands the stroke out: ${JSON.stringify(held)}`);
const drawnHost = await canvasHash(0);
check(drawnHost !== plain, "the viewer draws the held stroke");
await inPage("globalThis.heldStrokes = await views[0].inkStrokes(0); await views[0].setInkStrokes(0, []);");
await settle();
const left = await inPage("return (await views[0].inkStrokes(0)).length;");
check(left === 0, `setInkStrokes with none clears the held strokes (${left} left)`);
check((await canvasHash(0)) === plain, "the canvas shows the slide without them");
await inPage("await views[0].setInkStrokes(0, heldStrokes);");
await settle();
check((await canvasHash(0)) === drawnHost, "setInkStrokes with the strokes put back draws them again");

// A pen reports its pressure through the page's pointer events.
await inPage("await views[0].open(original, { name: 'deck.pptx' });");
await settle(1500);
await clearEvents();
await inPage('await views[0].setInk({ tool: "pen", color: [0, 128, 0], width: "thick" });');
const cdp = await page.context().newCDPSession(page);
const { x, y } = await middle(0);
const pen = (type, px, py, force) =>
  cdp.send("Input.dispatchMouseEvent", {
    type, x: px, y: py, button: type === "mouseMoved" ? "none" : "left", buttons: type === "mouseReleased" ? 0 : 1,
    clickCount: type === "mouseMoved" ? 0 : 1, pointerType: "pen", force,
  });
await cdp.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: x - 160, y: y + 40, pointerType: "pen" });
await pen("mousePressed", x - 160, y + 40, 0.2);
for (let step = 1; step <= 12; step++) {
  await pen("mouseMoved", x - 160 + step * 26, y + 40, 0.2 + step * 0.06);
  await page.waitForTimeout(40);
}
await pen("mouseReleased", x + 152, y + 40, 0);
await settle();
const penStroke = (await events(0, "ink"))[0];
const pressures = penStroke?.pressure ?? [];
check(penStroke && pressures.length === penStroke.points, "the pen's stroke has a pressure for each point");
check(pressures.length > 1 && Math.max(...pressures) - Math.min(...pressures) > 0.1, `the pressures follow the pen: ${pressures.map((p) => p.toFixed(2)).join(" ")}`);
await inPage('await views[0].setInk(null);');

check(problems.length === 0, `no console errors or page errors${problems.length ? `: ${problems.join(" | ")}` : ""}`);
await browser.close();
server.close();
if (failures.length) {
  console.error(`${failures.length} check(s) failed`);
  process.exit(1);
}
console.log("all checks passed");
