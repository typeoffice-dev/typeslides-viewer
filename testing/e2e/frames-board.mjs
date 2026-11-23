// Writes testing/frames/board.json: for every viewer frame of the mockup (the 「뷰어」, 「뷰어 웹」,
// 「뷰어 태블릿」 and 「뷰어 휴대폰」 groups) the size of its window in points and the texts the frame
// draws with their rectangles inside it, read from the generated mockup page in Chrome. The
// viewer's kittests hold what they draw to these numbers (crates/slideglance-viewer/tests/
// support/board.rs), so a frame is measured where it is drawn and never by eye.
//
//   node frames-board.mjs --mockup <ui-mockup.html> [--chrome <binary>] [--check]
//
// `--check` writes nothing and fails when the file differs from what the mockup gives.

import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

const HERE = dirname(fileURLToPath(import.meta.url));
const OUT = resolve(HERE, "../frames/board.json");
const GROUPS = ["뷰어 · ", "뷰어 웹 · ", "뷰어 태블릿 · ", "뷰어 휴대폰 · "];

const argv = process.argv.slice(2);
const opt = (name) => {
  const i = argv.indexOf(`--${name}`);
  return i < 0 ? undefined : argv[i + 1];
};
const mockup = opt("mockup");
if (!mockup) throw new Error("--mockup names no ui-mockup.html");
const chrome = opt("chrome") ?? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const check = argv.includes("--check");

/// The texts of the screen the app draws: its window, the page of a touch device or of the web
/// page, the display of a full-screen view. Each element's own text comes with its rectangle
/// relative to that screen in the app's points, leaving out what a slide draws (its words are
/// the example deck's, not the screen's).
function measure() {
  const frame = document.querySelector(".stage .scaler > *");
  const screen =
    frame.querySelector(".vk-page") ??
    frame.querySelector(".vw-page") ??
    frame.querySelector(".vw-d") ??
    frame;
  const origin = screen.getBoundingClientRect();
  // A full-screen view is drawn scaled into its frame: its points are the unscaled box's.
  const k = screen.offsetWidth && Math.abs(screen.offsetWidth - origin.width) > 1 ? screen.offsetWidth / origin.width : 1;
  const texts = [];
  for (const el of screen.querySelectorAll("*")) {
    if (el.closest(".slide")) continue;
    // Drawing the app does not publish to accessibility carries no words to compare.
    if (el.closest('[aria-hidden="true"]')) continue;
    const own = [...el.childNodes]
      .filter((n) => n.nodeType === Node.TEXT_NODE)
      .map((n) => n.textContent)
      .join("")
      .replace(/\s+/g, " ")
      .trim();
    if (!own) continue;
    const style = getComputedStyle(el);
    if (style.visibility === "hidden" || style.display === "none") continue;
    const r = el.getBoundingClientRect();
    if (r.width === 0 || r.height === 0) continue;
    texts.push({
      text: own,
      rect: [r.left - origin.left, r.top - origin.top, r.width, r.height].map((v) => Math.round(v * k * 2) / 2),
    });
  }
  return { size: [Math.round(origin.width * k), Math.round(origin.height * k)], texts };
}

const browser = await chromium.launch({ executablePath: chrome, headless: true });
try {
  const page = await browser.newPage({ viewport: { width: 1900, height: 1300 } });
  await page.goto(`file://${resolve(mockup)}`);
  const order = await page.evaluate(() => SCREEN_ORDER);
  const frames = order.filter((n) => GROUPS.some((g) => n.startsWith(g)));
  const board = {};
  for (const name of frames) {
    await page.goto(`file://${resolve(mockup)}#s=${encodeURIComponent(name)}`);
    await page.reload();
    await page.addStyleTag({ content: ".stage .scaler { transform: none !important; }" });
    await page.locator(".stage .scaler > *").first().waitFor();
    await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => r())));
    board[name] = await page.evaluate(measure);
  }
  const text = `${JSON.stringify({ frames: board }, null, 1)}\n`;
  if (check) {
    if (readFileSync(OUT, "utf8") !== text) {
      console.error("testing/frames/board.json differs from the mockup; write it again with frames-board.mjs");
      process.exitCode = 1;
    }
  } else {
    writeFileSync(OUT, text);
    console.log(`${Object.keys(board).length} frames written to ${OUT}`);
  }
} finally {
  await browser.close();
}
