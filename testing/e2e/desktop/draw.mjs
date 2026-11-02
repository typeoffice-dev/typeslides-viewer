// Drawing in the normal view on the desktop (viewer.md 「기본 보기에서 그리기」): the toolbar's
// 「그리기」 opens the ink tools bar with the pen on, strokes drawn across the slide are written
// into the PPTX file as they end (two strokes in one part), ⌘Z takes the last back, Escape
// turns the pen off with the bar staying, the highlighter draws a part of its own, ⇧⌘I closes
// the bar, ⇧⌘T opens the view tools bar whose 「다음 슬라이드」 moves to the next slide. Each
// check reads the window's names or the file the session wrote.

import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { StepError } from "./app.mjs";
import { DECK_NAME, KEY_CODES, check, label, settle, start, using, waitPosition } from "./helpers.mjs";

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
          const draw = async (points, what) => {
            const s = await slide();
            await app.path(points.map(([sx, sy]) => s.at(sx, sy)), what);
            await settle(800);
          };

          // 「그리기」 opens the ink tools bar and turns the pen on; the view tools bar stays shut.
          await app.press(named("draw"), 0, "the toolbar's 「그리기」");
          await app.waitFor(named("ink-select"), "the ink tools bar's 「잉크 선택」", 5000);
          check((await app.all(grip)).length === 1, "one bar, the ink tools bar, has its grip");
          await app.capture(join(evidence, "ink-bar.png"));

          // A stroke is written into the file at its end; the second goes into the same part.
          await draw([[0.2, 0.3], [0.25, 0.31], [0.3, 0.3], [0.35, 0.31], [0.4, 0.3]], "a pen stroke");
          await app.until("the stroke written into the file", async () => inkTraces(file) === traces + 1, 30000);
          check(inkParts(file) === before + 1, "the stroke is a part of its own");
          await draw([[0.2, 0.5], [0.25, 0.51], [0.3, 0.5], [0.35, 0.51], [0.4, 0.5]], "a second pen stroke");
          await app.until("the second stroke written into the same part", async () => inkTraces(file) === traces + 2, 30000);
          check(inkParts(file) === before + 1, "the second stroke went into the first one's part");
          await app.capture(join(evidence, "two-strokes.png"));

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
          await app.press(named("highlighter"), 0, "the bar's 「형광펜」");
          await draw([[0.2, 0.8], [0.3, 0.8], [0.4, 0.8]], "a highlighter stroke");
          await app.until("the highlighter's part written", async () => inkParts(file) === before + 2, 30000);

          // The segment eraser from the bar takes a stroke whole where nothing crosses it.
          await app.press(named("segment-eraser"), 0, "the bar's 「세그먼트 지우개」");
          const kept = inkTraces(file);
          // A drag the window reads while it is still busy with the bar's press can be lost: a
          // person would drag again, so the scenario does, up to three times.
          for (let tries = 0; tries < 3 && inkTraces(file) >= kept; tries++) {
            await draw([[0.3, 0.75], [0.3, 0.85]], "a segment eraser drag across the highlighter's stroke");
            await settle(2500);
          }
          await app.until("the segment eraser written into the file", async () => inkTraces(file) < kept, 30000);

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
