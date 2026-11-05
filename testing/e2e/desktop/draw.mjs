// Drawing in the normal view on the desktop (viewer.md 「기본 보기에서 그리기」): the toolbar's
// 「그리기」 opens the ink tools bar with the pen on, strokes drawn across the slide are written
// into the PPTX file as they end (two strokes in one part), ⌘Z takes the last back, Escape
// turns the pen off with the bar staying, the highlighter draws a part of its own, ⇧⌘I closes
// the bar, ⇧⌘T opens the view tools bar whose 「다음 슬라이드」 moves to the next slide. Each
// check reads the window's names or the file the session wrote.

import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync } from "node:fs";
import { chmodSync, existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { StepError } from "./app.mjs";
import { TEXT_REASON } from "./opening.mjs";
import { DECK_NAME, KEY_CODES, check, label, settle, start, tile, using, waitPosition } from "./helpers.mjs";

/// The pixels of the pen's red (#D13438, drawn pale where a thin stroke's edge is anti-aliased) in
/// `rect` (window points) of the capture, the tile's own border (a darker, browner red) left out.
function redIn(shot, rect) {
  const { data, width, height } = shot.image;
  const [x, y, w, h] = rect.map((v) => Math.round(v * shot.scale));
  let hits = 0;
  for (let j = Math.max(y, 0); j < Math.min(y + h, height); j++) {
    for (let i = Math.max(x, 0); i < Math.min(x + w, width); i++) {
      const k = (j * width + i) * 4;
      if (data[k] >= 185 && data[k + 1] < 160 && data[k + 2] < 160 && data[k] - data[k + 1] > 50) hits++;
    }
  }
  return hits;
}

/// The ink parts the PPTX file `file` holds, read from its entries.
function inkParts(file) {
  const listing = execFileSync("unzip", ["-l", file], { encoding: "utf8" });
  return listing.split("\n").filter((l) => /ppt\/ink\/ink\d+\.xml/.test(l)).length;
}

/// The traces the PPTX file's ink parts hold in all.
function inkTraces(file) {
  const text = execFileSync("unzip", ["-p", file, "ppt/ink/*"], { encoding: "utf8" });
  return (text.match(/<inkml:trace /g) ?? []).length;
}

/// Whether a tool button is published as on (a toggle with its value 1).
function on(node) {
  return node?.value === "1" || node?.selected === true;
}

/// The file's bytes as a digest, to tell a write.
function digest(file) {
  return createHash("sha256").update(readFileSync(file)).digest("hex");
}

export const drawScenarios = [
  {
    id: "desktop/draw-normal",
    async run(ctx) {
      const file = ctx.copy(ctx.decks.featurePptx, `${DECK_NAME}.pptx`);
      const evidence = join(ctx.evidence, "draw-normal");
      mkdirSync(evidence, { recursive: true });
      const named = (id) => ({ name: label(ctx, id) });
      const grip = { name: ctx.t("viewer-show-bar-grip") };
      const before = inkParts(file);
      const traces = inkTraces(file);
      try {
        await using(await start(ctx, { args: [file] }), async (app) => {
          await settle(1500);
          await waitPosition(ctx, app, 1);
          await settle(1000);
          // The slide of the normal view: the widest image named 「슬라이드 1…」.
          const slide = async () => {
            const found = await app.all({ role: "AXImage", contains: ctx.t("viewer-slides-shown", { number: 1 }) });
            const [x, y, w, h] = found.map((n) => n.frame).sort((a, b) => b[2] * b[3] - a[2] * a[3])[0];
            return { at: (sx, sy) => [x + sx * w, y + sy * h] };
          };
          // A tool's button is pressed and the tool waited for to be on before the next drag: a
          // drag the window reads while it is still taking the press is not the tool's.
          const toolOn = async (id, what) => {
            await app.press(named(id), 0, what);
            await app.until(`${what} published as on`, async () => on(await app.find(named(id))), 5000);
          };
          const draw = async (points, what) => {
            const s = await slide();
            await app.path(points.map(([sx, sy]) => s.at(sx, sy)), what, true, 120);
            await settle(800);
          };

          // 「그리기」 opens the ink tools bar and turns the pen on; the view tools bar stays shut.
          await app.press(named("draw"), 0, "the toolbar's 「그리기」");
          await app.waitFor(named("ink-select"), "the ink tools bar's 「잉크 선택」", 5000);
          // The pen the button turned on is published as on before the first drag: a drag the
          // window reads while it is still taking the press is not the pen's.
          await app.until("the pen published as on", async () => on(await app.find(named("pen"))), 5000);
          check((await app.all(grip)).length === 1, "one bar, the ink tools bar, has its grip");
          const listBefore = await app.capture(join(evidence, "ink-bar.png"));

          // A stroke is written into the file at its end; the second goes into the same part.
          await draw([[0.2, 0.3], [0.25, 0.31], [0.3, 0.3], [0.35, 0.31], [0.4, 0.3]], "a pen stroke");
          await app.until("the stroke written into the file", async () => inkTraces(file) === traces + 1, 30000);
          check(inkParts(file) === before + 1, "the stroke is a part of its own");
          await draw([[0.2, 0.5], [0.25, 0.51], [0.3, 0.5], [0.35, 0.51], [0.4, 0.5]], "a second pen stroke");
          await app.until("the second stroke written into the same part", async () => inkTraces(file) === traces + 2, 30000);
          check(inkParts(file) === before + 1, "the second stroke went into the first one's part");
          await app.capture(join(evidence, "two-strokes.png"));

          // The slide list's preview of the slide draws the ink the build now holds, and a change the
          // viewer saved itself is no outside change: the tile does not read 「방금 바뀜」.
          const frameOf = async () => {
            const node = await app.find(tile(1));
            check(node?.frame, "the slide list has no tile 1");
            const [wx, wy] = (await app.window()).frame;
            // Inside the tile's border.
            return [node.frame[0] - wx + 6, node.frame[1] - wy + 6, node.frame[2] - 12, node.frame[3] - 12];
          };
          const preview = await frameOf();
          let listed;
          await app.until("the list's preview of slide 1 drawing the strokes", async () => {
            listed = await app.capture(join(evidence, "list-ink.png"));
            return redIn(listed, preview) > redIn(listBefore, preview) + 3;
          }, 20000);
          const state = await app.find(tile(1));
          check(!`${state.title ?? ""}${state.description ?? ""}`.includes(ctx.t("viewer-slides-state-changed")), "the tile of the slide the viewer saved reads 「방금 바뀜」");
          ctx.rec.notes.push(`slide list preview: ${redIn(listBefore, preview)} pen pixels before the strokes, ${redIn(listed, preview)} after`);

          // ⌘Z takes the last stroke back, one step; ⇧⌘Z draws it again.
          await settle(1000);
          await app.key(KEY_CODES.Z, ["cmd"], "⌘Z");
          await app.until("⌘Z writing the last stroke out", async () => inkTraces(file) === traces + 1, 30000);
          await settle(1000);
          await app.key(KEY_CODES.Z, ["cmd", "shift"], "⇧⌘Z");
          await app.until("⇧⌘Z writing it back", async () => inkTraces(file) === traces + 2, 30000);

          // The picker opens under the bar's colour and width button; the grip's menu folds the
          // bar to its grip, and a press on the folded grip unfolds it. The pen stays on.
          await app.press({ name: ctx.t("viewer-show-color-width") }, 0, "the bar's 「색과 굵기」");
          await app.waitFor({ name: ctx.t("viewer-show-eraser-size") }, "the picker's eraser sizes", 5000).catch(() => undefined);
          await app.capture(join(evidence, "picker.png"));
          await app.key(KEY_CODES.Escape, [], "Esc: the picker closes");
          await settle(400);
          await app.press(grip, 0, "the bar's grip");
          await app.waitFor({ name: ctx.t("viewer-show-bar-fold") }, "the bar menu's 「접기」", 5000);
          await app.capture(join(evidence, "bar-menu.png"));
          await app.press({ name: ctx.t("viewer-show-bar-fold") }, 0, "「접기」");
          await app.waitGone(named("ink-select"), "the bar folded to its grip", 5000);
          await app.capture(join(evidence, "folded.png"));
          await app.press(grip, 0, "the folded grip");
          await app.waitFor(named("ink-select"), "the bar unfolded", 5000);

          // Escape turns the pen off and the bar stays; a drag then writes nothing.
          await app.key(KEY_CODES.Escape, [], "Esc: the pen off");
          await settle(500);
          await app.waitFor(named("ink-select"), "the bar open after Escape", 5000);
          const off = digest(file);
          await draw([[0.2, 0.7], [0.3, 0.71], [0.4, 0.7]], "a drag with the pen off");
          await settle(1500);
          check(digest(file) === off, "a drag with no tool on wrote the file");

          // The highlighter from the bar draws a part of its own.
          await toolOn("highlighter", "the bar's 「형광펜」");
          await draw([[0.2, 0.8], [0.3, 0.8], [0.4, 0.8]], "a highlighter stroke");
          await app.until("the highlighter's part written", async () => inkParts(file) === before + 2, 30000);

          // The bar's menu puts it along the top edge, the highlighter on; 「왼쪽에 두기」 puts it back.
          await app.press(grip, 0, "the bar's grip");
          await app.waitFor({ name: ctx.t("viewer-show-bar-to-top") }, "the bar menu's 「위쪽에 두기」", 5000);
          await app.press({ name: ctx.t("viewer-show-bar-to-top") }, 0, "「위쪽에 두기」");
          await settle(800);
          await app.capture(join(evidence, "bar-top.png"));
          check(on(await app.find(named("highlighter"))), "the highlighter is not published as on on the bar along the top");
          const [first, last] = [await app.find(named("pen")), await app.find(named("clear-ink"))];
          check(last.frame[0] - first.frame[0] > 400 && Math.abs(last.frame[1] - first.frame[1]) < 8, "the bar is not laid along the top edge");
          await app.press(grip, 0, "the bar's grip, along the top");
          await app.press({ name: ctx.t("viewer-show-bar-to-left") }, 0, "「왼쪽에 두기」");
          await app.waitFor(named("ink-select"), "the bar at the left again", 5000);

          // The segment eraser from the bar takes a stroke whole where nothing crosses it.
          await toolOn("segment-eraser", "the bar's 「세그먼트 지우개」");
          await settle(600);
          await app.capture(join(evidence, "segment-eraser.png"));
          check(on(await app.find(named("segment-eraser"))), "the bar's 「세그먼트 지우개」 is not published as on");
          const kept = inkTraces(file);
          // A drag the window reads while it is still busy with the bar's press can be lost: a
          // person would drag again, so the scenario does, up to three times.
          for (let tries = 0; tries < 3 && inkTraces(file) >= kept; tries++) {
            await draw([[0.3, 0.75], [0.3, 0.85]], "a segment eraser drag across the highlighter's stroke");
            await settle(2500);
          }
          await app.until("the segment eraser written into the file", async () => inkTraces(file) < kept, 30000);

          // 「잉크 선택」: a lasso drawn round the first stroke and still held (the tool's drag is no text
          // selection), then let go: the stroke is picked and Delete takes it out of the file.
          await toolOn("ink-select", "the bar's 「잉크 선택」");
          const lasso = await slide();
          // Each side in eight steps: the window samples the pointer once a frame.
          const corners = [[0.15, 0.22], [0.47, 0.22], [0.47, 0.38], [0.15, 0.38], [0.16, 0.23]];
          const ring = [];
          for (let i = 0; i + 1 < corners.length; i++) {
            for (let k = 0; k < 8; k++) {
              const t = k / 8;
              ring.push(lasso.at(corners[i][0] + (corners[i + 1][0] - corners[i][0]) * t, corners[i][1] + (corners[i + 1][1] - corners[i][1]) * t));
            }
          }
          ring.push(lasso.at(corners[4][0], corners[4][1]));
          await app.path(ring, "a lasso round the first stroke", false, 120);
          await settle(500);
          await app.capture(join(evidence, "lasso.png"));
          check(on(await app.find(named("ink-select"))), "the bar's 「잉크 선택」 is not published as on while the lasso is drawn");
          await app.release(ring[ring.length - 1][0], ring[ring.length - 1][1], "the lasso let go");
          await settle(800);
          const picked = inkTraces(file);
          await app.key(KEY_CODES.Delete, [], "Delete");
          await app.until("the picked stroke taken out of the file", async () => inkTraces(file) < picked, 30000);

          // ⇧⌘T opens the view tools bar: its 「다음 슬라이드」 moves on.
          await app.key(KEY_CODES.T, ["cmd", "shift"], "⇧⌘T");
          await app.until("the view tools bar's grip", async () => (await app.all(grip)).length === 2, 5000);
          await app.capture(join(evidence, "two-bars.png"));
          const next = await app.all(named("next-slide"));
          check(next.length >= 1, "a 「다음 슬라이드」 button");
          await app.press(named("next-slide"), next.length - 1, "the view bar's 「다음 슬라이드」");
          await app.waitFor({ role: "AXImage", contains: ctx.t("viewer-slides-shown", { number: 2 }) }, "slide 2", 10000);

          // ⇧⌘I closes the ink tools bar and the pen with it.
          await app.key(KEY_CODES.I, ["cmd", "shift"], "⇧⌘I");
          await app.waitGone(named("ink-select"), "the ink tools bar closed", 5000);
          await app.capture(join(evidence, "bar-closed.png"));
          ctx.rec.notes.push(`ink parts in the file: ${before} before, ${inkParts(file)} at the end; traces ${traces} before, ${inkTraces(file)} at the end`);
        });
      } catch (e) {
        throw e instanceof StepError ? e : new StepError(String(e?.message ?? e));
      }
    },
  },
];

/// The strip at the top of the slide area where the window's message bar stands.
const MESSAGE_STRIP = [252, 73, 1348, 44];

/// Draws one stroke across the first slide with the pen and waits for the bar 「잉크를 저장하지
/// 못했습니다」 with one of `reasons`; holds the bar to `frame`, and checks that the stroke is gone and the
/// pen is off.
async function refused(ctx, app, evidence, reasons, frame, slug) {
  const named = (id) => ({ name: label(ctx, id) });
  await app.press(named("draw"), 0, "the toolbar's 「그리기」");
  await app.waitFor(named("ink-select"), "the ink tools bar", 5000);
  const found = await app.all({ role: "AXImage", contains: ctx.t("viewer-slides-shown", { number: 1 }) });
  const [x, y, w, h] = found.map((n) => n.frame).sort((a, b) => b[2] * b[3] - a[2] * a[3])[0];
  const [wx, wy] = (await app.window()).frame;
  const strip = [x - wx + 0.15 * w, y - wy + 0.2 * h, 0.3 * w, 0.2 * h];
  const clean = redIn(await app.capture(join(evidence, `${slug}-before.png`)), strip);
  await app.path([[0.2, 0.3], [0.25, 0.31], [0.3, 0.3], [0.35, 0.31], [0.4, 0.3]].map(([sx, sy]) => [x + sx * w, y + sy * h]), "a pen stroke");
  const head = ctx.t("viewer-ink-failed", { reason: "" }).trim();
  const bar = await app.waitFor({ role: "AXStaticText", contains: head }, `the bar 「${head}」`, 30000);
  ctx.rec.notes.push(`the bar reads 「${bar.value}」`);
  check(reasons.some((r) => bar.value.includes(r)), `the bar's reason is not one of ${JSON.stringify(reasons)}: ${bar.value}`);
  await settle(800);
  const shot = await app.capture(join(evidence, `${slug}.png`));
  await ctx.compare(ctx.rec, shot, frame, {
    regions: [MESSAGE_STRIP],
    tolerance: 0.2,
    reason: `${TEXT_REASON}; the message bar alone: its sentence names this run's file and reason`,
    ignore: [/^잉크를 저장하지 못했습니다\./, /파일에 쓸 수 없습니다/, /^슬라이드 \d/],
  });
  check(!on(await app.find(named("pen"))), "the pen is still on after the stroke was refused");
  const left = redIn(shot, strip);
  check(left <= clean + 2, `the refused stroke is still on the slide (${left} pen pixels, ${clean} before)`);
}

export const drawRefusedScenarios = [
  {
    // A slide that holds the most strokes it may (1024, as the show's slides do) takes no more:
    // the window takes the stroke off the screen, keeps the tool on and says so on the bar.
    id: "desktop/draw-full",
    async run(ctx) {
      const file = ctx.copy(ctx.decks.featurePptx, `${DECK_NAME}.pptx`);
      const evidence = join(ctx.evidence, "draw-full");
      mkdirSync(evidence, { recursive: true });
      const named = (id) => ({ name: label(ctx, id) });
      const limit = 1024;
      const before = inkTraces(file);
      await using(await start(ctx, { args: [file] }), async (app) => {
        await settle(1500);
        await waitPosition(ctx, app, 1);
        await settle(1000);
        await app.press(named("draw"), 0, "the toolbar's 「그리기」");
        await app.waitFor(named("ink-select"), "the ink tools bar", 5000);
        const found = await app.all({ role: "AXImage", contains: ctx.t("viewer-slides-shown", { number: 1 }) });
        const [x, y, w, h] = found.map((n) => n.frame).sort((a, b) => b[2] * b[3] - a[2] * a[3])[0];
        // Short strokes in rows, each of its own, until the bar says the slide takes no more. A
        // stroke whose press and release land in one frame is no stroke, so the number drawn is
        // not the number the slide takes: the strokes go on a little past the limit at most.
        const full = { role: "AXStaticText", contains: ctx.t("viewer-ink-full") };
        let drawn = 0;
        while (drawn < limit + 400) {
          const sx = 0.1 + 0.6 * ((drawn % 32) / 32);
          const sy = 0.1 + 0.8 * (Math.floor(drawn / 32) / 43);
          await app.path([[sx, sy], [sx + 0.006, sy + 0.004], [sx + 0.012, sy]].map(([px, py]) => [x + px * w, y + py * h]), `stroke ${drawn + 1}`);
          drawn++;
          await sleep(20);
          if (drawn >= limit - 100 && drawn % 25 === 0 && (await app.find(full))) break;
        }
        ctx.rec.notes.push(`${drawn} strokes drawn`);
        await settle(3000);
        await app.capture(join(evidence, "after-strokes.png"));
        ctx.rec.notes.push(`after the strokes: ${inkTraces(file) - before} written`);
        const bar = await app.waitFor(full, "the bar 「이 슬라이드에는 잉크를 더 그릴 수 없습니다.」", 30000);
        ctx.rec.notes.push(`the bar reads 「${bar.value}」`);
        await app.until("the strokes written into the file", async () => inkTraces(file) - before >= limit - 40, 120000);
        await settle(2000);
        const kept = inkTraces(file) - before;
        ctx.rec.notes.push(`${kept} written`);
        check(kept <= limit, `the slide took ${kept} strokes, past its limit ${limit}`);
        check(kept >= limit - 40, `the slide took only ${kept} strokes of ${limit}`);
        check(on(await app.find(named("pen"))), "the pen went off with the refused stroke");
        const shot = await app.capture(join(evidence, "full.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 그리기 · 슬라이드의 잉크 한도", {
          regions: [MESSAGE_STRIP],
          tolerance: 0.2,
          reason: `${TEXT_REASON}; the message bar alone`,
          ignore: [/^슬라이드 \d/],
        });
      });
    },
  },
  {
    // A slide authored in the deck's code takes no ink element: the session refuses the stroke, the
    // window takes it off the screen, turns the tool off and says why.
    id: "desktop/draw-authored",
    async run(ctx) {
      const folder = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      const evidence = join(ctx.evidence, "draw-authored");
      mkdirSync(evidence, { recursive: true });
      await using(await start(ctx, { args: [folder] }), async (app) => {
        await settle(1500);
        await waitPosition(ctx, app, 1);
        await settle(1000);
        await refused(ctx, app, evidence, ["직접 작성한 슬라이드"], "뷰어 · 그리기 · 직접 작성한 슬라이드", "authored");
      });
    },
  },
  {
    // A stroke that cannot be written (the folder takes no new file): the stroke is not kept, the
    // tool goes off, the bar says why, and the file stays as it was; the tool turned on again tries
    // again.
    id: "desktop/draw-unsaved",
    async run(ctx) {
      const file = ctx.copy(ctx.decks.featurePptx, `${DECK_NAME}.pptx`);
      const evidence = join(ctx.evidence, "draw-unsaved");
      mkdirSync(evidence, { recursive: true });
      const folder = dirname(file);
      const before = digest(file);
      // The folder is read-only for as long as the viewer has the file, and restored after: the
      // lane clears its scratch folder by deleting it.
      chmodSync(folder, 0o555);
      try {
        await using(await start(ctx, { args: [file] }), async (app) => {
          await settle(1500);
          await waitPosition(ctx, app, 1);
          await settle(1000);
          await refused(ctx, app, evidence, [ctx.t("viewer-reason-write-denied")], "뷰어 · 그리기 · 저장하지 못함", "unsaved");
          check(digest(file) === before, "the file changed though the write was refused");
        });
      } finally {
        if (existsSync(folder)) chmodSync(folder, 0o755);
      }
    },
  },
];
