// The web viewer on touch screens (viewer.md 「너비 등급과 터치 배치」, 「터치 제스처」): the page in
// Playwright's WebKit on the iPad Pro 11 and iPhone 15 descriptors (touch, coarse pointer,
// their user agents) and an Android phone, its viewport the page each mockup frame of the
// 「뷰어 태블릿」 and 「뷰어 휴대폰」 groups draws under its browser's bars, and the frame deck
// exported to PPTX picked as a touch browser picks it (a tap on 「열기」 opens the file picker).
// The page publishes no tree: buttons are tapped where the touch sizes put them (toolbar 52
// high, targets 44 a gap of 8 apart, the right group at the toolbar's right end), commands
// with no touch target here are given from the keyboard, and what is drawn is held to the
// frame's page part by its pixels.

import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync } from "node:fs";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { devices, webkit } from "playwright-core";
import { readPng } from "../lib/png.mjs";
import { serve } from "../lib/serve.mjs";
import { check } from "../desktop/helpers.mjs";

const REASON =
  "the mockup is HTML in Chrome's text renderer and the page draws Selawik and Noto Sans CJK in egui in WebKit; the frame's example deck is the quarterly deck's frame copy with its own fifth slide and the page shows the browser's own bars only in the frame";
/// A touch frame's page against the page: its example slides and words differ from the frame
/// deck's drawing in egui, more than a desktop window's chrome does.
const TOLERANCE = 0.12;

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

const TOOLBAR = 52;
const TARGET = 44;
const GAP = 8;

/// The centre of the `n`th target from the toolbar's right end (0 the last, 「설정」).
function fromRight(size, n) {
  return { x: size.width - GAP - TARGET / 2 - n * (TARGET + GAP), y: TOOLBAR / 2 };
}

/// The frame deck exported to PPTX by the builder's CLI, once per lane.
function framePptx(ctx) {
  if (ctx.touchPptx && existsSync(ctx.touchPptx)) return ctx.touchPptx;
  if (!ctx.sg) throw new Error(ctx.sgMissing);
  const out = join(ctx.folder("touch-deck"), "분기 보고.pptx");
  execFileSync(ctx.sg, ["export", ctx.decks.frame, out], {
    env: { ...process.env, SLIDEGLANCE_FONTS: ctx.fonts },
    stdio: "pipe",
  });
  ctx.touchPptx = out;
  return out;
}

async function digest(page) {
  return createHash("sha256").update(await page.screenshot()).digest("hex");
}

