// Every control of the presenter view pressed with the pointer, as a person presses it (viewer.md
// 「보기」 발표자 보기): a real mouse move, press and release at the control's place, never the
// accessibility press that desktop/presenter.mjs gives (which reaches the command without the
// pointer path, so a control that the pointer cannot reach still passes there). Each control's
// effect is read back from the window: the position, the timer, the notes, the menus, the
// grid, the covers and the tools.

import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { readPng } from "../lib/png.mjs";
import { StepError } from "./app.mjs";
import { waitShown } from "./commands.mjs";
import { SCREEN, showOnMainDisplay, waitWindows, windowsBy } from "./presenter.mjs";
import { DECK_NAME, KEY_CODES, check, label, settle, start, toFrameSlide, using, waitPosition } from "./helpers.mjs";

const POSITION = /^슬라이드 (\d+)\/(\d+)$/;

/// The time a person takes between one press and the next move: the display the slide show stands
/// on draws with each frame of the presenter view and a frame takes up to 650 ms there (measured
/// under the two-display scenarios), and the pointer events posted meanwhile reach the window
/// together in the frame that follows, where a press and release followed by a move away find
/// no control under the pointer and a tool just chosen has not yet been drawn to take the press.
const PACE_MS = 700;

/// The centre of a node's frame on the screen.
function centreOf(node) {
  return [node.frame[0] + node.frame[2] / 2, node.frame[1] + node.frame[3] / 2];
}

/// A control of the presenter view, by role and name.
function control(ctx, id, role = "AXButton") {
  return { role, name: label(ctx, id) };
}

/// Presses the node `match` selects with the pointer: the pointer moves onto its centre, then
/// the left button goes down and up there.
async function click(app, match, step) {
  const node = await app.waitFor(match, step ?? `the control ${JSON.stringify(match)}`, 8000);
  const [x, y] = centreOf(node);
  await app.pointer(x - 3, y, false, `${step}: the pointer near`);
  await app.pointer(x, y, false, `${step}: the pointer onto it`);
  await app.pointer(x, y, true, step);
  await settle(PACE_MS);
  return [x, y];
}

/// Presses the strip's tile of slide `n`: its node is not an image (the slide shown is one).
async function clickTile(ctx, app, n, step) {
  const name = ctx.t("viewer-slides-shown", { number: n });
  const tile = await app.until(step, async () => {
    const nodes = await app.all({ name });
    return nodes.find((x) => x.role !== "AXImage" && x.frame && x.frame[1] > 0) ?? null;
  }, 8000);
  const [x, y] = centreOf(tile);
  await app.pointer(x - 3, y, false, `${step}: the pointer near`);
  await app.pointer(x, y, false, `${step}: the pointer onto it`);
  await app.pointer(x, y, true, step);
  await settle(PACE_MS);
  return tile.role;
}

/// The share of a capture's pixels within `tolerance` of `rgb`.
function share(shot, rgb, tolerance = 12) {
  const { data, width, height } = shot;
  let hits = 0;
  for (let i = 0; i < width * height; i++) {
    const j = i * 4;
    if (Math.abs(data[j] - rgb[0]) <= tolerance && Math.abs(data[j + 1] - rgb[1]) <= tolerance && Math.abs(data[j + 2] - rgb[2]) <= tolerance) hits++;
  }
  return hits / (width * height);
}

/// The share of a capture's pixels that `test` accepts.
function shareOf(shot, test) {
  const { data, width, height } = shot;
  let hits = 0;
  for (let i = 0; i < width * height; i++) {
    const j = i * 4;
    if (test(data[j], data[j + 1], data[j + 2])) hits++;
  }
  return hits / (width * height);
}

/// How many pixels two captures of the same size differ in.
function changed(a, b) {
  let n = 0;
  for (let i = 0; i < a.data.length; i += 4) {
    if (Math.abs(a.data[i] - b.data[i]) + Math.abs(a.data[i + 1] - b.data[i + 1]) + Math.abs(a.data[i + 2] - b.data[i + 2]) > 30) n++;
  }
  return n;
}

