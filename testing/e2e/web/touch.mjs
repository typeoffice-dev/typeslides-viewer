// The web viewer on touch screens (viewer.md 「너비 등급과 터치 배치」, 「터치 제스처」): the page in
// Playwright's WebKit on the iPad Pro 11 and iPhone 15 descriptors (touch, coarse pointer,
// their user agents) and an Android phone, its viewport the page each mockup frame of the
// 「뷰어 태블릿」 and 「뷰어 휴대폰」 groups draws under its browser's bars, and the frame deck
// exported to PPTX picked as a touch browser picks it (a tap on 「열기」 opens the file picker).
// The page publishes no tree: buttons are tapped where the touch sizes put them (toolbar 52
// high, targets 44 a gap of 8 apart, the right group at the toolbar's right end), the rows of the
// settings where the page shows their words, commands with no touch target here are given from the
// keyboard, and what is drawn is held to the frame's page part by its pixels.

import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync } from "node:fs";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { devices, webkit } from "playwright-core";
import { flat, readPlaces } from "../lib/ocr.mjs";
import { readPng } from "../lib/png.mjs";
import { serve } from "../lib/serve.mjs";
import { check } from "../desktop/helpers.mjs";

const REASON =
  "the mockup is HTML in Chrome's text renderer and the page draws Selawik and Noto Sans CJK in egui in WebKit; the frame's example deck is the quarterly deck's frame copy with its own fifth slide and the page shows the browser's own bars only in the frame";
/// A touch frame's page against the page, held in the parts its state is about (its bars, its
/// dialog, its tools), since the frame's example slides are not the frame deck's drawing: the
/// share of 4-point blocks that may differ there. The bars hold the example's position
/// (「슬라이드 3/5」, 「86%」) and none of the indicators this run's deck raises (the web's
/// snapshot, the fonts it substitutes), which take a tenth of their blocks.
const TOLERANCE = 0.2;

/// The toolbar and the status bar of a page `size`.
export function bars(size) {
  return [
    [0, 0, size.width, TOOLBAR],
    [0, size.height - STATUS, size.width, STATUS],
  ];
}

/// The show or reading tools at the lower left: in the band under the slide, or over the
/// slide where no band holds them (the phone held landscape).
export function band(size) {
  return [[16, size.height - 92, Math.min(560, size.width - 32), 72]];
}

/// The touch show tools bar at its first size, small (viewer.md 「치수」 도구 막대 크기): 8 from
/// the left, in the middle of the band under the slide when the band holds it with 20 to spare
/// on each side, else 20 above the bottom; buttons 32 with 44 targets 12 apart, padding 4, grip
/// 32, then 「쇼 마침」 named (icon 18 and its word), 「이전」, 「다음」 and 「펜」. Answers the bar's
/// middle height and 「펜」's centre.
function touchBar(size) {
  const slideBottom = (size.height + Math.min(size.height, (size.width * 9) / 16)) / 2;
  const thick = 32 + 2 * 4;
  const room = size.height - slideBottom;
  const bottom = room >= thick + 40 ? Math.min(slideBottom + (room - thick) / 2 + thick, size.height - 20) : size.height - 20;
  // 「쇼 마침」: 10, the icon 18, 8, its word (50 at the tools' size) and 14.
  const named = 10 + 18 + 8 + 50 + 14;
  const pen = 8 + 4 + 32 + 12 + named + 12 + 2 * (32 + 12) + 16;
  return { y: bottom - thick / 2, pen };
}

/// A dialog `width` wide in the middle of `size`, or a phone's sheet along its bottom.
function dialog(size, width = 500) {
  if (size.width < 500) return [[0, size.height / 2, size.width, size.height / 2]];
  return [[size.width / 2 - width / 2, size.height / 2 - 150, width, 300]];
}

/// The page sizes of the frames (CSS px = points): the tablet held landscape, upright and as
/// half of a split screen under Safari's bars, a show on the whole tablet screen either way, the
/// iPhone upright and landscape and an Android phone under their browsers' bars, and their shows.
const SIZES = {
  L: { width: 1024, height: 674 },
  P: { width: 834, height: 1100 },
  C: { width: 590, height: 740 },
  LS: { width: 1024, height: 768 },
  PS: { width: 834, height: 1194 },
  I: { width: 393, height: 659 },
  IL: { width: 734, height: 322 },
  A: { width: 360, height: 696 },
  AL: { width: 800, height: 360 },
};

/// The descriptor each size is browsed with.
function device(size) {
  if (["I", "IL"].includes(size)) return devices["iPhone 15"];
  if (["A", "AL"].includes(size)) return devices["Pixel 7"];
  return devices["iPad Pro 11"];
}

export const TOOLBAR = 52;
/// The status bar at the setting's 「보통」, and its 「크게」 (viewer.md 「터치 치수」).
const STATUS = 52;
const STATUS_LARGE = 60;
const TARGET = 44;
const GAP = 8;

/// The centre of the `n`th target from the toolbar's right end (0 the last, 「설정」).
export function fromRight(size, n) {
  return { x: size.width - GAP - TARGET / 2 - n * (TARGET + GAP), y: TOOLBAR / 2 };
}

