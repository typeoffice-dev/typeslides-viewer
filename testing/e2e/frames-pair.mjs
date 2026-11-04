// Sets the picture a viewer kittest drew for a frame beside the frame itself, for review: the
// mockup's screen on the left, the app's on the right, written as one PNG per frame.
//
//   SLIDEGLANCE_FRAMES_OUT=<shots> cargo nextest run -p slideglance-viewer ...
//   node frames-pair.mjs --mockup <ui-mockup.html> --shots <shots> --out <pairs> [--chrome <binary>] [--width <points>]
//
// `shots` holds what `board::hold` wrote (`<slug>.png` and `report.jsonl`); a pair is as wide
// as `--width` (1800 by default) in total, each side scaled down alike.

import { mkdirSync, readFileSync, existsSync } from "node:fs";
import { join, resolve } from "node:path";
import { chromium } from "playwright-core";
import { readPng, writePng } from "./lib/png.mjs";

const argv = process.argv.slice(2);
const opt = (name, fallback) => {
  const i = argv.indexOf(`--${name}`);
  return i < 0 ? fallback : argv[i + 1];
};
const mockup = resolve(opt("mockup"));
const shots = resolve(opt("shots"));
const out = resolve(opt("out"));
const width = Number(opt("width", 1800));
const chrome = opt("chrome", "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome");
// The space kittest leaves around what a harness draws, in points.
const MARGIN = 8;

const slug = (name) => [...name].map((c) => (/[\p{L}\p{N}]/u.test(c) ? c : "-")).join("");

/// `image` cut to `rect` = [x, y, w, h] pixels.
function crop(image, [x, y, w, h]) {
  const data = Buffer.alloc(w * h * 4);
  for (let r = 0; r < h; r++) {
    image.data.copy(data, r * w * 4, ((y + r) * image.width + x) * 4, ((y + r) * image.width + x + w) * 4);
  }
  return { width: w, height: h, data };
}

/// `image` scaled by `k` (<= 1), each target pixel the mean of the source pixels under it.
function shrink(image, k) {
  const w = Math.max(1, Math.round(image.width * k));
  const h = Math.max(1, Math.round(image.height * k));
  const data = Buffer.alloc(w * h * 4);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const x0 = Math.floor(x / k);
      const x1 = Math.min(image.width, Math.max(x0 + 1, Math.floor((x + 1) / k)));
      const y0 = Math.floor(y / k);
      const y1 = Math.min(image.height, Math.max(y0 + 1, Math.floor((y + 1) / k)));
      const sum = [0, 0, 0, 0];
      let n = 0;
      for (let sy = y0; sy < y1; sy++) {
        for (let sx = x0; sx < x1; sx++) {
          const i = (sy * image.width + sx) * 4;
          for (let c = 0; c < 4; c++) sum[c] += image.data[i + c];
          n++;
        }
      }
      for (let c = 0; c < 4; c++) data[(y * w + x) * 4 + c] = Math.round(sum[c] / n);
    }
  }
  return { width: w, height: h, data };
}

function side(a, b) {
  const gap = 12;
  const w = a.width + gap + b.width;
  const h = Math.max(a.height, b.height);
  const data = Buffer.alloc(w * h * 4, 255);
  for (const [img, x0] of [[a, 0], [b, a.width + gap]]) {
    for (let y = 0; y < img.height; y++) {
      img.data.copy(data, (y * w + x0) * 4, y * img.width * 4, (y + 1) * img.width * 4);
    }
  }
  return { width: w, height: h, data };
}

const report = join(shots, "report.jsonl");
if (!existsSync(report)) throw new Error(`${report} is not there: run the frame tests with SLIDEGLANCE_FRAMES_OUT first`);
const frames = readFileSync(report, "utf8")
  .split("\n")
  .filter(Boolean)
  .map((l) => JSON.parse(l).frame);
mkdirSync(out, { recursive: true });
const browser = await chromium.launch({ executablePath: chrome, headless: true });
try {
  const page = await browser.newPage({ viewport: { width: 1900, height: 1300 } });
  for (const name of [...new Set(frames)]) {
    const file = join(shots, `${slug(name)}.png`);
    if (!existsSync(file)) continue;
    await page.goto(`file://${mockup}#s=${encodeURIComponent(name)}`);
    await page.reload();
    await page.addStyleTag({ content: ".stage .scaler { transform: none !important; }" });
    const frame = page.locator(".stage .scaler > *").first();
    await frame.waitFor();
    await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => r())));
    const screen = frame.locator(".vk-page, .vw-page, .vw-d").first();
    const target = (await screen.count()) ? screen : frame;
    const reference = join(out, `${slug(name)}.mockup.png`);
    await target.screenshot({ path: reference, animations: "disabled" });
    const left = readPng(reference);
    const app = readPng(file);
    const right = crop(app, [MARGIN, MARGIN, app.width - 2 * MARGIN, app.height - 2 * MARGIN]);
    const k = Math.min(1, (width - 12) / (left.width + right.width));
    writePng(join(out, `${slug(name)}.png`), side(shrink(left, k), shrink(right, k)));
  }
} finally {
  await browser.close();
}
console.log(`pairs written to ${out}`);
