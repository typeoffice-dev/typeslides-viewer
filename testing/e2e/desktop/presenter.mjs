// The presenter view and the displays a show stands on (viewer.md 「보기」 발표자 보기, 「두
// 디스플레이」, 「상태와 문구」 슬라이드 쇼와 발표자 보기), and the 「슬라이드 쇼」 settings that
// change them.
//
// On one display the presenter view stands in the window. The scenarios that need a second
// display add one for as long as they run (desktop/virtual-display.m, the lane's addDisplay):
// 1600 x 900 points at scale 1, the size the mockup draws a whole screen at, so the presenter
// view and the slide show on it are held to their frames without scaling. The slide show is
// sent to the main display through 「쇼를 띄울 디스플레이」, which leaves the presenter view on
// the added one.

import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { readPng } from "../lib/png.mjs";
import { StepError } from "./app.mjs";
import { escapeTo, waitShown } from "./commands.mjs";
import {
  DECK_NAME, KEY_CODES, SIDE_MENU, check, label, settle, start, toFrameSlide, using, waitData, waitPosition,
} from "./helpers.mjs";
import { TEXT_REASON, openSettings, pick } from "./settings.mjs";

/// The added display's size, the mockup's whole screen.
export const SCREEN = [1600, 900];

/// The frames' example values the app draws as this run's: the elapsed time (「12:34」, 「08:02」),
/// the time of day (「오후 2:40」) and the notes of the frames' example slide, which the frame
/// deck's third slide does not hold.
const PRESENTER_EXAMPLES = [
  /^\d{2}:\d{2}$/,
  /^(오전|오후) \d{1,2}:\d{2}$/,
  /^매출은 신규 계약/,
];

/// The places on the 2560 x 1440 layout the frames draw at 1600 x 900 that this run fills with
/// its own: the slide shown, the next slide, the notes and the strip draw the frame deck as the
/// app does and the mockup draws its own example slides; the elapsed time and the time of day
/// read the clock.
const SLIDES_REASON =
  "the slides, the next slide, the strip and the notes draw the frame deck as the app renders it, the mockup its own HTML drawing of the example slides; the elapsed time and the time of day read this run's clock";

/// The parts of a presenter frame `size` points large left out of the pixel comparison: the
/// slide shown, the next slide, the notes and the strip (viewer.md 「치수」 발표자 보기, scaled).
function presenterMask([w, h]) {
  const x = (v) => (v / 2560) * w;
  const y = (v) => (v / 1440) * h;
  return [
    [x(24), y(112), x(1513), y(851)],
    [x(1776), y(112), x(571), y(321)],
    [x(1593), y(454), x(2560 - 32 - 1593), y(1230 - 454)],
    [0, y(1286), w, h - y(1286)],
    [x(25), y(72), x(400), y(40)],
    [x(1200), y(72), x(340), y(40)],
  ];
}

/// The app's windows on the screen, by size: the one `size` points large and the others.
export async function windowsBy(app, size) {
  // A window on the whole of a display brings a title bar strip above it, which is no window.
  const all = (await app.windows()).filter((w) => w.bounds[1] >= 0 && w.bounds[3] > 40);
  const fits = (w) => Math.abs(w.bounds[2] - size[0]) < 2 && Math.abs(w.bounds[3] - size[1]) < 2;
  return { on: all.filter(fits), off: all.filter((w) => !fits(w)), all };
}

/// Waits until the app shows `count` windows, one of them `size` points large.
export async function waitWindows(app, count, size, what) {
  let last;
  try {
    return await app.until(what, async () => {
      const w = await windowsBy(app, size);
      last = w.all;
      return w.all.length === count && w.on.length >= 1 ? w : null;
    }, 15000);
  } catch (e) {
    throw new StepError(`${e.message}; the app's windows: ${JSON.stringify(last)}`);
  }
}


/// The elapsed time the presenter view shows, `mm:ss`.
async function elapsed(app) {
  const nodes = await app.all({ role: "AXStaticText" });
  const node = nodes.find((n) => /^\d{2}:\d{2}$/.test(n.value ?? ""));
  if (!node) throw new StepError("the presenter view shows no elapsed time");
  return node.value;
}

/// A button of the presenter view, by the command's name.
function button(ctx, id) {
  return { role: "AXButton", name: label(ctx, id) };
}

