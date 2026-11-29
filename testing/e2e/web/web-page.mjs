// The web page's own states (viewer.md 「상태와 문구」 웹): the page bar and the 「열기」 menu, a
// browser that picks no folders, a choice that cannot be opened, the files being read, the
// presentation as it was opened with its PDF download, the show in the browser's full screen,
// the settings in the browser's storage, the keyboard sheet and the keys the page claims from
// the browser, the on-screen keyboard's text input, the canvas's size, and the page in a
// supported browser and one where the module does not start. The page publishes no
// accessibility tree: what it draws is read from its pixels, its marks and its DOM.

import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { decodePng, MENU_PROBE, OPEN_BUTTON, SETTLED, menuOpen } from "../../web-first-paint/page.mjs";
import { DECK_NAME, check } from "../desktop/helpers.mjs";
import { serve } from "../lib/serve.mjs";
import { VIEWPORT, WebPage, usingPage } from "./page.mjs";
import { TEXT_REASON, backTo, changedFrom, chord, digest, opened, primaryButton } from "./scenarios.mjs";

/// An iPad's Safari as it names itself when it asks for the mobile page.
const IPAD = {
  userAgent:
    "Mozilla/5.0 (iPad; CPU OS 16_4 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/16.4 Mobile/15E148 Safari/604.1",
  hasTouch: true,
};

/// The mean colour of a square of `size` CSS pixels at (x, y) on the page.
async function colourAt(web, x, y, size = 6) {
  const shot = decodePng(await web.page.screenshot({ clip: { x, y, width: size, height: size } }));
  const sum = [0, 0, 0];
  for (let i = 0; i < shot.pixels.length; i += 4) for (let c = 0; c < 3; c++) sum[c] += shot.pixels[i + c];
  const n = shot.pixels.length / 4;
  return sum.map((v) => v / n);
}

/// The find field on the toolbar row: the widest run of the field's white in the band below
/// the page bar, in the right half of the page; its centre in CSS pixels.
async function findField(web) {
  const shot = decodePng(await web.page.screenshot());
  const scale = shot.width / VIEWPORT.width;
  let best = null;
  // A touch page draws no page bar over a presentation: its toolbar is the page's top row.
  const [top, bottom] = web.touch ? [8, 48] : [44, 100];
  for (let y = top; y < bottom; y += 2) {
    const py = Math.round(y * scale);
    let start = -1;
    for (let x = Math.round(shot.width / 2); x <= shot.width; x++) {
      const i = (py * shot.width + x) * 4;
      const white = x < shot.width && Math.min(shot.pixels[i], shot.pixels[i + 1], shot.pixels[i + 2]) >= 250;
      if (white && start < 0) start = x;
      if (!white && start >= 0) {
        if (!best || x - start > best.width) best = { x: (start + x) / 2 / scale, y, width: x - start };
        start = -1;
      }
    }
  }
  if (!best || best.width < 80 * scale) throw new Error("no find field on the toolbar row");
  // The touch toolbar's field is pressed in the row's middle, away from its border.
  if (web.touch) best.y = (top + bottom) / 2;
  return best;
}

/// The element that has the keyboard: the canvas, the text input eframe types through, or
/// another.
function focused(web) {
  return web.page.evaluate(() => {
    const e = document.activeElement;
    if (!e) return "none";
    if (e.tagName === "CANVAS") return "canvas";
    return e.tagName === "INPUT" && e.type !== "file" ? "text" : e.tagName.toLowerCase();
  });
}

/// Whether the page kept the browser's own action for `keys` from running: a capturing
/// listener on the window added after the page's own records `defaultPrevented` (the canvas
/// stops the event before it bubbles back to the window).
async function claimed(web, keys) {
  await web.page.evaluate(() => {
    window.__claimed = null;
    const record = (e) => {
      // The modifiers are pressed first, each its own event.
      if (["Meta", "Control", "Alt", "Shift"].includes(e.key)) return;
      window.__claimed = e.defaultPrevented;
      window.removeEventListener("keydown", record, true);
    };
    window.addEventListener("keydown", record, true);
  });
  await web.press(keys);
  return web.page.evaluate(() => window.__claimed);
}