/// The place of the slide shown: the largest image the window names 「슬라이드 n」.
async function currentSlide(app) {
  const images = (await app.all({ role: "AXImage" })).filter((n) => /^슬라이드 \d+$/.test(n.title ?? n.description ?? n.name ?? ""));
  images.sort((a, b) => b.frame[2] * b.frame[3] - a.frame[2] * a.frame[3]);
  if (!images.length) throw new StepError("the presenter view names no slide shown");
  return images[0];
}

/// The slide the presenter view's position text names.
async function slideAt(app) {
  const nodes = await app.all({ role: "AXStaticText" });
  const node = nodes.find((n) => POSITION.test(n.value ?? ""));
  return node ? Number(POSITION.exec(node.value)[1]) : null;
}

async function waitSlide(app, n, what) {
  await app.until(what, async () => (await slideAt(app)) === n, 8000).catch(async (e) => {
    throw new StepError(`${e.message}; the position reads ${await slideAt(app)}`);
  });
}

/// The elapsed time the presenter view shows.
async function elapsed(app) {
  const nodes = await app.all({ role: "AXStaticText" });
  const node = nodes.find((n) => /^\d{2}:\d{2}$/.test(n.value ?? ""));
  if (!node) throw new StepError("the presenter view shows no elapsed time");
  return node.value;
}

/// What the lane writes for each control: pressed as expected, or the failure; the run goes on
/// to the other controls and fails at the end with every control that did not answer.
const FAILED = [];
async function each(ctx, notes, name, body) {
  try {
    await body();
    notes.push(`${name}: pressed with the pointer, as expected`);
  } catch (e) {
    notes.push(`${name}: ${e.message}`);
    FAILED.push(`${name}: ${e.message}`);
    // A menu, grid or cover a failed step left open must not hold the next control.
    await settle(300);
  }
}

function failures() {
  const all = FAILED.splice(0);
  if (all.length) throw new StepError(`${all.length} control(s) did not answer the pointer:\n  ${all.join("\n  ")}`);
}

