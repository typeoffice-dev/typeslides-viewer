// The slide show's tools on the desktop (viewer.md 「보기」 슬라이드 쇼, 「펜」): the number typed
// then Return, the all-slides grid, the black and white screens, the pen with its menu, the
// highlighter, the eraser and clearing the ink, the laser pointer, slide zoom and the 「기타
// 슬라이드 쇼 옵션」 menu, each given by its key or its button in the show tools bar and read
// back from the window: the slide the show names, the buttons' states and the screen's pixels.
// The show screens are 2560 by 1440 point frames in the mockup and the show takes whatever
// screen the lane runs on, so the captures are held to the frames' colours and marks, not
// compared block by block.

import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { readPng } from "../lib/png.mjs";
import { StepError } from "./app.mjs";
import { DECK_NAME, KEY_CODES, check, label, position, settle, settledWindow, start, using } from "./helpers.mjs";
import { toSrgb } from "./playback.mjs";

/// The slide the show names to the screen reader, `n` of 「슬라이드 n」.
async function showing(app) {
  // The driver matches a node's name against its title or description; the slide's node is
  // named 「슬라이드 n」.
  for (let n = 1; n <= 40; n++) {
    if (await app.find({ role: "AXImage", name: `슬라이드 ${n}` })) return n;
  }
  return null;
}

async function waitShowing(app, n, what) {
  await app.until(what ?? `the show on slide ${n}`, async () => (await showing(app)) === n, 10000).catch(async (e) => {
    const images = (await app.all({ role: "AXImage" })).map((x) => x.title ?? x.description);
    throw new Error(`${e.message}; the window's images: ${JSON.stringify(images)}`);
  });
}

/// The share of a capture's pixels within `tolerance` of `rgb`.
function share(shot, rgb, tolerance = 6) {
  const { data, width, height } = shot.image;
  let hits = 0;
  for (let i = 0; i < width * height; i++) {
    const j = i * 4;
    if (Math.abs(data[j] - rgb[0]) <= tolerance && Math.abs(data[j + 1] - rgb[1]) <= tolerance && Math.abs(data[j + 2] - rgb[2]) <= tolerance) hits++;
  }
  return hits / (width * height);
}

/// How many pixels two captures of the same size differ in.
function changed(a, b) {
  let n = 0;
  for (let i = 0; i < a.image.data.length; i += 4) {
    if (Math.abs(a.image.data[i] - b.image.data[i]) + Math.abs(a.image.data[i + 1] - b.image.data[i + 1]) + Math.abs(a.image.data[i + 2] - b.image.data[i + 2]) > 30) n++;
  }
  return n;
}