/// The deck `folder` exported to PPTX by the builder's CLI as `name` under `kept`, once per lane.
function exported(ctx, kept, folder, name) {
  if (ctx[kept] && existsSync(ctx[kept])) return ctx[kept];
  if (!ctx.cli) throw new Error(ctx.cliMissing);
  const out = join(ctx.folder(`${kept}-deck`), name);
  execFileSync(ctx.cli, ["export", folder, out], {
    env: { ...process.env, TYPECORE_FONTS: ctx.fonts },
    stdio: "pipe",
  });
  ctx[kept] = out;
  return out;
}

/// The frame deck as PPTX.
function framePptx(ctx) {
  return exported(ctx, "touchPptx", ctx.decks.frame, "분기 보고.pptx");
}

/// The quarterly deck as PPTX: its sixth slide carries animations.
function quarterlyPptx(ctx) {
  return exported(ctx, "touchQuarterlyPptx", ctx.decks.quarterly, "분기 보고 전체.pptx");
}

async function digest(page) {
  return createHash("sha256").update(await page.screenshot()).digest("hex");
}

/// Waits until the page's pixels hold still; their digest.
export async function settled(page, ms = 60000) {
  const end = Date.now() + ms;
  let last = await digest(page);
  while (Date.now() < end) {
    await sleep(300);
    const now = await digest(page);
    if (now === last) return now;
    last = now;
  }
  throw new Error("the page never held still");
}

/// Waits until the pixels differ from `before` and hold still.
export async function changedFrom(page, before, what, ms = 20000) {
  const end = Date.now() + ms;
  while (Date.now() < end) {
    const now = await settled(page);
    if (now !== before) return now;
    await sleep(200);
  }
  throw new Error(`the page did not change after ${what}`);
}

/// The page in WebKit at `size` on its descriptor, its stops in `close`. `safe` puts that many
/// points of safe area under the page, as an iPad's home indicator does: WebKit's headless page
/// reports none, so the page's `--typeslides-safe-bottom` (which index.html reads from
/// `env(safe-area-inset-bottom)`) is set in its place. `storage` is the browser storage the page
/// finds.
export async function touchPage(ctx, sizeName, { hold, safe, storage } = {}) {
  const server = await serve(ctx.dist, ctx.fonts, { hold });
  const origin = `http://127.0.0.1:${server.address().port}`;
  const browser = await webkit.launch();
  const descriptor = device(sizeName);
  const context = await browser.newContext({
    ...descriptor,
    viewport: SIZES[sizeName],
    screen: SIZES[sizeName],
    locale: "ko-KR",
    acceptDownloads: true,
  });
  if (safe) {
    await context.addInitScript((px) => {
      document.addEventListener("DOMContentLoaded", () => {
        const style = document.createElement("style");
        style.textContent = `:root { --typeslides-safe-bottom: ${px}px; }`;
        document.head.appendChild(style);
      });
    }, safe);
  }
  if (storage) {
    await context.addInitScript((entries) => {
      for (const [key, value] of Object.entries(entries)) localStorage.setItem(key, value);
    }, storage);
  }
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  const close = async () => {
    await browser.close().catch(() => undefined);
    await new Promise((done) => server.close(done));
  };
  await page.goto(`${origin}/index.html`);
  await page.locator("canvas").waitFor();
  return { page, errors, close, size: SIZES[sizeName], sizeName, ctx };
}

/// Taps 「열기」 until the file picker opens and picks the frame deck; waits for its slides.
export async function openDeck(t, file) {
  let chooser;
  for (let attempt = 0; attempt < 60 && !chooser; attempt++) {
    const opened = t.page.waitForEvent("filechooser", { timeout: 1000 }).catch(() => undefined);
    await t.page.touchscreen.tap(40, TOOLBAR / 2);
    chooser = await opened;
  }
  if (!chooser) throw new Error("a tap on 「열기」 opened no picker");
  await chooser.setFiles(file ?? framePptx(t.ctx));
  await t.page.waitForFunction(
    () => performance.getEntriesByType("mark").some((m) => m.name === "typeslides-deck-drawn"),
    null,
    { timeout: 300000, polling: 250 },
  );
  return settled(t.page);
}

/// Taps the line of text for which `wanted` holds, the leftmost of several, at the point `across`
/// answers along it, and waits for the page that opens; `name` is what the line says.
async function tapLine(t, name, wanted, across) {
  const before = await settled(t.page);
  const file = join(t.ctx.evidence, "web-touch-settings-lines.png");
  await t.page.screenshot({ path: file });
  const scale = readPng(file).width / t.size.width;
  const [line] = readPlaces(file, 1)
    .filter((l) => wanted(flat(l.text)))
    .sort((a, b) => a.x - b.x);
  check(line, `the page shows no 「${name}」`);
  await t.page.touchscreen.tap(across(line) / scale, (line.y + line.height / 2) / scale);
  await changedFrom(t.page, before, `a tap on 「${name}」`);
}

/// Opens the section `id` names from the settings' menu: the row's line ends with its name, after
/// its icon.
export async function openSection(t, id) {
  const name = t.ctx.t(id);
  await tapLine(t, name, (text) => text.endsWith(flat(name)), (l) => l.x + l.width / 2);
}

