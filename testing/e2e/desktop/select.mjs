// Selecting on the slide and copying, on the desktop (viewer.md 「텍스트 선택과 복사」): a press
// selects the cover's title and ⌘C copies its text, a drag over its words copies them, a double
// click copies a word, and the element's menu (a secondary click) copies its text and its
// locator, which `sg layout --at` reads back to the same element. The slide is found by the node
// the canvas publishes for it (「슬라이드 1」) and the points on it are the cover's (lib/select.mjs).
// The clipboard is read with pbpaste; what the person had on it is put back however the
// scenario ends.

import { execFileSync } from "node:child_process";
import { join } from "node:path";
import { StepError } from "./app.mjs";
import { DECK_NAME, KEY_CODES, check, label, settle, start, using, waitPosition } from "./helpers.mjs";
import { COVER, TITLE, onSlide, roundTrip } from "../lib/select.mjs";

/// macOS's virtual key code of C.
const KEY_C = 8;

const TEXT_REASON =
  "the mockup is HTML in Chrome's text renderer and the app draws Selawik and Noto Sans CJK in egui: glyph shapes and word widths differ";

/// The title bar, the toolbar and the status bar, in window points (the slide differs: the
/// frames show the example deck's slide 3, the scenario the cover).
const BARS = [
  [0, 0, 1600, 73],
  [0, 973, 1600, 27],
];

function pasteboard() {
  return execFileSync("/usr/bin/pbpaste").toString();
}

function setPasteboard(text) {
  execFileSync("/usr/bin/pbcopy", { input: text });
}

/// Waits until the pasteboard holds something other than `marker`, and returns it.
async function copied(app, marker, what) {
  return app.until(what, async () => {
    const now = pasteboard();
    return now !== marker ? now : null;
  });
}

export const selectScenarios = [
  {
    id: "desktop/select-copy",
    async run(ctx) {
      const kept = pasteboard();
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      try {
        await using(await start(ctx, { args: [deck] }), async (app) => {
          await waitPosition(ctx, app, 1);
          const name = ctx.t("viewer-slides-shown", { number: 1 });
          const node = await app.waitFor({ role: "AXImage", name }, `the slide's node 「${name}」`);
          const rect = node.frame;
          const at = (p) => onSlide(rect, p);
          const marker = "slideglance-e2e-marker";
          const copy = async (what) => {
            setPasteboard(marker);
            await app.key(KEY_C, ["cmd"]);
            return copied(app, marker, what);
          };

          // A press on the title's box under its words selects it; ⌘C copies its text.
          const below = at(COVER.belowWords);
          await app.pointer(below[0], below[1]);
          await app.pointer(below[0], below[1], true, "a press on the title");
          const whole = await copy("the title's text after ⌘C");
          check(whole === TITLE, `⌘C on the selected title copied ${JSON.stringify(whole)}`);
          await settle();
          const element = await app.capture(join(ctx.evidence, "desktop-select-element.png"));
          await ctx.compare(ctx.rec, element, "뷰어 · 요소 선택", { regions: BARS, reason: `${TEXT_REASON}; the bars alone, the frame's slide being the example deck's` });

          // A drag over the start of the line copies those words.
          await app.drag(at(COVER.lineStart), at(COVER.dragTo), "a drag over the title's words");
          const part = await copy("the dragged words after ⌘C");
          check(part.length > 0 && TITLE.startsWith(part) && part.length < TITLE.length, `the drag copied ${JSON.stringify(part)}`);
          ctx.rec.notes.push(`dragged and copied ${JSON.stringify(part)}`);
          await settle();
          const text = await app.capture(join(ctx.evidence, "desktop-select-text.png"));
          await ctx.compare(ctx.rec, text, "뷰어 · 텍스트 선택", { regions: BARS, reason: `${TEXT_REASON}; the bars alone, the frame's slide being the example deck's` });

          // A double click copies the word under it.
          const word = at(COVER.inWord);
          await app.pointer(word[0], word[1]);
          await app.clicks(word[0], word[1], 2, "a double click in 「SlideGlance」");
          const one = await copy("the word after ⌘C");
          check(one.trim() === "SlideGlance", `a double click copied ${JSON.stringify(one)}`);

          // The element's menu: its text, then its locator.
          const menuRow = (id) => ({ role: "AXButton", name: label(ctx, id) });
          for (const id of ["copy-text", "copy-location"]) {
            await app.key(KEY_CODES.Escape);
            await app.key(KEY_CODES.Escape);
            await app.pointer(below[0], below[1]);
            await app.pointer(below[0], below[1], true, "a secondary press on the title", true);
            await app.waitFor(menuRow(id), `the menu row 「${label(ctx, id)}」`);
            if (id === "copy-text") {
              await settle();
              const shot = await app.capture(join(ctx.evidence, "desktop-select-menu.png"));
              await ctx.compare(ctx.rec, shot, "뷰어 · 요소 바로 가기 메뉴", { regions: BARS, reason: `${TEXT_REASON}; the bars alone, the frame's slide being the example deck's` });
            }
            setPasteboard(marker);
            await app.press(menuRow(id), 0, `the menu row 「${label(ctx, id)}」`);
            const got = await copied(app, marker, `the copy of 「${label(ctx, id)}」`);
            await app.waitGone(menuRow(id), "the menu to close");
            if (id === "copy-text") {
              check(got === TITLE, `「텍스트 복사」 copied ${JSON.stringify(got)}`);
            } else {
              const answer = roundTrip(ctx, deck, got);
              ctx.rec.notes.push(`locator ${got}; sg layout --at answered ${answer.split("\n")[0]}`);
            }
          }
        });
      } catch (e) {
        throw e instanceof StepError ? e : new StepError(String(e?.message ?? e));
      } finally {
        setPasteboard(kept);
      }
    },
  },
];