/// Presses 「다음」 in the presenter view until `text` shows, at most `most` times.
async function nextUntil(ctx, app, text, most) {
  for (let i = 0; i < most; i++) {
    if (await app.find({ role: "AXStaticText", value: text })) return;
    await app.press(button(ctx, "next"));
    await settle(300);
  }
  await app.waitFor({ role: "AXStaticText", value: text }, `「${text}」 after 「다음」`);
}

/// Opens 설정 › 슬라이드 쇼 and picks 「주 디스플레이」 for 「쇼를 띄울 디스플레이」; back to the view after.
export async function showOnMainDisplay(ctx, app) {
  await openSettings(ctx, app, "viewer-settings-section-show");
  await settle();
  const name = ctx.t("viewer-settings-show-display");
  const main = ctx.t("viewer-settings-show-display-main");
  await pick(app, name, main);
  await waitData(app, "settings.json", (v) => v.show_display === "main", "settings.json to name the main display for the show");
  await app.press({ role: "AXRadioButton", name: ctx.t("app-settings-back") });
  return main;
}

/// A slide whose first effect, a click away, plays for a minute, so the slide is drawn by its
/// playing frames, not as a picture at rest, and so is the slide before any click, whose effect
/// has not played yet: the presenter view's slide, the slide show and the presenter's preview of
/// the next slide each stand as a played place of the cache.
const animated = (name, key) => `import { Animate, Fade, Shape, Slide } from "@typeslides/components";

export default function ${name}() {
  return (
    <Slide layout="title-content" key="${key}">
      <Shape key="bar" frame={{ x: "2cm", y: "5cm", width: "20cm", height: "4cm" }} geometry="rect" fill={{ scheme: "accent1" }} />
      <Animate>
        <Fade target="bar" duration={60} />
      </Animate>
    </Slide>
  );
}
`;

/// The share of the pixels of `rect` (x, y, width, height in window points) of the capture
/// `image`, `scale` pixels a point, that are white: a slide's paper against the presenter view's
/// dark ground.
function whiteShare(image, scale, [x, y, w, h]) {
  let white = 0;
  let all = 0;
  for (let py = Math.round(y * scale); py < Math.round((y + h) * scale); py += 4) {
    for (let px = Math.round(x * scale); px < Math.round((x + w) * scale); px += 4) {
      const i = (py * image.width + px) * 4;
      if (image.data[i] > 235 && image.data[i + 1] > 235 && image.data[i + 2] > 235) white += 1;
      all += 1;
    }
  }
  return white / all;
}

/// Checks that the display under each of `windows` shows it, as `when` says: read from the
/// screen, since a window's number gives its own pixels whatever its display shows.
function checkDisplays(ctx, app, windows, when) {
  windows.forEach((win, i) => {
    const image = readPng(app.captureScreen(win.bounds, join(ctx.evidence, `desktop-two-displays-${when}-${i + 1}.png`)));
    const [, , w, h] = win.bounds;
    const share = whiteShare(image, image.width / w, [0, 0, w, h]);
    ctx.rec.notes.push(`${when}: the white share of the display at ${win.bounds.slice(0, 2)}: ${share.toFixed(2)}`);
    check(share > 0.05, `${when}: the display at ${win.bounds} does not show its window (white share ${share.toFixed(2)})`);
  });
}

