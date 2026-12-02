// Selecting on the slide and copying, on the web page (viewer.md 「텍스트 선택과 복사」): the
// same steps as desktop/select.mjs on the cover of the quarterly deck. The page publishes no
// accessibility tree, so the slide is found in its pixels (normal-view.mjs `slideInArea`) and
// the element's menu rows are pressed where the menu opens, under the pointer. The clipboard
// is the browser's, read through `navigator.clipboard` with the permission granted to the
// page; the browser's own context menu must stay shut over the canvas. The slide's menu copies
// the slide's locator, and a locator pasted on another slide goes back to its slide and selects
// its element: the paste is the page's `paste` event carrying the clipboard's text, which the
// browser raises for ⌘V (Ctrl+V); the slide shown is read back by the slide menu's locator.

import { createHash } from "node:crypto";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { COVER, NOT_A_LOCATOR, NOWHERE, TITLE, changedHash, onSlide, roundTrip, roundTripSlide, stated } from "../lib/select.mjs";
import { DECK_NAME } from "../desktop/helpers.mjs";
import { slideInArea } from "./normal-view.mjs";
import { VIEWPORT, WebPage, usingPage } from "./page.mjs";

const TEXT_REASON =
  "the mockup is HTML in Chrome's text renderer and the page draws Selawik and Noto Sans CJK in egui: glyph shapes and word widths differ";

/// Where a menu row stands from the point a secondary click opened the menu at, in points: the
/// menu's top left is the pointer, its rows 28 points tall under a 4 point margin.
const MENU_ROW = (index) => [40, 4 + 14 + 28 * index];

const MARKER = "slideglance-e2e-marker";

/// A point where no element is on every slide of the quarterly deck, its bottom left corner, in
/// slide px: the slide's menu opening there has its one row under the pointer.
const EMPTY = [15, 705];

const FRAME = (frame) => [frame, { shift: [0, -31], regions: [[0, 78, VIEWPORT.width, 30]], reason: `${TEXT_REASON}; the toolbar row only, read 31 points higher: the frame draws a browser window and a title bar above the page, and its slide is the example deck's` }];

/// ⌘V with `text` on the clipboard, as the browser gives it to the page: its `paste` event on
/// the document with the clipboard's data.
async function paste(web, text) {
  await setClipboard(web, text);
  await web.page.evaluate((t) => {
    const data = new DataTransfer();
    data.setData("text/plain", t);
    document.dispatchEvent(new ClipboardEvent("paste", { clipboardData: data, bubbles: true, cancelable: true }));
  }, text);
  await sleep(400);
}

/// The digest of the page's pixels.
async function pixels(web) {
  return createHash("sha256").update(await web.page.screenshot()).digest("hex");
}

async function setClipboard(web, text) {
  await web.page.evaluate((t) => navigator.clipboard.writeText(t), text);
}

async function clipboard(web) {
  return web.page.evaluate(() => navigator.clipboard.readText());
}

/// Waits until the clipboard holds something other than the marker, and returns it.
async function copied(web, what, ms = 10000) {
  const end = Date.now() + ms;
  while (Date.now() < end) {
    const now = await clipboard(web);
    if (now !== MARKER) return now;
    await sleep(100);
  }
  throw new Error(`nothing was copied: ${what}`);
}

/// ⌘C as the browser gives it: the page's copy event, which the viewer answers inside it.
async function copy(web, what) {
  await setClipboard(web, MARKER);
  await web.page.evaluate(() => document.execCommand("copy"));
  return copied(web, what);
}

