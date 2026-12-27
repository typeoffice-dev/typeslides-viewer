// Checks the animation display of the embedding (docs/design/embedding.md 「애니메이션 표시」) in
// headless Chrome on the reference page: the order tags are drawn over the canvas and only
// there, the effect rows are the slide's own in order, a press on a tag is told as
// `effectSelected` and `selectEffect` selects the shape the state names, the slide's animations
// play and stop with `effectsPlaying` and `effectsEnded`, and every refusal carries its code.
//
//   (cd .. && npm ci) && node animations.mjs --dist <page folder> --fonts <app font folder> \
//       --deck <pptx of the builder's quarterly deck, which `typeslides export` writes>
//       [--chrome <binary>]
//
// The deck's `motion` slide holds ten effects on five shapes: a title, two text boxes, a box and
// a picture, in six click steps.

import { copyFileSync } from "node:fs";
import { basename, join } from "node:path";

import { chromium } from "playwright-core";

import { DEFAULT_CHROME, RENDER_ARGS, decodePng, serve } from "../web-first-paint/page.mjs";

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
const page = await browser.newPage({ viewport: { width: 1400, height: 800 } });
page.on("pageerror", (e) => problems.push(`pageerror ${e.message}`));
page.on("console", (m) => m.type() === "error" && problems.push(`console ${m.text()}`));

/** Runs `source` in the page with `view` and the events the view told since `mark()`. */
const inPage = (source, argument) =>
  page.evaluate(`(async (argument) => { const view = globalThis.views[0]; ${source} })(${JSON.stringify(argument ?? null)})`);
/** What a call rejects with, or null when it resolves. */
const refusal = (call) =>
  inPage(`try { await (${call}); return null; } catch (e) { return e.code ?? String(e); }`);
const frames = () => page.evaluate("new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))");
const shot = async () => decodePng(await page.locator("#views canvas").screenshot());
const events = () =>
  inPage(`const taken = globalThis.__events.splice(0); return taken;`);

