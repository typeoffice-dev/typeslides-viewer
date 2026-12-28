// 「인쇄」 on the desktop (viewer.md 「인쇄」): the dialog from each entry, what each 「인쇄 모양」 and
// 「범위 지정」 bring, and the pages handed to the system's print window, which is closed with its
// own 「취소」. Nothing is sent to a printer.

import { join } from "node:path";
import { escapeTo, waitShown } from "./commands.mjs";
import { DECK_NAME, FRAME_SLIDE, KEY_CODES, STATUS_INDICATORS, check, chords, command, dialogRect, enabled, label, menu, position, settle, start, toFrameSlide, using, waitPosition } from "./helpers.mjs";
import { cells, difference } from "./playback.mjs";
import { pick } from "./settings.mjs";

const TEXT_REASON =
  "the mockup is HTML in Chrome's text renderer and the app draws Selawik and Noto Sans CJK in egui: glyph shapes and word widths differ";
const BARS = [
  [0, 0, 1600, 73],
  [0, 973, 1600, 27],
];

/// What the frames' example slide says behind the dialog, which no other presentation says.
const EXAMPLE = [/^영업이익률$/, /^12\.4%$/, /^▲ 1\.1%p$/];

/// The middle of the window, where the slide is drawn: apart from the bars and the slide list.
const SLIDE_AREA = [240, 110, 1320, 820];

/// 「인쇄」 of the app's own dialog, apart from the toolbar's button of the same name.
function runButton(ctx) {
  return { role: "AXButton", name: ctx.t("viewer-print-run"), under: { role: "AXWindow", under: { role: "AXGroup" } } };
}

/// Waits for the system's print window, whatever language the system names its buttons in, and
/// closes it with its cancel button; `seen` is run while it is open. The app's own dialog, which
/// has a 「취소」 too, is gone first.
async function cancelPrintWindow(ctx, app, seen = async () => {}) {
  await app.waitGone({ role: "AXPopUpButton", contains: ctx.t("viewer-print-shape") }, "the print dialog to close");
  const cancel = await app.until("the system's print window", async () => {
    const buttons = await app.all({ role: "AXButton" });
    return buttons.find((b) => ["Cancel", "취소"].includes(b.title)) ?? null;
  }, 180000);
  await settle();
  await seen();
  await app.press({ role: "AXButton", name: cancel.title });
  await app.until("「인쇄」 to run again", () => enabled(app, label(ctx, "print")));
}

/// Keeps the picture of the system's print window over the pages, and checks that it gives each of
/// the `sheets` pages of the document a sheet of its own.
async function keepPrintWindow(ctx, app, name, sheets) {
  const [panel] = await app.panels();
  check(panel, "the system's print window stands nowhere over the app's");
  await app.captureWindow(panel, join(ctx.evidence, `desktop-print-window-${name}.png`));
  // The choice of every page is the one that names a number, in whatever language the system speaks.
  const all = (await app.all({ role: "AXRadioButton" })).map((b) => b.title ?? "").find((t) => /\d/.test(t));
  check(all, "the print window does not say how many pages there are");
  check(Number(all.match(/\d+/)[0]) === sheets, `${name}: the print window says 「${all}」 for ${sheets} pages`);
  ctx.rec.notes.push(`${name}: 「${all}」`);
}

/// Prints by ⌘P with the values the dialog opens with, and closes the system's print window.
async function printAndCancel(ctx, app, seen) {
  const keys = chords(ctx, "print")[0];
  await app.key(keys.code, keys.mods);
  await app.waitFor({ role: "AXPopUpButton", contains: ctx.t("viewer-print-shape") }, "the print dialog");
  await app.press(runButton(ctx));
  await cancelPrintWindow(ctx, app, seen);
}