export const selectScenarios = [
  {
    id: "web/select-copy",
    async run(ctx) {
      const web = await WebPage.open(ctx);
      await usingPage(web, async (web) => {
        await web.context.grantPermissions(["clipboard-read", "clipboard-write"], { origin: web.origin });
        const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
        await web.pickFolder(deck);
        await web.waitMark("slideglance-faces-settled");
        await web.page.mouse.move(VIEWPORT.width / 2, VIEWPORT.height - 120);
        await sleep(500);
        const first = await web.shot(join(ctx.evidence, "web-select-open.png"));
        const { slide } = slideInArea(first.image, first.scale);
        const rect = [slide.left, slide.top, slide.right - slide.left, slide.bottom - slide.top];
        const at = (p) => onSlide(rect, p);
        // The browser's own menu is refused over the canvas: the page's handler prevents it.
        await web.page.evaluate(() => {
          window.__menuPrevented = null;
          document.querySelector("canvas").addEventListener("contextmenu", (e) => {
            window.__menuPrevented = e.defaultPrevented;
          });
        });

        // A press on the title's box selects it; ⌘C copies its text.
        const below = at(COVER.belowWords);
        await web.click(below[0], below[1]);
        await sleep(300);
        const whole = await copy(web, "⌘C on the selected title");
        if (whole !== TITLE) throw new Error(`⌘C on the selected title copied ${JSON.stringify(whole)}`);
        const element = await web.shot(join(ctx.evidence, "web-select-element.png"));
        await ctx.compare(ctx.rec, element, "뷰어 웹 · 요소 선택", { shift: [0, -31], regions: [[0, 78, VIEWPORT.width, 30]], reason: `${TEXT_REASON}; the toolbar row only, read 31 points higher: the frame draws a browser window and a title bar above the page, and its slide is the example deck's` });

        // A drag over the start of the line copies those words.
        const [fx, fy] = at(COVER.lineStart);
        const [tx, ty] = at(COVER.dragTo);
        await web.page.mouse.move(fx, fy);
        await web.page.mouse.down();
        for (let i = 1; i <= 8; i++) await web.page.mouse.move(fx + ((tx - fx) * i) / 8, fy + ((ty - fy) * i) / 8);
        await web.page.mouse.up();
        await sleep(300);
        const part = await copy(web, "⌘C on the dragged words");
        if (!(part.length > 0 && TITLE.startsWith(part) && part.length < TITLE.length)) {
          throw new Error(`the drag copied ${JSON.stringify(part)}`);
        }
        ctx.rec.notes.push(`dragged and copied ${JSON.stringify(part)}`);
        const text = await web.shot(join(ctx.evidence, "web-select-text.png"));
        await ctx.compare(ctx.rec, text, "뷰어 웹 · 텍스트 선택", { shift: [0, -31], regions: [[0, 78, VIEWPORT.width, 30]], reason: `${TEXT_REASON}; the toolbar row only, read 31 points higher: the frame draws a browser window and a title bar above the page, and its slide is the example deck's` });

        // A double click copies the word under it.
        const word = at(COVER.inWord);
        await web.page.mouse.dblclick(word[0], word[1]);
        await sleep(300);
        const one = await copy(web, "⌘C on a double-clicked word");
        if (one.trim() !== "SlideGlance") throw new Error(`a double click copied ${JSON.stringify(one)}`);

        // The element's menu: its text, then its locator.
        let elementLocator = null;
        for (const [index, id] of [[0, "copy-text"], [1, "copy-location"]]) {
          await web.press("Escape");
          await web.press("Escape");
          await web.page.mouse.move(below[0], below[1]);
          await sleep(100);
          await web.page.mouse.down({ button: "right" });
          await sleep(100);
          await web.page.mouse.up({ button: "right" });
          await sleep(400);
          if (await web.page.evaluate(() => window.__menuPrevented) !== true) {
            throw new Error("the browser's own context menu was not prevented over the canvas");
          }
          if (index === 0) {
            const shot = await web.shot(join(ctx.evidence, "web-select-menu.png"));
            await ctx.compare(ctx.rec, shot, "뷰어 웹 · 요소 바로 가기 메뉴", { shift: [0, -31], regions: [[0, 78, VIEWPORT.width, 30]], reason: `${TEXT_REASON}; the toolbar row only, read 31 points higher: the frame draws a browser window and a title bar above the page, and its slide is the example deck's` });
          }
          await setClipboard(web, MARKER);
          const [dx, dy] = MENU_ROW(index);
          await web.click(below[0] + dx, below[1] + dy);
          const got = await copied(web, `the menu row ${id}`);
          if (id === "copy-text") {
            if (got !== TITLE) throw new Error(`「텍스트 복사」 copied ${JSON.stringify(got)}`);
          } else {
            const answer = roundTrip(ctx, deck, got);
            elementLocator = got;
            ctx.rec.notes.push(`locator ${got}; typeslides layout --at answered ${answer.split("\n")[0]}`);
          }
        }

        // The slide's menu, where no element is: its one row copies the slide's locator.
        const empty = at(EMPTY);
        const slideLocation = async (shot) => {
          await web.press("Escape");
          await web.press("Escape");
          await web.page.mouse.move(empty[0], empty[1]);
          await sleep(100);
          await web.page.mouse.down({ button: "right" });
          await sleep(100);
          await web.page.mouse.up({ button: "right" });
          await sleep(400);
          if (shot) {
            const image = await web.shot(join(ctx.evidence, "web-select-slide-menu.png"));
            await ctx.compare(ctx.rec, image, ...FRAME("뷰어 웹 · 슬라이드 바로 가기 메뉴"));
          }
          await setClipboard(web, MARKER);
          const [dx, dy] = MENU_ROW(0);
          await web.click(empty[0] + dx, empty[1] + dy);
          return copied(web, "the slide menu's row");
        };
        const slideLocator = await slideLocation(true);
        ctx.rec.notes.push(`slide locator ${slideLocator}; typeslides layout --at answered ${roundTripSlide(ctx, deck, slideLocator, "cover", 1)}`);
        const shownSlide = async () => stated(await slideLocation(false)).slide;

        // A locator pasted on slide 3 goes back to the cover and selects the title.
        const toThird = async () => {
          await web.press("Escape");
          await web.press("PageDown");
          await web.press("PageDown");
          await sleep(500);
          if ((await shownSlide()) !== 3) throw new Error("Page Down twice did not show slide 3");
        };
        await toThird();
        await paste(web, elementLocator);
        const selected = await copy(web, "⌘C on the element the paste selected");
        if (selected !== TITLE) throw new Error(`⌘C after the paste copied ${JSON.stringify(selected)}`);
        const jumped = await web.shot(join(ctx.evidence, "web-paste-jumped.png"));
        await ctx.compare(ctx.rec, jumped, ...FRAME("뷰어 웹 · 붙여 넣은 위치로 이동"));
        if ((await shownSlide()) !== 1) throw new Error("the paste did not show slide 1");

        // A text that is no locator, and a locator naming nothing, change nothing but the bar.
        await toThird();
        for (const [text, frame, shot] of [
          [NOT_A_LOCATOR, "뷰어 웹 · 위치가 아닌 텍스트", "web-paste-invalid.png"],
          [NOWHERE, "뷰어 웹 · 위치를 찾지 못함", "web-paste-not-found.png"],
        ]) {
          const before = await pixels(web);
          await paste(web, text);
          if ((await pixels(web)) === before) throw new Error(`the paste of ${JSON.stringify(text)} showed no bar`);
          const image = await web.shot(join(ctx.evidence, shot));
          await ctx.compare(ctx.rec, image, ...FRAME(frame));
          if ((await shownSlide()) !== 3) throw new Error(`the paste of ${JSON.stringify(text)} left slide 3`);
        }

        // A locator of a slide changed since it was copied still goes there, with a notice.
        await paste(web, changedHash(elementLocator));
        const changed = await web.shot(join(ctx.evidence, "web-paste-changed.png"));
        await ctx.compare(ctx.rec, changed, ...FRAME("뷰어 웹 · 바뀐 슬라이드로 이동"));
        if ((await shownSlide()) !== 1) throw new Error("the paste of a changed slide's locator did not show slide 1");
      });
    },
  },
];