export const showToolsScenarios = [
  {
    id: "desktop/show-pen",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      const evidence = join(ctx.evidence, "show-pen");
      mkdirSync(evidence, { recursive: true });
      const NEXT = { role: "AXButton", name: label(ctx, "next") };
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await settle(1500);
        await app.key(KEY_CODES.Enter, ["cmd", "shift"], "「처음부터」");
        await settledWindow(app, 1200);
        await settle(1500);
        await waitShowing(app, 1);
        const w = await settledWindow(app, 1200);
        const centre = [w.frame[0] + w.frame[2] / 2, w.frame[1] + w.frame[3] / 2];
        // Each capture in sRGB, as the frames' colours are written.
        const shot = async (name) => {
          const taken = await app.capture(join(evidence, `${name}.png`));
          toSrgb(taken.file);
          return { ...taken, image: readPng(taken.file) };
        };
        // The bars the show opens with hide after a while without the pointer; the slide at rest
        // is the one without them, which the slide uncovered later is held to.
        await app.waitGone(NEXT, "the show's bars hiding", 20000);
        await settle(600);
        const plain = await shot("slide-1");

        // The number then Return goes to that slide.
        await app.key(KEY_CODES.Num3, [], "3");
        await app.key(KEY_CODES.Enter, [], "Return");
        await waitShowing(app, 3, "slide 3 after 3 then Return");
        await app.key(KEY_CODES.Num1, [], "1");
        await app.key(KEY_CODES.Enter, [], "Return");
        await waitShowing(app, 1, "slide 1 after 1 then Return");

        // B covers the slide with black, W with white; any key only uncovers it.
        await app.key(KEY_CODES.B, [], "B");
        await settle(600);
        const black = await shot("black");
        check(share(black, [0, 0, 0]) > 0.99, `the black screen is ${(share(black, [0, 0, 0]) * 100).toFixed(1)}% black`);
        check(!(await app.find(NEXT)), "the tools bar shows over the black screen");
        await app.key(KEY_CODES.ArrowRight, [], "→ over the black screen");
        await waitShowing(app, 1, "→ over the black screen uncovers slide 1 without stepping");
        await app.key(KEY_CODES.W, [], "W");
        await settle(600);
        const white = await shot("white");
        check(share(white, [255, 255, 255]) > 0.99, `the white screen is ${(share(white, [255, 255, 255]) * 100).toFixed(1)}% white`);
        await app.key(KEY_CODES.Escape, [], "Esc over the white screen");
        await settle(600);
        check((await app.window()).frame[2] > 1200, "Esc over the white screen ended the show");
        const uncovered = await shot("uncovered");
        const moved = changed(uncovered, plain);
        const front = await app.driver.ask({ op: "front" });
        check(
          moved < plain.image.width * plain.image.height * 0.01,
          `the slide did not come back after the white screen: ${moved} of ${plain.image.width * plain.image.height} pixels differ, the window is ${JSON.stringify((await app.window()).frame)}, the front app is ${front.name}, the capture is evidence/uncovered.png`,
        );

        // G opens the grid: #191919 behind, the current slide's #DA6A53 border; a press on a
        // preview goes there, Esc closes it.
        await app.key(KEY_CODES.G, [], "G");
        await app.waitFor({ role: "AXButton", name: "2" }, "the grid's slide 2", 15000);
        const grid = await shot("grid");
        check(share(grid, [0x19, 0x19, 0x19], 3) > 0.4, "the grid's background is not #191919");
        check(share(grid, [0xda, 0x6a, 0x53], 8) > 0.0005, "the grid marks no current slide");
        await app.key(KEY_CODES.Escape, [], "Esc over the grid");
        await app.waitGone({ role: "AXButton", name: "2" }, "the grid closed by Esc", 5000);
        await app.key(KEY_CODES.G, [], "G");
        await app.waitFor({ role: "AXButton", name: "2" }, "the grid's slide 2 again", 15000);
        await app.press({ role: "AXButton", name: "2" }, 0, "slide 2 in the grid");
        await waitShowing(app, 2, "slide 2 pressed in the grid");

        // ⌘P turns the pen on; a drag draws and steps nothing; E clears the slide's ink.
        await app.key(KEY_CODES.P, ["cmd"], "⌘P");
        await settle(400);
        const before = await shot("pen-before");
        await app.drag([centre[0] - 200, centre[1] + 100], [centre[0] + 200, centre[1] + 140], "a stroke with the pen");
        await settle(600);
        const inked = await shot("pen-ink");
        check((await showing(app)) === 2, "the pen's stroke stepped the show");
        // The pen's red, #D13438, is on the slide only where the ink is.
        const red = (shot) => share(shot, [0xd1, 0x34, 0x38], 24);
        check(red(before) === 0 && red(inked) > 0, "the pen drew nothing");
        // The ink stays on its slide: away and back, it is there.
        await app.key(KEY_CODES.ArrowRight, [], "→ with the pen on");
        await waitShowing(app, 3, "the next slide with the pen on");
        await app.key(KEY_CODES.ArrowLeft, [], "←");
        await waitShowing(app, 2);
        // The slide comes back a frame before the ink over it does on a loaded machine: the ink
        // is waited for, and its absence after the wait is the failure.
        await app
          .until("the ink back on slide 2", async () => red(await shot("pen-back")) > red(inked) * 0.8, 10000)
          .catch(() => {
            throw new StepError("the ink did not stay on slide 2");
          });
        await app.key(KEY_CODES.E, [], "E");
        await settle(600);
        check(red(await shot("pen-cleared")) === 0, "E left ink on the slide");

        // The pen from the bar: the highlighter draws, the eraser takes the stroke away, pressing
        // the eraser again turns the pen off.
        const bar = async (id, what) => {
          await app.pointer(centre[0] + 30, centre[1] + 30, false, "a pointer move");
          await app.pointer(centre[0] + 40, centre[1] + 35, false, "a pointer move");
          // A tool that is on is published as selected, which the system may give another role.
          const tool = { name: label(ctx, id) };
          await app.waitFor(tool, `the tools bar's ${what}`, 3000).catch(async (e) => {
            await shot(`bar-${id}-missing`);
            throw e;
          });
          await app.press(tool, 0, `the bar's ${what}`);
        };
        await bar("pen", "pen");
        await app.press({ name: label(ctx, "highlighter") }, 0, "「형광펜」");
        await settle(300);
        await app.drag([centre[0] - 200, centre[1] - 50], [centre[0] + 200, centre[1] - 50], "a stroke with the highlighter");
        await settle(600);
        const lit = await shot("highlighter");
        // The highlighter's #FFFF00 at half over white.
        const yellow = (shot) => share(shot, [0xff, 0xff, 0x80], 12);
        check(yellow(lit) > 0, "the highlighter drew nothing");
        await bar("pen", "pen");
        await app.press({ name: label(ctx, "eraser") }, 0, "「지우개」");
        await app.pointer(centre[0], centre[1] - 50, true, "the eraser on the stroke");
        await settle(600);
        check(yellow(await shot("erased")) === 0, "the eraser left the stroke");
        // The ink bar has no row for 「펜 끄기」: the tool that is on turns off when it is pressed again.
        // The bars hide while the pointer rests on the slide: a pointer move shows them.
        await app.pointer(centre[0] + 30, centre[1] + 30, false, "a pointer move");
        await app.pointer(centre[0] + 40, centre[1] + 35, false, "a pointer move");
        const eraser = { name: label(ctx, "eraser") };
        await app.waitFor(eraser, "the ink bar's eraser", 5000);
        await app.press(eraser, 0, "「지우개」 again: the pen off");
        await settle(600);
        await shot("pen-off");
        await app.pointer(centre[0], centre[1], true, "a click with the pen off");
        await waitShowing(app, 3, "the click stepped the show with the pen off");

        // ⌘L: the laser pointer's red ring where the pointer stands; ⌘L again turns it off.
        await app.key(KEY_CODES.L, ["cmd"], "⌘L");
        await app.pointer(centre[0] + 10, centre[1] + 10, false, "the laser over the slide");
        await settle(500);
        const laser = await shot("laser");
        check(share(laser, [0xd1, 0x34, 0x38], 12) > 0, "the laser draws no red ring");
        await app.pointer(centre[0] + 10, centre[1] + 10, true, "a click with the laser on");
        await settle(800);
        check((await showing(app)) === 3, "a click with the laser on stepped the show");
        await app.key(KEY_CODES.L, ["cmd"], "⌘L again");

        // Slide zoom from the bar: a press magnifies there, Esc leaves the zoom, not the show.
        const unzoomed = await shot("unzoomed");
        await bar("slide-zoom", "slide zoom");
        await app.pointer(centre[0] - 100, centre[1] - 60, true, "a press to zoom");
        await settle(1500);
        const zoomed = await shot("zoomed");
        check(changed(zoomed, unzoomed) > unzoomed.image.width * unzoomed.image.height * 0.05, "the press did not zoom the slide");
        check((await showing(app)) === 3, "the zoom's press stepped the show");
        await app.key(KEY_CODES.Escape, [], "Esc over the zoom");
        await settle(1000);
        check((await app.window()).frame[2] > 1200, "Esc over the zoom ended the show");
        await app.key(KEY_CODES.Escape, [], "Esc over the zoom tool");

        // Past the last slide the end screen says how to end; 「이전」 goes back to the last slide.
        await app.key(KEY_CODES.Num4, [], "4");
        await app.key(KEY_CODES.Enter, [], "Return");
        await app.key(KEY_CODES.Num9, [], "9");
        await app.key(KEY_CODES.Enter, [], "Return");
        const last = await app.until("the last slide", async () => showing(app), 10000);
        await app.key(KEY_CODES.ArrowRight, [], "→ past the last slide");
        const ended = { role: "AXStaticText", value: ctx.t("viewer-show-ended") };
        await app.waitFor(ended, "the end screen's words", 10000);
        await shot("end");
        await app.key(KEY_CODES.ArrowLeft, [], "← from the end screen");
        await waitShowing(app, last, "the last slide again");

        // The 「기타 슬라이드 쇼 옵션」 menu: 「검은 화면」 covers the slide, 「쇼 마침」 ends the show.
        await bar("more-options", "more options");
        await app.press({ name: label(ctx, "black-screen") }, 0, "「검은 화면」");
        await settle(600);
        check(share(await shot("more-black"), [0, 0, 0]) > 0.99, "「검은 화면」 from the menu did not cover the slide");
        await app.key(KEY_CODES.Space, [], "Space");
        await settle(400);
        await bar("more-options", "more options");
        await app.press({ name: label(ctx, "end-show") }, 0, "「쇼 마침」");
        await app.until("the show ended", async () => (await app.window()).frame[2] < 1700, 10000);
      });
    },
  },
  {
    // The all-slides grid scrolls past the screen's foot (viewer.md 「보기」 슬라이드 쇼): the
    // builder's feature deck, whose rows run far below the screen. The wheel and a trackpad
    // gesture scroll it; End brings the last row with the chosen last slide, Home the first;
    // Return goes to the slide chosen. Each preview is a button named by its number, and its
    // frame says whether it stands on the screen.
    id: "desktop/show-grid-scroll",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.featureFolder, "feature-deck");
      await using(await start(ctx, { args: [deck] }), async (app) => {
        // The deck's whole build first, so the grid holds every slide.
        const [, last] = await app.until("the feature deck built", async () => {
          const at = await position(ctx, app);
          return at?.[1] > 16 ? at : null;
        }, 180000);
        await settle(1500);
        // The window is already wider than a show test of 1200 points: the show is read as the
        // window covering the main screen, once its animation has stood.
        const screen = (await app.driver.ask({ op: "screens" })).screens[0].frame;
        await app.key(KEY_CODES.Enter, ["cmd", "shift"], "「처음부터」");
        await app.until("the show on the whole screen", async () => {
          const now = await app.window();
          return now.ok && now.frame[2] >= screen[2] - 1 && now.frame[3] >= screen[3] - 1 ? now : null;
        }, 60000);
        await settle(2000);
        const w = await app.window();
        await app.key(KEY_CODES.G, [], "G");
        await app.waitFor({ role: "AXButton", name: "1" }, "the grid's slide 1", 30000);
        await settle(1500);
        const [, top, , height] = w.frame;
        const foot = top + height;
        // The grid's previews, each named by its number and 「· 숨긴 슬라이드」 when hidden; only
        // the rows on the screen are drawn, so a preview off it is found by no name.
        const preview = async (n) =>
          (await app.find({ role: "AXButton", name: String(n) })) ??
          (await app.find({ role: "AXButton", name: ctx.t("viewer-show-all-hidden", { number: n }) }));
        const shown = (b) => Boolean(b?.frame) && b.frame[1] >= top - 1 && b.frame[1] + b.frame[3] <= foot + 1;
        await app.capture(join(ctx.evidence, "show-grid-open.png"));
        check(shown(await preview(1)), `slide 1 is not on the screen when the grid opens (${JSON.stringify((await preview(1))?.frame)} on ${JSON.stringify(w.frame)})`);
        check(!shown(await preview(last)), `slide ${last} is on the screen before any scroll`);
        check((await app.all({ role: "AXButton" })).length < last, "the grid published every slide, the rows off the screen too");
        const at = { x: w.frame[0] + w.frame[2] / 2, y: top + height / 2 };
        const scroll = async (events, gap) => {
          const r = await app.driver.ask({ op: "scroll", ...at, events, gap });
          if (!r.ok) throw new StepError("the scroll events were not posted");
          await settle(800);
        };
        // Where the rows stand: the top of the first preview drawn, counted from the grid's top
        // as if every row above it were drawn too.
        const rowsAt = async () => {
          const drawn = (await app.all({ role: "AXButton" }))
            .map((b) => ({ n: Number.parseInt(String(b.title ?? b.description ?? ""), 10), frame: b.frame }))
            .filter((b) => Number.isInteger(b.n) && b.frame)
            .sort((p, q) => p.n - q.n);
          const first = drawn[0];
          const pitch = drawn.find((b) => b.n === first.n + 4);
          const row = pitch ? pitch.frame[1] - first.frame[1] : first.frame[3];
          return first.frame[1] - Math.floor((first.n - 1) / 4) * row;
        };
        // The wheel: notches down move the rows up.
        const before = await rowsAt();
        await scroll(Array(6).fill({ unit: "line", dy: -3, dx: 0 }));
        // The rows are read until they have moved: the window draws the scroll a frame after the
        // events, later on a loaded machine.
        const moved = async (from, what) => {
          let now = from;
          await app
            .until(`the grid's rows moved by ${what}`, async () => {
              now = await rowsAt();
              return now < from - 50;
            }, 10000)
            .catch(() => {
              throw new StepError(`${what} left the grid's rows in place (at ${from}, then ${now})`);
            });
          return now;
        };
        const wheeled = await moved(before, "the wheel");
        // A trackpad gesture: two fingers up move them further.
        const pixel = (dy, phase) => ({ unit: "pixel", dy, phase, momentum: 0 });
        await scroll([pixel(-40, 1), ...Array(10).fill(pixel(-40, 2)), pixel(0, 4)]);
        await moved(wheeled, "the trackpad");
        await app.capture(join(ctx.evidence, "show-grid-scrolled.png"));
        // End: the last slide chosen and on the screen; Home: the first back.
        await app.key(KEY_CODES.End, [], "End over the grid");
        await app.until(`slide ${last} on the screen after End`, async () => shown(await preview(last)), 10000);
        await app.capture(join(ctx.evidence, "show-grid-end.png"));
        await app.key(KEY_CODES.Home, [], "Home over the grid");
        await app.until("slide 1 on the screen after Home", async () => shown(await preview(1)), 10000);
        // The scroll bar at the screen's right edge: its handle dragged to the foot brings the
        // last row.
        const edge = w.frame[0] + w.frame[2] - 3;
        await app.drag([edge, top + 20], [edge, foot - 10], "the grid's scroll bar dragged down");
        await app.until(`slide ${last} on the screen after the bar's drag`, async () => shown(await preview(last)), 10000);
        check(!shown(await preview(1)), "slide 1 stayed on the screen after the bar's drag");
        await app.capture(join(ctx.evidence, "show-grid-bar.png"));
        await app.key(KEY_CODES.Home, [], "Home over the grid");
        await app.until("slide 1 on the screen after Home", async () => shown(await preview(1)), 10000);
        await app.key(KEY_CODES.End, [], "End over the grid");
        await app.until(`slide ${last} on the screen after End`, async () => shown(await preview(last)), 10000);
        await app.key(KEY_CODES.Enter, [], "Return over the grid");
        await app.waitGone({ role: "AXButton", name: "1" }, "the grid closed by Return", 10000);
        await app.until(`the show on slide ${last}`, async () => Boolean(await app.find({ role: "AXImage", name: `슬라이드 ${last}` })), 15000);
        await app.key(KEY_CODES.Escape, [], "Esc");
        await app.until("the show ended", async () => (await app.window()).frame[2] < screen[2] - 1, 10000);
      });
    },
  },
  {
    // A trackpad flick whose events reach the window together, as they do on a slow frame: the
    // moves and the end of one gesture land in one frame, and the grid still scrolls by them.
    id: "desktop/show-grid-flick",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.featureFolder, "feature-deck");
      await using(await start(ctx, { args: [deck] }), async (app) => {
        const [, last] = await app.until("the feature deck built", async () => {
          const at = await position(ctx, app);
          return at?.[1] > 16 ? at : null;
        }, 180000);
        await settle(1500);
        const screen = (await app.driver.ask({ op: "screens" })).screens[0].frame;
        await app.key(KEY_CODES.Enter, ["cmd", "shift"], "「처음부터」");
        await app.until("the show on the whole screen", async () => {
          const now = await app.window();
          return now.ok && now.frame[2] >= screen[2] - 1 && now.frame[3] >= screen[3] - 1 ? now : null;
        }, 60000);
        await settle(2000);
        const w = await app.window();
        await app.key(KEY_CODES.G, [], "G");
        await app.waitFor({ role: "AXButton", name: "1" }, "the grid's slide 1", 30000);
        await settle(1500);
        const rowsAt = async () => {
          const drawn = (await app.all({ role: "AXButton" }))
            .map((b) => ({ n: Number.parseInt(String(b.title ?? b.description ?? ""), 10), frame: b.frame }))
            .filter((b) => Number.isInteger(b.n) && b.frame)
            .sort((p, q) => p.n - q.n);
          const first = drawn[0];
          const pitch = drawn.find((b) => b.n === first.n + 4);
          const row = pitch ? pitch.frame[1] - first.frame[1] : first.frame[3];
          return first.frame[1] - Math.floor((first.n - 1) / 4) * row;
        };
        const before = await rowsAt();
        const at = { x: w.frame[0] + w.frame[2] / 2, y: w.frame[1] + w.frame[3] / 2 };
        const pixel = (dy, phase) => ({ unit: "pixel", dy, phase, momentum: 0 });
        // The start, the moves and the end follow each other within a few milliseconds.
        const r = await app.driver.ask({ op: "scroll", ...at, events: [pixel(-40, 1), ...Array(10).fill(pixel(-40, 2)), pixel(0, 4)], gap: 1 });
        if (!r.ok) throw new StepError("the scroll events were not posted");
        let now = before;
        await app
          .until("the grid's rows moved by the flick", async () => {
            now = await rowsAt();
            return now < before - 50;
          }, 10000)
          .catch(() => {
            throw new StepError(`a flick left the grid's rows in place (at ${before}, then ${now})`);
          });
        await app.key(KEY_CODES.Escape, [], "Esc");
        await app.key(KEY_CODES.Escape, [], "Esc");
        await app.until("the show ended", async () => (await app.window()).frame[2] < screen[2] - 1, 10000);
      });
    },
  },
];