/// The window answers and draws once the system's print window has closed: the key `code` moves the
/// view to slide `n`, and the slide drawn is another one.
async function drawsOn(ctx, app, code, n, file) {
  const area = async (name) => {
    const shot = await app.capture(join(ctx.evidence, name));
    return cells(shot.image, shot.scale, SLIDE_AREA, 8);
  };
  await settle();
  const before = await area(`${file}-before.png`);
  await app.key(code);
  await waitPosition(ctx, app, n, `slide ${n} after the print window closed`);
  await app.until(`slide ${n} drawn after the print window closed`, async () => difference(await area(`${file}-after.png`), before).share > 0.01, 10000);
}

export const printScenarios = [
  {
    id: "desktop/print",
    async run(ctx) {
      // Five slides, the fourth hidden.
      const deck = ctx.copy(ctx.decks.frame, DECK_NAME, "문서");
      const shape = ctx.t("viewer-print-shape");
      const run = runButton(ctx);
      const note = (count) => ctx.t("viewer-print-note", { count });
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await toFrameSlide(ctx, app);
        const opened = async (give, how) => {
          await give();
          await app.waitFor({ role: "AXPopUpButton", contains: shape }, `the print dialog after ${how}`);
        };
        const row = ctx.commands.menuBar.flatMap((m) => m.rows).find((r) => r.command === "print");
        const keys = chords(ctx, "print")[0];
        const gives = [
          ["the toolbar", () => app.press({ role: "AXButton", name: label(ctx, "print") })],
          ["the menu row", () => menu(app, ctx.ko.get(row.label ?? command(ctx, "print").label))],
          ["⌘P", () => app.key(keys.code, keys.mods)],
        ];
        for (const [how, give] of gives) {
          await opened(give, how);
          await app.press({ role: "AXButton", name: ctx.t("viewer-print-cancel") }, 0, `「취소」 after ${how}`);
          await app.waitGone({ role: "AXPopUpButton", contains: shape }, `the dialog to close after ${how}`);
        }
        await opened(gives[2][1], gives[2][0]);
        // The frames show A4, whatever paper is usual where this runs.
        await pick(app, ctx.t("viewer-print-paper"), ctx.t("viewer-print-paper-a4"));
        await app.waitFor({ role: "AXStaticText", value: note(4) }, "the four slides that are not hidden");
        const compared = async (file, frame) => {
          await settle();
          const shot = await app.capture(join(ctx.evidence, file));
          await ctx.compare(ctx.rec, shot, frame, {
            regions: [...BARS, await dialogRect(app)],
            mask: [STATUS_INDICATORS],
            ignore: EXAMPLE,
            reason: `${TEXT_REASON}; the bars and the dialog only`,
          });
        };
        await compared("desktop-print-dialog.png", "뷰어 · 인쇄");

        // A handout stands upright, with a line round each slide and the slides' numbers.
        await pick(app, shape, ctx.t("viewer-print-shape-handouts", { count: 6 }));
        await app.waitFor({ role: "AXPopUpButton", contains: ctx.t("viewer-print-turn-upright") }, "the handout upright");
        for (const key of ["viewer-print-frame", "viewer-print-slide-numbers"]) {
          const box = await app.waitFor({ role: "AXCheckBox", name: ctx.t(key) }, `「${ctx.t(key)}」`);
          check(Number(box.value) === 1, `「${ctx.t(key)}」 is off for a handout`);
        }
        await compared("desktop-print-handouts.png", "뷰어 · 인쇄 · 유인물");

        // Slides by number: one the presentation does not have refuses the print.
        await pick(app, shape, ctx.t("viewer-print-shape-slides"));
        await pick(app, ctx.t("viewer-print-slides"), ctx.t("viewer-print-slides-numbers"));
        const field = { role: "AXTextField", name: ctx.t("viewer-print-numbers") };
        await app.waitFor(field, "the field of the slides' numbers");
        await app.set(field, "1, 9");
        await app.waitFor({ role: "AXStaticText", value: ctx.t("viewer-print-numbers-none") }, "the line saying no slide has that number");
        check(!(await app.find(run)).enabled, "a number no slide has can be printed");
        await compared("desktop-print-numbers.png", "뷰어 · 인쇄 · 범위 지정");
        await app.set(field, "4, 1-2");
        await app.waitFor({ role: "AXStaticText", value: note(3) }, "the three slides named, the hidden one among them");

        // The pages go to the system's print window. Its 「취소」 prints nothing, and the command
        // runs again.
        await app.press(run);
        await cancelPrintWindow(ctx, app, () => app.capture(join(ctx.evidence, "desktop-print-window.png")));
        check(!(await app.find({ role: "AXStaticText", value: ctx.t("app-print-window-failed") })), "a cancelled print is told as a failure");

        // The dialog opens with the values it was answered with.
        await opened(gives[2][1], gives[2][0]);
        const kept = await app.find(field);
        check(kept?.value === "4, 1-2", `the numbers answered with are gone: ${kept?.value}`);
        await app.press({ role: "AXButton", name: ctx.t("viewer-print-cancel") });
      });
    },
  },
  {
    // Every choice of the dialog, each print taken to the system's print window. macOS is given
    // the pages from memory and no file of them is left, so what the choices do to the pages is
    // read in the browser (web/print-options), which makes them by the same code; here the dialog
    // opens again with the values the print was made with.
    id: "desktop/print-options",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.frame, DECK_NAME, "문서");
      const t = (id, args) => ctx.t(id, args);
      const box = (id) => ({ role: "AXCheckBox", contains: t(id, { count: 0 }).split("(")[0].trim() });
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await toFrameSlide(ctx, app);
        const lists = async (values) => {
          for (const [name, value] of Object.entries(values)) {
            await app.waitFor({ role: "AXPopUpButton", name: `${t(name)}: ${value}` }, `「${t(name)}」 at 「${value}」`);
          }
        };
        const boxes = async (values) => {
          for (const [name, on] of Object.entries(values)) {
            const found = await app.waitFor(box(name), `「${t(name, { count: 0 })}」`);
            const usable = found.enabled ?? true;
            check(on === null ? !usable : usable && Number(found.value) === Number(on), `「${found.title}」 is ${usable ? found.value : "not usable"}`);
          }
        };
        const keys = chords(ctx, "print")[0];
        const open = async () => {
          await app.key(keys.code, keys.mods);
          await app.waitFor({ role: "AXPopUpButton", contains: t("viewer-print-shape") }, "the print dialog");
        };
        // Prints what the dialog says, and opens it again.
        const printed = async (name, count, sheets) => {
          await app.waitFor({ role: "AXStaticText", value: t("viewer-print-note", { count }) }, `the ${count} slides of ${name}`);
          await app.press(runButton(ctx));
          await cancelPrintWindow(ctx, app, () => keepPrintWindow(ctx, app, name, sheets));
          await open();
        };
        await open();
        await printed("the dialog's own values", 4, 4);

        await pick(app, t("viewer-print-paper"), t("viewer-print-paper-a3"));
        await pick(app, t("viewer-print-turn"), t("viewer-print-turn-upright"));
        await pick(app, t("viewer-print-colour"), t("viewer-print-colour-grey"));
        for (const id of ["viewer-print-fit", "viewer-print-frame", "viewer-print-hidden"]) await app.press(box(id));
        await boxes({ "viewer-print-fit": false, "viewer-print-frame": true, "viewer-print-slide-numbers": null, "viewer-print-hidden": true });
        await printed("the slides", 5, 5);
        await lists({
          "viewer-print-shape": t("viewer-print-shape-slides"),
          "viewer-print-slides": t("viewer-print-slides-all"),
          "viewer-print-paper": t("viewer-print-paper-a3"),
          "viewer-print-turn": t("viewer-print-turn-upright"),
          "viewer-print-colour": t("viewer-print-colour-grey"),
        });
        await boxes({ "viewer-print-fit": false, "viewer-print-frame": true, "viewer-print-slide-numbers": null, "viewer-print-hidden": true });

        // A handout, turned wide and without its slides' numbers.
        await pick(app, t("viewer-print-shape"), t("viewer-print-shape-handouts", { count: 6 }));
        await boxes({ "viewer-print-frame": true, "viewer-print-slide-numbers": true });
        await pick(app, t("viewer-print-turn"), t("viewer-print-turn-wide"));
        await app.press(box("viewer-print-slide-numbers"));
        await printed("the handout", 5, 1);
        await lists({ "viewer-print-shape": t("viewer-print-shape-handouts", { count: 6 }), "viewer-print-turn": t("viewer-print-turn-wide") });
        await boxes({ "viewer-print-frame": true, "viewer-print-slide-numbers": false });

        // The notes of the slide shown, then the outline: neither has a slide's frame or number.
        for (const [shape, slides, count] of [["viewer-print-shape-notes", "viewer-print-slides-current", 1], ["viewer-print-shape-outline", "viewer-print-slides-all", 5]]) {
          await pick(app, t("viewer-print-shape"), t(shape));
          await pick(app, t("viewer-print-slides"), t(slides));
          await boxes({ "viewer-print-frame": null, "viewer-print-slide-numbers": null });
          await printed(t(shape), count, 1);
          await lists({ "viewer-print-shape": t(shape), "viewer-print-slides": t(slides), "viewer-print-turn": t("viewer-print-turn-upright") });
        }
        await app.press({ role: "AXButton", name: t("viewer-print-cancel") });
      });
    },
  },
  {
    // The system's print window runs its own loop while it is open: the view answers and draws after
    // it has closed, after a second one straight on it, and after one that follows a slide show.
    id: "desktop/print-again",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.frame, DECK_NAME, "문서");
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await toFrameSlide(ctx, app);
        await printAndCancel(ctx, app);
        await drawsOn(ctx, app, KEY_CODES.ArrowDown, FRAME_SLIDE + 1, "desktop-print-once");
        await printAndCancel(ctx, app);
        await printAndCancel(ctx, app);
        await drawsOn(ctx, app, KEY_CODES.ArrowUp, FRAME_SLIDE, "desktop-print-twice");
        await app.key(KEY_CODES.Enter, ["cmd", "shift"]);
        await waitShown(ctx, app, "Show", "the slide show");
        await settle(1500);
        await escapeTo(ctx, app, "Normal", "the window back after the show");
        const [at] = (await position(ctx, app)) ?? [];
        check(at, "no slide's position after the show");
        await printAndCancel(ctx, app);
        await drawsOn(ctx, app, KEY_CODES.ArrowDown, at + 1, "desktop-print-after-show");
      });
    },
  },
  {
    id: "desktop/print-progress",
    async run(ctx) {
      // The feature deck is long enough that the making of its pages is seen in the status bar,
      // while the view keeps answering.
      const deck = ctx.copy(ctx.decks.featureFolder, "feature-deck");
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await waitPosition(ctx, app, 1, "the feature deck's first slide");
        await app.press({ role: "AXButton", name: label(ctx, "print") });
        await app.waitFor({ role: "AXPopUpButton", contains: ctx.t("viewer-print-shape") }, "the print dialog");
        await app.press(runButton(ctx));
        const head = ctx.t("app-print-progress").split("{")[0];
        const progress = await app.waitFor({ role: "AXStaticText", contains: head }, "the print's progress", 30000);
        ctx.rec.notes.push(`progress seen: 「${progress.value}」`);
        check(!(await enabled(app, label(ctx, "print"))), "「인쇄」 can be pressed while pages are made");
        // The view answers while the pages are made: the next slide.
        await app.key(125);
        await waitPosition(ctx, app, 2, "the next slide while the pages are made");
        await cancelPrintWindow(ctx, app);
      });
    },
  },
];