try {
  await page.goto(`http://127.0.0.1:${server.address().port}/reference.html`);
  await page.waitForFunction(() => globalThis.views?.length === 1 && globalThis.views[0].state() !== null, null, { timeout: 60000 });
  const animated = await inPage(
    `
    globalThis.__events = [];
    view.onEvent((e) => globalThis.__events.push(e));
    const bytes = new Uint8Array(await (await fetch(argument)).arrayBuffer());
    await view.open(bytes, { name: "quarterly.pptx" });
    await view.built();
    for (let i = 0; i < view.state().slides; i++) {
      if ((await view.effects(i)).length > 0) return i;
    }
    return -1;
  `,
    `/${basename(args.deck)}`,
  );
  check(animated >= 0, `a slide of the deck has effects (slide ${animated})`);
  await inPage(`await view.goTo(argument, { drawn: true });`, animated);

  // The rows.
  const rows = await inPage(`return await view.effects();`);
  check(rows.length === 10, `ten effect rows (${rows.length})`);
  check(rows.every((r, i) => r.index === i && /^\d+$/.test(r.shape)), "the rows are numbered in order and name their shape as the file has it");
  check(
    JSON.stringify(rows.map((r) => r.start)) ===
      JSON.stringify(["click", "with", "after", "click", "after", "click", "with", "click", "click", "click"]),
    "how each effect starts",
  );
  check(JSON.stringify(rows.map((r) => r.step)) === JSON.stringify([1, 1, 1, 2, 2, 3, 3, 4, 5, 6]), "the click steps");
  check(rows.every((r) => r.tag === r.step && r.trigger === null), "a tag shows its click step, no click on a shape starts one");
  check(rows.slice(0, 9).every((r) => r.class === "entrance") && rows[9].class === "exit", "nine entrances and the last effect exits");
  check(
    rows[0].shape === rows[7].shape && rows[0].shape === rows[9].shape && rows[1].shape === rows[5].shape && rows[2].shape === rows[6].shape && new Set(rows.map((r) => r.shape)).size === 5,
    "effects of one shape name the same shape: five shapes",
  );
  check(rows[0].name === "진행 순서" && rows[1].name === "채우기 없음" && rows[2].name === "채우기 있음", "a shape is named by its words");
  check(rows.every((r) => r.key && r.playable && !r.selected), "every row has its key, plays, and none is selected");
  check((await inPage(`return await view.effects(0);`)).length === 0 || animated === 0, "a slide without animations has no rows");
  check((await refusal(`view.effects(9999)`)) === "no-slide", "rows of a slide the deck lacks: no-slide");
  check((await refusal(`view.effects("x")`)) === "bad-arguments", "rows of a slide that is not a number: bad-arguments");

  // The tags, drawn over the canvas and nowhere else.
  await frames();
  const without = await shot();
  check((await inPage(`return view.state().animationTags;`)) === false, "the tags are off by default");
  await inPage(`await view.setAnimationTags(true);`);
  await frames();
  const tagged = await shot();
  check((await inPage(`return view.state().animationTags;`)) === true, "setAnimationTags(true) is the state's animationTags");
  const mask = new Uint8Array(without.width * without.height);
  let differing = 0;
  for (let i = 0; i < mask.length; i++) {
    const p = i * 4;
    if (without.pixels[p] !== tagged.pixels[p] || without.pixels[p + 1] !== tagged.pixels[p + 1] || without.pixels[p + 2] !== tagged.pixels[p + 2]) {
      mask[i] = 1;
      differing++;
    }
  }
  check(differing > 0, `the tags are drawn: ${differing} pixels differ`);
  // The connected groups of changed pixels are the tags: each of the five shapes has one.
  const groups = [];
  const seen = new Uint8Array(mask.length);
  for (let start = 0; start < mask.length; start++) {
    if (!mask[start] || seen[start]) continue;
    const box = { minX: Infinity, minY: Infinity, maxX: -1, maxY: -1, pixels: 0 };
    const stack = [start];
    seen[start] = 1;
    while (stack.length) {
      const at = stack.pop();
      const [x, y] = [at % without.width, Math.floor(at / without.width)];
      box.minX = Math.min(box.minX, x);
      box.maxX = Math.max(box.maxX, x);
      box.minY = Math.min(box.minY, y);
      box.maxY = Math.max(box.maxY, y);
      box.pixels++;
      for (const [dx, dy] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
        const [nx, ny] = [x + dx, y + dy];
        const next = ny * without.width + nx;
        if (nx >= 0 && ny >= 0 && nx < without.width && ny < without.height && mask[next] && !seen[next]) {
          seen[next] = 1;
          stack.push(next);
        }
      }
    }
    groups.push(box);
  }
  const tagGroups = groups.filter((g) => g.pixels >= 20);
  check(tagGroups.length >= 5 && tagGroups.every((g) => g.maxX - g.minX < 200 && g.maxY - g.minY < 60), `the changes are tag-sized boxes (${tagGroups.length})`);
  const canvasBox = await page.locator("#views canvas").boundingBox();

  // A press on a tag selects its shape and is told; selectEffect selects the shape the state names.
  await events();
  let pressed = null;
  for (const g of tagGroups) {
    await page.mouse.click(canvasBox.x + (g.minX + g.maxX) / 2, canvasBox.y + (g.minY + g.maxY) / 2);
    await frames();
    const told = (await events()).filter((e) => e.type === "effectSelected" && e.shape !== null);
    if (told.length > 0) {
      pressed = told.at(-1);
      break;
    }
  }
  check(pressed !== null && rows.some((r) => r.shape === pressed.shape && r.index === pressed.index), "a press on a tag tells effectSelected with its shape and first effect");
  const state = await inPage(`return view.state();`);
  const row = rows.find((r) => r.shape === pressed?.shape);
  check(row && state.selection === row.key, "the state's selection is the key of the effect's shape");
  const lit = await inPage(`return (await view.effects()).map((r) => r.selected);`);
  check(lit.every((on, i) => on === (rows[i].shape === pressed?.shape)), "the rows of the shape selected are selected");

  const other = rows.find((r) => r.shape !== pressed?.shape && r.start === "click");
  await inPage(`await view.selectEffect(argument);`, other.shape);
  const told = (await events()).filter((e) => e.type === "effectSelected");
  check(told.at(-1)?.shape === other.shape && told.at(-1)?.index === rows.findIndex((r) => r.shape === other.shape), "selectEffect selects the shape and tells it");
  check((await inPage(`return view.state().selection;`)) === other.key, "selectEffect is the state's selection");
  await inPage(`await view.selectEffect(null);`);
  const cleared = (await events()).filter((e) => e.type === "effectSelected");
  check(cleared.at(-1)?.shape === null && cleared.at(-1)?.index === null, "selectEffect(null) tells that no shape with an effect is selected");
  check((await inPage(`return view.state().selection;`)) === null, "and clears the state's selection");
  check((await refusal(`view.selectEffect("999999")`)) === "no-effect", "a shape with no effect: no-effect");

  // The command toggles the tags, and turning them off gives the first picture back.
  await inPage(`await view.setAnimationTags(false);`);
  await frames();
  check((await shot()).pixels.equals(without.pixels), "with the tags off the canvas is as it was");
  await inPage(`await view.run("animations");`);
  check((await inPage(`return view.state().animationTags;`)) === true, "run('animations') turns the tags on");
  await inPage(`await view.run("animations");`);
  check((await inPage(`return view.state().animationTags;`)) === false, "and off");

  // The play.
  await events();
  await inPage(`await view.playEffects();`);
  check((await inPage(`return view.state().effectsPlaying;`)) === true, "playEffects is the state's effectsPlaying");
  await inPage(`await view.stopEffects();`);
  const stopped = await events();
  check((await inPage(`return view.state().effectsPlaying;`)) === false, "stopEffects ends it");
  check(stopped.some((e) => e.type === "effectsEnded" && e.reason === "api"), "effectsEnded tells why: api");
  check(stopped.some((e) => e.type === "state" && e.changed.includes("effectsPlaying")), "the state event names effectsPlaying");
  await inPage(`await view.playEffects({ from: 7 });`);
  await page.waitForFunction(() => globalThis.__events.some((e) => e.type === "effectsEnded"), null, { timeout: 60000 });
  const settled = (await events()).filter((e) => e.type === "effectsEnded");
  check(settled.length === 1 && settled[0].reason === "settled", "a play from effect 7 settles by itself");
  await inPage(`await view.playEffects();`);
  await inPage(`await view.goTo(0);`);
  const left = (await events()).filter((e) => e.type === "effectsEnded");
  check(left.length === 1 && left[0].reason === "slide", "another slide ends the play: slide");
  check((await refusal(`view.playEffects()`)) === "no-effects", "a slide without animations: no-effects");
  await inPage(`await view.goTo(argument, { drawn: true });`, animated);
  check((await refusal(`view.playEffects({ from: 99 })`)) === "bad-arguments", "an effect that is not there: bad-arguments");
  check((await refusal(`view.playEffects({ from: "x" })`)) === "bad-arguments", "from that is not an index: bad-arguments");
  await inPage(`await view.run("sorter");`);
  check((await refusal(`view.playEffects()`)) === "not-normal", "another mode: not-normal");
  check((await refusal(`view.selectEffect(null)`)) === "not-normal", "selecting in another mode: not-normal");
  check((await inPage(`return (await view.effects(argument)).length;`, animated)) === 10, "rows are read in any mode");
} finally {
  await browser.close();
  server.close();
}
check(problems.length === 0, `the page logged no error${problems.length ? `: ${problems.join("; ")}` : ""}`);
if (failures.length) {
  console.log(`\n${failures.length} check(s) failed`);
  process.exit(1);
}