/// Presses every control of the presenter view, which stands in `app`'s window or on a display.
async function everyControl(ctx, app, where, grab, grabAudience) {
  const notes = ctx.rec.notes;
  const NOTES_TEXT = { role: "AXStaticText", contains: "전년 대비" };

  await each(ctx, notes, `${where}: 「다음」 and 「이전」`, async () => {
    const from = await slideAt(app);
    await click(app, control(ctx, "next"), "the presenter view's 「다음」");
    await app.until("the position moved on", async () => (await slideAt(app)) !== from, 8000);
    await click(app, control(ctx, "previous"), "the presenter view's 「이전」");
    await waitSlide(app, from, "the position back");
  });

  await each(ctx, notes, `${where}: the timer's pause, resume and restart`, async () => {
    await click(app, control(ctx, "pause-timer"), "「타이머 일시 중지」");
    await app.waitFor({ role: "AXStaticText", value: ctx.t("viewer-presenter-paused") }, "「일시 중지됨」");
    const stood = await elapsed(app);
    await settle(2200);
    check((await elapsed(app)) === stood, `the paused timer moved from ${stood}`);
    await click(app, control(ctx, "resume-timer"), "「타이머 다시 시작」");
    await app.until("the timer running", async () => (await elapsed(app)) !== stood, 6000);
    await click(app, control(ctx, "restart-timer"), "「타이머 다시 설정」");
    await app.until("the timer back at zero", async () => /^00:0[0-2]$/.test(await elapsed(app)), 6000);
  });

  await each(ctx, notes, `${where}: the notes' size`, async () => {
    const first = (await app.waitFor(NOTES_TEXT, "the notes")).frame[3];
    await click(app, control(ctx, "notes-larger"), "「노트 글자 크게」");
    await app.until("the notes larger", async () => (await app.find(NOTES_TEXT)).frame[3] > first, 6000);
    await click(app, control(ctx, "notes-smaller"), "「노트 글자 작게」");
    await app.until("the notes back", async () => Math.abs((await app.find(NOTES_TEXT)).frame[3] - first) < 1, 6000);
  });

  await each(ctx, notes, `${where}: a slide of the strip`, async () => {
    const from = await slideAt(app);
    const other = from === 1 ? 2 : 1;
    await clickTile(ctx, app, other, `slide ${other} of the strip`);
    await waitSlide(app, other, `the show on slide ${other}`);
    await clickTile(ctx, app, from, `slide ${from} of the strip`);
    await waitSlide(app, from, `the show back on slide ${from}`);
  });

  await each(ctx, notes, `${where}: 「기타 슬라이드 쇼 옵션」 and the black screen`, async () => {
    await click(app, control(ctx, "more-options"), "「기타 슬라이드 쇼 옵션」");
    await app.waitFor({ role: "AXButton", name: ctx.t("viewer-command-black-screen") }, "「검은 화면」", 6000);
    await click(app, { role: "AXButton", name: ctx.t("viewer-command-black-screen") }, "「검은 화면」");
    // The cover is an image named 「검은 화면」 over the slide until pressed.
    const cover = { role: "AXImage", name: ctx.t("viewer-command-black-screen") };
    await app.waitFor(cover, "the black cover", 6000);
    await settle(500);
    // The presenter view's slide shown is black and the rest of the view stays; the audience's
    // display is black all over (the frame 「뷰어 · 발표자 보기 · 검은 화면」).
    const black = (shot) => shareOf(shot, (r, g, b) => r < 8 && g < 8 && b < 8);
    const presenter = await grab(`${where}-black`);
    check(black(presenter) > 0.3 && black(presenter) < 0.9, `the black cover covers ${(black(presenter) * 100).toFixed(1)}% of the presenter view`);
    if (grabAudience) {
      const audience = await grabAudience(`${where}-black-audience`);
      check(black(audience) > 0.99, `the audience's display is ${(black(audience) * 100).toFixed(1)}% black under the black screen`);
    }
    await click(app, cover, "the black cover pressed");
    await app.waitGone(cover, "the black cover gone", 6000);
  });

  await each(ctx, notes, `${where}: 「모든 슬라이드 보기」`, async () => {
    await click(app, control(ctx, "all-slides"), "「모든 슬라이드 보기」");
    await app.waitFor({ role: "AXButton", name: "2" }, "the grid's slide 2", 8000);
    await app.key(KEY_CODES.Escape, [], "Esc closes the grid");
    await app.waitGone({ role: "AXButton", name: "2" }, "the grid closed", 6000);
  });

  await each(ctx, notes, `${where}: the pen menu draws on the slide shown and clears it`, async () => {
    const slide = await currentSlide(app);
    const [cx, cy] = centreOf(slide);
    const before = await grab(`${where}-pen-before`);
    await click(app, control(ctx, "pen"), "the pen");
    await app.waitFor({ name: ctx.t("viewer-command-highlighter") }, "the pen menu's 「형광펜」", 6000);
    await click(app, { name: ctx.t("viewer-command-highlighter") }, "「형광펜」");
    await app.waitGone({ name: ctx.t("viewer-command-highlighter") }, "the pen menu closed", 6000);
    const from = await slideAt(app);
    await app.drag([cx - slide.frame[2] / 4, cy], [cx + slide.frame[2] / 4, cy + 20], "a stroke with the highlighter");
    await settle(600);
    // The highlighter's yellow at half over the white slide.
    const yellow = (shot) => shareOf(shot, (r, g, b) => r > 0xf0 && g > 0xf0 && b > 0x50 && b < 0xc0);
    const inked = await grab(`${where}-pen-ink`);
    check(yellow(before) === 0, "the slide shows yellow before the highlighter draws");
    check(yellow(inked) > 0, "the highlighter drew nothing on the slide shown");
    check((await slideAt(app)) === from, "the highlighter's stroke stepped the show");
    await click(app, control(ctx, "pen"), "the pen again");
    const clear = { name: ctx.t("viewer-command-clear-ink") };
    await app.waitFor(clear, "the pen menu's 「슬라이드의 모든 잉크 지우기」", 6000);
    await click(app, clear, "「슬라이드의 모든 잉크 지우기」");
    await settle(600);
    check(yellow(await grab(`${where}-pen-cleared`)) === 0, "the ink stayed after 「슬라이드의 모든 잉크 지우기」");
    await click(app, control(ctx, "pen"), "the pen again");
    await app.waitFor({ name: ctx.t("viewer-command-pen-off") }, "the pen menu's 「펜 끄기」", 6000);
    await click(app, { name: ctx.t("viewer-command-pen-off") }, "「펜 끄기」");
    await app.waitGone({ name: ctx.t("viewer-command-pen-off") }, "the pen menu closed", 6000);
  });

  await each(ctx, notes, `${where}: the laser pointer draws its ring and a press on the slide steps nothing`, async () => {
    const slide = await currentSlide(app);
    const [cx, cy] = centreOf(slide);
    const from = await slideAt(app);
    // The laser's red ring and core: a strong red.
    const red = (shot) => shareOf(shot, (r, g, b) => r > 170 && g < 100 && b < 100);
    const before = await grab(`${where}-laser-before`);
    await click(app, control(ctx, "laser"), "the laser pointer");
    await app.pointer(cx - 20, cy, false, "the laser over the slide");
    await app.pointer(cx, cy, false, "the laser over the slide");
    await settle(600);
    check(red(await grab(`${where}-laser`)) > red(before), "the laser draws no red ring on the slide shown");
    await app.pointer(cx, cy, true, "a press on the slide with the laser on");
    await settle(600);
    check((await slideAt(app)) === from, "a press on the slide with the laser on stepped the show");
    await click(app, control(ctx, "laser"), "the laser pointer off");
    await settle(400);
    await app.pointer(cx, cy, false, "the pointer back over the slide");
    await app.pointer(cx + 5, cy, false, "the pointer over the slide");
    await settle(400);
    check(red(await grab(`${where}-laser-off`)) <= red(before), "the ring stayed after the laser was turned off");
  });

  await each(ctx, notes, `${where}: the slide zoom magnifies the slide shown`, async () => {
    const slide = await currentSlide(app);
    const [cx, cy] = centreOf(slide);
    const plain = await grab(`${where}-zoom-before`);
    await click(app, control(ctx, "slide-zoom"), "the slide zoom");
    // Where the slide has its text (the upper left quarter), so the magnified slide differs from the plain one.
    const [zx, zy] = [slide.frame[0] + slide.frame[2] / 8, slide.frame[1] + slide.frame[3] / 8];
    await app.pointer(zx - 10, zy - 10, false, "the pointer over the slide");
    await app.pointer(zx, zy, true, "a press on the slide magnifies it");
    await settle(800);
    // A magnified slide of sparse text changes a little under 1 % of the window (measured 0.9 %);
    // the timer's digits alone change under 0.1 %.
    check(changed(plain, await grab(`${where}-zoom`)) > plain.width * plain.height * 0.004, "the slide shown did not change under the zoom");
    await app.key(KEY_CODES.Escape, [], "Esc leaves the zoom");
    await settle(600);
    check(changed(plain, await grab(`${where}-zoom-after`)) < plain.width * plain.height * 0.02, "the zoom stayed after Esc");
    await app.key(KEY_CODES.Escape, [], "Esc turns the zoom tool off");
    await settle(300);
  });

  await each(ctx, notes, `${where}: 「팁」`, async () => {
    await click(app, { role: "AXButton", name: ctx.ko.get("viewer-command-shortcuts.tips") }, "「팁」");
    await app.waitFor({ role: "AXStaticText", value: ctx.t("viewer-shortcuts-title") }, "the shortcut sheet", 8000);
    await app.key(KEY_CODES.Escape, [], "Esc closes the sheet");
    await app.waitGone({ role: "AXStaticText", value: ctx.t("viewer-shortcuts-title") }, "the shortcut sheet closed", 6000);
    await app.waitFor({ role: "AXStaticText", value: ctx.t("viewer-presenter-next-heading") }, "the presenter view after the sheet", 6000);
  });
}