export const presenterScenarios = [
  {
    // The presenter view's bottom tools open the show's menus (viewer.md 「발표자 보기」): the pen
    // menu, and 「기타 슬라이드 쇼 옵션」, whose 「발표자 보기 숨기기」 puts the show in its place and
    // whose 「발표자 보기 표시」, from the show tools bar's same menu, brings it back.
    id: "desktop/presenter-menus",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.frame, DECK_NAME);
      await using(await start(ctx, { args: [deck], size: [1280, 800] }), async (app) => {
        await toFrameSlide(ctx, app);
        await app.press(button(ctx, "presenter"));
        await waitShown(ctx, app, "Presenter", "the presenter view in the window");
        await settle(800);
        await app.press(button(ctx, "pen"), 0, "the presenter view's pen");
        await app.waitFor({ name: ctx.t("viewer-command-highlighter") }, "the pen menu's 「형광펜」", 5000);
        await app.capture(join(ctx.evidence, "desktop-presenter-pen.png"));
        await app.key(KEY_CODES.Escape, [], "Esc closes the pen menu");
        await app.waitGone({ name: ctx.t("viewer-command-highlighter") }, "the pen menu closed", 5000);
        await waitShown(ctx, app, "Presenter", "the presenter view kept after Esc over its menu");
        await app.press(button(ctx, "more-options"), 0, "the presenter view's more options");
        const hide = { role: "AXButton", name: ctx.t("viewer-command-hide-presenter") };
        await app.waitFor(hide, "「발표자 보기 숨기기」", 5000);
        await app.capture(join(ctx.evidence, "desktop-presenter-more.png"));
        await app.press(hide, 0, "「발표자 보기 숨기기」");
        await app.until("the presenter view hidden", async () => !(await app.find({ role: "AXButton", name: ctx.ko.get("viewer-command-shortcuts.tips") })), 10000);
        // The show takes the whole screen in an animation; the pointer moves once it stands.
        await settle(2000);
        const w = await app.window();
        const centre = [w.frame[0] + w.frame[2] / 2, w.frame[1] + w.frame[3] / 2];
        await app.pointer(centre[0] - 30, centre[1], false, "a pointer move");
        await app.pointer(centre[0], centre[1] + 10, false, "a pointer move");
        await app.waitFor(button(ctx, "more-options"), "the show tools' more options", 5000);
        await app.press(button(ctx, "more-options"), 0, "the show tools' more options");
        const show = { role: "AXButton", name: ctx.t("viewer-command-show-presenter") };
        await app.press(show, 0, "「발표자 보기 표시」");
        await waitShown(ctx, app, "Presenter", "the presenter view back");
        await app.key(KEY_CODES.Escape, [], "Esc");
      });
    },
  },
  {
    // One display: the presenter view in the window with its own dark title bar, its timer, the
    // notes' size, the last slide's places, the end, and 「슬라이드 쇼 사용」 leaving the slide
    // show alone on the whole screen.
    id: "desktop/presenter-window",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.frame, DECK_NAME);
      await using(await start(ctx, { args: [deck], size: [1280, 800] }), async (app) => {
        const screens = await app.driver.ask({ op: "screens" });
        check(screens.screens.length === 1, `the presenter view stands in the window only with one display; ${screens.screens.length} are connected`);
        await toFrameSlide(ctx, app);
        await app.press(button(ctx, "presenter"));
        await waitShown(ctx, app, "Presenter", "the presenter view in the window");
        check((await app.windows()).length === 1, "the presenter view on one display opened a second window");
        await app.waitFor({ role: "AXStaticText", value: ctx.t("viewer-presenter-title", { name: DECK_NAME }) }, "the presenter view's title bar");
        await settle(800);
        const shot = await app.capture(join(ctx.evidence, "desktop-presenter-window.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 발표자 보기 · 창", {
          size: [1280, 800],
          reason: `${TEXT_REASON}; ${SLIDES_REASON}`,
          mask: presenterMask([1280, 768]).map(([x, y, w, h]) => [x, y + 32, w, h]),
          ignore: PRESENTER_EXAMPLES,
          tolerance: 0.05,
        });

        // The timer pauses, resumes and restarts; the show goes on meanwhile.
        await app.press(button(ctx, "pause-timer"));
        await app.waitFor({ role: "AXStaticText", value: ctx.t("viewer-presenter-paused") }, "「일시 중지됨」");
        await app.waitFor(button(ctx, "resume-timer"), "「타이머 다시 시작」 in place of 「타이머 일시 중지」");
        const stood = await elapsed(app);
        await settle(2200);
        check((await elapsed(app)) === stood, `the paused timer moved from ${stood}`);
        await app.press(button(ctx, "resume-timer"));
        await app.until("the timer running again", async () => (await elapsed(app)) !== stood, 5000);
        await app.press(button(ctx, "restart-timer"));
        await app.until("the timer back at zero", async () => /^00:0[0-2]$/.test(await elapsed(app)), 5000);

        // The notes' text grows and shrinks.
        const notes = { role: "AXStaticText", contains: "전년 대비" };
        const first = (await app.waitFor(notes, "the third slide's notes")).frame[3];
        await app.press(button(ctx, "notes-larger"));
        await app.until("the notes larger", async () => (await app.find(notes)).frame[3] > first, 5000);
        await app.press(button(ctx, "notes-smaller"));
        await app.until("the notes back to their size", async () => Math.abs((await app.find(notes)).frame[3] - first) < 1, 5000);

        // The last slide: the end of the show in the next slide's place and no notes; then the
        // end screen.
        await nextUntil(ctx, app, ctx.t("viewer-presenter-end-label"), 4);
        await app.waitFor({ role: "AXStaticText", value: ctx.t("viewer-notes-empty-message") }, "the last slide's missing notes");
        await app.press(button(ctx, "next"));
        await app.waitFor({ role: "AXStaticText", value: ctx.t("viewer-show-at-end") }, "「쇼 끝」 after the last slide");
        await app.press(button(ctx, "previous"));

        // 「슬라이드 쇼 사용」 leaves the slide show alone on the whole screen; Esc ends it.
        await app.press(button(ctx, "use-slide-show"));
        await waitShown(ctx, app, "Show", "the slide show alone after 「슬라이드 쇼 사용」");
        await settle(1200);
        await app.key(KEY_CODES.Escape);
        await waitShown(ctx, app, "Normal", "the normal view after Esc");
      });
    },
  },
  {
    // Two displays: the presenter view on one, the slide show on the other, both on the whole
    // display; 「처음부터」 starts both while 「발표자 보기 사용」 is on and the slide show alone
    // when it is off; 「화면 전환」 swaps them and 「슬라이드 쇼 사용」 leaves the slide show alone.
    id: "desktop/two-displays",
    async run(ctx) {
      const display = await ctx.lane.addDisplay(SCREEN[0], SCREEN[1]);
      try {
        const deck = ctx.copy(ctx.decks.frame, DECK_NAME);
        await using(await start(ctx, { args: [deck] }), async (app) => {
          await waitPosition(ctx, app, 1);
          const main = await showOnMainDisplay(ctx, app);
          ctx.rec.notes.push(`the slide show goes on 「${main}」, the presenter view on the added display (${display.id})`);
          await toFrameSlide(ctx, app);
          await app.press(button(ctx, "presenter"));
          let w = await waitWindows(app, 2, SCREEN, "the presenter view on the added display and the slide show on the main one");
          await settle(1500);
          checkDisplays(ctx, app, w.all, "started");
          let shot = await app.captureWindow(w.on[0], join(ctx.evidence, "desktop-presenter.png"));
          await ctx.compare(ctx.rec, shot, "뷰어 · 발표자 보기", {
            size: SCREEN,
            reason: `${TEXT_REASON}; ${SLIDES_REASON}`,
            mask: presenterMask(SCREEN),
            ignore: PRESENTER_EXAMPLES,
            tolerance: 0.05,
          });
          // The slide show stands on the main display, the slide shown.
          const audience = w.off[0];
          check(audience.bounds[0] === 0 && audience.bounds[1] === 0, `the slide show stands at ${audience.bounds}, not on the main display`);
          app.captureNumber(audience.number, join(ctx.evidence, "desktop-two-displays-audience.png"));
          ctx.rec.notes.push(
            "「뷰어 · 두 디스플레이」 draws both screens side by side at 48.5 %: each is held by its own frame (「뷰어 · 발표자 보기」 above, the slide show by its place and slide below), not the composite",
          );

          // The paused timer's frame.
          await app.press(button(ctx, "pause-timer"));
          await app.waitFor({ role: "AXStaticText", value: ctx.t("viewer-presenter-paused") });
          await settle(400);
          shot = await app.captureWindow(w.on[0], join(ctx.evidence, "desktop-presenter-paused.png"));
          await ctx.compare(ctx.rec, shot, "뷰어 · 발표자 보기 · 타이머 일시 중지", {
            size: SCREEN,
            reason: `${TEXT_REASON}; ${SLIDES_REASON}`,
            mask: presenterMask(SCREEN),
            ignore: PRESENTER_EXAMPLES,
            tolerance: 0.05,
          });
          await app.press(button(ctx, "resume-timer"));

          // The last slide, with no notes.
          await nextUntil(ctx, app, ctx.t("viewer-presenter-end-label"), 4);
          await settle(600);
          shot = await app.captureWindow(w.on[0], join(ctx.evidence, "desktop-presenter-last.png"));
          await ctx.compare(ctx.rec, shot, "뷰어 · 발표자 보기 · 노트 없는 마지막 슬라이드", {
            size: SCREEN,
            reason: `${TEXT_REASON}; ${SLIDES_REASON}`,
            mask: presenterMask(SCREEN).filter((_, i) => i !== 1 && i !== 2),
            // The frame's sentence is the whole notes box (.vw-notes, 584 x 485 at this size),
            // the app's the line it draws at the box's top left: their places are compared by
            // the pixels here, which hold the line where the frame draws it.
            ignore: [...PRESENTER_EXAMPLES, ctx.t("viewer-notes-empty-message")],
            tolerance: 0.05,
          });

          // 「화면 전환」 swaps the displays.
          await app.press(button(ctx, "swap-displays"));
          w = await app.until("the presenter view on the main display and the slide show on the added one", async () => {
            const now = await windowsBy(app, SCREEN);
            if (now.all.length !== 2 || now.on.length !== 1) return null;
            const show = now.on[0];
            const presenter = now.off[0];
            return presenter.bounds[0] === 0 && show.bounds[0] !== 0 ? now : null;
          }, 15000);
          await app.waitFor({ role: "AXButton", name: ctx.ko.get("viewer-command-shortcuts.tips") }, "the presenter view after the swap");
          await settle(1500);
          checkDisplays(ctx, app, w.all, "swapped");

          // 「슬라이드 쇼 사용」: the slide show on both displays, each window staying on its own.
          await app.press(button(ctx, "use-slide-show"));
          await app.until(
            "the presenter view to be gone",
            async () => !(await app.find({ role: "AXButton", name: ctx.ko.get("viewer-command-shortcuts.tips") })),
            15000,
          );
          await settle(1500);
          const both = await windowsBy(app, SCREEN);
          const places = JSON.stringify(both.all.map((v) => v.bounds));
          check(
            both.all.length === 2 && both.on.length === 1 && both.on[0].bounds[0] !== 0 && both.off[0].bounds[0] === 0,
            `the slide show does not stand on both displays: ${places}`,
          );
          checkDisplays(ctx, app, both.all, "both");
          await escapeTo(ctx, app, "Normal", "the window back after the show");

          // 「처음부터」 with two displays starts the presenter view; with 「발표자 보기 사용」 off,
          // the slide show alone on its display.
          await app.press(button(ctx, "from-start"));
          await waitWindows(app, 2, SCREEN, "「처음부터」 starting the presenter view and the slide show");
          await escapeTo(ctx, app, "Normal");
          await openSettings(ctx, app, "viewer-settings-section-show");
          const presenterView = await app.waitFor({ role: "AXCheckBox", contains: ctx.t("viewer-settings-presenter-view") });
          await app.press({ role: "AXCheckBox", name: presenterView.title });
          await waitData(app, "settings.json", (v) => v.presenter_view === false, "settings.json to hold the presenter view off");
          await app.press({ role: "AXRadioButton", name: ctx.t("app-settings-back") });
          await app.press(button(ctx, "from-start"));
          await app.until("the slide show alone on the main display", async () => {
            const all = (await app.windows()).filter((w) => w.bounds[1] >= 0 && w.bounds[3] > 40);
            return all.length === 1 && all[0].bounds[0] === 0 && all[0].bounds[2] !== SCREEN[0];
          }, 15000);
          // The window takes the screen in an animation; keys wait for it to end.
          await settle(1500);
          await escapeTo(ctx, app, "Normal");
        });
      } finally {
        await display.stop();
      }
    },
  },
  {
    // Two displays and a window that stands in the system's full screen: the presenter view and
    // the slide show cover the whole of their displays, the menu bar's strip with them. Whichever
    // way the show ends (Esc, going on after the last slide, the audience's display taken away) the
    // window is in full screen again; closing the window or quitting in the middle of the show
    // leaves the menu bar and the Dock as they were.
    id: "desktop/two-displays-full-screen",
    async run(ctx) {
      let display = await ctx.lane.addDisplay(SCREEN[0], SCREEN[1]);
      try {
        const deck = ctx.copy(ctx.decks.frame, DECK_NAME);
        const hidden = async (app) => (await app.driver.ask({ op: "front" })).options;
        const showFromFullScreen = async (app, first) => {
          // The main display's size is read each time: the system may give it another resolution when the
          // other display goes, and a process that lives through that is told the one from before.
          const main = () => ctx.lane.screen().screens.map((s) => s.frame).find(([x, y]) => x === 0 && y === 0);
          const whole = (w, [, , width, height]) => w.bounds[0] === 0 && w.bounds[2] === width && w.bounds[3] === height;
          const full = (when) => app.until(`the window in full screen ${when}`, async () => {
            if (!(await app.driver.ask({ op: "window" })).full) return false;
            const size = main();
            return (await app.windows()).some((w) => whole(w, size));
          }, 15000);
          if (first) {
            await waitPosition(ctx, app, 1);
            check((await hidden(app)) === 0, "the menu bar or the Dock is hidden before the show");
            const buttons = await app.all({ role: "AXButton" });
            const green = buttons.findIndex((b) => b.subrole === "AXFullScreenButton");
            check(green >= 0, "the window has no full screen button");
            await app.press({ role: "AXButton" }, green, "the full screen button");
          }
          await full(first ? "before the show" : "between two shows");
          await settle(1500);
          await app.press(button(ctx, "from-start"));
          const w = await waitWindows(app, 2, SCREEN, "the presenter view on the main display and the slide show on the added one");
          await settle(1500);
          check(w.off.length === 1 && whole(w.off[0], main()), `the presenter view stands at ${w.off.map((v) => v.bounds)}, not on the whole of the main display`);
          checkDisplays(ctx, app, w.all, "from-full-screen");
          return full;
        };
        await using(await start(ctx, { args: [deck], size: [1280, 800] }), async (app) => {
          let full = await showFromFullScreen(app, true);
          await escapeTo(ctx, app, "Normal", "the window back after Esc");
          await full("after Esc");

          full = await showFromFullScreen(app, false);
          await nextUntil(ctx, app, ctx.t("viewer-presenter-end-label"), 6);
          // 「다음」 leads to the show's end and is off there: the key goes on from it.
          await app.press(button(ctx, "next"));
          await app.waitFor({ role: "AXStaticText", value: ctx.t("viewer-show-at-end") }, "「쇼 끝」 after the last slide");
          await app.key(KEY_CODES.ArrowRight, [], "→ at the show's end");
          await waitShown(ctx, app, "Normal", "the window back after the last slide");
          await full("after the last slide");

          full = await showFromFullScreen(app, false);
          await display.stop();
          display = null;
          await settle(3000);
          await escapeTo(ctx, app, "Normal", "the window back after its show lost a display");
          await full("after the display was taken away");
        });

        display = await ctx.lane.addDisplay(SCREEN[0], SCREEN[1]);
        for (const [code, how] of [[KEY_CODES.W, "⌘W"], [KEY_CODES.Q, "⌘Q"]]) {
          await using(await start(ctx, { args: [deck], size: [1280, 800] }), async (app) => {
            await showFromFullScreen(app, true);
            await app.key(code, ["cmd"], `${how} in the middle of the show`);
            await app.until(`the menu bar and the Dock back after ${how}`, async () => (await hidden(app)) === 0, 15000);
          });
        }
      } finally {
        await display?.stop();
      }
    },
  },
  {
    // Two displays and a slide that plays on its own: the presenter view draws the slide in its
    // place beside the slide show, whose screen and the preview of the next slide are played
    // places too; none of the three may release another's layers, which left the presenter view's
    // slide empty.
    id: "desktop/presenter-played-slide",
    async run(ctx) {
      const display = await ctx.lane.addDisplay(SCREEN[0], SCREEN[1]);
      try {
        const deck = ctx.copy(ctx.decks.frame, DECK_NAME);
        writeFileSync(join(deck, "slides", "animated.tsx"), animated("Animated", "animated"));
        writeFileSync(join(deck, "slides", "animated-next.tsx"), animated("AnimatedNext", "animated-next"));
        const entry = join(deck, "deck.tsx");
        writeFileSync(
          entry,
          readFileSync(entry, "utf8")
            .replace('import Cover from "./slides/cover";', 'import Animated from "./slides/animated";\nimport AnimatedNext from "./slides/animated-next";\nimport Cover from "./slides/cover";')
            .replace("      <Cover />", "      <Animated />\n      <AnimatedNext />\n      <Cover />"),
        );
        await using(await start(ctx, { args: [deck] }), async (app) => {
          await settle(3000);
          await showOnMainDisplay(ctx, app);
          await app.press(button(ctx, "presenter"));
          const w = await waitWindows(app, 2, SCREEN, "the presenter view and the slide show");
          await app.press(button(ctx, "next"));
          await settle(4000);
          const file = join(ctx.evidence, "desktop-presenter-played.png");
          await app.captureWindow(w.on[0], file);
          // The slide's place in the presenter view (viewer.md 「치수」 발표자 보기, scaled).
          const share = whiteShare(readPng(file), 1, [(24 / 2560) * SCREEN[0], (112 / 1440) * SCREEN[1], (1513 / 2560) * SCREEN[0], (851 / 1440) * SCREEN[1]]);
          ctx.rec.notes.push(`the white share of the presenter view's slide place: ${share.toFixed(2)}`);
          check(share > 0.2, `the presenter view's slide place is empty (white share ${share.toFixed(2)})`);
          await escapeTo(ctx, app, "Normal", "the window back after the show");
        });
      } finally {
        await display.stop();
      }
    },
  },
  {
    // 설정 › 슬라이드 쇼: its frame, and each row read by what it changes: the show ends after
    // its last slide with 「검은 화면으로 끝내기」 off, the colours are kept, the timer waits at
    // zero with 「쇼를 시작하면 타이머 시작」 off.
    id: "desktop/settings-show",
    async run(ctx) {
      const home = ctx.folder("home-show");
      const deck = ctx.copy(ctx.decks.frame, DECK_NAME);
      await using(await start(ctx, { home, args: [deck] }), async (app) => {
        await waitPosition(ctx, app, 1);
        await openSettings(ctx, app, "viewer-settings-section-show");
        await app.waitFor({ role: "AXPopUpButton", contains: ctx.t("viewer-settings-show-tools") });
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-settings-show.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 설정 · 슬라이드 쇼", {
          reason: `${TEXT_REASON}; the side menu is left out, the frame's listing every later section; the nine ink and laser colour discs are captured with the display's colour profile (3.05% measured, every word in place)`,
          tolerance: 0.035,
          mask: [SIDE_MENU],
          // The look's checkbox sets its text 8 after the box, the frame's rows further in; the
          // same widget the other settings frames hold.
          ignore: [ctx.t("viewer-settings-show-hidden.description")],
        });
        const black = await app.waitFor({ role: "AXCheckBox", contains: ctx.t("viewer-settings-black-end") });
        await app.press({ role: "AXCheckBox", name: black.title });
        await waitData(app, "settings.json", (v) => v.end_black === false, "settings.json to hold the end screen off");
        await pick(app, ctx.t("viewer-settings-show-tools"), ctx.t("viewer-settings-show-tools-never"));
        await waitData(app, "settings.json", (v) => v.show_tools === "never", "settings.json to hold the tools never shown");
        await app.press({ role: "AXRadioButton", name: ctx.t("viewer-show-color-green") }, 0, "the laser pointer's green");
        await waitData(app, "settings.json", (v) => v.laser_colour === "green", "settings.json to hold the green laser");
        await app.press({ role: "AXRadioButton", name: ctx.t("viewer-show-color-blue") }, 1, "the pen's blue");
        await waitData(app, "settings.json", (v) => v.pen_colour === "blue", "settings.json to hold the blue pen");
        const timer = await app.waitFor({ role: "AXCheckBox", contains: ctx.t("viewer-settings-start-timer") });
        await app.press({ role: "AXCheckBox", name: timer.title });
        await waitData(app, "settings.json", (v) => v.timer_starts === false, "settings.json to hold the timer waiting");
        await app.press({ role: "AXRadioButton", name: ctx.t("app-settings-back") });

        // No end screen: the next after the last slide ends the show.
        await app.press(button(ctx, "from-start"));
        await waitShown(ctx, app, "Show");
        await settle(1500);
        // The shown slides are 1, 2, 3 and 5 (the fourth is hidden).
        for (const n of [2, 3, 5]) {
          await app.key(KEY_CODES.ArrowRight);
          await app.waitFor({ role: "AXButton", name: ctx.t("viewer-slides-shown", { number: n }) }, `slide ${n} in the show`);
          await settle(800);
        }
        await app.key(KEY_CODES.ArrowRight);
        await waitShown(ctx, app, "Normal", "the show ended after its last slide, with no end screen");

        // The timer waits at zero.
        await app.press(button(ctx, "presenter"));
        await waitShown(ctx, app, "Presenter");
        await app.waitFor({ role: "AXStaticText", value: ctx.t("viewer-presenter-paused") }, "「일시 중지됨」 from the show's start");
        await settle(1500);
        check((await elapsed(app)) === "00:00", "the timer did not wait at zero");
        await app.press(button(ctx, "end-show"));
        await waitShown(ctx, app, "Normal");
      });
    },
  },
];
