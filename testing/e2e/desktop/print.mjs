// 「인쇄」 on the desktop (viewer.md 「인쇄」): the dialog from each entry, what each 「인쇄 모양」 and
// 「범위 지정」 bring, and the pages handed to the system's print window, which is closed with its
// own 「취소」. Nothing is sent to a printer.

import { join } from "node:path";
import { DECK_NAME, check, chords, command, dialogRect, enabled, label, menu, settle, start, toFrameSlide, using, waitPosition } from "./helpers.mjs";
import { pick } from "./settings.mjs";

const TEXT_REASON =
  "the mockup is HTML in Chrome's text renderer and the app draws Selawik and Noto Sans CJK in egui: glyph shapes and word widths differ";
const BARS = [
  [0, 0, 1600, 73],
  [0, 973, 1600, 27],
];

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