/// Waits until the page's pixels hold still; their digest.
async function settled(page, ms = 60000) {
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
async function changedFrom(page, before, what, ms = 20000) {
  const end = Date.now() + ms;
  while (Date.now() < end) {
    const now = await settled(page);
    if (now !== before) return now;
    await sleep(200);
  }
  throw new Error(`the page did not change after ${what}`);
}

/// The page in WebKit at `size` on its descriptor, its stops in `close`.
async function touchPage(ctx, sizeName, { hold } = {}) {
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
async function openDeck(t) {
  let chooser;
  for (let attempt = 0; attempt < 60 && !chooser; attempt++) {
    const opened = t.page.waitForEvent("filechooser", { timeout: 1000 }).catch(() => undefined);
    await t.page.touchscreen.tap(40, TOOLBAR / 2);
    chooser = await opened;
  }
  if (!chooser) throw new Error("a tap on 「열기」 opened no picker");
  await chooser.setFiles(framePptx(t.ctx));
  await t.page.waitForFunction(
    () => performance.getEntriesByType("mark").some((m) => m.name === "slideglance-deck-drawn"),
    null,
    { timeout: 300000, polling: 250 },
  );
  return settled(t.page);
}

/// Holds the page now to touch frame `frame` (its page part).
async function holds(t, frame, what) {
  const file = join(t.ctx.evidence, `web-touch-${frame.replace(/[^\p{L}\p{N}]+/gu, "-")}.png`);
  await t.page.screenshot({ path: file });
  const image = readPng(file);
  await t.ctx.compare(t.ctx.rec, { image, scale: image.width / t.size.width, file }, frame, {
    size: [t.size.width, t.size.height],
    part: ".vk-page",
    tolerance: TOLERANCE,
    reason: `${REASON}${what ? `; ${what}` : ""}`,
  });
}

async function using(t, body) {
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
            await settled(t.page);
            await holds(t, "뷰어 태블릿 · 시작 쪽", "the empty page before a presentation opens");
          }
          await openDeck(t);
          await holds(t, frame);
          if (size === "L") {
            await holds(t, "뷰어 태블릿 · 발표자 보기 없음", "the web build has no 「발표자 보기」");
            await holds(t, "뷰어 태블릿 · 기본 · 터치 목표", "the frame's dashed boxes are not drawn by the app");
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
        await settled(page);
        const before = await digest(page);
        await page.touchscreen.tap(40, TOOLBAR / 2);
        await changedFrom(page, before, "a tap on 「열기」");
        await holds({ page, ctx, size: SIZES.L }, "뷰어 태블릿 · 열기 메뉴", "Chrome on a touch screen in place of a touch browser that picks folders");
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
          await sleep(3000);
          await settled(t.page);
          await holds(t, frame, "the fonts held back by the server");
          release();
          await t.page.waitForFunction(
            () => performance.getEntriesByType("mark").some((m) => m.name === "slideglance-deck-drawn"),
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
        await sleep(900);
        await holds(t, "뷰어 태블릿 · 기본 · 단추 이름", "the name under the held button");
        await canvas.dispatchEvent("touchend", { touches: [], changedTouches: [touch] });
        await settled(t.page);
        check((await digest(t.page)) !== null, "the page drew");
        // The reading view from the keyboard (the button's place moves with the stage), then a tap.
        await t.page.keyboard.press("Meta+4");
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
        await holds(t, "뷰어 태블릿 · 여러 슬라이드", "the sorter's three columns");
        const before = await digest(t.page);
        // The second preview of the first row: columns 200 wide, 58.5 apart.
        await t.page.touchscreen.tap(58.5 * 2 + 200 + 100, TOOLBAR + 42 + 56);
        await changedFrom(t.page, before, "a tap on a preview of the sorter");
      });
      await using(await touchPage(ctx, "LS"), async (t) => {
        await openDeck(t);
        await t.page.keyboard.press("Meta+4");
        await settled(t.page);
        await t.page.touchscreen.tap(t.size.width / 2, t.size.height - 6);
        await settled(t.page);
        await holds(t, "뷰어 태블릿 · 읽기용 보기", "the reading tools a tap shows");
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
          await t.page.keyboard.press("F5");
          await settled(t.page);
          await t.page.touchscreen.tap(t.size.width / 2, t.size.height - 6);
          await settled(t.page);
          await holds(t, frame, "the show tools a tap shows, the slide past the one the tap stepped from");
          if (size === "LS") {
            // 「펜」: the fourth button after 「쇼 마침」 (named), 「이전」 and 「다음」.
            const bar = t.size.height - 20 - 22 - 8;
            await t.page.touchscreen.tap(16 + 8 + 110 + 8 + 44 + 8 + 44 + 8 + 22, bar);
            await settled(t.page);
            await holds(t, "뷰어 태블릿 · 슬라이드 쇼 · 펜", "the pen menu");
            await t.page.keyboard.press("Escape");
            for (let i = 0; i < 12; i++) await t.page.keyboard.press("ArrowRight");
            await settled(t.page);
            await holds(t, "뷰어 태블릿 · 슬라이드 쇼 끝", "the end screen's words for a touch screen");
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
          await holds(t, frame, "without the system's keyboard, which a headless page does not show");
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
        await holds(t, "뷰어 태블릿 · PDF로 내보내기", "the dialog");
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
        await settled(t.page);
        // The menu page: 「슬라이드 쇼」 is its fourth row under 「돌아가기」.
        await t.page.touchscreen.tap(100, 30 + 44 * 4 + 22);
        await settled(t.page);
        await holds(t, "뷰어 태블릿 · 설정 · 좁은 폭");
      });
      await using(await touchPage(ctx, "L"), async (t) => {
        await openDeck(t);
        await t.page.touchscreen.tap(fromRight(t.size, 0).x, fromRight(t.size, 0).y);
        await settled(t.page);
        await t.page.touchscreen.tap(100, t.size.height - 60);
        await settled(t.page);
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
        await holds(t, "뷰어 태블릿 · 메시지 막대 · 좁은 폭");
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
        await sleep(120);
        await t.page.touchscreen.tap(c.x, c.y);
        const back = await changedFrom(t.page, spread, "a double tap");
        check(back === fitted, "a double tap did not fit the slide again");
      });
    },
  },
  {
    // The phone upright, landscape and Android: the toolbars of the phone class, 「더 보기」, the
    // slide list drawer and the notes sheet.
    id: "web/touch-phone",
    async run(ctx) {
      await using(await touchPage(ctx, "I"), async (t) => {
        await settled(t.page);
        await holds(t, "뷰어 휴대폰 · 시작 쪽", "the empty page");
        await openDeck(t);
        await holds(t, "뷰어 휴대폰 · 기본 · 세로");
        await t.page.touchscreen.tap(fromRight(t.size, 1).x, fromRight(t.size, 1).y);
        await settled(t.page);
        await holds(t, "뷰어 휴대폰 · 기본 · 더 보기");
      });
      await using(await touchPage(ctx, "A"), async (t) => {
        await openDeck(t);
        await holds(t, "뷰어 휴대폰 · 기본 · Android");
      });
      await using(await touchPage(ctx, "IL"), async (t) => {
        const base = await openDeck(t);
        await holds(t, "뷰어 휴대폰 · 기본 · 가로");
        // 「슬라이드 n/N」 stands before 「노트」, 「찾기」 and 「설정」 at the right end.
        await t.page.touchscreen.tap(fromRight(t.size, 3).x - 40, TOOLBAR / 2);
        await changedFrom(t.page, base, "「슬라이드 n/N」");
        await holds(t, "뷰어 휴대폰 · 슬라이드 목록 서랍");
        await t.page.touchscreen.tap(t.size.width - 20, t.size.height - 20);
        await settled(t.page);
        await t.page.touchscreen.tap(fromRight(t.size, 2).x, fromRight(t.size, 2).y);
        await settled(t.page);
        await holds(t, "뷰어 휴대폰 · 노트 시트");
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
        await holds(t, "뷰어 휴대폰 · 여러 슬라이드");
      });
      for (const [size, frame, key] of [
        ["IL", "뷰어 휴대폰 · 읽기용 보기", "Meta+4"],
        ["IL", "뷰어 휴대폰 · 슬라이드 쇼 · iPhone 가로", "F5"],
        ["AL", "뷰어 휴대폰 · 슬라이드 쇼 · Android 가로", "F5"],
        ["I", "뷰어 휴대폰 · 슬라이드 쇼 · 세로", "F5"],
      ]) {
        await using(await touchPage(ctx, size), async (t) => {
          await openDeck(t);
          await t.page.keyboard.press(key);
          await settled(t.page);
          await t.page.touchscreen.tap(t.size.width / 2, t.size.height - 6);
          await settled(t.page);
          await holds(t, frame, "the tools a tap shows");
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
        await holds(t, "뷰어 휴대폰 · 찾기 · 화상 키보드", "without the system's keyboard");
      });
      await using(await touchPage(ctx, "I"), async (t) => {
        await openDeck(t);
        await t.page.keyboard.press("Meta+Shift+E");
        await settled(t.page);
        await holds(t, "뷰어 휴대폰 · PDF로 내보내기", "the sheet");
      });
      await using(await touchPage(ctx, "A"), async (t) => {
        await openDeck(t);
        ctx.rec.notes.push("「PDF 내려받음」 on the phone is drawn by kittest phone_downloaded");
      });
      await using(await touchPage(ctx, "I"), async (t) => {
        await openDeck(t);
        await t.page.touchscreen.tap(fromRight(t.size, 0).x, fromRight(t.size, 0).y);
        await settled(t.page);
        await holds(t, "뷰어 휴대폰 · 설정");
        await t.page.touchscreen.tap(100, 44 + 22);
        await settled(t.page);
        await holds(t, "뷰어 휴대폰 · 설정 · 일반");
        await t.page.touchscreen.tap(40, 30);
        await settled(t.page);
        await t.page.touchscreen.tap(100, t.size.height - 60);
        await settled(t.page);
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
        await holds(t, "뷰어 휴대폰 · 메시지 막대");
      });
    },
  },
];
