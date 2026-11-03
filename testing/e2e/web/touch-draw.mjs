// Drawing in the normal view on a touch tablet (viewer.md 「기본 보기에서 그리기」, 「터치 제스처」): the
// toolbar's 「그리기」 opens the ink tools bar, which does not fit one line in the slide area of the
// tablet held landscape and gathers its aids under 「더 보기」; the bar's grip, held, opens the bar
// menu with its 「터치로 그리기」; the same value stands in 설정 › 보기. The page publishes no tree: the
// targets are tapped where the touch sizes put them, and each state is held to its frame's page part.

import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { check } from "../desktop/helpers.mjs";
import { holds as readsWords } from "../lib/ocr.mjs";
import { changedFrom, fromRight, holds, openDeck, settled, touchPage, using } from "./touch.mjs";

/// The ink tools bar's grip and 「더 보기」 in the narrow tablet class's page (590 points wide), on the
/// bar's row 80 points under the page's top.
const GRIP = { x: 41, y: 80 };
const MORE = { x: 463, y: 80 };

/// A finger held on `at` for `ms`, then lifted: a long press.
async function longPress(page, at, ms = 800) {
  const canvas = page.locator("canvas");
  const touch = { identifier: 7, clientX: at.x, clientY: at.y, pageX: at.x, pageY: at.y };
  await canvas.dispatchEvent("touchstart", { touches: [touch], changedTouches: [touch] });
  for (let i = 0; i < ms / 100; i++) {
    await sleep(100);
    await canvas.dispatchEvent("touchmove", { touches: [touch], changedTouches: [touch] });
  }
  await canvas.dispatchEvent("touchend", { touches: [], changedTouches: [touch] });
}

/// Reads the words the page shows in its upper `height` points and fails naming the `words` it
/// does not show.
async function reads(t, slug, words, height = 460) {
  const file = join(t.ctx.evidence, `web-touch-draw-${slug}.png`);
  await t.page.screenshot({ path: file, clip: { x: 0, y: 0, width: t.size.width, height } });
  const { missing, text } = readsWords(file, words);
  check(missing.length === 0, `the page does not show ${JSON.stringify(missing)}; it reads 「${text}」`);
}

export const touchDrawScenarios = [
  {
    // The bar of the narrow tablet class does not fit one line: its aids and the history's ends stand
    // behind 「더 보기」, whose menu has 44 point rows and checks what is on; the grip held opens the bar
    // menu. The frames draw the landscape tablet, where this build's whole bar still fits one line, so
    // the states are held by their words, read from the page.
    id: "web/touch-tablet-draw",
    async run(ctx) {
      await using(await touchPage(ctx, "C"), async (t) => {
        const base = await openDeck(t);
        ctx.rec.notes.push("the frames 「뷰어 태블릿 · 그리기」 and its menus draw the landscape tablet (772 points of slide area), where this build keeps the whole bar on one line (737 points); the collapsed bar and its menus are read here at 590 points");
        await t.page.keyboard.press("Meta+Shift+I");
        await changedFrom(t.page, base, "⇧⌘I");
        const bar = await settled(t.page);

        await t.page.touchscreen.tap(MORE.x, MORE.y);
        await changedFrom(t.page, bar, "a tap on 「더 보기」");
        await reads(t, "more", [t.ctx.t("viewer-command-straight-line"), t.ctx.t("viewer-command-ruler"), t.ctx.t("viewer-command-shape-recognition"), t.ctx.t("viewer-command-ink-replay"), t.ctx.t("viewer-command-clear-ink")]);
        await t.page.keyboard.press("Escape");
        await settled(t.page);

        await longPress(t.page, GRIP);
        await changedFrom(t.page, bar, "a long press on the bar's grip");
        await reads(t, "menu", [t.ctx.t("viewer-show-bar-to-top"), t.ctx.t("viewer-show-bar-to-bottom"), t.ctx.t("viewer-show-bar-to-left"), t.ctx.t("viewer-show-bar-to-right"), t.ctx.t("viewer-draw-touch"), t.ctx.t("viewer-show-bar-fold"), t.ctx.t("viewer-show-bar-close")]);
      });
    },
  },
  {
    // The settings of the tablet held upright, its 「보기」 section: a device that takes touch input has
    // 「터치로 그리기」 in the drawing group.
    id: "web/touch-tablet-draw-settings",
    async run(ctx) {
      await using(await touchPage(ctx, "P"), async (t) => {
        await openDeck(t);
        await t.page.touchscreen.tap(fromRight(t.size, 0).x, fromRight(t.size, 0).y);
        const general = await settled(t.page);
        // 「보기」 is the second row of the side menu.
        await t.page.touchscreen.tap(100, 137);
        await changedFrom(t.page, general, "a tap on 「보기」");
        await reads(t, "settings-view", [ctx.t("viewer-draw-touch")], 700);
        await holds(t, "뷰어 태블릿 · 설정 · 보기");
      });
    },
  },
];
