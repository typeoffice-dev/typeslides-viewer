// The web viewer's scenarios: the page in headless Chrome, a presentation folder handed to its
// folder chooser, its fonts arriving, the command table from the keyboard, the show in its
// window and a shape trigger in it, the about page, and the toolbar's narrow-window stages.
// What is drawn is read from the page's pixels (eframe's web runner publishes no accessibility
// tree): a command must change them, and its inverse must give back the very pixels it left.

import { createHash } from "node:crypto";
import { networkInterfaces } from "node:os";
import { copyFileSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { webkit } from "playwright-core";
import { decodePngBytes, readPng } from "../lib/png.mjs";
import { serve } from "../lib/serve.mjs";
import { SETTLED, decodePng } from "../../web-first-paint/page.mjs";
import { DECK_NAME, check } from "../desktop/helpers.mjs";
import { mediaDecks } from "../desktop/media.mjs";
import { loadingProblems } from "./loading.mjs";
import { VIEWPORT, WebPage, usingPage } from "./page.mjs";
import { menuRow, showBar } from "../lib/show-bar.mjs";
import { pageScenarios } from "./web-page.mjs";

export const TEXT_REASON =
  "the mockup is HTML in Chrome's text renderer and the page draws Selawik and Noto Sans CJK in egui: glyph shapes and word widths differ";

/// The status bar's 「노트」 and 「메모」 at the page's 1600 × 1000, in page points.
const STATUS_NOTES = { x: 1172, y: 987 };
const STATUS_COMMENTS = { x: 1235, y: 987 };
/// The status bar's 「애니메이션」, which stands on a slide that has animations: the quarterly
/// deck's sixth slide (its motion slide), the place measured with the frame tests' harness as
/// the others are.
const STATUS_ANIMATIONS = { x: 1222, y: 987 };

/// A digest of the page's pixels.
export async function digest(web) {
  const shot = await web.page.screenshot();
  return createHash("sha256").update(shot).digest("hex");
}

/// Waits until the pixels differ from `before` and stop changing; returns their digest.
export async function changedFrom(web, before, what, ms = 15000) {
  const end = Date.now() + ms;
  let last = null;
  while (Date.now() < end) {
    const now = await digest(web);
    if (now !== before && now === last) return now;
    last = now;
    await sleep(150);
  }
  throw new Error(`the page did not change after ${what}`);
}

/// Waits until the pixels have stood still for `ms`, and returns their digest: the show's bars
/// hide after three seconds of the pointer at rest, so a picture taken before they went is not
/// the picture the show comes back to.
export async function stillFor(web, ms, what, limit = 30000) {
  const end = Date.now() + limit;
  let since = Date.now();
  let last = await digest(web);
  while (Date.now() < end) {
    await sleep(150);
    const now = await digest(web);
    if (now !== last) {
      last = now;
      since = Date.now();
    } else if (Date.now() - since >= ms) {
      return now;
    }
  }
  throw new Error(`the page did not stand still for ${ms} ms ${what}`);
}

/// Waits until the pixels are `want` again.
export async function backTo(web, want, what, ms = 15000) {
  const end = Date.now() + ms;
  while (Date.now() < end) {
    if ((await digest(web)) === want) return;
    await sleep(150);
  }
  // What the page showed instead goes to the evidence folder, beside the picture it should show.
  if (web.evidence) {
    const at = join(web.evidence, `back-to-${what.replace(/[^\p{L}\p{N}]+/gu, "-").slice(0, 40)}`);
    await web.shot(`${at}-got.png`).catch(() => undefined);
  }
  throw new Error(`the page did not come back to its pixels after ${what}`);
}

/// The share of the pixels in `rect` (points: x, y, width, height) of the shot `shot` that are
/// ink: dark enough to be text, not the page, a slide's fill or a bar.
function inkShare(shot, [x, y, w, h]) {
  const { image, scale } = shot;
  let ink = 0;
  let all = 0;
  for (let py = y * scale; py < (y + h) * scale; py += scale) {
    for (let px = x * scale; px < (x + w) * scale; px += scale) {
      const i = (py * image.width + px) * 4;
      const lum = 0.2126 * image.data[i] + 0.7152 * image.data[i + 1] + 0.0722 * image.data[i + 2];
      if (lum < 110) ink += 1;
      all += 1;
    }
  }
  return ink / all;
}

/// How many rows of the band `[y, y + h)` points of the shot hold the error bar's fill
/// (`MESSAGE_ERROR.fill`, #FDECEA) across at least half the page's width.
function errorBarRows(shot, y, h) {
  const { image, scale } = shot;
  let rows = 0;
  for (let py = y * scale; py < (y + h) * scale; py += scale) {
    let fill = 0;
    for (let px = 0; px < image.width; px += 4 * scale) {
      const i = (py * image.width + px) * 4;
      const [r, g, b] = [image.data[i], image.data[i + 1], image.data[i + 2]];
      if (Math.abs(r - 0xfd) <= 3 && Math.abs(g - 0xec) <= 3 && Math.abs(b - 0xea) <= 3) fill += 1;
    }
    if (fill * 4 * scale >= image.width / 2) rows += 1;
  }
  return rows;
}

/// How many rows of the band `[y, y + h)` points of a screenshot `png` (a PNG buffer at one
/// device pixel a point) hold the warning bar's fill (`MESSAGE_WARNING.fill`, #FFF7E0) across at
/// least half its width.
function warningBarRows(png, y, h) {
  const image = decodePngBytes(png);
  let rows = 0;
  for (let py = y; py < y + h; py++) {
    let fill = 0;
    for (let px = 0; px < image.width; px += 4) {
      const i = (py * image.width + px) * 4;
      const [r, g, b] = [image.data[i], image.data[i + 1], image.data[i + 2]];
      if (Math.abs(r - 0xff) <= 3 && Math.abs(g - 0xf7) <= 3 && Math.abs(b - 0xe0) <= 3) fill += 1;
    }
    if (fill * 4 >= image.width / 2) rows += 1;
  }
  return rows;
}

/// An IPv4 address of this machine other than loopback: a page served there over plain HTTP
/// is not a secure context.
function outwardAddress() {
  for (const list of Object.values(networkInterfaces())) {
    for (const a of list ?? []) {
      if (a.family === "IPv4" && !a.internal) return a.address;
    }
  }
  return null;
}

/// The slide area of the page at `VIEWPORT`: right of the slide list, below the page bar and
/// the toolbar, above the status bar.
const SLIDE_AREA = [260, 130, VIEWPORT.width - 270, VIEWPORT.height - 170];

/// Where the quarterly deck's first slide sets its title at `VIEWPORT`, and the band across
/// the slide area's middle where the slide area's notice stands.
const TITLE_BAND = [300, 180, 1000, 70];
const CARD_BAND = [600, 420, 700, 140];
/// Inside the slide list's first preview at `VIEWPORT`.
const FIRST_TILE = [40, 100, 170, 80];

/// The share of the pixels in `rect` (points) of the shot that are `colour`, within 2.
function colourShare(shot, [x, y, w, h], [r, g, b]) {
  const { image, scale } = shot;
  let hit = 0;
  let all = 0;
  for (let py = y * scale; py < (y + h) * scale; py += scale) {
    for (let px = x * scale; px < (x + w) * scale; px += scale) {
      const i = (py * image.width + px) * 4;
      if (Math.abs(image.data[i] - r) <= 2 && Math.abs(image.data[i + 1] - g) <= 2 && Math.abs(image.data[i + 2] - b) <= 2) hit += 1;
      all += 1;
    }
  }
  return hit / all;
}

/// The quarterly deck copied with a line of its second slide in Noto Sans JP: only that slide
/// needs the Japanese Gothic group, which the page fetches on confirmation.
export function japaneseDeck(ctx) {
  const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
  const results = join(deck, "slides", "results.tsx");
  const text = readFileSync(results, "utf8");
  const line = "<P level={1}>신규 고객 수 증가</P>";
  check(text.includes(line), "the quarterly deck's results slide changed");
  writeFileSync(
    results,
    text.replace(
      line,
      '<P level={1}><R font={{ latin: "Noto Sans JP", ea: "Noto Sans JP" }} lang="ja-JP">新規顧客数の増加</R></P>',
    ),
  );
  return deck;
}

/// The information bar's band in the shot: the rows from the page bar down that hold its fill
/// (`MESSAGE_INFO.fill`, #EEF4FD) across the slide area, as { top, bottom } in points, or null.
export function infoBar(shot) {
  const { image, scale } = shot;
  let top = null;
  let bottom = null;
  for (let y = 40; y < 220; y++) {
    let fill = 0;
    for (let x = 300; x < 1500; x += 6) {
      const i = (y * scale * image.width + x * scale) * 4;
      const [r, g, b] = [image.data[i], image.data[i + 1], image.data[i + 2]];
      if (Math.abs(r - 0xee) <= 3 && Math.abs(g - 0xf4) <= 3 && Math.abs(b - 0xfd) <= 3) fill += 1;
    }
    if (fill >= 100) {
      top ??= y;
      bottom = y;
    }
  }
  return top === null ? null : { top, bottom };
}

/// The centre of the accent-filled button (`ACCENT`, #B04024) nearest the right end of the bar
/// `bar` in the shot, in points, or null.
export function accentButton(shot, bar) {
  const { image, scale } = shot;
  const y = Math.round((bar.top + bar.bottom) / 2);
  let right = null;
  let left = null;
  for (let x = VIEWPORT.width - 1; x > 300; x--) {
    const i = (y * scale * image.width + x * scale) * 4;
    const [r, g, b] = [image.data[i], image.data[i + 1], image.data[i + 2]];
    const accent = Math.abs(r - 0xb0) <= 6 && Math.abs(g - 0x40) <= 6 && Math.abs(b - 0x24) <= 6;
    if (accent) {
      right ??= x;
      left = x;
    } else if (right !== null && right - x > 4) {
      break;
    }
  }
  return right === null ? null : { x: (left + right) / 2, y };
}

/// The presentation folder `deck` (the quarterly deck unless named) opened in a fresh page, its
/// faces settled; the pointer parked where it hovers nothing.
export async function opened(ctx, { deck: from = ctx.decks.quarterly, ...options } = {}) {
  const web = await WebPage.open(ctx, options);
  try {
    const deck = ctx.copy(from, DECK_NAME);
    await web.pickFolder(deck);
    await web.waitMark("typeslides-faces-settled");
    await web.page.mouse.move(VIEWPORT.width / 2, VIEWPORT.height - 120);
    await sleep(500);
    await quiet(web);
    return web;
  } catch (e) {
    // The caller never receives the page, so its server and context are closed here: a
    // listening server left behind keeps the run's process, and the desktop lock it holds, alive.
    await web.close();
    throw e;
  }
}

/// Waits until the page's pixels have not changed for `quietMs`. A picture a deck holds is decoded
/// after the faces have settled, and its slide's preview takes it a few seconds later, so a
/// scenario that holds the page to its own pixels starts from the page the picture has landed in.
export async function quiet(web, quietMs = 4000, ms = 40000) {
  const end = Date.now() + ms;
  let last = await digest(web);
  let since = Date.now();
  while (Date.now() < end) {
    await sleep(250);
    const now = await digest(web);
    if (now !== last) {
      last = now;
      since = Date.now();
    } else if (Date.now() - since >= quietMs) {
      return;
    }
  }
  throw new Error(`the page's pixels did not stop changing within ${ms} ms`);
}

/// Playwright's name for a key of the command table.
const KEYS = {
  Num1: "1", Num2: "2", Num4: "4", Num5: "5", Comma: ",", Slash: "/", Minus: "-", Plus: "=",
  Enter: "Enter", Escape: "Escape", Space: " ", Backspace: "Backspace",
  ArrowLeft: "ArrowLeft", ArrowRight: "ArrowRight", ArrowDown: "ArrowDown", ArrowUp: "ArrowUp",
  Home: "Home", End: "End", PageUp: "PageUp", PageDown: "PageDown",
};

/// The first key chord of command `id` in Playwright notation (⌘ is Meta: the page runs on
/// macOS, where egui reads ⌘ as the command key).
export function chord(ctx, id, index = 0) {
  const row = ctx.commands.commands.find((c) => c.id === id);
  const c = row.inputs.filter((i) => typeof i === "object")[index];
  const key = KEYS[c.key] ?? c.key;
  return [c.command && "Meta", c.alt && "Alt", c.shift && "Shift", key].filter(Boolean).join("+");
}

/// The vertical offset, in points, of the page's drawing of the viewer against the desktop
/// window's: the page bar's height less the title bar's. Found from the toolbar row: the shift
/// that best lines the two images' rows up.
function rowOffset(web, desktop, scale) {
  const profile = (img) => {
    const rows = [];
    for (let y = 0; y < img.height; y += scale) {
      let s = 0;
      for (let x = 0; x < Math.min(img.width, 900 * scale); x += 4 * scale) {
        const i = (y * img.width + x) * 4;
        s += img.data[i] + img.data[i + 1] + img.data[i + 2];
      }
      rows.push(s);
    }
    return rows;
  };
  const a = profile(web);
  const b = profile(desktop);
  let best = [Infinity, 0];
  for (let dy = -60; dy <= 60; dy++) {
    let e = 0;
    let n = 0;
    for (let y = 33; y < 120; y++) {
      if (y + dy < 0 || y + dy >= a.length) continue;
      e += Math.abs(a[y + dy] - b[y]);
      n++;
    }
    if (n && e / n < best[0]) best = [e / n, dy];
  }
  return best[1];
}

/// The domains the page marked as the ones it fetches fonts from (`typeslides-fonts-from:<domain>`).
async function fontsFrom(web) {
  return Object.keys(await web.marks())
    .filter((name) => name.startsWith("typeslides-fonts-from:"))
    .map((name) => name.slice("typeslides-fonts-from:".length));
}

/// Checks that the page says it fetches its fonts from its own server, by the domain alone.
export async function fontsFromThePage(web, what) {
  const from = await fontsFrom(web);
  if (from.length !== 1 || from[0] !== "127.0.0.1") {
    throw new Error(`${what}: the page names ${JSON.stringify(from)} as where fonts come from, not 127.0.0.1`);
  }
  const at = Object.keys(await web.marks())
    .filter((name) => name.startsWith("typeslides-fonts-at:"))
    .map((name) => name.slice("typeslides-fonts-at:".length));
  if (at.length !== 1 || !/^http:\/\/127\.0\.0\.1:\d+\/fonts\/$/.test(at[0])) {
    throw new Error(`${what}: the page gives ${JSON.stringify(at)} as the address fonts come from`);
  }
}

export function webScenarios() {
  return [
    ...pageScenarios(),
    {
      id: "web/loading",
      async run(ctx) {
        // The page before the viewer's first frame: the module sent slowly, as it is, compressed
        // and compressed with no size known; light and dark (loading.mjs).
        const problems = await loadingProblems({ browser: ctx.browser, dist: ctx.dist, fonts: ctx.fonts });
        if (problems.length) throw new Error(problems.join(" | "));
      },
    },
    {
      id: "web/fonts-arrive",
      async run(ctx) {
        await usingPage(await WebPage.open(ctx), async (web) => {
          const before = web.fontRequests.length;
          ctx.rec.notes.push(`${before} font files fetched before a presentation was picked`);
          const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
          const picked = Date.now();
          await web.pickFolder(deck);
          const drawn = await web.waitMark("typeslides-deck-drawn");
          const drawnShot = await web.shot(join(ctx.evidence, "web-drawn.png"));
          const settled = await web.waitMark("typeslides-faces-settled");
          const settledShot = await web.shot(join(ctx.evidence, "web-settled.png"));
          const after = web.fontRequests.length - before;
          ctx.rec.notes.push(
            `deck drawn at ${Math.round(drawn)} ms, faces settled at ${Math.round(settled)} ms (picked ${Date.now() - picked} ms before this line); ${after} font files fetched for the deck`,
          );
          if (!(settled >= drawn)) throw new Error("the faces settled before the deck was first drawn");
          if (after === 0) throw new Error("the deck's faces were never fetched");
          // The slide's text is drawn once its faces arrived: ink where the text stands.
          const ink = inkShare(settledShot, SLIDE_AREA);
          ctx.rec.notes.push(`ink on the slide once its faces settled ${ink.toFixed(4)}`);
          if (ink < 0.003) throw new Error("the slide's text is not drawn once its faces settled");
          const same = createHash("sha256").update(drawnShot.image.data).digest("hex") === createHash("sha256").update(settledShot.image.data).digest("hex");
          ctx.rec.notes.push(same ? "the first drawing already had every face" : "the slides were drawn again when their faces arrived");
          if (web.errors.length || web.failed.length) {
            throw new Error(`the page reported: ${[...web.errors, ...web.failed].join(" | ")}`);
          }
        });
      },
    },
    {
      id: "web/fonts-absent",
      async run(ctx) {
        // The host serves no fonts/ folder: the page says so in an error bar with 「다시 시도」
        // before anything is opened and the empty page says the presentation cannot be drawn;
        // the bar stays once a presentation is opened, and the UI's spaces are no boxes.
        const refuse = (path) => path.startsWith("/fonts/");
        await usingPage(await WebPage.open(ctx, { refuse }), async (web) => {
          // The loading display lands its slabs one after another before it reveals the app.
          await web.page.locator("#loading").waitFor({ state: "hidden", timeout: 60000 });
          await sleep(1000);
          await fontsFromThePage(web, "the error bar of the app fonts");
          const empty = await web.shot(join(ctx.evidence, "web-fonts-absent.png"));
          if (errorBarRows(empty, 40, 120) < 20) throw new Error("no error bar says the app fonts could not be fetched");
          await ctx.compare(ctx.rec, empty, "뷰어 웹 · 글꼴을 받지 못함", {
            shift: [0, -33],
            regions: [[0, 0, VIEWPORT.width, 150]],
            tolerance: 0.2,
            reason: `${TEXT_REASON}; the bars above the page only: the frame draws a browser's address bar and title row above the page, and its example slide`,
          });
          const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
          await web.pickFolder(deck);
          await web.waitMark("typeslides-deck-drawn");
          await sleep(500);
          const open = await web.shot(join(ctx.evidence, "web-fonts-absent-open.png"));
          if (errorBarRows(open, 40, 160) < 20) throw new Error("the fonts error bar went when a presentation was opened");
          const others = web.failed.filter((f) => !f.startsWith("503 /fonts/"));
          if (others.length) throw new Error(`the page reported: ${others.join(" | ")}`);
        });
      },
    },
    {
      id: "web/fonts-slow",
      async run(ctx) {
        // The CJK faces arrive late: until they do, the slides whose Hangul waits for them are
        // not drawn in another face (no `.notdef` boxes where the title stands; the slide area
        // says the fonts are being fetched), and once they arrive the title is drawn.
        const slow = (path) => path.startsWith("/fonts/") && /NotoSansCJK/.test(path);
        await usingPage(await WebPage.open(ctx, { slow, delay: 12000 }), async (web) => {
          const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
          await web.pickFolder(deck);
          await web.waitMark("typeslides-deck-drawn");
          await sleep(800);
          const waiting = await web.shot(join(ctx.evidence, "web-fonts-waiting.png"));
          const before = inkShare(waiting, TITLE_BAND);
          const card = inkShare(waiting, CARD_BAND);
          const stripes = colourShare(waiting, FIRST_TILE, [0xe9, 0xe9, 0xe9]);
          await web.waitMark("typeslides-faces-settled", 180000);
          await sleep(800);
          const drawn = await web.shot(join(ctx.evidence, "web-fonts-arrived.png"));
          const after = inkShare(drawn, TITLE_BAND);
          ctx.rec.notes.push(`title ink while awaited ${before.toFixed(4)}, card ink ${card.toFixed(4)}, title ink once arrived ${after.toFixed(4)}, striped preview ${stripes.toFixed(3)}`);
          if (before > 0.002) throw new Error("the title is drawn in another face (boxes) while its fonts are fetched");
          if (card < 0.001) throw new Error("the slide area does not say its fonts are being fetched");
          if (stripes < 0.2) throw new Error(`the first preview is not striped while it waits (${stripes.toFixed(3)})`);
          if (after < 0.01) throw new Error("the title is not drawn once its fonts arrived");
        });
      },
    },
    {
      id: "web/slow-origin",
      async run(ctx) {
        // WebKit runs the page's WebAssembly without its compiler where the page is not a secure
        // context: served over plain HTTP from an outward address the page warns at once; from
        // 127.0.0.1, a secure context, it does not.
        const address = outwardAddress();
        if (!address) throw new Error("this machine has no outward IPv4 address to serve the page at");
        const browser = await webkit.launch();
        try {
          const rows = {};
          for (const host of [address, "127.0.0.1"]) {
            const server = await serve(ctx.dist, ctx.fonts, { host });
            const page = await browser.newPage({ viewport: VIEWPORT, deviceScaleFactor: 1, locale: "ko-KR" });
            try {
              await page.goto(`http://${host}:${server.address().port}/index.html`);
              await page.locator("canvas").waitFor();
              await page.waitForFunction(() => document.getElementById("loading")?.hidden ?? true, null, { timeout: 120000 });
              await sleep(1500);
              const png = await page.screenshot();
              if (host === address) {
                const file = join(ctx.evidence, "web-slow-origin.png");
                writeFileSync(file, png);
                const image = decodePngBytes(png, file);
                await ctx.compare(ctx.rec, { image, scale: image.width / VIEWPORT.width, file }, "뷰어 웹 · 느리게 실행하는 주소", {
            shift: [0, 2],
            regions: [[260, 80, 1340, 32]],
            tolerance: 0.2,
            reason: `${TEXT_REASON}; the warning bar only, from the slide list's edge: the frame draws no toolbar and no list under its page bar`,
          });
              }
              rows[host === address ? "outward" : "loopback"] = {
                secure: await page.evaluate(() => window.isSecureContext),
                bar: warningBarRows(png, 40, 120),
              };
            } finally {
              await page.close();
              server.close();
            }
          }
          ctx.rec.notes.push(`WebKit at ${JSON.stringify(rows)}`);
          if (rows.outward.secure) throw new Error(`the page at ${address} is a secure context; the check needs one that is not`);
          if (rows.outward.bar < 20) throw new Error("no warning bar where WebKit runs the viewer slowly");
          if (rows.loopback.bar > 0) throw new Error("a warning bar on 127.0.0.1, where WebKit runs the viewer at full speed");
        } finally {
          await browser.close();
        }
      },
    },
    {
      id: "web/build-progress",
      async run(ctx) {
        // The feature deck's first build runs between the page's frames: the status line's
        // step and count change while it runs, and the frames keep coming. The evaluation is
        // one step; its frame is the longest and is noted, not bounded.
        await usingPage(await WebPage.open(ctx), async (web) => {
          const status = { x: 0, y: VIEWPORT.height - 24, width: 640, height: 24 };
          await web.page.evaluate(() => {
            window.__frames = [];
            const tick = (t) => {
              window.__frames.push(t);
              requestAnimationFrame(tick);
            };
            requestAnimationFrame(tick);
          });
          await web.pickFolder(ctx.copy(ctx.decks.featureFolder, "feature-deck"));
          const picked = await web.page.evaluate(() => performance.now());
          const seen = new Set();
          const end = Date.now() + 180000;
          let drawn = null;
          while (Date.now() < end) {
            const shot = await web.page.screenshot({ clip: status });
            seen.add(createHash("sha256").update(shot).digest("hex"));
            drawn = (await web.marks())["typeslides-deck-drawn"];
            if (drawn !== undefined) break;
            await sleep(50);
          }
          if (drawn === undefined) throw new Error("the feature deck was not drawn within 180 s");
          const frames = await web.page.evaluate(
            ([from, to]) => window.__frames.filter((t) => t >= from && t <= to),
            [picked, drawn],
          );
          const gaps = frames.slice(1).map((t, i) => t - frames[i]).sort((a, b) => a - b);
          const median = gaps[Math.floor(gaps.length / 2)] ?? Infinity;
          const longest = gaps[gaps.length - 1] ?? Infinity;
          ctx.rec.notes.push(
            `the build took ${(drawn - picked).toFixed(0)} ms over ${frames.length} frames: median frame ${median.toFixed(1)} ms, longest ${longest.toFixed(0)} ms; the status line showed ${seen.size} different images`,
          );
          if (seen.size < 3) throw new Error(`the status line showed ${seen.size} images while the deck built`);
          if (frames.length < 10 || median > 50) {
            throw new Error(`the page drew ${frames.length} frames, median ${median.toFixed(1)} ms, while the deck built`);
          }
          if (web.errors.length) throw new Error(`the page reported ${web.errors.join("; ")}`);
        });
      },
    },
    {
      id: "web/fonts-confirm",
      async run(ctx) {
        // A presentation that needs the Japanese Gothic group: the page asks in the bar and
        // fetches no file of the group until 「받기」, then fetches its two files beside the
        // page and draws the slide (viewer.md 「글꼴」, 「웹」 기본 글꼴과 한국어 고딕 밖의 묶음).
        await usingPage(await WebPage.open(ctx), async (web) => {
          const deck = japaneseDeck(ctx);
          await web.pickFolder(deck);
          await web.waitMark("typeslides-faces-settled");
          await web.press("ArrowDown");
          const asked = () => web.fontRequests.filter((r) => r.path.includes("NotoSansCJKjp")).map((r) => r.path);
          let shot = null;
          for (let i = 0; i < 100 && !(shot && infoBar(shot)); i++) {
            await sleep(200);
            shot = await web.shot(join(ctx.evidence, "web-fonts-confirm.png"));
          }
          const bar = shot && infoBar(shot);
          check(bar, "no confirmation bar");
          await fontsFromThePage(web, "the confirmation bar");
          await sleep(2000);
          check(asked().length === 0, `files of the group were fetched unasked: ${asked().join(", ")}`);
          // The bar is compared with the frame on the desktop (desktop/fonts-fetch), whose
          // window is the frame's; the page lays it out wider.
          // 「받기」 is the bar's primary button: its accent fill, nearest the bar's right end.
          const button = accentButton(shot, bar);
          check(button, "the bar shows no 「받기」");
          await web.click(button.x, button.y);
          const end = Date.now() + 120000;
          while (Date.now() < end && (asked().length < 2 || infoBar(await web.shot(join(ctx.evidence, "web-fonts-fetched.png"))))) {
            await sleep(300);
          }
          const files = [...new Set(asked())].sort();
          check(files.length === 2, `the page fetched ${files.join(", ")}`);
          ctx.rec.notes.push(`fetched on confirmation: ${files.join(", ")}`);
          check(!infoBar(await web.shot(join(ctx.evidence, "web-fonts-fetched.png"))), "the bar stays once the group arrived");
        });
      },
    },
    {
      id: "web/fonts-loading",
      async run(ctx) {
        // The app's own faces arrive slowly: the page bar says it fetches them, with how many
        // of their files arrived (viewer.md 「웹」 앱 글꼴 받는 중).
        await usingPage(await WebPage.open(ctx, { slow: (path) => path.startsWith("/fonts/"), delay: 6000 }), async (web) => {
          await web.page.evaluate(SETTLED);
          await fontsFromThePage(web, "the bar while the app fonts download");
          const shot = await web.shot(join(ctx.evidence, "web-fonts-loading.png"));
          check(web.fontRequests.length >= 1, "the page fetched no app font");
          await ctx.compare(ctx.rec, shot, "뷰어 웹 · 글꼴 받는 중", {
            regions: [[0, 0, 700, 40]],
            tolerance: 0.15,
            reason: `${TEXT_REASON}; the page bar only, whose count is this fetch's`,
          });
        });
      },
    },
    {
      id: "web/fonts-refused",
      async run(ctx) {
        // The host cannot hand out one of the CJK faces the page asks for: the page keeps drawing
        // with the faces it has and settles; the file is reported, nothing throws.
        let refused = null;
        const refuse = (path) => {
          if (path.startsWith("/fonts/") && /NotoSansCJK/.test(path) && !refused) {
            refused = path;
          }
          return path === refused;
        };
        await usingPage(await WebPage.open(ctx, { refuse }), async (web) => {
          const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
          await web.pickFolder(deck);
          await web.waitMark("typeslides-faces-settled");
          if (!refused) throw new Error("the page asked for no CJK face to refuse");
          ctx.rec.notes.push(`refused ${refused}`);
          await sleep(500);
          const shot = await web.shot(join(ctx.evidence, "web-font-refused.png"));
          if (errorBarRows(shot, 40, 160) < 20) throw new Error("no error bar names the font file that could not be fetched");
          await ctx.compare(ctx.rec, shot, "뷰어 웹 · 앱 글꼴 일부를 받지 못함", {
            shift: [0, -33],
            regions: [[0, 0, VIEWPORT.width, 150]],
            tolerance: 0.2,
            reason: `${TEXT_REASON}; the bars above the page only: the frame draws a browser's address bar and title row above the page, and its example slide`,
          });
          const others = web.failed.filter((f) => f !== `503 ${refused}`);
          if (web.errors.length || others.length) {
            throw new Error(`the page reported: ${[...web.errors, ...others].join(" | ")}`);
          }
        });
      },
    },
    {
      id: "web/open-folder",
      async run(ctx) {
        await usingPage(await WebPage.open(ctx), async (web) => {
          const first = ctx.copy(ctx.decks.quarterly, DECK_NAME);
          await web.pickFolder(first);
          await web.waitMark("typeslides-faces-settled");
          const one = await digest(web);
          // 「열기」 from the keyboard opens the chooser again; another folder replaces the deck.
          const other = ctx.copy(ctx.decks.featureFolder, "feature-deck");
          await web.pickFolder(other, () => web.press(chord(ctx, "open")));
          await changedFrom(web, one, "the second folder", 120000);
        });
      },
    },
    {
      id: "web/commands",
      async run(ctx) {
        await usingPage(await opened(ctx), async (web) => {
          const base = await digest(web);
          // A command and the one that undoes it, from the keyboard.
          const pairs = [
            ["sorter", "normal"],
            ["reading", "end-show"],
            ["zoom-in", "zoom-fit"],
            ["zoom-out", "zoom-fit"],
            ["next-slide", "previous-slide"],
            ["last-slide", "first-slide"],
            ["shortcuts", "end-show"],
          ];
          for (const [doIt, undo] of pairs) {
            const keys = chord(ctx, doIt);
            await web.press(keys);
            await changedFrom(web, base, `${doIt} (${keys})`);
            const back = undo === "end-show" ? "Escape" : chord(ctx, undo);
            await web.press(back);
            await backTo(web, base, `${undo} (${back}) after ${doIt}`);
          }
          // PageDown and PageUp, the other keys of the next and previous slide.
          await web.press(chord(ctx, "next-slide", 1));
          await changedFrom(web, base, "Page Down");
          await web.press(chord(ctx, "previous-slide", 1));
          await backTo(web, base, "Page Up");
          // Find: the field, a search, the next and the previous hit.
          await web.press(chord(ctx, "find"));
          await web.page.keyboard.type("분기");
          await web.press("Enter");
          const found = await changedFrom(web, base, "a search for 「분기」");
          await web.press(chord(ctx, "next-result"));
          await changedFrom(web, found, "the next hit");
          await web.press(chord(ctx, "previous-result"));
          await backTo(web, found, "the previous hit");
          // The PDF is handed to the browser as a download: 「PDF로 내보내기」 asks for the file
          // name, and 「내보내기」 (the dialog's accent button) makes it.
          const download = web.page.waitForEvent("download", { timeout: 120000 });
          await web.press(chord(ctx, "export-pdf"));
          await sleep(800);
          await web.click(...(await primaryButton(web, join(ctx.evidence, "web-export-dialog.png"))));
          const file = await download;
          const path = join(ctx.folder("download"), file.suggestedFilename());
          await file.saveAs(path);
          if (readFileSync(path).subarray(0, 5).toString() !== "%PDF-") throw new Error("the download is not a PDF");
          ctx.rec.notes.push(`downloaded ${file.suggestedFilename()}`);
          // Settings over the view.
          const now = await digest(web);
          await web.press(chord(ctx, "settings"));
          await changedFrom(web, now, "settings (⌘,)");
          const stored = await web.page.evaluate(() => Object.keys(localStorage));
          ctx.rec.notes.push(`local storage keys: ${JSON.stringify(stored)}`);
        });
      },
    },
    {
      id: "web/print",
      async run(ctx) {
        // 「인쇄」: the dialog, and its accent button prints the pages in a frame of the page, or
        // saves them where the browser shows no PDF inside one. A page of its own, since a
        // browser's print window holds the page it stands over.
        await usingPage(await opened(ctx), async (web) => {
          const base = await digest(web);
          const saved = web.page.waitForEvent("download", { timeout: 120000 }).then((d) => `saved ${d.suggestedFilename()}`, () => null);
          const framed = web.page.waitForSelector("iframe[src^='blob:']", { state: "attached", timeout: 120000 }).then(() => "printed in a frame", () => null);
          await web.press(chord(ctx, "print"));
          await changedFrom(web, base, "the print dialog");
          await sleep(800);
          await web.click(...(await primaryButton(web, join(ctx.evidence, "web-print-dialog.png"))));
          const printed = await Promise.race([saved, framed]);
          if (!printed) throw new Error("the page neither printed nor saved the document");
          ctx.rec.notes.push(printed);
        });
      },
    },
    {
      id: "web/panes",
      async run(ctx) {
        // eframe's web runner publishes no accessibility tree: 「노트」 and 「메모」 are pressed where
        // the status bar draws them at the page's 1600 × 1000 (the right group's place, measured
        // with the frame tests' harness over the quarterly deck), and what they do is read from
        // the page's pixels.
        await usingPage(await opened(ctx), async (web) => {
          const park = () => web.page.mouse.move(VIEWPORT.width / 2, VIEWPORT.height - 120);
          const press = async ({ x, y }) => {
            await web.click(x, y);
            await park();
          };
          const base = await digest(web);
          await press(STATUS_NOTES);
          await changedFrom(web, base, "「노트」 folding the notes pane");
          await press(STATUS_NOTES);
          await backTo(web, base, "「노트」 opening the notes pane again");
          await press(STATUS_COMMENTS);
          const open = await changedFrom(web, base, "「메모」 opening the comments pane");
          await web.shot(join(ctx.evidence, "web-comments.png"));
          await press(STATUS_COMMENTS);
          await backTo(web, base, "「메모」 closing the comments pane");
          ctx.rec.notes.push(`comments pane drawn (${open.slice(0, 8)})`);
        });
      },
    },
    {
      id: "web/animations",
      async run(ctx) {
        // The animation display of the normal view: 「애니메이션」 stands in the status bar on the
        // quarterly deck's motion slide and turns on the order tags over the slide and the
        // animation pane at its right; the page publishes no accessibility tree, so what it draws
        // is read from the page's pixels.
        await usingPage(await opened(ctx), async (web) => {
          for (let n = 1; n < 6; n++) await web.press("ArrowDown");
          await quiet(web, 1500);
          const base = await digest(web);
          await web.click(STATUS_ANIMATIONS.x, STATUS_ANIMATIONS.y);
          await web.page.mouse.move(VIEWPORT.width / 2, VIEWPORT.height - 120);
          const open = await changedFrom(web, base, "「애니메이션」 opening the animation pane");
          await web.shot(join(ctx.evidence, "web-animations.png"));
          await web.click(STATUS_ANIMATIONS.x, STATUS_ANIMATIONS.y);
          await web.page.mouse.move(VIEWPORT.width / 2, VIEWPORT.height - 120);
          await backTo(web, base, "「애니메이션」 closing the animation pane");
          ctx.rec.notes.push(`animation pane drawn (${open.slice(0, 8)})`);
        });
      },
    },
    {
      id: "web/show",
      async run(ctx) {
        await usingPage(await opened(ctx), async (web) => {
          const base = await digest(web);
          for (const id of ["from-start", "from-current"]) {
            await web.press(chord(ctx, id));
            const shown = await changedFrom(web, base, id);
            // The page takes the screen through the Fullscreen API only from V22 (eframe 0.37's
            // web runner leaves the viewport's fullscreen command undone): recorded, not held.
            const full = await web.page.evaluate(() => document.fullscreenElement !== null);
            ctx.rec.notes.push(`${id}: the page is ${full ? "" : "not "}in fullscreen`);
            await web.press(chord(ctx, "next"));
            const next = await changedFrom(web, shown, "the next step of the show");
            await web.press(chord(ctx, "previous"));
            await changedFrom(web, next, "the previous step of the show");
            await web.press(chord(ctx, "end-show"));
            await backTo(web, base, `Esc after ${id}`);
          }
        });
      },
    },
    {
      // The show's tools on the page (viewer.md 「보기」 슬라이드 쇼, 「펜」): the number then
      // Return, the grid (G), the black and white screens (B, W), the pen (⌘P) drawing and E
      // clearing, the laser (⌘L), 「펜 끄기」 (⌘A), and from the show tools bar the pen menu's
      // highlighter and eraser, slide zoom and the 「기타 슬라이드 쇼 옵션」 menu. The page
      // publishes no tree, so the bar's buttons are pressed where it draws them (lib/show-bar.mjs).
      id: "web/show-tools",
      async run(ctx) {
        await usingPage(await opened(ctx), async (web) => {
          const mouse = web.page.mouse;
          const layout = showBar(VIEWPORT);
          const bar = (i) => layout.button(i);
          const press = async (i) => {
            await mouse.move(VIEWPORT.width / 2 + 3, VIEWPORT.height / 2);
            await mouse.move(VIEWPORT.width / 2, VIEWPORT.height / 2);
            await sleep(200);
            await mouse.click(bar(i).x, bar(i).y);
          };
          /// The dark menu open above the bar's button `i`: its top edge, found by its #2B2B2B
          /// fill going up from just above the bar in the button's column.
          const menuTop = async (i) => {
            const shot = decodePng(await web.page.screenshot());
            const x = Math.round(bar(i).x + 30);
            const fill = (y) => {
              const j = (y * shot.width + x) * 4;
              const p = shot.pixels;
              return Math.abs(p[j] - 0x2b) < 4 && Math.abs(p[j + 1] - 0x2b) < 4 && Math.abs(p[j + 2] - 0x2b) < 4;
            };
            // A menu's bottom stands within a few points of the bar; the slide's own dark pixels
            // further up are not looked at.
            let y = Math.round(bar(i).y - 30);
            const lowest = y - 60;
            while (y > lowest && !fill(y)) y--;
            if (y === lowest) throw new Error("no menu over the page");
            while (y > 0 && (fill(y - 1) || fill(y - 2) || fill(y - 3))) y--;
            return { x: x - 30, y };
          };
          const row = async (button, i) => {
            const top = await menuTop(button);
            const at = menuRow(top.x, top.y, i);
            await mouse.click(at.x, at.y);
          };
          await web.press(chord(ctx, "from-start"));
          await changedFrom(web, await digest(web), "「처음부터」");
          const slide1 = await stillFor(web, 4000, "after 「처음부터」");
          await web.press("3");
          await web.press("Enter");
          const slide3 = await changedFrom(web, slide1, "3 then Return");
          await web.press("1");
          await web.press("Enter");
          await backTo(web, slide1, "1 then Return");
          await web.press(chord(ctx, "black-screen"));
          await changedFrom(web, slide1, "B");
          await web.press("ArrowRight");
          await backTo(web, slide1, "→ over the black screen");
          await web.press(chord(ctx, "white-screen"));
          await changedFrom(web, slide1, "W");
          await web.press("Escape");
          await backTo(web, slide1, "Esc over the white screen");
          await web.press(chord(ctx, "all-slides"));
          await changedFrom(web, slide1, "G");
          await web.press("Escape");
          await backTo(web, slide1, "Esc over the grid");
          // The pen draws, and the stroke steps nothing; E clears it.
          await web.press(chord(ctx, "pen"));
          await mouse.move(500, 500);
          await mouse.down();
          await mouse.move(700, 520, { steps: 6 });
          await mouse.up();
          const inked = await changedFrom(web, slide1, "a stroke with the pen");
          check(inked !== slide3, "the stroke stepped the show");
          // E takes the ink away; the tools bar the drag showed may still stand, so the page is
          // held to having changed from the inked one, not to its first pixels.
          await web.press(chord(ctx, "clear-ink"));
          await changedFrom(web, inked, "E");
          await sleep(3500);
          // The highlighter and the eraser from the pen menu.
          await press(2);
          await sleep(300);
          await row(2, 1);
          await mouse.move(500, 400);
          await mouse.down();
          await mouse.move(800, 400, { steps: 6 });
          await mouse.up();
          await changedFrom(web, slide1, "a stroke with the highlighter");
          await press(2);
          await sleep(300);
          await row(2, 2);
          const lit = await digest(web);
          await mouse.click(650, 400);
          await changedFrom(web, lit, "the eraser on the stroke");
          await web.press(chord(ctx, "pen-off"));
          // The laser's ring where the pointer stands, and gone with ⌘L again.
          await web.press(chord(ctx, "laser"));
          await mouse.move(800, 450);
          await changedFrom(web, slide1, "⌘L");
          await web.press(chord(ctx, "laser"));
          await mouse.move(VIEWPORT.width / 2, VIEWPORT.height - 120);
          // Slide zoom from the bar, left by Esc.
          await press(4);
          await sleep(300);
          await mouse.click(600, 400);
          await sleep(1500);
          const zoomed = await digest(web);
          check(zoomed !== slide1, "the press did not zoom the slide");
          await web.press("Escape");
          await web.press("Escape");
          // The 「기타 슬라이드 쇼 옵션」 menu opens over the show and Esc closes it, leaving the show.
          await press(6);
          await sleep(300);
          await menuTop(6);
          await web.press("Escape");
          await mouse.move(VIEWPORT.width / 2, VIEWPORT.height / 2);
          // The tools bar, whose fill reads as the menu's over the slide, hides once the
          // pointer rests.
          await sleep(3500);
          let open = true;
          await menuTop(6).catch(() => {
            open = false;
          });
          check(!open, "Esc left the menu open");
        });
      },
    },
    {
      // The show started the moment a presentation folder is picked, before its fonts settle:
      // 「처음부터」 is pressed again and again until the page changes to the show, and each
      // 「다음」 then changes the slide drawn; the builder's feature deck.
      id: "web/show-after-open",
      async run(ctx) {
        await usingPage(await WebPage.open(ctx), async (web) => {
          const deck = ctx.copy(ctx.decks.featureFolder, "feature-deck");
          await web.pickFolder(deck);
          const began = Date.now();
          const before = await digest(web);
          // The show has no status bar: the page's bottom row is the show's black.
          const inShow = async () => {
            const clip = { x: 4, y: VIEWPORT.height - 6, width: 2, height: 2 };
            const shot = decodePng(await web.page.screenshot({ clip }));
            return shot.pixels[0] < 40 && shot.pixels[1] < 40 && shot.pixels[2] < 40;
          };
          while (!(await inShow())) {
            if (Date.now() - began > 120000) throw new Error("the show never started after the folder was picked");
            await web.press(chord(ctx, "from-start"));
            await sleep(100);
          }
          let shown = await changedFrom(web, before, "「처음부터」", 120000);
          ctx.rec.notes.push(`the show started ${Date.now() - began} ms after the folder was picked`);
          await web.page.screenshot({ path: join(ctx.evidence, "web-show-after-open-0.png") });
          for (let n = 1; n <= 6; n++) {
            const pressed = Date.now();
            await web.press(chord(ctx, "next"));
            shown = await changedFrom(web, shown, `「다음」 ${n}`).finally(() =>
              web.page.screenshot({ path: join(ctx.evidence, `web-show-after-open-${n}.png`) }));
            ctx.rec.notes.push(`「다음」 ${n} drawn ${Date.now() - pressed} ms after the press`);
          }
        });
      },
    },
    {
      // A shape trigger on the page: the playback VRT's slide-show deck (cases/playback-show)
      // picked as a PPTX file. Its first slide has one main click step (box 2 fades in) and a
      // trigger sequence on the shape 「trigger」 (box 4 turns by a quarter). The page publishes
      // no tree, so the shape is clicked where the show draws it: the slide fitted to the page.
      id: "web/show-trigger",
      async run(ctx) {
        const builder = join(dirname(ctx.decks.quarterly), "..", "..");
        const deck = join(ctx.folder("trigger"), "show.pptx");
        copyFileSync(join(builder, "testing", "vrt", "cases", "playback-show", "deck.pptx"), deck);
        await usingPage(await WebPage.open(ctx), async (web) => {
          await web.pickFile(deck);
          await web.waitMark("typeslides-deck-drawn");
          await web.page.mouse.move(VIEWPORT.width / 2, VIEWPORT.height - 120);
          await sleep(500);
          const base = await digest(web);
          await web.press(chord(ctx, "from-start"));
          await changedFrom(web, base, "from-start");
          // The slide fitted to the page, 16:9, in CSS pixels.
          const width = Math.min(VIEWPORT.width, (VIEWPORT.height * 16) / 9);
          const height = (width * 9) / 16;
          const slide = [(VIEWPORT.width - width) / 2, (VIEWPORT.height - height) / 2, width, height];
          const at = (x, y) => [slide[0] + x * slide[2], slide[1] + y * slide[3]];
          const turned = [0.6, 0.35, 0.3, 0.3];
          const background = [0.02, 0.02, 0.05, 0.05];
          const region = (shot, [x, y, w, h]) => {
            const [left, top] = at(x, y);
            let sum = [0, 0, 0];
            let n = 0;
            for (let py = Math.round(top * shot.scale); py < (top + h * slide[3]) * shot.scale; py += 2) {
              for (let px = Math.round(left * shot.scale); px < (left + w * slide[2]) * shot.scale; px += 2) {
                const i = (py * shot.image.width + px) * 4;
                sum = sum.map((v, c) => v + shot.image.data[i + c]);
                n++;
              }
            }
            return sum.map((v) => v / n);
          };
          const far = (a, b) => Math.max(...a.map((v, i) => Math.abs(v - b[i])));
          await sleep(1500);
          const before = await web.shot(join(ctx.evidence, "web-trigger-before.png"));
          // The main click step first: the trigger plays after the slide's last main step too.
          await web.press(chord(ctx, "next"));
          await sleep(1500);
          const stepped = await web.shot(join(ctx.evidence, "web-trigger-stepped.png"));
          if (far(region(before, turned), region(stepped, turned)) >= 8) throw new Error("the main step moved box 4");
          // The trigger shape's centre: x 0.5, y 0.815 of the slide.
          const [x, y] = at(0.5, 0.815);
          await web.click(x, y);
          await sleep(1500);
          const after = await web.shot(join(ctx.evidence, "web-trigger-after.png"));
          const moved = far(region(stepped, turned), region(after, turned));
          ctx.rec.notes.push(`box 4's region moved ${moved.toFixed(1)} levels after the click on the trigger`);
          if (moved <= 20) throw new Error("the click on the trigger did not turn box 4");
          if (far(region(after, background), region(before, background)) >= 8) {
            throw new Error("the click on the trigger moved the show off slide 1");
          }
          await web.press(chord(ctx, "end-show"));
          await backTo(web, base, "Esc after the trigger");
        });
      },
    },
    {
      // Media in the page's show (viewer.md 「보기」 미디어): on the example presentation's media
      // slide (4), a click on the video plays it in a video element over its place on the slide;
      // the media controls the canvas draws under it pause and play it, mute it and move it; every
      // media command from the keyboard acts on the element; a click on the sound plays it in an
      // audio element; leaving the slide and ending the show take the elements away. The page
      // publishes no tree, so the controls are clicked where viewer.md places them: under the video,
      // 36 high, 4 inside, buttons 28 wide 4 apart.
      id: "web/show-media",
      async run(ctx) {
        const decks = mediaDecks(ctx);
        const page = await WebPage.open(ctx);
        await page.pickFile(join(decks, "plain.pptx"));
        await page.waitMark("typeslides-deck-drawn");
        await page.page.mouse.move(VIEWPORT.width / 2, VIEWPORT.height - 120);
        await sleep(500);
        await usingPage(page, async (web) => {
          const media = () =>
            web.page.evaluate(() =>
              [...document.querySelectorAll("video, audio")].map((m) => ({
                tag: m.tagName.toLowerCase(),
                paused: m.paused,
                at: m.currentTime,
                volume: m.volume,
                // What the element holds, so a video that never moves says why: no data, an error,
                // nothing to seek in.
                ready: m.readyState,
                network: m.networkState,
                failed: m.error ? m.error.code : null,
                seekable: m.seekable.length ? [m.seekable.start(0), m.seekable.end(m.seekable.length - 1)] : [],
                hidden: getComputedStyle(m).display === "none",
                rect: (() => {
                  const r = m.getBoundingClientRect();
                  return [r.x, r.y, r.width, r.height];
                })(),
              })),
            );
          const until = async (what, test, ms = 15000) => {
            const end = Date.now() + ms;
            while (Date.now() < end) {
              const now = await media();
              if (test(now)) return now;
              await sleep(100);
            }
            throw new Error(`waited ${ms} ms for ${what}: ${JSON.stringify(await media())}`);
          };
          // The pictures the list is still drawing land first: the page the show comes back to is
          // the one that has stopped changing.
          await quiet(web);
          const base = await digest(web);
          await web.press(chord(ctx, "from-start"));
          await changedFrom(web, base, "from-start");
          await web.page.keyboard.press("4");
          await web.page.keyboard.press("Enter");
          await sleep(1500);
          const width = Math.min(VIEWPORT.width, (VIEWPORT.height * 16) / 9);
          const height = (width * 9) / 16;
          const slide = [(VIEWPORT.width - width) / 2, (VIEWPORT.height - height) / 2, width / 33.867];
          const centre = ([x, y, w, h]) => [slide[0] + (x + w / 2) * slide[2], slide[1] + (y + h / 2) * slide[2]];
          const clip = [9, 10, 8, 4.5];
          const [cx, cy] = centre(clip);
          await web.shot(join(ctx.evidence, "web-media-slide.png"));
          await web.click(cx, cy);
          let now = await until("the video playing", (m) => m.some((x) => x.tag === "video" && !x.paused));
          const video = now.find((x) => x.tag === "video");
          const expected = [slide[0] + clip[0] * slide[2], slide[1] + clip[1] * slide[2], clip[2] * slide[2], clip[3] * slide[2]];
          const off = Math.max(...video.rect.map((v, i) => Math.abs(v - expected[i])));
          if (off > 3) throw new Error(`the video stands ${off.toFixed(1)} px off its place: ${video.rect} for ${expected}`);
          if (Math.abs(video.volume - 0.8) > 0.01) throw new Error(`the video plays at ${video.volume}, not 80%`);
          // The controls under the video: the pointer over it shows them.
          await web.page.mouse.move(cx, cy + 5);
          await sleep(500);
          await web.shot(join(ctx.evidence, "web-media-controls.png"));
          const bar = [expected[0], expected[1] + expected[3]];
          const button = (n) => [bar[0] + 4 + 14 + n * 32, bar[1] + 18];
          await web.click(...button(0));
          await until("「일시 중지」 paused it", (m) => m.some((x) => x.tag === "video" && x.paused));
          await web.click(...button(0));
          await until("「재생」 played it", (m) => m.some((x) => x.tag === "video" && !x.paused));
          // The commands from the keyboard.
          const steps = [
            ["media-mute", (m) => m.some((x) => x.tag === "video" && x.volume === 0)],
            ["media-mute", (m) => m.some((x) => x.tag === "video" && x.volume > 0.79)],
            ["media-volume-down", (m) => m.some((x) => x.tag === "video" && Math.abs(x.volume - 0.7) < 0.011)],
            ["media-volume-up", (m) => m.some((x) => x.tag === "video" && Math.abs(x.volume - 0.8) < 0.011)],
            ["media-play-pause", (m) => m.some((x) => x.tag === "video" && x.paused)],
          ];
          for (const [id, test] of steps) {
            await web.press(chord(ctx, id));
            await until(id, test);
          }
          let at = (await media()).find((x) => x.tag === "video").at;
          // The clip lasts one second and plays on while the commands above are pressed: on a
          // loaded machine it has reached its end (0.997 s seen), where a seek forward has no room
          // to move and the player rewinds it. The seek is tried from the start of the clip.
          for (let back = 0; at > 0.5 && back < 4; back++) {
            await web.page.evaluate(() => {
              window.sgRewound = false;
              document.querySelector("video").addEventListener("seeked", () => { window.sgRewound = true; }, { once: true });
            });
            await web.press(chord(ctx, "media-seek-back"));
            const end = Date.now() + 15000;
            while (!(await web.page.evaluate(() => window.sgRewound)) && Date.now() < end) await sleep(100);
            await sleep(300);
            at = (await media()).find((x) => x.tag === "video").at;
          }
          if (at > 0.5) throw new Error(`the video stands at ${at} after four seeks back`);
          // The clip lasts one second and may rewind when it ends, so a seek to its end is on the
          // element for a moment only: the position each `seeked` event finds is kept in the page
          // and read from there, not caught by polling.
          await web.page.evaluate(() => {
            const v = document.querySelector("video");
            window.sgSeeks = [];
            v.addEventListener("seeked", () => window.sgSeeks.push(v.currentTime));
          });
          const seeks = async (from) => (await web.page.evaluate(() => window.sgSeeks)).slice(from);
          const untilSeek = async (what, test) => {
            const first = (await web.page.evaluate(() => window.sgSeeks)).length;
            return { first, wait: async () => {
              const end = Date.now() + 15000;
              while (Date.now() < end) {
                const found = await seeks(first);
                if (found.some(test)) return found;
                await sleep(100);
              }
              throw new Error(`waited 15000 ms for ${what}: before the key the video stood at ${at}, seeked at ${JSON.stringify(await seeks(first))}, ${JSON.stringify(await media())}`);
            } };
          };
          const forward = await untilSeek("media-seek-forward", (t) => t > at + 0.2);
          await web.press(chord(ctx, "media-seek-forward"));
          await forward.wait();
          const back = await untilSeek("media-seek-back", (t) => Math.abs(t - at) < 0.05);
          await web.press(chord(ctx, "media-seek-back"));
          await back.wait();
          await web.press(chord(ctx, "media-next-bookmark"));
          await web.press(chord(ctx, "media-previous-bookmark"));
          await sleep(300);
          await web.press(chord(ctx, "media-play-pause"));
          await until("media-play-pause again", (m) => m.some((x) => x.tag === "video" && !x.paused));
          await web.press(chord(ctx, "media-stop"));
          await until("media-stop took the video away", (m) => !m.some((x) => x.tag === "video"));
          // The sound plays in an audio element.
          const [tx, ty] = centre([18, 10, 1.5, 1.5]);
          await web.click(tx, ty);
          await until("the sound playing", (m) => m.some((x) => x.tag === "audio"));
          // The video again; the next slide takes it away; the end of the show too.
          await web.click(cx, cy);
          await until("the video playing", (m) => m.some((x) => x.tag === "video" && !x.paused));
          await web.press(chord(ctx, "next"));
          await until("the next slide took the video away", (m) => m.length === 0);
          await web.press(chord(ctx, "end-show"));
          // The show ended on slide 5, which the normal view then shows: its first slide again is
          // the page as it opened.
          await sleep(800);
          await web.press(chord(ctx, "first-slide"));
          await backTo(web, base, "Esc after the media");
        });
        // The video played once, left alone: the browser starts it a moment after the press, and the
        // show lets it play its whole second all the same.
        const once = await WebPage.open(ctx);
        await once.pickFile(join(decks, "once.pptx"));
        await once.waitMark("typeslides-deck-drawn");
        await usingPage(once, async (web) => {
          await quiet(web);
          const base = await digest(web);
          await web.press(chord(ctx, "from-start"));
          await changedFrom(web, base, "from-start");
          await web.page.keyboard.press("4");
          await web.page.keyboard.press("Enter");
          await sleep(1500);
          // Where the video stood when it reached its end or the show stopped it.
          await web.page.evaluate(() => {
            window.sgOver = [];
            const { play, pause } = HTMLMediaElement.prototype;
            const over = (m) => window.sgOver.push(m.currentTime);
            HTMLMediaElement.prototype.play = function () {
              this.addEventListener("ended", () => over(this), { once: true });
              return play.call(this);
            };
            HTMLMediaElement.prototype.pause = function () {
              if (this.tagName === "VIDEO" && this.src) over(this);
              return pause.call(this);
            };
          });
          const scale = Math.min(VIEWPORT.width / 33.867, VIEWPORT.height / 19.05);
          const slide = [(VIEWPORT.width - 33.867 * scale) / 2, (VIEWPORT.height - 19.05 * scale) / 2];
          await web.click(slide[0] + 13 * scale, slide[1] + 12.25 * scale);
          const end = Date.now() + 20000;
          let over = [];
          while (over.length === 0 && Date.now() < end) {
            await sleep(100);
            over = await web.page.evaluate(() => window.sgOver);
          }
          check(over.length > 0, "the video played once was not over 20 s after its press");
          check(over[0] > 0.9, `the show stopped the video of 1 s at ${over[0]} s`);
        });
      },
    },
    {
      // The other media features on the page, one deck each (desktop/media_decks.py): the
      // transition's sound in an audio element, the cameo's camera in a video element over its
      // place (the browser's fake camera), the captions as the video element's track, the
      // highlighted button darker while held and its sound, linked media playing nothing, a video
      // at a web address that waits for a press though the slide starts it, the bookmark commands on a video with bookmarks, and the animated GIF changing colour.
      id: "web/show-media-features",
      async run(ctx) {
        const decks = mediaDecks(ctx);
        const elements = (web) =>
          web.page.evaluate(() =>
            [...document.querySelectorAll("video, audio, iframe")].map((m) => ({
              tag: m.tagName.toLowerCase(),
              stream: !!m.srcObject,
              tracks: m.textTracks ? m.textTracks.length : 0,
              hidden: getComputedStyle(m).display === "none",
            })),
          );
        const until = async (web, what, test, ms = 15000) => {
          const end = Date.now() + ms;
          while (Date.now() < end) {
            if (test(await elements(web))) return;
            await sleep(100);
          }
          throw new Error(`waited ${ms} ms for ${what}: ${JSON.stringify(await elements(web))}`);
        };
        const width = Math.min(VIEWPORT.width, (VIEWPORT.height * 16) / 9);
        const height = (width * 9) / 16;
        const scale = width / 33.867;
        const left = (VIEWPORT.width - width) / 2;
        const top = (VIEWPORT.height - height) / 2;
        const centre = ([x, y, w, h]) => [left + (x + w / 2) * scale, top + (y + h / 2) * scale];
        const showOn = async (web, deck, n) => {
          await web.pickFile(join(decks, deck));
          await web.waitMark("typeslides-deck-drawn");
          await web.page.mouse.move(VIEWPORT.width / 2, VIEWPORT.height - 120);
          await sleep(500);
          await web.press(chord(ctx, "from-start"));
          await sleep(1500);
          await web.page.keyboard.press(String(n));
          await web.page.keyboard.press("Enter");
          await sleep(1500);
        };
        await usingPage(await WebPage.open(ctx), async (web) => {
          await showOn(web, "transition.pptx", 5);
          await until(web, "the transition's sound", (m) => m.some((x) => x.tag === "audio"));
          await web.press(chord(ctx, "end-show"));
          await until(web, "the end of the show took it away", (m) => m.length === 0);
        });
        await usingPage(await WebPage.open(ctx), async (web) => {
          await showOn(web, "cameo.pptx", 4);
          await until(web, "the cameo's camera", (m) => m.some((x) => x.tag === "video" && x.stream && !x.hidden));
          await web.shot(join(ctx.evidence, "web-cameo.png"));
          await web.press(chord(ctx, "next"));
          await until(web, "the next slide took the camera away", (m) => m.length === 0);
        });
        await usingPage(await WebPage.open(ctx), async (web) => {
          await showOn(web, "captions.pptx", 4);
          await web.click(...centre([9, 10, 8, 4.5]));
          await until(web, "the video with its caption track", (m) => m.some((x) => x.tag === "video" && x.tracks === 1));
        });
        await usingPage(await WebPage.open(ctx), async (web) => {
          await showOn(web, "highlight.pptx", 4);
          const [x, y] = centre([25, 14, 6, 2]);
          const before = await web.shot(join(ctx.evidence, "web-highlight-before.png"));
          await web.page.mouse.move(x, y);
          await web.page.mouse.down();
          await sleep(400);
          const held = await web.shot(join(ctx.evidence, "web-highlight-held.png"));
          await web.page.mouse.up();
          // The outline's magenta and green dashes on the button's top edge.
          const top = centre([25, 14, 6, 0])[1];
          const dashed = (shot) => {
            const seen = new Set();
            for (let dx = -60; dx <= 60; dx += 0.5) {
              for (let dy = -1.5; dy <= 1.5; dy += 0.5) {
                const i = (Math.round((top + dy) * shot.scale) * shot.image.width + Math.round((x + dx) * shot.scale)) * 4;
                const [r, g, b] = [shot.image.data[i], shot.image.data[i + 1], shot.image.data[i + 2]];
                if (r > 150 && g < 90 && b > 150) seen.add("magenta");
                if (g > 200 && r < 130 && b < 130) seen.add("green");
              }
            }
            return seen.size === 2;
          };
          if (dashed(before)) throw new Error("the button at rest is outlined");
          if (!dashed(held)) throw new Error("the held button is not outlined");
          await until(web, "the click's sound", (m) => m.some((x) => x.tag === "audio"));
        });
        await usingPage(await WebPage.open(ctx), async (web) => {
          await showOn(web, "linked.pptx", 4);
          await web.click(...centre([9, 10, 8, 4.5]));
          await sleep(1000);
          if ((await elements(web)).length !== 0) throw new Error("linked media played in the browser");
        });
        await usingPage(await WebPage.open(ctx), async (web) => {
          const asked = [];
          web.page.on("request", (r) => new URL(r.url()).hostname === "media.invalid" && asked.push(r.url()));
          await showOn(web, "online.pptx", 4);
          await web.shot(join(ctx.evidence, "web-online-waiting.png"));
          const before = await elements(web);
          if (before.length !== 0 || asked.length !== 0) throw new Error(`the slide opened an address by itself: ${JSON.stringify([before, asked])}`);
          await web.click(...centre([9, 10, 8, 4.5]));
          await until(web, "the frame of the video pressed", (m) => m.some((x) => x.tag === "iframe"));
        });
        await usingPage(await WebPage.open(ctx), async (web) => {
          await showOn(web, "bookmarks.pptx", 4);
          await web.click(...centre([9, 10, 8, 4.5]));
          await until(web, "the video", (m) => m.some((x) => x.tag === "video"));
          await web.press(chord(ctx, "media-play-pause"));
          const at = () => web.page.evaluate(() => {
            const v = document.querySelector("video");
            return v ? v.currentTime : -1;
          });
          const near = async (what, t) => {
            const end = Date.now() + 5000;
            while (Date.now() < end) {
              if (Math.abs((await at()) - t) < 0.05) return;
              await sleep(100);
            }
            throw new Error(`${what}: the video stands at ${await at()}, not at ${t}`);
          };
          // From wherever it paused, at most two presses reach the later bookmark.
          for (let i = 0; i < 2 && Math.abs((await at()) - 0.75) > 0.05; i++) {
            await web.press(chord(ctx, "media-next-bookmark"));
            await sleep(400);
          }
          await near("media-next-bookmark", 0.75);
          await web.press(chord(ctx, "media-previous-bookmark"));
          await near("media-previous-bookmark", 0.25);
          await web.press(chord(ctx, "media-next-bookmark"));
          await near("media-next-bookmark again", 0.75);
        });
        await usingPage(await WebPage.open(ctx), async (web) => {
          await showOn(web, "gif.pptx", 4);
          const [x, y] = centre([25, 10, 4, 4]);
          const seen = new Set();
          const end = Date.now() + 4000;
          while (Date.now() < end && seen.size < 2) {
            const shot = await web.shot(join(ctx.evidence, `web-gif-${seen.size}.png`));
            const i = (Math.round(y * shot.scale) * shot.image.width + Math.round(x * shot.scale)) * 4;
            const [r, g] = [shot.image.data[i], shot.image.data[i + 1]];
            if (r > 200 && g < 60) seen.add("red");
            if (g > 200 && r < 60) seen.add("green");
            await sleep(200);
          }
          if (seen.size !== 2) throw new Error(`the GIF showed ${[...seen]}`);
        });
      },
    },
    {
      id: "web/about",
      async run(ctx) {
        // 「TypeSlides Viewer 정보」 has no key: it is reached on the settings page's side
        // menu, which is clicked where the desktop window publishes its 「정보」 row, moved by
        // the page bar's height against the title bar's.
        const layout = ctx.layout?.about;
        if (!layout) throw new Error("the desktop lane did not record where 「정보」 is (desktop/about-licenses runs first)");
        await usingPage(await opened(ctx), async (web) => {
          await web.press(chord(ctx, "settings"));
          await sleep(600);
          const shot = await web.shot(join(ctx.evidence, "web-settings.png"));
          const desktop = readPng(layout.capture);
          const dy = rowOffset(shot.image, desktop, shot.scale);
          ctx.rec.notes.push(`the page draws the viewer ${dy} points below the desktop window's drawing`);
          ctx.layout.toolbarOffset = dy;
          const before = await digest(web);
          await web.click(layout.x, layout.y + dy);
          await changedFrom(web, before, "the side menu's 「정보」");
          const about = await web.shot(join(ctx.evidence, "web-about.png"));
          await ctx.compare(ctx.rec, about, "뷰어 · 설정 · 정보", {
            shift: [0, dy],
            regions: [[0, 33, 1600, 900]],
            tolerance: 0.06,
            reason: `${TEXT_REASON}; the page bar replaces the title bar, and the side menu draws every later section`,
          });
        });
      },
    },
    {
      id: "web/narrow-stages",
      async run(ctx) {
        // The toolbar's stages at the page widths the web frames draw them at (the widest the
        // page shows each at), the page's bar and the toolbar row compared with them.
        const stages = [
          ["뷰어 웹 · 좁은 창 · 찾기 칸 줄임", 564],
          ["뷰어 웹 · 좁은 창 · 찾기 단추", 484],
          ["뷰어 웹 · 좁은 창 · 더 보기", 354],
        ];
        for (const [frame, width] of stages) {
          await usingPage(await opened(ctx, { viewport: { width, height: 700 } }), async (web) => {
            const shot = await web.shot(join(ctx.evidence, `web-stage-${width}.png`));
            await ctx.compare(ctx.rec, shot, frame, {
              size: [width, 230],
              regions: [[0, 0, width, 80]],
              reason: `${TEXT_REASON}; the page's bar and the toolbar row only`,
            });
          });
        }
      },
    },
  ];
}

/// The middle of the primary button the page shows, in page points: the largest area of the light
/// palette's accent (#B04024) on the page, recorded in `file`.
export async function primaryButton(web, file) {
  const { image, scale } = await web.shot(file);
  const { data, width, height } = image;
  // The accent's pixels, taken from here as their areas are walked.
  const accent = new Uint8Array(width * height);
  for (let p = 0; p < accent.length; p++) {
    const i = p * 4;
    const near = Math.abs(data[i] - 0xb0) + Math.abs(data[i + 1] - 0x40) + Math.abs(data[i + 2] - 0x24);
    accent[p] = near < 24 ? 1 : 0;
  }
  // A ticked check box has the accent too, in a smaller area.
  let button = { size: 0 };
  for (let start = 0; start < accent.length; start++) {
    if (!accent[start]) continue;
    accent[start] = 0;
    const area = { size: 0, left: width, right: 0, top: height, bottom: 0 };
    const open = [start];
    while (open.length) {
      const p = open.pop();
      const [x, y] = [p % width, Math.floor(p / width)];
      area.size += 1;
      area.left = Math.min(area.left, x);
      area.right = Math.max(area.right, x);
      area.top = Math.min(area.top, y);
      area.bottom = Math.max(area.bottom, y);
      const beside = [x > 0 && p - 1, x < width - 1 && p + 1, y > 0 && p - width, y < height - 1 && p + width];
      for (const q of beside) {
        if (q !== false && accent[q]) {
          accent[q] = 0;
          open.push(q);
        }
      }
    }
    if (area.size > button.size) button = area;
  }
  if (!button.size) throw new Error(`no primary button on the page (${file})`);
  return [(button.left + button.right) / 2 / scale, (button.top + button.bottom) / 2 / scale];
}