export function pageScenarios() {
  return [
    {
      // The page bar with 「프레젠테이션 열기…」, and 「열기」's menu of the folder and the file
      // choosers, from the bar's button and from ⌘O.
      id: "web/open-menu",
      async run(ctx) {
        await usingPage(await WebPage.open(ctx), async (web) => {
          await web.page.mouse.move(VIEWPORT.width / 2, VIEWPORT.height / 2);
          await web.page.evaluate(SETTLED);
          // The page bar holds the open button where the page's bar draws it: the menu below
          // opens from it.
          await web.shot(join(ctx.evidence, "web-page-bar.png"));
          for (let i = 0; i < 60 && !menuOpen(await web.page.screenshot({ clip: MENU_PROBE })); i++) {
            await web.click(OPEN_BUTTON.x, OPEN_BUTTON.y);
            await web.page.evaluate(SETTLED);
          }
          check(menuOpen(await web.page.screenshot({ clip: MENU_PROBE })), "the open button opened no menu");
          await web.page.mouse.move(OPEN_BUTTON.x + 20, 53);
          await web.page.evaluate(SETTLED);
          const menu = await web.shot(join(ctx.evidence, "web-open-menu.png"));
          await ctx.compare(ctx.rec, menu, "뷰어 웹 · 열기", {
            shift: [-2, -42],
            regions: [[14, 80, 165, 56]],
            tolerance: 0.15,
            reason: `${TEXT_REASON}; the menu only: the frame draws a browser's address bar above the page and no toolbar below the page bar`,
          });
          await web.press("Escape");
          await web.page.evaluate(SETTLED);
          check(!menuOpen(await web.page.screenshot({ clip: MENU_PROBE })), "Esc left the menu open");
          // ⌘O opens the same menu, whose file row opens the file chooser with the PPTX types.
          const chooser = web.page.waitForEvent("filechooser", { timeout: 30000 });
          await web.pickFile(join(ctx.folder("open-menu"), "none.pptx"), () => web.press(chord(ctx, "open"))).catch(() => undefined);
          const picked = await chooser;
          const accept = await picked.element().getAttribute("accept");
          check(accept?.includes(".pptx") && accept.includes("presentationml"), `the file chooser takes ${accept}`);
          check(!picked.isMultiple(), "the file chooser takes several files");
          ctx.rec.notes.push(`file chooser accept: ${accept}`);
        });
      },
    },
    {
      // A browser whose folder chooser picks files only (iPad Safari): no folder row, 「열기」
      // opens the PPTX chooser at once, and the empty page names PPTX files only.
      id: "web/no-folders",
      async run(ctx) {
        await usingPage(await WebPage.open(ctx, { device: IPAD }), async (web) => {
          const folders = await web.page.locator('input[data-open="folder"]').count();
          check(folders === 0, "the page made a folder chooser on a browser that picks no folders");
          await web.page.evaluate(SETTLED);
          const empty = await web.shot(join(ctx.evidence, "web-no-folders.png"));
          await ctx.compare(ctx.rec, empty, "뷰어 웹 · 폴더를 고르지 못하는 브라우저", {
            regions: [[0, 0, 1600, 1000]],
            tolerance: 0.12,
            reason: `${TEXT_REASON}; the toolbar and status bar the page draws below its bar are drawn by the viewer, which the frame leaves out`,
          });
          let picked = null;
          for (let i = 0; i < 60 && !picked; i++) {
            const chooser = web.page.waitForEvent("filechooser", { timeout: 1000 }).catch(() => null);
            await web.click(OPEN_BUTTON.x, OPEN_BUTTON.y);
            picked = await chooser;
          }
          check(picked, "「열기」 opened no chooser");
          check((await picked.element().getAttribute("data-open")) === "file", "「열기」 opened another chooser than the file's");
          check(!menuOpen(await web.page.screenshot({ clip: MENU_PROBE })), "「열기」 opened a menu of one row");
        });
      },
    },
    {
      // A file that is no PPTX package and a folder that holds no presentation: the error bar
      // over the presentation open before, which stays.
      id: "web/cannot-open",
      async run(ctx) {
        await usingPage(await opened(ctx), async (web) => {
          const slide = { x: 700, y: 400, width: 200, height: 120 };
          const before = await web.page.screenshot({ clip: slide });
          const base = await digest(web);
          const bad = join(ctx.folder("cannot-open"), "broken.pptx");
          writeFileSync(bad, "not a zip package");
          await web.pickFile(bad);
          await changedFrom(web, base, "a PPTX file that cannot be opened");
          await web.page.mouse.move(VIEWPORT.width / 2, VIEWPORT.height - 120);
          await web.page.evaluate(SETTLED);
          const shot = await web.shot(join(ctx.evidence, "web-cannot-open-pptx.png"));
          await ctx.compare(ctx.rec, shot, "뷰어 웹 · 열 수 없는 PPTX", {
            regions: [[1000, 82, 600, 38]],
            tolerance: 0.15,
            reason: `${TEXT_REASON}; the bar's right end with 「다른 파일 열기…」 and its close button: the reason is the import error's (a broken package here, the size limit in the frame), and the page lays the bar over the slide area beside the slide list`,
          });
          const after = await web.page.screenshot({ clip: slide });
          check(Buffer.compare(before, after) === 0, "the presentation open before was not kept");
          const empty = ctx.folder("not-a-deck");
          writeFileSync(join(empty, "notes.txt"), "no presentation here");
          const barred = await digest(web);
          await web.pickFolder(empty);
          await changedFrom(web, barred, "a folder that is no presentation");
          await web.shot(join(ctx.evidence, "web-cannot-open-folder.png"));
        });
      },
    },
    {
      // The files chosen read in parts: the reading state is drawn before the deck is made.
      id: "web/reading",
      async run(ctx) {
        await usingPage(await WebPage.open(ctx), async (web) => {
          const deck = ctx.copy(ctx.decks.featureFolder, "feature-deck");
          await web.pickFolder(deck);
          const reading = await web.waitMark("slideglance-reading");
          await web.shot(join(ctx.evidence, "web-reading.png")).catch(() => undefined);
          const drawn = await web.waitMark("slideglance-deck-drawn");
          ctx.rec.notes.push(`reading drawn at ${Math.round(reading)} ms, the deck at ${Math.round(drawn)} ms`);
          check(reading < drawn, "the deck was drawn before the reading state");
        });
      },
    },
    {
      // The presentation as it was opened, and its PDF handed to the browser's downloads with
      // the information bar naming the file.
      id: "web/presentation",
      async run(ctx) {
        await usingPage(await opened(ctx), async (web) => {
          // 「PDF로 내보내기」 asks for the file name; 「내보내기」 (the dialog's accent button)
          // makes the PDF.
          const download = web.page.waitForEvent("download", { timeout: 120000 });
          await web.press(chord(ctx, "export-pdf"));
          await sleep(800);
          await web.click(...(await primaryButton(web, join(ctx.evidence, "web-presentation-export.png"))));
          const file = await download;
          check(file.suggestedFilename() === `${DECK_NAME}.pdf`, `the download is named ${file.suggestedFilename()}`);
          await sleep(800);
          await web.page.mouse.move(VIEWPORT.width / 2, VIEWPORT.height - 120);
          await web.page.evaluate(SETTLED);
          const shot = await web.shot(join(ctx.evidence, "web-presentation.png"));
          await ctx.compare(ctx.rec, shot, "뷰어 웹 · 프레젠테이션", {
            shift: [0, -33],
            regions: [[0, 80, 720, 26], [252, 114, 1348, 27]],
            tolerance: 0.15,
            reason: `${TEXT_REASON}; the toolbar and the information bar naming the download: the frame draws a browser's address bar and a title row above them`,
          });
        });
      },
    },
    {
      // The show in the browser's full screen: asked for by the key that starts it, left with
      // Esc, which ends the show; the page bar is not drawn while it runs.
      id: "web/show-full-screen",
      async run(ctx) {
        await usingPage(await opened(ctx), async (web) => {
          const base = await digest(web);
          const full = () => web.page.evaluate(() => document.fullscreenElement !== null);
          await web.press(chord(ctx, "from-start"));
          await changedFrom(web, base, "「처음부터」");
          const end = Date.now() + 5000;
          while (!(await full()) && Date.now() < end) await sleep(100);
          check(await full(), "the show did not take the browser's full screen");
          const top = await colourAt(web, 4, 4);
          check(Math.max(...top) < 40, `the page bar is drawn over the show (${top.map(Math.round)})`);
          await web.shot(join(ctx.evidence, "web-show-full-screen.png"));
          await web.press("Escape");
          await backTo(web, base, "Esc out of the show");
          check(!(await full()), "the page stayed in full screen after the show");
        });
      },
    },
    {
      // A browser that refuses the page's full screen (an iPhone's Safari): the show fills the
      // page below the browser's own bars, with no page bar, and Esc ends it.
      id: "web/show-full-screen-refused",
      async run(ctx) {
        await usingPage(await opened(ctx), async (web) => {
          // The browser refuses element full screen, as Safari on a phone does.
          await web.page.evaluate(() => {
            Element.prototype.requestFullscreen = () => Promise.reject(new TypeError("full screen refused"));
            Object.defineProperty(document, "fullscreenEnabled", { value: false, configurable: true });
          });
          const base = await digest(web);
          await web.press(chord(ctx, "from-start"));
          await changedFrom(web, base, "「처음부터」");
          await sleep(1200);
          check(!(await web.page.evaluate(() => document.fullscreenElement !== null)), "the page took full screen though it was refused");
          const top = await colourAt(web, 4, 4);
          check(Math.max(...top) < 40, `the page bar is drawn over the show (${top.map(Math.round)})`);
          const shot = await web.shot(join(ctx.evidence, "web-show-no-full-screen.png"));
          await ctx.compare(ctx.rec, shot, "뷰어 웹 · 전체 화면이 없는 쇼", {
            shift: [0, -33],
            tolerance: 0.3,
            reason: `${TEXT_REASON}; the frame draws a browser's address bar and a title row above the page, and its example slide`,
          });
          await web.press("Escape");
          await backTo(web, base, "Esc out of the show");
        });
      },
    },
    {
      // The settings page of the web viewer, its sections without the desktop's, and the
      // settings read from the browser's local storage (the dark theme set there).
      id: "web/settings",
      async run(ctx) {
        await usingPage(await opened(ctx), async (web) => {
          const before = await digest(web);
          await web.press(chord(ctx, "settings"));
          await changedFrom(web, before, "「설정」");
          await web.page.mouse.move(VIEWPORT.width / 2, VIEWPORT.height - 40);
          await web.page.evaluate(SETTLED);
          const shot = await web.shot(join(ctx.evidence, "web-settings-page.png"));
          await ctx.compare(ctx.rec, shot, "뷰어 웹 · 설정", {
            regions: [[0, 40, 1600, 900]],
            tolerance: 0.12,
            reason: `${TEXT_REASON}; the page below the page bar`,
          });
        });
        // 「어둡게 모드 끄기」 stored on holds the light theme under the browser's dark scheme.
        const storage = { "SlideGlance/settings.json": JSON.stringify({ schema: 1, appearance: "light" }) };
        await usingPage(await WebPage.open(ctx, { storage, device: { colorScheme: "dark" } }), async (web) => {
          await web.page.evaluate(SETTLED);
          await sleep(500);
          const body = await colourAt(web, VIEWPORT.width / 2, VIEWPORT.height / 2);
          ctx.rec.notes.push(`with 「어둡게 모드 끄기」 stored under the dark scheme the page's middle is ${body.map(Math.round)}`);
          check(Math.min(...body) > 180, "the page did not read 「어둡게 모드 끄기」 from the browser's storage");
          const keys = await web.page.evaluate(() => Object.keys(localStorage));
          check(keys.every((k) => k.startsWith("SlideGlance/")), `the page keeps ${JSON.stringify(keys)}`);
        });
      },
    },
    {
      // The web viewer's keyboard sheet, and the keys the page claims from the browser: ⌘F and
      // ⌘1 in the normal view are the viewer's, ⌘L (the show's laser) is the browser's there.
      id: "web/keyboard",
      async run(ctx) {
        await usingPage(await opened(ctx), async (web) => {
          await sleep(300);
          check(await claimed(web, chord(ctx, "find")), "⌘F reached the browser's find");
          await web.press("Escape");
          check(await claimed(web, chord(ctx, "normal")), "⌘1 reached the browser's tabs");
          check(!(await claimed(web, chord(ctx, "laser"))), "⌘L was kept from the browser outside the show");
          const base = await digest(web);
          await web.press(chord(ctx, "shortcuts"));
          await changedFrom(web, base, "「키보드 바로 가기」");
          await web.page.mouse.move(VIEWPORT.width / 2, VIEWPORT.height - 40);
          await web.page.evaluate(SETTLED);
          const shot = await web.shot(join(ctx.evidence, "web-keyboard.png"));
          await ctx.compare(ctx.rec, shot, "뷰어 웹 · 키보드", {
            regions: [[0, 40, 1600, 900]],
            tolerance: 0.12,
            reason: `${TEXT_REASON}; the sheet below the page bar`,
          });
        });
      },
    },
    {
      // A tap on the find field gives the keyboard to the page's text input (a touch system
      // then shows its on-screen keyboard); a tap on the slide gives it back to the canvas.
      id: "web/on-screen-keyboard",
      async run(ctx) {
        await usingPage(await opened(ctx, { device: { hasTouch: true } }), async (web) => {
          const field = await findField(web);
          ctx.rec.notes.push(`find field at ${Math.round(field.x)}, ${field.y}`);
          await web.page.touchscreen.tap(field.x, field.y);
          await web.page.evaluate(SETTLED);
          check((await focused(web)) === "text", `a tap on the find field left the keyboard with ${await focused(web)}`);
          await web.page.keyboard.type("분기");
          await web.page.touchscreen.tap(VIEWPORT.width / 2, VIEWPORT.height / 2);
          await web.page.evaluate(SETTLED);
          check((await focused(web)) !== "text", "a tap on the slide left the keyboard with the text input");
        });
      },
    },
    {
      // The canvas fills what the browser shows and keeps a backing store of its CSS size times
      // the pixel ratio, through a resize and at another ratio.
      id: "web/canvas-size",
      async run(ctx) {
        const store = (web) =>
          web.page.evaluate(() => {
            const c = document.querySelector("canvas");
            const r = c.getBoundingClientRect();
            return { w: c.width, h: c.height, cw: r.width, ch: r.height, vw: innerWidth, vh: innerHeight, dpr: devicePixelRatio, pos: getComputedStyle(c).position };
          });
        const fits = (s) => s.pos === "fixed" && s.cw === s.vw && s.ch === s.vh && s.w === Math.round(s.cw * s.dpr) && s.h === Math.round(s.ch * s.dpr);
        for (const ratio of [1, 2]) {
          await usingPage(await WebPage.open(ctx, { device: { deviceScaleFactor: ratio } }), async (web) => {
            await web.page.evaluate(SETTLED);
            const first = await store(web);
            check(fits(first), `at ratio ${ratio} the canvas is ${JSON.stringify(first)}`);
            await web.page.setViewportSize({ width: 1100, height: 700 });
            const end = Date.now() + 5000;
            let resized = await store(web);
            while (!(fits(resized) && resized.vw === 1100) && Date.now() < end) {
              await sleep(100);
              resized = await store(web);
            }
            check(fits(resized) && resized.vw === 1100, `after a resize at ratio ${ratio} the canvas is ${JSON.stringify(resized)}`);
            ctx.rec.notes.push(`ratio ${ratio}: ${JSON.stringify(first)} then ${JSON.stringify(resized)}`);
          });
        }
      },
    },
    {
      // A supported browser starts the module from relative paths with no import map, its
      // features all validated; a module that cannot be fetched shows the startup failure in
      // the browser's language in place of a blank page.
      id: "web/startup",
      async run(ctx) {
        await usingPage(await WebPage.open(ctx), async (web) => {
          const maps = await web.page.locator('script[type="importmap"]').count();
          check(maps === 0, "the page reads its module through an import map");
          const valid = await web.page.evaluate(async () => {
            const bytes = await (await fetch("./slideglance-viewer-web_bg.wasm")).arrayBuffer();
            return WebAssembly.validate(bytes);
          });
          check(valid, "the browser does not validate the module");
        });
        const server = await serve(ctx.dist, ctx.fonts, { refuse: (path) => path.endsWith("_bg.wasm") });
        const context = await ctx.browser.newContext({ viewport: VIEWPORT, deviceScaleFactor: 1, locale: "ko-KR" });
        try {
          const page = await context.newPage();
          await page.goto(`http://127.0.0.1:${server.address().port}/index.html`);
          await page.locator("#startup-failure:not([hidden])").waitFor({ timeout: 60000 });
          const text = await page.locator("#startup-failure").innerText();
          ctx.rec.notes.push(`startup failure: ${text.replace(/\s+/g, " ")}`);
          check(/시작하지 못했습니다/.test(text), "the startup failure is not in the browser's language");
          check(/이유: /.test(text), "the startup failure gives no reason");
          check((await page.locator("canvas").count()) === 0, "a canvas was drawn though the module did not start");
        } finally {
          await context.close();
          await new Promise((done) => server.close(done));
        }
      },
    },
  ];
}
