// Hiding slides on the web page (viewer.md 「슬라이드 숨기기」): the slide's menu on slide 2
// offers 「슬라이드 숨기기」 after 「슬라이드 위치 복사」, which hides it in memory (the page has
// no file to write: its bar says so), and the show then steps from slide 1 to slide 3; the
// settings' 「숨긴 슬라이드 표시」, clicked where the desktop window publishes it, plays it in its
// place; the same menu then offers 「숨기기 취소」. The slide the show stood on is read back from
// the slide menu's locator, since the page publishes no tree.

import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { onSlide, stated } from "../lib/select.mjs";
import { DECK_NAME } from "../desktop/helpers.mjs";
import { slideInArea } from "./normal-view.mjs";
import { VIEWPORT, WebPage, usingPage } from "./page.mjs";

/// Where a menu row stands from the point a secondary click opened the menu at (select.mjs).
const MENU_ROW = (index) => [40, 4 + 14 + 28 * index];

/// A point where no element is on every slide of the quarterly deck, in slide px.
const EMPTY = [15, 705];

const MARKER = "slideglance-e2e-marker";

/// The settings page's content column is 960 wide in the middle of what the side menu (200) leaves.
const SIDE = 200;
const CONTENT = 960;
/// A check box's side.
const BOX = 14;

/// The check boxes the settings page draws in its content column, top to bottom, as the centre of
/// each in CSS pixels: a square of BOX points whose left and right edges stand on the column's
/// left edge, found in `shot`'s pixels.
function checkboxes({ image, scale }) {
  const left = Math.round((SIDE + (image.width / scale - SIDE - CONTENT) / 2) * scale);
  const right = left + Math.round((BOX - 2) * scale);
  const ink = (x, y) => {
    const i = (y * image.width + x) * 4;
    return image.data[i] + image.data[i + 1] + image.data[i + 2] < 600;
  };
  const edge = (x, y) => ink(x, y) || ink(x + 1, y);
  const found = [];
  for (let y = Math.round(80 * scale); y < image.height - BOX * scale; y++) {
    let all = true;
    for (let dy = Math.round(3 * scale); dy <= Math.round(10 * scale) && all; dy++) {
      all = edge(left, y + dy) && edge(right, y + dy);
    }
    if (!all) continue;
    const top = y / scale;
    if (found.length && top - found[found.length - 1].top < BOX) continue;
    found.push({ top, x: left / scale + (BOX - 2) / 2 + 1, y: top + BOX / 2 + 1 });
  }
  return found;
}

export const hidingScenarios = [
  {
    id: "web/hide-slides",
    async run(ctx) {
      // Where the settings page draws its side menu's 「슬라이드 쇼」 and 「돌아가기」 in the page's
      // 1600 x 1000 viewport, the memory bar up; the box of 「숨긴 슬라이드 표시」 is the last of
      // the section's two boxes, found in the page's pixels (`checkboxes`), since the rows above
      // it come and go with the section's settings.
      const layout = { section: { x: 78, y: 196 }, back: { x: 70, y: 67 } };
      const dy = 0;
      const web = await WebPage.open(ctx);
      await usingPage(web, async (web) => {
        await web.context.grantPermissions(["clipboard-read", "clipboard-write"], { origin: web.origin });
        await web.pickFolder(ctx.copy(ctx.decks.quarterly, DECK_NAME));
        await web.waitMark("slideglance-faces-settled");
        await web.page.mouse.move(VIEWPORT.width / 2, VIEWPORT.height - 120);
        await sleep(500);
        const first = await web.shot(join(ctx.evidence, "web-hide-open.png"));
        const { slide } = slideInArea(first.image, first.scale);
        const empty = onSlide([slide.left, slide.top, slide.right - slide.left, slide.bottom - slide.top], EMPTY);
        const slideMenu = async (row) => {
          await web.press("Escape");
          await web.page.mouse.move(empty[0], empty[1]);
          await sleep(100);
          await web.page.mouse.down({ button: "right" });
          await sleep(100);
          await web.page.mouse.up({ button: "right" });
          await sleep(400);
          const [dx, dyRow] = MENU_ROW(row);
          await web.click(empty[0] + dx, empty[1] + dyRow);
          await sleep(400);
        };
        const shownSlide = async () => {
          await web.page.evaluate((t) => navigator.clipboard.writeText(t), MARKER);
          await slideMenu(0);
          const end = Date.now() + 10000;
          while (Date.now() < end) {
            const text = await web.page.evaluate(() => navigator.clipboard.readText());
            if (text !== MARKER) return stated(text).slide;
            await sleep(100);
          }
          throw new Error("the slide menu copied no locator");
        };
        // The show from the beginning moved on until it leaves slide 1 (the cover's transition
        // and steps take the first presses): the slide it then stands on.
        const afterNext = async () => {
          for (let presses = 1; presses <= 8; presses++) {
            await web.press("Escape");
            await web.press("Home");
            await web.press("Meta+Shift+Enter");
            await sleep(1500);
            for (let i = 0; i < presses; i++) {
              await web.press("ArrowRight");
              await sleep(1200);
            }
            await web.press("Escape");
            await sleep(800);
            const at = await shownSlide();
            if (at !== 1) return at;
          }
          throw new Error("the show never left slide 1");
        };

        // Slide 2 hidden from its menu: the show steps over it.
        await web.press("PageDown");
        await sleep(500);
        if ((await shownSlide()) !== 2) throw new Error("Page Down did not show slide 2");
        await slideMenu(1);
        const memory = await web.shot(join(ctx.evidence, "web-hide-hidden.png"));
        await ctx.compare(ctx.rec, memory, "뷰어 웹 · 숨긴 슬라이드를 저장하지 않음", { shift: [0, -31], regions: [[0, 78, VIEWPORT.width, 30]], reason: "the mockup is HTML in Chrome's text renderer and the page draws Selawik and Noto Sans CJK in egui; the toolbar row only, read 31 points higher: the frame draws a browser window and a title bar above the page, and its slide is the example deck's" });
        const skipped = await afterNext();
        if (skipped !== 3) throw new Error(`with slide 2 hidden the show stood on slide ${skipped} after 「다음」`);

        // 「숨긴 슬라이드 표시」 in the settings: the show plays it in its place.
        ctx.rec.notes.push(`settings layout ${JSON.stringify(layout)}, page offset ${dy}`);
        const toggle = async (shot) => {
          await web.press("Meta+,");
          await sleep(1000);
          await web.click(layout.section.x, layout.section.y + dy);
          await sleep(600);
          const boxes = checkboxes(await web.shot(join(ctx.evidence, "web-hide-boxes.png")));
          if (boxes.length !== 2) throw new Error(`the settings' 「슬라이드 쇼」 draws ${boxes.length} check boxes, not two`);
          await web.click(boxes[1].x, boxes[1].y + dy);
          await sleep(600);
          if (shot) await web.shot(join(ctx.evidence, shot));
          await web.click(layout.back.x, layout.back.y + dy);
          await sleep(600);
        };
        await toggle("web-hide-setting.png");
        const played = await afterNext();
        if (played !== 2) throw new Error(`with the hidden slides shown the show stood on slide ${played} after 「다음」`);

        // The same menu on slide 2 now offers 「숨기기 취소」 in that place.
        await slideMenu(1);
        await toggle(null);
        const back = await afterNext();
        if (back !== 2) throw new Error(`with slide 2 shown again the show stood on slide ${back} after 「다음」`);
      });
    },
  },
];
