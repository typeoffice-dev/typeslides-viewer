// Ink on the desktop (viewer.md 「잉크 저장」, 「잉크 편집」, 「펜 보조 기능」, 「쇼 도구 막대와 잉크 도구
// 막대」): the show's two toolbars closed and opened again from their keys and the 「기타 슬라이드 쇼
// 옵션」 menu, strokes drawn with the pen, the straight line and shape recognition, undone and
// redone, lassoed, copied, pasted, partly erased and deleted, the ink kept into the PPTX file at
// the keep prompt, then picked in the normal view (one stroke and two with ⇧), its menu opened and
// the stroke deleted and put back; a presentation folder written by hand refuses the ink with its
// bar. Each check reads the window (names, states) or the file the session wrote; the show screens
// are the mockup's 2560 by 1440 point frames and the show takes whatever screen the lane runs on,
// so the show captures are kept as evidence and held to the bars' presence, not compared block
// by block.

import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { StepError } from "./app.mjs";
import { waitShown } from "./commands.mjs";
import { DECK_NAME, KEY_CODES, check, label, settle, start, using, waitPosition } from "./helpers.mjs";
import { openSettings, pick } from "./settings.mjs";

/// The ink parts and the slide parts the PPTX file `file` holds, read from its entries.
function inkParts(file) {
  const listing = execFileSync("unzip", ["-l", file], { encoding: "utf8" });
  return listing.split("\n").filter((l) => /ppt\/ink\/ink\d+\.xml/.test(l)).length;
}

/// The ink parts' text in the PPTX file `file`, joined.
function inkText(file) {
  return execFileSync("unzip", ["-p", file, "ppt/ink/*"], { encoding: "utf8" });
}

/// The side of the show bar button named `name`, in points: the bars' size (viewer.md 「치수」 도구
/// 막대 크기) reads from it.
async function buttonSide(app, name) {
  // A tool or picker button is a toggle button (AXCheckBox), the others plain buttons (AXButton).
  const node = await app.until(`the bar button 「${name}」`, async () =>
    (await app.find({ role: "AXCheckBox", name })) ?? (await app.find({ role: "AXButton", name })), 5000);
  return Math.round(node.frame[2]);
}

/// What the PPTX file `file` holds as a digest, to tell a write: every part but its core
/// properties, where each save states its time.
function digest(file) {
  const parts = execFileSync("unzip", ["-p", file, "-x", "docProps/core.xml"], { maxBuffer: 1 << 30 });
  return createHash("sha256").update(parts).digest("hex");
}

/// Plays the show from the beginning on the whole screen; answers the window.
async function showFromStart(ctx, app) {
  // A key pressed before the presentation has opened starts nothing.
  await waitPosition(ctx, app, 1);
  await app.key(KEY_CODES.Enter, ["cmd", "shift"], "「처음부터」");
  await waitShown(ctx, app, "Show", "the show");
  // The window takes the screen in an animation; keys wait for it to end.
  await settle(1500);
  return app.window();
}

/// Moves the pointer twice over the show, which shows the bars that hide.
async function stir(app, centre) {
  await app.pointer(centre[0] + 30, centre[1] + 30, false, "a pointer move");
  await app.pointer(centre[0] + 40, centre[1] + 36, false, "a pointer move");
}

/// The screen point at the shares (x, y) of the window `w`'s slide, fitted 16:9 and centred.
function onSlide(w, x, y) {
  const [left, top, width, height] = w.frame;
  const h = Math.min(height, (width * 9) / 16);
  const sw = (h * 16) / 9;
  const ox = left + (width - sw) / 2;
  const oy = top + (height - h) / 2;
  return [ox + x * sw, oy + y * h];
}

/// A stroke through the shares `points` of the show's slide.
/// The pen takes the pointer's place once a frame, so the points of a stroke are posted further
/// apart than a frame of a loaded machine lasts; at 30 ms a stroke lost its corners and a rough
/// box was recognised as an ellipse.
const STROKE_GAP_MS = 30;

async function stroke(app, w, points, what) {
  await app.path(points.map(([x, y]) => onSlide(w, x, y)), what, true, STROKE_GAP_MS);
  await settle(400);
}