export const presenterPointerScenarios = [
  {
    id: "desktop/presenter-pointer",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.frame, DECK_NAME);
      await using(await start(ctx, { args: [deck], size: [1280, 800] }), async (app) => {
        await toFrameSlide(ctx, app);
        await app.press(control(ctx, "presenter"));
        await waitShown(ctx, app, "Presenter", "the presenter view in the window");
        await settle(1000);
        const evidence = join(ctx.evidence, "presenter-pointer");
        mkdirSync(evidence, { recursive: true });
        const grab = async (name) => readPng((await app.capture(join(evidence, `${name}.png`))).file);
        await everyControl(ctx, app, "one display", grab);
        failures();
        await app.waitFor(control(ctx, "use-slide-show"), "「슬라이드 쇼 사용」");
        await click(app, control(ctx, "use-slide-show"), "「슬라이드 쇼 사용」");
        await waitShown(ctx, app, "Show", "the slide show alone");
        await settle(1200);
        await app.key(KEY_CODES.Escape);
        await waitShown(ctx, app, "Normal", "the normal view after Esc");
      });
    },
  },
  {
    id: "desktop/presenter-pointer-two-displays",
    async run(ctx) {
      const display = await ctx.lane.addDisplay(SCREEN[0], SCREEN[1]);
      try {
        const deck = ctx.copy(ctx.decks.frame, DECK_NAME);
        await using(await start(ctx, { args: [deck] }), async (app) => {
          await waitPosition(ctx, app, 1);
          await showOnMainDisplay(ctx, app);
          await toFrameSlide(ctx, app);
          await app.press(control(ctx, "presenter"));
          // The windows are listed once they have settled: asking the accessibility tree for them
          // while the presenter view is still being placed on the added display leaves it a
          // 1280 x 600 window for the whole wait (measured: the same wait passes after 4 s).
          await settle(4000);
          await waitWindows(app, 2, SCREEN, "the presenter view on the added display and the slide show on the main one");
          // Before any press: PowerPoint's presenter view is the main window of its process and its
          // slide show window is not, so the keys of the show reach the presenter view.
          await app.until("the presenter view holding the keyboard, not the slide show", async () => {
            const main = await app.window();
            const presenter = (await windowsBy(app, SCREEN)).on[0];
            const at = (a, b) => Math.abs(a - b) < 2;
            return main.ok && presenter && at(main.frame[0], presenter.bounds[0]) && at(main.frame[1], presenter.bounds[1]) ? main : null;
          }, 6000);
          await settle(1500);
          const evidence = join(ctx.evidence, "presenter-pointer");
          mkdirSync(evidence, { recursive: true });
          const grab = async (name) => {
            const w = await windowsBy(app, SCREEN);
            return readPng((await app.captureWindow(w.on[0], join(evidence, `${name}.png`))).file);
          };
          const grabAudience = async (name) => {
            const w = await windowsBy(app, SCREEN);
            return readPng((await app.captureWindow(w.off[0], join(evidence, `${name}.png`))).file);
          };
          await everyControl(ctx, app, "two displays", grab, grabAudience);
          failures();
          await app.captureWindow((await windowsBy(app, SCREEN)).on[0], join(ctx.evidence, "presenter-pointer", "before-swap.png")).catch(() => {});
          await click(app, control(ctx, "swap-displays"), "「화면 전환」");
          await app.until("the presenter view on the main display after the swap", async () => {
            const now = await windowsBy(app, SCREEN);
            return now.all.length === 2 && now.on.length === 1 && now.off[0].bounds[0] === 0 ? now : null;
          }, 15000);
          await settle(1500);
          await click(app, control(ctx, "end-show"), "「쇼 마침」");
          await waitShown(ctx, app, "Normal", "the normal view after 「쇼 마침」");
        });
      } finally {
        await display.stop();
      }
    },
  },
];
