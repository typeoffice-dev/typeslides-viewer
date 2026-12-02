// Selecting on the slide and copying, on the desktop (viewer.md 「텍스트 선택과 복사」): a press
// selects the cover's title and ⌘C copies its text, a drag over its words copies them, a double
// click copies a word, and the element's menu (a secondary click) copies its text and its
// locator, which `typeslides layout --at` reads back to the same element. A secondary click where no
// element is opens the slide's menu, whose 「슬라이드 위치 복사」 copies the slide's locator, read
// back to the same slide and no element. A locator put on the pasteboard and pasted with ⌘V on
// another slide goes back to its slide and selects its element; a text that is no locator, a
// locator naming nothing, and a locator of a changed slide each show their message bar. The
// slide is found by the node
// the canvas publishes for it (「슬라이드 1」) and the points on it are the cover's (lib/select.mjs).
// The clipboard is read with pbpaste; what the person had on it is put back however the
// scenario ends.

import { execFileSync } from "node:child_process";
import { join } from "node:path";
import { StepError } from "./app.mjs";
import { DECK_NAME, KEY_CODES, check, label, settle, start, using, waitPosition, waitText } from "./helpers.mjs";
import { COVER, NOT_A_LOCATOR, NOWHERE, TITLE, changedHash, onSlide, roundTrip, roundTripSlide } from "../lib/select.mjs";

/// macOS's virtual key codes of C and V.
const KEY_C = 8;
const KEY_V = 9;