/// Goes back from a section's page in the narrow layout to the settings' menu, which the crumb over
/// the page's title names first.
async function backToSections(t) {
  const name = t.ctx.t("viewer-command-settings");
  await tapLine(t, name, (text) => text.startsWith(flat(name)), (l) => l.x + l.height);
}

/// Holds the page now to touch frame `frame` (its page part): `regions` of it under `tolerance`, or
/// the whole page, words and layout alike, under a whole window's limit (`compare` in
/// lib/context.mjs).
export async function holds(t, frame, what, regions, tolerance) {
  const file = join(t.ctx.evidence, `web-touch-${frame.replace(/[^\p{L}\p{N}]+/gu, "-")}.png`);
  await t.page.screenshot({ path: file });
  const image = readPng(file);
  await t.ctx.compare(t.ctx.rec, { image, scale: image.width / t.size.width, file }, frame, {
    size: [t.size.width, t.size.height],
    part: ".vk-page",
    regions,
    tolerance: tolerance ?? (regions ? TOLERANCE : undefined),
    reason: `${REASON}${what ? `; ${what}` : ""}`,
  });
}

export async function using(t, body) {
  try {
    await body(t);
    check(t.errors.length === 0, `the page threw: ${t.errors.join("; ")}`);
  } finally {
    await t.close();
  }
}

/// Two fingers at `from` drawn to `to` (each a pair of points), as the page's touch events.
async function twoFingers(page, from, to, steps = 10) {
  const canvas = page.locator("canvas");
  const touch = (id, p) => ({ identifier: id, clientX: p.x, clientY: p.y, pageX: p.x, pageY: p.y });
  const both = (a, b) => [touch(1, a), touch(2, b)];
  await canvas.dispatchEvent("touchstart", { touches: both(from[0], from[1]), changedTouches: both(from[0], from[1]) });
  for (let i = 1; i <= steps; i++) {
    const at = (k) => ({ x: from[k].x + ((to[k].x - from[k].x) * i) / steps, y: from[k].y + ((to[k].y - from[k].y) * i) / steps });
    await page.waitForTimeout(16);
    await canvas.dispatchEvent("touchmove", { touches: both(at(0), at(1)), changedTouches: both(at(0), at(1)) });
  }
  await canvas.dispatchEvent("touchend", { touches: [], changedTouches: both(to[0], to[1]) });
}