/// Presses a tool's button and waits for the tool to be published as on before the next drag: a
/// drag the window reads while it is still taking the press is not the tool's.
async function toolOn(app, tool, what, want = true) {
  await app.press(tool, 0, what);
  await app.until(`${what} published as ${want ? "on" : "off"}`, async () => {
    const node = await app.find(tool);
    return (node?.value === "1" || node?.selected === true) === want;
  }, 5000);
}

/// Opens a menu with a secondary press at `at` and waits for its entry `item`; the press is given
/// again while the entry is absent, and never once it is there.
async function openMenu(app, at, what, item, name) {
  for (let tries = 1; ; tries++) {
    await app.pointer(at[0], at[1], true, what, true);
    try {
      await app.waitFor(item, name, 4000);
      return;
    } catch (e) {
      if (tries >= 4) throw e;
    }
  }
}

/// Ends the show with Esc until `prompt` (the keep-ink question) is up: an Esc the window reads
/// before it has dropped the tool or the picked strokes only drops those, so the key is given
/// again, waiting for the condition between presses and never pressing once it holds.
async function endTheShow(app, prompt, evidence, ctx) {
  for (let tries = 1; ; tries++) {
    await app.key(KEY_CODES.Escape, [], "Esc: the show ends");
    try {
      await app.waitFor(prompt, "the prompt 「잉크 주석을 유지하시겠습니까?」", 10000);
      return;
    } catch (e) {
      // The key is given again only while the show is still up: once the normal view is back, the
      // question was not asked (or was answered by the key), and another Esc cannot bring it.
      const ended = await app.find({ role: "AXSlider", name: ctx.t("panels-zoom-slider") });
      if (evidence) await app.capture(join(evidence, "no-keep-prompt.png")).catch(() => undefined);
      if (ended) throw new StepError("the show ended without asking whether to keep the ink");
      if (tries >= 4) throw e;
    }
  }
}

/// A rough box through its corners, eight steps per side.
function roughBox(x0, y0, x1, y1) {
  const corners = [[x0, y0], [x1, y0 + 0.01], [x1 - 0.005, y1], [x0 + 0.005, y1 - 0.005], [x0 + 0.004, y0 + 0.008]];
  const out = [];
  for (let i = 0; i + 1 < corners.length; i++) {
    for (let s = 0; s < 8; s++) {
      const t = s / 8;
      out.push([corners[i][0] + (corners[i + 1][0] - corners[i][0]) * t, corners[i][1] + (corners[i + 1][1] - corners[i][1]) * t]);
    }
  }
  out.push(corners[corners.length - 1]);
  return out;
}