/// A point of the cover where no element is, in slide px.
const EMPTY = [640, 450];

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
          // A drag whose presses the window read late (a stall on a loaded machine) leaves the
          // title's element selected whole: it is given again, up to three times, each miss noted.
          let part;
          for (let n = 1; n <= 3; n++) {
            await app.drag(at(COVER.lineStart), at(COVER.dragTo), "a drag over the title's words");
            part = await copy("the dragged words after ⌘C");
            if (part.length > 0 && TITLE.startsWith(part) && part.length < TITLE.length) break;
            ctx.rec.notes.push(`drag ${n} copied ${JSON.stringify(part)}`);
          }
          check(part.length > 0 && TITLE.startsWith(part) && part.length < TITLE.length, `the drag copied ${JSON.stringify(part)}`);
          ctx.rec.notes.push(`dragged and copied ${JSON.stringify(part)}`);
          await settle();
          const text = await app.capture(join(ctx.evidence, "desktop-select-text.png"));
          await ctx.compare(ctx.rec, text, "뷰어 · 텍스트 선택", { regions: BARS, reason: `${TEXT_REASON}; the bars alone, the frame's slide being the example deck's` });

          // A double click copies the word under it.
          const word = at(COVER.inWord);
          // A double click whose two presses the window read as separate ones (a stall of the
          // window between them on a loaded machine) leaves the earlier selection: it is given
          // again, up to three times, and each miss is noted.
          let one;
          for (let n = 1; n <= 3; n++) {
            await app.pointer(word[0], word[1]);
            await app.clicks(word[0], word[1], 2, "a double click in 「SlideGlance」");
            one = await copy("the word after ⌘C");
            if (one.trim() === "SlideGlance") break;
            ctx.rec.notes.push(`double click ${n} copied ${JSON.stringify(one)}`);
          }
          check(one.trim() === "SlideGlance", `a double click copied ${JSON.stringify(one)}`);

          // The element's menu: its text, then its locator.
          const menuRow = (id) => ({ role: "AXButton", name: label(ctx, id) });
          let elementLocator = null;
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
              elementLocator = got;
              ctx.rec.notes.push(`locator ${got}; typeslides layout --at answered ${answer.split("\n")[0]}`);
            }
          }

          // The slide's menu, where no element is: the slide's locator.
          const empty = at(EMPTY);
          await app.key(KEY_CODES.Escape);
          await app.key(KEY_CODES.Escape);
          await app.pointer(empty[0], empty[1]);
          await app.pointer(empty[0], empty[1], true, "a secondary press where no element is", true);
          const slideRow = menuRow("copy-slide-location");
          await app.waitFor(slideRow, `the menu row 「${label(ctx, "copy-slide-location")}」`);
          if (await app.find(menuRow("copy-text"))) throw new StepError("the slide's menu has the element's rows");
          await settle();
          const slideMenu = await app.capture(join(ctx.evidence, "desktop-select-slide-menu.png"));
          await ctx.compare(ctx.rec, slideMenu, "뷰어 · 슬라이드 바로 가기 메뉴", { regions: BARS, reason: `${TEXT_REASON}; the bars alone, the frame's slide being the example deck's` });
          setPasteboard(marker);
          await app.press(slideRow, 0, `the menu row 「${label(ctx, "copy-slide-location")}」`);
          const slideLocator = await copied(app, marker, "the slide's locator");
          await app.waitGone(slideRow, "the menu to close");
          ctx.rec.notes.push(`slide locator ${slideLocator}; typeslides layout --at answered ${roundTripSlide(ctx, deck, slideLocator, "cover", 1)}`);

          // ⌘V of a locator on another slide goes back to its slide and selects its element.
          const paste = async (text, what) => {
            setPasteboard(text);
            await app.key(KEY_V, ["cmd"], what);
          };
          const barText = (key, args) => waitText(app, ctx.t(key, args), `the bar 「${ctx.t(key, args)}」`);
          const toThird = async () => {
            await app.key(KEY_CODES.PageDown);
            await app.key(KEY_CODES.PageDown);
            await waitPosition(ctx, app, 3);
          };
          await toThird();
          await paste(elementLocator, "⌘V of the title's locator on slide 3");
          await waitPosition(ctx, app, 1, "the jump back to slide 1");
          const selected = await copy("⌘C on the element the paste selected");
          check(selected === TITLE, `⌘C after the paste copied ${JSON.stringify(selected)}`);
          await settle();
          const jumped = await app.capture(join(ctx.evidence, "desktop-paste-jumped.png"));
          await ctx.compare(ctx.rec, jumped, "뷰어 · 붙여 넣은 위치로 이동", { regions: BARS, reason: `${TEXT_REASON}; the bars alone, the frame's slide being the example deck's` });

          // A text that is no locator, and a locator naming nothing, change nothing.
          await toThird();
          for (const [text, key, frame, shot] of [
            [NOT_A_LOCATOR, "viewer-locator-invalid", "뷰어 · 위치가 아닌 텍스트", "desktop-paste-invalid.png"],
            [NOWHERE, "viewer-locator-not-found", "뷰어 · 위치를 찾지 못함", "desktop-paste-not-found.png"],
          ]) {
            await paste(text, `⌘V of ${JSON.stringify(text)}`);
            await barText(key);
            await waitPosition(ctx, app, 3, "slide 3 still shown");
            await settle();
            const image = await app.capture(join(ctx.evidence, shot));
            await ctx.compare(ctx.rec, image, frame, { regions: BARS, reason: `${TEXT_REASON}; the bars alone, the frame's slide being the example deck's` });
          }

          // A locator of a slide changed since it was copied still goes there, with a notice.
          await paste(changedHash(elementLocator), "⌘V of a locator with another content hash");
          await waitPosition(ctx, app, 1, "the jump to the changed slide");
          await barText("viewer-locator-changed", { number: 1 });
          await settle();
          const changed = await app.capture(join(ctx.evidence, "desktop-paste-changed.png"));
          await ctx.compare(ctx.rec, changed, "뷰어 · 바뀐 슬라이드로 이동", { regions: BARS, reason: `${TEXT_REASON}; the bars alone, the frame's slide being the example deck's` });
        });
      } catch (e) {
        throw e instanceof StepError ? e : new StepError(String(e?.message ?? e));
      } finally {
        setPasteboard(kept);
      }
    },
  },
];