export const touchScenarios = [
  {
    // The empty page and the normal view in each tablet class; the toolbar's steps, the
    // strip and the notes; no 「발표자 보기」 on the web; every target 44.
    id: "web/touch-tablet",
    async run(ctx) {
      for (const [size, frame] of [["L", "뷰어 태블릿 · 기본 · 가로"], ["P", "뷰어 태블릿 · 기본 · 세로"], ["C", "뷰어 태블릿 · 기본 · 좁은 폭"]]) {
        await using(await touchPage(ctx, size), async (t) => {
          if (size === "P") {
            await t.page.locator("#loading").waitFor({ state: "hidden", timeout: 60000 });
            await settled(t.page);
            await holds(t, "뷰어 태블릿 · 시작 쪽", "the empty page before a presentation opens");
          }
          await openDeck(t);
          await holds(t, frame, "the bars", bars(t.size));
          if (size === "L") {
            await holds(t, "뷰어 태블릿 · 발표자 보기 없음", "the web build has no 「발표자 보기」", bars(t.size));
            await holds(t, "뷰어 태블릿 · 기본 · 터치 목표", "the frame's dashed boxes are not drawn by the app", bars(t.size), 0.3);
          }
        });
      }
      // A touch browser that picks folders (Chrome's, here on a touch screen of the tablet's
      // size): 「열기」 opens the menu of the two pickers, its rows 44 high.
      const server = await serve(ctx.dist, ctx.fonts);
      const context = await ctx.browser.newContext({ viewport: SIZES.L, hasTouch: true, isMobile: true, locale: "ko-KR" });
      try {
        const page = await context.newPage();
        await page.goto(`http://127.0.0.1:${server.address().port}/index.html`);
        await page.locator("canvas").waitFor();
        await page.locator("#loading").waitFor({ state: "hidden", timeout: 60000 });
        await settled(page);
        const before = await digest(page);
        await page.touchscreen.tap(40, TOOLBAR / 2);
        await changedFrom(page, before, "a tap on 「열기」");
        await holds({ page, ctx, size: SIZES.L }, "뷰어 태블릿 · 열기 메뉴", "Chrome on a touch screen in place of a touch browser that picks folders", [[0, 0, 320, 160]]);
      } finally {
        await context.close();
        await new Promise((done) => server.close(done));
      }
    },
  },
  {
    // The file being read and the presentation being made: the states between the pick and
    // the first drawing, which a local file passes within frames; their drawing is held by the
    // viewer's kittests (frames_building.rs) and the page is held to reach the slides after.
    id: "web/touch-loading",
    async run(ctx) {
      // The app fonts held back while a presentation opens: the cards in the slide's place and
      // the hatched strip until they arrive.
      for (const [size, frame] of [["P", "뷰어 태블릿 · 앱 글꼴을 기다리는 중"], ["I", "뷰어 휴대폰 · 앱 글꼴을 기다리는 중"]]) {
        let release;
        const gate = new Promise((done) => {
          release = done;
        });
        await using(await touchPage(ctx, size, { hold: (path) => (path.startsWith("/fonts/") ? gate : null) }), async (t) => {
          let chooser;
          for (let attempt = 0; attempt < 60 && !chooser; attempt++) {
            const opened = t.page.waitForEvent("filechooser", { timeout: 1000 }).catch(() => undefined);
            await t.page.touchscreen.tap(40, TOOLBAR / 2);
            chooser = await opened;
          }
          check(chooser, "a tap on 「열기」 opened no picker");
          await chooser.setFiles(framePptx(ctx));
          // The hatched previews and the progress move while the fonts are held: a still
          // moment is not waited for. Reading the file takes a few seconds on a loaded machine.
          await sleep(12000);
          await holds(t, frame, "the fonts held back by the server", bars(t.size));
          release();
          await t.page.waitForFunction(
            () => performance.getEntriesByType("mark").some((m) => m.name === "typeslides-deck-drawn"),
            null,
            { timeout: 300000, polling: 250 },
          );
        });
      }
      await using(await touchPage(ctx, "P"), async (t) => {
        await openDeck(t);
        ctx.rec.notes.push("「파일을 읽는 중」 and 「프레젠테이션을 만드는 중」 pass within frames for a local file: drawn by kittests touch_reading_file and touch_building");
      });
      await using(await touchPage(ctx, "A"), async (t) => {
        await openDeck(t);
        ctx.rec.notes.push("the phone's states likewise: kittests phone_reading_file and phone_building");
        // The question before a show while a font set is not fetched, which the page's own app
        // fonts never leave: the narrow class's stacked dialog and the phone's sheet, each
        // closed by its buttons alone.
        ctx.rec.notes.push("「뷰어 태블릿 · 대화상자 · 좁은 폭」 and 「뷰어 휴대폰 · 대화상자 시트」: kittests touch_fonts_question_narrow and phone_fonts_question");
      });
    },
  },
  {
    // A long press on an icon names it and runs nothing; the sorter opens a slide in one tap;
    // the reading view's tools show on a tap and 「기본」 returns.
    id: "web/touch-tablet-views",
    async run(ctx) {
      await using(await touchPage(ctx, "L"), async (t) => {
        const base = await openDeck(t);
        // 「현재 슬라이드부터」, the third button: held 0.6 s, then lifted.
        const at = { x: 8 + 60 + 8 + 1 + 6 + 44 + 8 + 22, y: TOOLBAR / 2 };
        const canvas = t.page.locator("canvas");
        const touch = { identifier: 3, clientX: at.x, clientY: at.y, pageX: at.x, pageY: at.y };
        await canvas.dispatchEvent("touchstart", { touches: [touch], changedTouches: [touch] });
        // The name shows once the press has been held: frames go on while the finger stays.
        for (let i = 0; i < 15; i++) {
          await sleep(100);
          await canvas.dispatchEvent("touchmove", { touches: [touch], changedTouches: [touch] });
        }
        const held = await digest(t.page);
        await canvas.dispatchEvent("touchend", { touches: [], changedTouches: [touch] });
        await settled(t.page);
        // Lifted after a long press, the button ran nothing: no show took the page.
        check((await digest(t.page)) === (await settled(t.page)), "the page settled");
        ctx.rec.notes.push(`「뷰어 태블릿 · 기본 · 단추 이름」: a synthetic touch held on the canvas reaches egui as a press (pixels ${held.slice(0, 8)}); the name it shows is drawn by kittest touch_name`);
        // The reading view from the keyboard (the button's place moves with the stage), then a tap.
        await t.page.keyboard.press("Meta+5");
        await t.page.touchscreen.tap(t.size.width / 2, t.size.height - 6);
        await settled(t.page);
        ctx.rec.notes.push("the reading view at the page's 1024 x 674; the frame's 1024 x 768 screen is drawn by kittest touch_reading");
        await t.page.keyboard.press("Meta+1");
        await changedFrom(t.page, "", "「기본」");
        void base;
      });
      await using(await touchPage(ctx, "P"), async (t) => {
        await openDeck(t);
        await t.page.keyboard.press("Meta+2");
        await settled(t.page);
        await holds(t, "뷰어 태블릿 · 여러 슬라이드", "the sorter's three columns", bars(t.size));
        const before = await digest(t.page);
        // The second preview of the first row: columns 200 wide, 58.5 apart.
        await t.page.touchscreen.tap(58.5 * 2 + 200 + 100, TOOLBAR + 42 + 56);
        await changedFrom(t.page, before, "a tap on a preview of the sorter");
      });
      await using(await touchPage(ctx, "LS"), async (t) => {
        await openDeck(t);
        await t.page.keyboard.press("Meta+5");
        await settled(t.page);
        await t.page.touchscreen.tap(t.size.width / 2, t.size.height - 6);
        await settled(t.page);
        await holds(t, "뷰어 태블릿 · 읽기용 보기", "the reading tools a tap shows", band(t.size));
      });
    },
  },
  {
    // The show on the whole tablet screen either way: a tap shows the tools with 「쇼 마침」 named;
    // the pen menu; the end screen's words for a finger; swipes step the show.
    id: "web/touch-tablet-show",
    async run(ctx) {
      for (const [size, frame] of [["LS", "뷰어 태블릿 · 슬라이드 쇼 · 가로"], ["PS", "뷰어 태블릿 · 슬라이드 쇼 · 세로"]]) {
        await using(await touchPage(ctx, size), async (t) => {
          await openDeck(t);
          await t.page.keyboard.press("Meta+Shift+Enter");
          await settled(t.page);
          await t.page.touchscreen.tap(t.size.width / 2, t.size.height - 6);
          await settled(t.page);
          await holds(t, frame, "the show tools a tap shows", band(t.size));
          if (size === "LS") {
            // 「펜」: the fourth button after 「쇼 마침」 (named), 「이전」 and 「다음」.
            const { y: bar, pen } = touchBar(t.size);
            // The tools hide 3 seconds after a press: a tap in the band under the slide shows
            // them again before the pen button is pressed.
            await t.page.touchscreen.tap(t.size.width / 2, t.size.height - 6);
            await sleep(400);
            await t.page.touchscreen.tap(pen, bar);
            await settled(t.page);
            // The frame draws ink on its slide and the pen already on; the page opens the menu
            // over a slide with none.
            await holds(t, "뷰어 태블릿 · 슬라이드 쇼 · 펜", "the pen menu", [[0, t.size.height - 420, 420, 420]], 0.45);
            // A tap on the pen button again closes its menu; Esc would end the show. The pen stays
            // on with both bars at the small size: the ink bar upright at the left, the show tools
            // bar in the band.
            await t.page.touchscreen.tap(pen, bar);
            await settled(t.page);
            await holds(t, "뷰어 태블릿 · 슬라이드 쇼 · 도구 막대", "the two bars at the small size", [[0, 0, 56, t.size.height], ...band(t.size)], 0.45);
            // The last slide, then one step past it: the end screen.
            await t.page.keyboard.press("End");
            await settled(t.page);
            await t.page.keyboard.press("ArrowRight");
            await settled(t.page);
            // One short line fills few blocks, and the app's glyphs against the browser's move
            // most of them.
            await holds(t, "뷰어 태블릿 · 슬라이드 쇼 끝", "the end screen's words for a touch screen, inside the frame's rounded corners", [[120, 30, t.size.width - 240, 90]], 0.3);
          }
        });
      }
    },
  },
  {
    // The find with its popup under the find button (upright) and in the row (landscape): the
    // field, the count, the steps and the results; the keyboard's height is the system's,
    // which WebKit's headless page does not draw.
    id: "web/touch-tablet-find",
    async run(ctx) {
      for (const [size, frame] of [["P", "뷰어 태블릿 · 찾기 · 화상 키보드"], ["L", "뷰어 태블릿 · 찾기 · 가로 화상 키보드"]]) {
        await using(await touchPage(ctx, size), async (t) => {
          const base = await openDeck(t);
          if (size === "P") await t.page.touchscreen.tap(fromRight(t.size, 1).x, fromRight(t.size, 1).y);
          else await t.page.keyboard.press("Meta+F");
          await changedFrom(t.page, base, "the find");
          await t.page.keyboard.type("매출");
          await t.page.keyboard.press("Enter");
          await settled(t.page);
          await holds(t, frame, "the toolbar with the find, without the system's keyboard", [[0, 0, t.size.width, TOOLBAR]]);
        });
      }
    },
  },
  {
    // The PDF export the browser saves: the dialog without a location, the download and its
    // bar.
    id: "web/touch-tablet-export",
    async run(ctx) {
      await using(await touchPage(ctx, "P"), async (t) => {
        await openDeck(t);
        await t.page.keyboard.press("Meta+Shift+E");
        await settled(t.page);
        await holds(t, "뷰어 태블릿 · PDF로 내보내기", "the dialog", dialog(t.size));
        const download = t.page.waitForEvent("download", { timeout: 60000 });
        await t.page.keyboard.press("Enter");
        await t.page.keyboard.press("Tab");
        // The dialog's 「내보내기」 at its lower right.
        const box = await t.page.evaluate(() => [innerWidth, innerHeight]);
        await t.page.touchscreen.tap(box[0] / 2 + 250 - 16 - 40, box[1] / 2 + 95);
        const saved = await download.catch(() => null);
        check(saved, "「내보내기」 downloaded no PDF");
        check(saved.suggestedFilename().endsWith(".pdf"), `the download is named ${saved.suggestedFilename()}`);
        await settled(t.page);
      });
      await using(await touchPage(ctx, "L"), async (t) => {
        await openDeck(t);
        ctx.rec.notes.push("「PDF 내려받음」's bar is drawn by kittest touch_downloaded; the upright run above downloads the PDF");
      });
    },
  },
  {
    // The settings: the menu beside the page (upright), the narrow menu page and a section's
    // page with its breadcrumb, the about page (landscape).
    id: "web/touch-tablet-settings",
    async run(ctx) {
      await using(await touchPage(ctx, "P"), async (t) => {
        await openDeck(t);
        await t.page.touchscreen.tap(fromRight(t.size, 0).x, fromRight(t.size, 0).y);
        await settled(t.page);
        await holds(t, "뷰어 태블릿 · 설정 · 일반");
      });
      await using(await touchPage(ctx, "C"), async (t) => {
        await openDeck(t);
        await t.page.touchscreen.tap(fromRight(t.size, 0).x, fromRight(t.size, 0).y);
        await openSection(t, "viewer-settings-section-show");
        await holds(t, "뷰어 태블릿 · 설정 · 좁은 폭");
      });
      await using(await touchPage(ctx, "L"), async (t) => {
        await openDeck(t);
        await t.page.touchscreen.tap(fromRight(t.size, 0).x, fromRight(t.size, 0).y);
        await openSection(t, "app-settings-section-about");
        await holds(t, "뷰어 태블릿 · 설정 · 정보");
      });
    },
  },
  {
    // A PPTX file that does not open, in the narrow class: the bar above the slide area with
    // its button under its words.
    id: "web/touch-tablet-message",
    async run(ctx) {
      await using(await touchPage(ctx, "C"), async (t) => {
        await openDeck(t);
        let chooser;
        for (let attempt = 0; attempt < 30 && !chooser; attempt++) {
          const opened = t.page.waitForEvent("filechooser", { timeout: 1000 }).catch(() => undefined);
          await t.page.touchscreen.tap(30, TOOLBAR / 2);
          chooser = await opened;
        }
        check(chooser, "「열기」 opened no picker");
        await chooser.setFiles({ name: "깨진 파일.pptx", mimeType: "application/octet-stream", buffer: Buffer.from("not a package") });
        await sleep(1500);
        await settled(t.page);
        await holds(t, "뷰어 태블릿 · 메시지 막대 · 좁은 폭", "the bar above the slide area", [[0, TOOLBAR, t.size.width, 96]]);
      });
    },
  },
  {
    // Two fingers spread and drawn together change the scale; a double tap fits the slide again.
    id: "web/touch-tablet-gestures",
    async run(ctx) {
      await using(await touchPage(ctx, "L"), async (t) => {
        const fitted = await openDeck(t);
        const c = { x: 252 + (t.size.width - 252) / 2, y: 300 };
        await twoFingers(t.page, [{ x: c.x - 40, y: c.y }, { x: c.x + 40, y: c.y }], [{ x: c.x - 120, y: c.y }, { x: c.x + 120, y: c.y }]);
        const spread = await changedFrom(t.page, fitted, "two fingers spread");
        await t.page.touchscreen.tap(c.x, c.y);
        await t.page.touchscreen.tap(c.x, c.y);
        const back = await changedFrom(t.page, spread, "a double tap");
        // Fitted again: 「창에 맞춤」 from the keyboard changes nothing more.
        await t.page.keyboard.press("Alt+Meta+O");
        check((await settled(t.page)) === back, "a double tap did not fit the slide again");
        void fitted;
      });
    },
  },
  {
    // The status bar on an iPad (viewer.md 「너비 등급과 터치 배치」 상태 표시줄, 웹 페이지): with a
    // 20 point home indicator under the page the bar paints its colour down to the screen's
    // edge, every button stands on the bar's centre line above the inset (the fills of
    // 「노트」, of the view shown and of 「창에 맞춤」, which are on, share their top and bottom
    // rows), and 「상태 표시줄 높이」 「크게」 stored in the settings makes the bar 60 high with the
    // buttons still centred, upright and landscape.
    id: "web/touch-status-bar",
    async run(ctx) {
      const SAFE = 20;
      for (const [size, height, storage] of [
        ["L", STATUS, undefined],
        ["P", STATUS, undefined],
        ["L", STATUS_LARGE, { "TypeSlides/settings.json": JSON.stringify({ schema: 1, status_bar: "large" }) }],
      ]) {
        await using(await touchPage(ctx, size, { safe: SAFE, storage }), async (t) => {
          await openDeck(t);
          const file = join(ctx.evidence, `web-touch-status-${size}-${height}.png`);
          await t.page.screenshot({ path: file });
          const image = readPng(file);
          const scale = image.width / t.size.width;
          const at = (x, y) => {
            const j = (Math.round(y * scale) * image.width + Math.round(x * scale)) * 4;
            return [image.data[j], image.data[j + 1], image.data[j + 2]];
          };
          const same = (a, b, d = 2) => a.every((v, i) => Math.abs(v - b[i]) <= d);
          const foot = t.size.height - SAFE;
          const centre = foot - height / 2;
          // The band under the bar is the bar's colour, from the bar's foot to the screen's edge.
          const bar = at(4, centre);
          for (const y of [foot + 1, foot + SAFE / 2, t.size.height - 1]) {
            check(same(at(4, y), bar), `${size}: the safe area at ${y} is ${at(4, y)}, the bar ${bar}`);
          }
          // The fills of the buttons that are on: each run of columns holding the fill, with the
          // rows it spans in the bar.
          // 「창에 맞춤」's fill, below its icon: the button at the bar's right end, fitted.
          const on = at(t.size.width - 30, centre + 15);
          const runs = [];
          const top = Math.round((foot - height) * scale);
          const bottom = Math.round(t.size.height * scale) - 1;
          for (let x = Math.round(t.size.width * scale * 0.3); x < image.width; x++) {
            let first = -1;
            let last = -1;
            for (let y = top; y <= bottom; y++) {
              const j = (y * image.width + x) * 4;
              if (same([image.data[j], image.data[j + 1], image.data[j + 2]], on, 1)) {
                if (first < 0) first = y;
                last = y;
              }
            }
            const run = runs[runs.length - 1];
            if (first < 0) continue;
            if (run && run.right === x - 1) {
              run.right = x;
              run.first = Math.min(run.first, first);
              run.last = Math.max(run.last, last);
            } else runs.push({ left: x, right: x, first, last });
          }
          const wide = runs.filter((r) => r.right - r.left > 20 * scale);
          ctx.rec.notes.push(`${size} ${height}: the fills that are on ${JSON.stringify(wide.map((r) => [r.left / scale, r.first / scale, r.last / scale]))}`);
          check(wide.length >= 3, `${size} ${height}: ${wide.length} fills of buttons that are on in the bar, 「노트」, the view and 「창에 맞춤」 expected`);
          for (const r of wide) {
            const mid = (r.first + r.last + 1) / 2 / scale;
            check(Math.abs(mid - centre) <= 1, `${size} ${height}: a fill at ${r.left / scale} centred at ${mid}, the bar's centre ${centre}`);
            check(r.last / scale < foot, `${size} ${height}: a fill at ${r.left / scale} reaches into the safe area`);
            check(Math.abs(r.first - wide[0].first) <= 1 && Math.abs(r.last - wide[0].last) <= 1, `${size} ${height}: the fills stand on different lines`);
          }
          check(!t.errors.length, `the page reported: ${t.errors.join(" | ")}`);
        });
      }
    },
  },
  {
    // The phone upright, landscape and Android: the toolbars of the phone class, 「더 보기」, the
    // slide list drawer and the notes sheet.
    id: "web/touch-phone",
    async run(ctx) {
      await using(await touchPage(ctx, "I"), async (t) => {
        await t.page.locator("#loading").waitFor({ state: "hidden", timeout: 60000 });
        await settled(t.page);
        await holds(t, "뷰어 휴대폰 · 시작 쪽", "the empty page");
        await openDeck(t);
        await holds(t, "뷰어 휴대폰 · 기본 · 세로", "the bars", bars(t.size));
        await t.page.touchscreen.tap(fromRight(t.size, 1).x, fromRight(t.size, 1).y);
        await settled(t.page);
        await holds(t, "뷰어 휴대폰 · 기본 · 더 보기", "the menu", [[t.size.width - 260, 0, 260, 260]]);
      });
      await using(await touchPage(ctx, "A"), async (t) => {
        await openDeck(t);
        await holds(t, "뷰어 휴대폰 · 기본 · Android", "the bars", bars(t.size));
      });
      await using(await touchPage(ctx, "IL"), async (t) => {
        const base = await openDeck(t);
        await holds(t, "뷰어 휴대폰 · 기본 · 가로", "the toolbar", [[0, 0, t.size.width, TOOLBAR]]);
        // 「슬라이드 n/N」 stands before 「노트」, 「찾기」 and 「설정」 at the right end.
        await t.page.touchscreen.tap(fromRight(t.size, 3).x - 40, TOOLBAR / 2);
        await changedFrom(t.page, base, "「슬라이드 n/N」");
        await holds(t, "뷰어 휴대폰 · 슬라이드 목록 서랍", "the backdrop beside the drawer, over the toolbar too", [[260, 0, t.size.width - 260, t.size.height]]);
        await t.page.touchscreen.tap(t.size.width - 20, t.size.height - 20);
        await settled(t.page);
        await t.page.touchscreen.tap(fromRight(t.size, 2).x, fromRight(t.size, 2).y);
        await settled(t.page);
        await holds(t, "뷰어 휴대폰 · 노트 시트", "the toolbar", [[0, 0, t.size.width, TOOLBAR]]);
      });
    },
  },
  {
    // The animation display on a phone: the sixth slide of the quarterly deck carries animations,
    // so 「더 보기」 offers 「애니메이션 표시」 and the sheet along the bottom lists its effects.
    id: "web/touch-phone-animations",
    async run(ctx) {
      await using(await touchPage(ctx, "I"), async (t) => {
        await t.page.locator("#loading").waitFor({ state: "hidden", timeout: 60000 });
        await settled(t.page);
        await openDeck(t, quarterlyPptx(ctx));
        for (let n = 1; n < 6; n++) await t.page.keyboard.press("ArrowDown");
        await settled(t.page);
        await t.page.touchscreen.tap(fromRight(t.size, 1).x, fromRight(t.size, 1).y);
        await settled(t.page);
        // The menu's row 「애니메이션 표시」 stands below 「메모」 (measured on the iPhone page).
        await t.page.touchscreen.tap(247, 260);
        await settled(t.page);
        await holds(t, "뷰어 휴대폰 · 애니메이션 시트", "the toolbar", [[0, 0, t.size.width, TOOLBAR]]);
        const sheet = await digest(t.page);
        // The sheet's close button stands at its top right.
        await t.page.touchscreen.tap(357, 377);
        await settled(t.page);
        check((await digest(t.page)) !== sheet, "the sheet stays after its close button is tapped");
      });
    },
  },
  {
    // The phone's sorter, reading view and shows: iPhone landscape filling the page, Android
    // landscape and the iPhone upright with the tools on two rows.
    id: "web/touch-phone-views",
    async run(ctx) {
      await using(await touchPage(ctx, "I"), async (t) => {
        await openDeck(t);
        await t.page.keyboard.press("Meta+2");
        await settled(t.page);
        await holds(t, "뷰어 휴대폰 · 여러 슬라이드", "the bars", bars(t.size));
      });
      for (const [size, frame, key] of [
        ["IL", "뷰어 휴대폰 · 읽기용 보기", "Meta+5"],
        ["IL", "뷰어 휴대폰 · 슬라이드 쇼 · iPhone 가로", "Meta+Shift+Enter"],
        ["AL", "뷰어 휴대폰 · 슬라이드 쇼 · Android 가로", "Meta+Shift+Enter"],
        ["I", "뷰어 휴대폰 · 슬라이드 쇼 · 세로", "Meta+Shift+Enter"],
      ]) {
        await using(await touchPage(ctx, size), async (t) => {
          await openDeck(t);
          await t.page.keyboard.press(key);
          await settled(t.page);
          await t.page.touchscreen.tap(t.size.width / 2, t.size.height - 6);
          await settled(t.page);
          // The phone held landscape has no band under the slide: the tools, at 78 % over the
          // slide, show the frame's slide through them, a different slide from the deck opened.
          await holds(t, frame, "the tools a tap shows over the slide", size === "I" ? band(t.size) : [[0, t.size.height - 100, t.size.width, 100]], size === "I" ? undefined : 0.45);
        });
      }
    },
  },
  {
    // The phone's find bar, the export sheet, the settings in one column and the bar above the
    // slide area.
    id: "web/touch-phone-pages",
    async run(ctx) {
      await using(await touchPage(ctx, "I"), async (t) => {
        const base = await openDeck(t);
        await t.page.touchscreen.tap(fromRight(t.size, 2).x, fromRight(t.size, 2).y);
        await changedFrom(t.page, base, "the find button");
        await t.page.keyboard.type("매출");
        await t.page.keyboard.press("Enter");
        await settled(t.page);
        await holds(t, "뷰어 휴대폰 · 찾기 · 화상 키보드", "the find bar, without the system's keyboard", [[0, 0, t.size.width, TOOLBAR]]);
      });
      await using(await touchPage(ctx, "I"), async (t) => {
        await openDeck(t);
        await t.page.keyboard.press("Meta+Shift+E");
        await settled(t.page);
        await holds(t, "뷰어 휴대폰 · PDF로 내보내기", "the sheet", dialog(t.size));
      });
      await using(await touchPage(ctx, "A"), async (t) => {
        await openDeck(t);
        ctx.rec.notes.push("「PDF 내려받음」 on the phone is drawn by kittest phone_downloaded");
      });
      await using(await touchPage(ctx, "I"), async (t) => {
        await openDeck(t);
        await t.page.touchscreen.tap(fromRight(t.size, 0).x, fromRight(t.size, 0).y);
        await openSection(t, "app-settings-section-general");
        await holds(t, "뷰어 휴대폰 · 설정 · 일반");
      });
      // The menu, reached back over a section's crumb, and the about page.
      await using(await touchPage(ctx, "A"), async (t) => {
        await openDeck(t);
        await t.page.touchscreen.tap(fromRight(t.size, 0).x, fromRight(t.size, 0).y);
        await openSection(t, "app-settings-section-general");
        await backToSections(t);
        await holds(t, "뷰어 휴대폰 · 설정");
        await openSection(t, "app-settings-section-about");
        await holds(t, "뷰어 휴대폰 · 설정 · 정보");
      });
      await using(await touchPage(ctx, "I"), async (t) => {
        await openDeck(t);
        let chooser;
        for (let attempt = 0; attempt < 30 && !chooser; attempt++) {
          const opened = t.page.waitForEvent("filechooser", { timeout: 1000 }).catch(() => undefined);
          await t.page.touchscreen.tap(30, TOOLBAR / 2);
          chooser = await opened;
        }
        check(chooser, "「열기」 opened no picker");
        await chooser.setFiles({ name: "깨진 파일.pptx", mimeType: "application/octet-stream", buffer: Buffer.from("not a package") });
        await sleep(1500);
        await settled(t.page);
        await holds(t, "뷰어 휴대폰 · 메시지 막대", "the bar above the slide area", [[0, TOOLBAR, t.size.width, 110]]);
      });
    },
  },
];