export const inkScenarios = [
  {
    id: "desktop/show-ink",
    async run(ctx) {
      const file = ctx.copy(ctx.decks.featurePptx, `${DECK_NAME}.pptx`);
      const evidence = join(ctx.evidence, "show-ink");
      mkdirSync(evidence, { recursive: true });
      const named = (id) => ({ name: label(ctx, id) });
      const grip = { name: ctx.t("viewer-show-bar-grip") };
      const before = inkParts(file);
      // Copying ink writes a line on the clipboard, which is the person's: it is put back.
      const clipboard = execFileSync("pbpaste", { encoding: "utf8" });
      try {
        await using(await start(ctx, { args: [file] }), async (app) => {
          await settle(1500);
          const w = await showFromStart(ctx, app);
          const centre = [w.frame[0] + w.frame[2] / 2, w.frame[1] + w.frame[3] / 2];

          // Two bars, each with its grip.
          await stir(app, centre);
          await app.waitFor(named("ink-select"), "the ink bar's 「잉크 선택」", 5000);
          check((await app.all(grip)).length === 2, "each bar has its grip 「막대 메뉴」");
          const medium = await buttonSide(app, label(ctx, "ink-select"));
          check(medium === 38, `the bars start at 「보통」 with a pointer: a button ${medium} points, not 38`);
          await app.capture(join(evidence, "two-bars.png"));

          // ⇧⌘I closes the ink bar and opens it again; ⇧⌘T does the same for the show tools bar;
          // a closed bar is offered back in 「기타 슬라이드 쇼 옵션」.
          await app.key(KEY_CODES.I, ["cmd", "shift"], "⇧⌘I");
          await app.waitGone(named("ink-select"), "the ink bar closed", 5000);
          await stir(app, centre);
          await app.press(named("more-options"), 0, "「기타 슬라이드 쇼 옵션」");
          await app.waitFor(named("ink-bar"), "the menu row 「잉크 도구 막대」", 5000);
          await app.capture(join(evidence, "reopen-menu.png"));
          await app.press(named("ink-bar"), 0, "the menu row 「잉크 도구 막대」");
          await stir(app, centre);
          await app.waitFor(named("ink-select"), "the ink bar open again", 5000);
          await app.key(KEY_CODES.T, ["cmd", "shift"], "⇧⌘T");
          await stir(app, centre);
          await app.waitGone(named("more-options"), "the show tools bar closed", 5000);
          // With the bar closed, a secondary press on the show opens the same menu at the pointer,
          // and its row 「쇼 도구 막대」 opens the bar again.
          await app.pointer(centre[0], centre[1], true, "a secondary press on the show", true);
          await app.waitFor(named("tools-bar"), "the menu row 「쇼 도구 막대」 at the pointer", 5000);
          await app.capture(join(evidence, "more-at-pointer.png"));
          await app.press(named("tools-bar"), 0, "the menu row 「쇼 도구 막대」");
          await stir(app, centre);
          await app.waitFor(named("more-options"), "the show tools bar open again", 5000);

          // The ink bar's grip: its menu puts it along the top, folds it to its grip, and a press on
          // the folded grip unfolds it.
          const gripPress = async (what) => {
            await stir(app, centre);
            await app.press(grip, 0, what);
            await settle(300);
          };
          await gripPress("the ink bar's grip");
          await app.waitFor({ name: ctx.t("viewer-show-bar-to-top") }, "the bar menu's 「위쪽에 두기」", 5000);
          await app.capture(join(evidence, "bar-menu.png"));
          await app.press({ name: ctx.t("viewer-show-bar-to-top") }, 0, "「위쪽에 두기」");
          await stir(app, centre);
          await app.capture(join(evidence, "bar-across.png"));
          await gripPress("the ink bar's grip, along the top");
          await app.press({ name: ctx.t("viewer-show-bar-fold") }, 0, "「접기」");
          await stir(app, centre);
          await app.waitGone(named("ink-select"), "the ink bar folded to its grip", 5000);
          await app.capture(join(evidence, "bar-folded.png"));
          await gripPress("the folded grip");
          await app.waitFor(named("ink-select"), "the ink bar unfolded", 5000);
          await gripPress("the ink bar's grip");
          await app.press({ name: ctx.t("viewer-show-bar-to-left") }, 0, "「왼쪽에 두기」");

          // 「색과 굵기」: the picker gives the pen blue and turns it on; the pen menu of the show
          // tools bar holds the ink tools too.
          await stir(app, centre);
          await app.press({ name: ctx.t("viewer-show-color-width") }, 0, "「색과 굵기」");
          await app.waitFor({ name: ctx.t("viewer-show-eraser-large") }, "the picker's part eraser sizes", 5000);
          await app.capture(join(evidence, "picker.png"));
          await app.press({ name: ctx.t("viewer-show-color-blue") }, 0, "blue in the picker");
          await stir(app, centre);
          // The pen the picker turned on is a pressed toggle, not a plain button: match by name.
          await app.press({ name: label(ctx, "pen") }, 1, "the show tools bar's 「펜」");
          await app.waitFor({ name: label(ctx, "part-eraser") }, "the pen menu's 「부분 지우개」", 5000);
          await app.capture(join(evidence, "pen-menu.png"));
          await app.key(KEY_CODES.Escape, [], "closing the pen menu");

          // The highlighter over the first slide's title lays itself on the words' lines.
          await stir(app, centre);
          await toolOn(app, named("highlighter"), "「형광펜」");
          await stroke(app, w, [[0.08, 0.14], [0.3, 0.16], [0.55, 0.15]], "the highlighter over the title");
          await app.capture(join(evidence, "highlight-words.png"));
          await app.key(KEY_CODES.Z, ["cmd"], "⌘Z: the highlighter back");

          // The pen: a stroke, a straight line, a rough box recognised as a rectangle.
          await app.key(KEY_CODES.P, ["cmd"], "⌘P");
          await stroke(app, w, [[0.2, 0.3], [0.3, 0.32], [0.4, 0.3]], "a pen stroke");
          await stir(app, centre);
          await toolOn(app, named("straight-line"), "「직선」");
          await stroke(app, w, [[0.2, 0.45], [0.3, 0.47], [0.42, 0.49]], "a straight line");
          await app.capture(join(evidence, "straight.png"));
          await stir(app, centre);
          await toolOn(app, named("straight-line"), "「직선」 off", false);
          // 「자」: the ruler lies on the slide, ⇧⌥→ turns it to 15° and ⌥← back a degree; its node
          // reads 14; a stroke beside its edge follows it, a stroke away from it does not.
          await stir(app, centre);
          await app.press(named("ruler"), 0, "「자」");
          await settle(500);
          await app.key(KEY_CODES.ArrowRight, ["alt", "shift"], "⇧⌥→");
          await settle(500);
          await app.key(KEY_CODES.ArrowLeft, ["alt"], "⌥←");
          await settle(600);
          const ruler = await app.waitFor({ role: "AXSlider", name: label(ctx, "ruler") }, "the ruler's node", 5000);
          check(Number(ruler.value) === 14, `the ruler stands at ${ruler.value}°, not 14°`);
          await stroke(app, w, [[0.62, 0.5], [0.7, 0.48], [0.78, 0.5]], "a stroke beside the ruler's edge");
          await app.capture(join(evidence, "ruler.png"));
          await stir(app, centre);
          await app.press(named("ruler"), 0, "「자」 off");
          await toolOn(app, named("shape-recognition"), "「도형 인식」");
          await stroke(app, w, roughBox(0.55, 0.3, 0.75, 0.55), "a rough box");
          await app.capture(join(evidence, "shape.png"));
          // 「연필」: a stroke in PowerPoint's own pencil, kept with the rest at the prompt.
          await stir(app, centre);
          await toolOn(app, named("pencil"), "「연필」");
          await stroke(app, w, [[0.2, 0.62], [0.32, 0.6], [0.44, 0.63]], "a pencil stroke");
          await app.capture(join(evidence, "pencil.png"));
          await stir(app, centre);
          await app.press(named("shape-recognition"), 0, "「도형 인식」 again");
          // ⌘Z takes the box back, ⇧⌘Z draws it again.
          await app.key(KEY_CODES.Z, ["cmd"], "⌘Z");
          await settle(300);
          await app.key(KEY_CODES.Z, ["cmd", "shift"], "⇧⌘Z");
          await settle(300);

          // The part eraser takes the middle of the first stroke.
          await stir(app, centre);
          await toolOn(app, named("part-eraser"), "「부분 지우개」");
          await stroke(app, w, [[0.3, 0.25], [0.3, 0.35]], "the part eraser across the first stroke");

          // 「잉크 선택」: a lasso around the straight line picks it; ⌘C copies it, ⌘V writes the copy
          // into the file as a part of its own, Delete takes the show's line out.
          await stir(app, centre);
          await toolOn(app, named("ink-select"), "「잉크 선택」");
          await stroke(app, w, [[0.15, 0.42], [0.47, 0.42], [0.47, 0.53], [0.15, 0.53], [0.151, 0.425]], "a lasso around the line");
          await app.capture(join(evidence, "lasso.png"));
          // A secondary press on the picked line opens the ink menu.
          const line = onSlide(w, 0.3, 0.465);
          await openMenu(app, line, "a secondary press on the picked line", named("copy-ink"), "the ink menu's 「잉크 복사」");
          await app.capture(join(evidence, "show-ink-menu.png"));
          await app.key(KEY_CODES.Escape, [], "closing the ink menu");
          // The key that follows is given once the menu is gone: both reach the window in one
          // frame when posted together, and under load the copy then finds no picked strokes.
          await app.waitGone(named("copy-ink"), "the ink menu closed", 5000);
          await settle(400);
          await app.key(KEY_CODES.C, ["cmd"], "⌘C");
          await app.until("the copy's line on the clipboard", async () =>
            execFileSync("pbpaste", { encoding: "utf8" }).startsWith("TypeSlides ink"), 10000);
          await app.key(KEY_CODES.V, ["cmd"], "⌘V");
          await app.until("the pasted line written into the file", async () => inkParts(file) === before + 1, 20000);
          await app.key(KEY_CODES.Delete, [], "Delete");
          await settle(500);

          // Ending the show asks whether to keep the ink; 「예」 writes it into the file.
          await app.key(KEY_CODES.Escape, [], "Esc: the tool off");
          await settle(500);
          const prompt = { role: "AXStaticText", contains: ctx.t("viewer-show-keep-ink").slice(0, 10) };
          await endTheShow(app, prompt, evidence, ctx);
          await app.capture(join(evidence, "keep-prompt.png"));
          await app.press({ role: "AXButton", name: ctx.t("viewer-show-keep-ink-yes") }, 0, "「예」");
          await app.until("the show's ink written into the file", async () => inkParts(file) > before + 1, 20000);
          const kept = inkParts(file);
          // The kept strokes are written one after the other: the pencil's is waited for, and its
          // absence after the wait is the failure.
          await app
            .until("the pencil stroke written", async () => inkText(file).includes('name="inkEffects" value="pencil"'), 30000)
            .catch(() => {
              throw new StepError("the pencil stroke kept as PowerPoint's pencil brush");
            });

          // The normal view: a press picks a stroke, ⇧ adds another, the menu deletes, ⌘Z puts it back.
          await app.until("the normal view", async () => (await app.window()).frame[2] < 1700, 10000);
          await settle(1500);
          const slide = await app.waitFor({ role: "AXImage", name: ctx.t("viewer-slides-shown", { number: 1 }) }, "the slide in the normal view", 10000)
            .catch(() => app.waitFor({ name: ctx.t("viewer-slides-shown", { number: 1 }) }, "the slide in the normal view", 10000));
          const [sx, sy, sw, sh] = slide.frame;
          const at = (x, y) => [sx + x * sw, sy + y * sh];
          const [ax, ay] = at(0.22, 0.305);
          const [bx, by] = at(0.562, 0.42);
          // The two picks are given again while the ink menu does not come: a press the window
          // read as the end of another gesture picks nothing, and the menu of the picked strokes is
          // what says they are picked. A press on the empty slide lets go of what was picked.
          for (let tries = 1; ; tries++) {
            await app.pointer(ax, ay);
            await app.pointer(ax, ay, true, "a press on the first stroke");
            // The recognised rectangle's edge lies a few points from the side that was drawn (it
            // is fitted to the stroke's samples), so a press that finds no stroke is given again
            // a little to either side of the drawn one.
            const bxs = bx + [0, -4, 4, -8, 8][tries - 1];
            await app.pointer(bxs, by);
            await app.pointer(bxs, by, true, "a ⇧ press on the box's left side", false, ["shift"]);
            await settle(400);
            await app.capture(join(evidence, "two-picked.png"));
            await app.pointer(bxs, by, true, "a secondary press on the picked box", true);
            try {
              await app.waitFor(named("delete-ink"), "the ink menu's 「잉크 삭제」", 4000);
              break;
            } catch (e) {
              if (tries >= 5) throw e;
              await app.key(KEY_CODES.Escape, [], "closing the menu");
              const [ex, ey] = at(0.9, 0.9);
              await app.pointer(ex, ey);
              await app.pointer(ex, ey, true, "a press on the empty slide, which lets go of the picks");
              await settle(500);
            }
          }
          await app.capture(join(evidence, "ink-menu.png"));
          const picked = digest(file);
          await app.press(named("delete-ink"), 0, "「잉크 삭제」");
          await app.until("the picked strokes taken out of the file", async () => digest(file) !== picked, 20000);
          const deleted = digest(file);
          // The window learns of the edit when the session answers, a frame after the file changed.
          await settle(1000);
          await app.key(KEY_CODES.Z, ["cmd"], "⌘Z in the normal view");
          await app.until("⌘Z writing them back", async () => digest(file) === picked, 20000);
          await settle(1000);
          await app.key(KEY_CODES.Z, ["cmd", "shift"], "⇧⌘Z in the normal view");
          await app.until("⇧⌘Z taking them out again", async () => digest(file) !== picked, 20000);
          check(deleted !== picked, "「잉크 삭제」 wrote the file");
          // ⌘Z once more puts the strokes back for the part eraser below.
          await settle(1000);
          await app.key(KEY_CODES.Z, ["cmd"], "⌘Z in the normal view, again");
          await app.until("⌘Z writing them back again", async () => digest(file) === picked, 20000);
          await settle(1000);

          // The ink menu's 「부분 지우개」: a drag across the box takes its middle out.
          const [cx, cy] = at(0.65, 0.3045);
          await app.pointer(cx, cy);
          await app.pointer(cx, cy, true, "a press on the box's top side");
          await app.pointer(cx, cy, true, "a secondary press on the box", true);
          await app.press(named("part-eraser"), 0, "the ink menu's 「부분 지우개」");
          const unerased = digest(file);
          // A drag the window reads while it is still busy with the menu closing can be lost: a
          // person would drag again, so the scenario does, up to three times.
          for (let tries = 0; tries < 3 && digest(file) === unerased; tries++) {
            await app.path([at(0.65, 0.25), at(0.65, 0.4)], "the part eraser across the box's top", true, 30);
            await settle(2500);
          }
          await app.capture(join(evidence, "normal-part-eraser.png"));
          await app.until("the part eraser written into the file", async () => digest(file) !== unerased, 20000);
          // 「잉크 재생」 from the slide's menu: a secondary press where no element stands.
          const [ex, ey] = at(0.93, 0.93);
          // The part eraser is still on: its menu row turns it off, and a press on the empty slide
          // lets go of the picked strokes, so that the secondary press opens the slide's menu.
          await app.pointer(ex, ey);
          await app.pointer(ex, ey, true, "a secondary press, which opens the ink menu", true);
          await app.press(named("part-eraser"), 0, "the ink menu's 「부분 지우개」 off");
          await settle(500);
          await app.pointer(ex, ey, true, "a press on the empty slide, which lets go of the picks");
          await settle(500);
          await app.pointer(ex, ey, true, "a secondary press on the empty slide", true);
          await app.capture(join(evidence, "slide-menu.png"));
          await app.press(named("ink-replay"), 0, "the slide menu's 「잉크 재생」");
          await settle(500);
          await app.capture(join(evidence, "replay-normal.png"));
          await settle(2500);
          ctx.rec.notes.push(`ink parts in the file: ${before} before, ${kept} kept, ${inkParts(file)} at the end`);
        });

        // A presentation folder written by hand refuses the show's ink with its bar; this run picks
        // 「크게」 for the bars first (설정 › 슬라이드 쇼 「도구 막대 크기」).
        const folder = ctx.copy(ctx.decks.quarterly, DECK_NAME);
        await using(await start(ctx, { home: ctx.folder("home-bar-size"), args: [folder] }), async (app) => {
          await settle(1500);
          await openSettings(ctx, app, "viewer-settings-section-show");
          await pick(app, ctx.t("viewer-settings-bar-size"), ctx.t("viewer-settings-bar-size-large"));
          await app.capture(join(evidence, "bar-size-setting.png"));
          await app.press({ role: "AXRadioButton", name: ctx.t("app-settings-back") });
          const w = await showFromStart(ctx, app);
          const centre = [w.frame[0] + w.frame[2] / 2, w.frame[1] + w.frame[3] / 2];
          await stir(app, centre);
          const large = await buttonSide(app, label(ctx, "ink-select"));
          check(large === 44, `「크게」 draws a bar button ${large} points, not 44`);
          await app.capture(join(evidence, "bars-large.png"));
          // The slide is drawn before the pen is: a stroke on a slide still drawing is lost.
          await settle(2500);
          await app.key(KEY_CODES.P, ["cmd"], "⌘P");
          await stroke(app, w, [[0.2, 0.3], [0.25, 0.31], [0.3, 0.3], [0.35, 0.31], [0.4, 0.3]], "a pen stroke");
          // The stroke is drawn when the bar's undo can take it back: the question at the end of the
          // show is asked only of ink that was drawn.
          await app.until("the stroke taken (「실행 취소」 enabled)", async () => {
            const undo = await app.find({ role: "AXButton", name: label(ctx, "undo-ink") });
            return undo !== null && undo.enabled !== false;
          }, 10000);
          await app.key(KEY_CODES.Escape, [], "Esc: the pen off");
          await settle(500);
          await endTheShow(app, { role: "AXStaticText", contains: ctx.t("viewer-show-keep-ink").slice(0, 10) }, evidence, ctx);
          await app.press({ role: "AXButton", name: ctx.t("viewer-show-keep-ink-yes") }, 0, "「예」");
          const failed = ctx.t("viewer-ink-failed", { reason: "" }).trim();
          await app.waitFor({ role: "AXStaticText", contains: failed.slice(0, 10) }, "the bar 「잉크를 저장하지 못했습니다」", 20000);
          await app.capture(join(evidence, "refused.png"));
        });
      } catch (e) {
        throw e instanceof StepError ? e : new StepError(String(e?.message ?? e));
      } finally {
        execFileSync("pbcopy", { input: clipboard });
      }
    },
  },
];
