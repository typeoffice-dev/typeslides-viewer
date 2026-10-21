// Checks that the web viewer opens a PPTX file, in headless Chrome driven by Playwright with the
// page served as ../web-first-paint serves it:
//
// - picked: the page bar's open button opens the pickers' menu, its file row opens the file
//   picker (the input marked `data-open="file"`, taking PPTX files), and the file chosen there is
//   read, imported and its first slide drawn;
// - dropped: the same file dropped on the page opens the same way.
//
// A presentation counts as drawn when the page marked `slideglance-deck-drawn` and the slide area
// differs from the empty page in at least a fifth of its pixels. Each way prints whether it
// passed and why not; the check exits 1 when one failed, after writing the screenshot of the
// moment it failed when `--shot` names a file.
//
//   npm ci && node open.mjs --dist <page folder> --fonts <font folder> --pptx <file>
//                           [--chrome <binary>] [--shot <png>] [--timeout <seconds>]

import { writeFileSync } from "node:fs";
import { basename, resolve } from "node:path";
import { inflateSync } from "node:zlib";

import { chromium } from "playwright-core";

import {
  DEFAULT_CHROME,
  MENU_ROWS,
  OPEN_BUTTON,
  RENDER_ARGS,
  serve,
} from "../web-first-paint/serve.mjs";

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, arg, i, all) => {
    if (arg.startsWith("--")) pairs.push([arg.slice(2), all[i + 1]]);
    return pairs;
  }, []),
);
for (const required of ["dist", "fonts", "pptx"]) {
  if (!args[required]) throw new Error(`--${required} is required`);
}
const timeoutMs = Number(args.timeout ?? 180) * 1000;
const pptx = resolve(args.pptx);

/** The slide area of the 1280 x 800 page: right of the slide list, between the bars. */
const SLIDE_AREA = { x: 300, y: 120, width: 940, height: 600 };

/** The width, height and RGBA bytes of an 8-bit, non-interlaced PNG (Chrome's screenshots). */
function decodePng(png) {
  let at = 8;
  let width, height, channels;
  const data = [];
  while (at < png.length) {
    const length = png.readUInt32BE(at);
    const type = png.toString("latin1", at + 4, at + 8);
    const body = png.subarray(at + 8, at + 8 + length);
    if (type === "IHDR") {
      width = body.readUInt32BE(0);
      height = body.readUInt32BE(4);
      const [depth, colour, , , interlace] = body.subarray(8, 13);
      if (depth !== 8 || interlace !== 0) throw new Error("an unexpected PNG form");
      channels = { 2: 3, 6: 4 }[colour];
      if (!channels) throw new Error(`PNG colour type ${colour}`);
    } else if (type === "IDAT") {
      data.push(body);
    }
    at += 12 + length;
  }
  const raw = inflateSync(Buffer.concat(data));
  const stride = width * channels;
  const out = Buffer.alloc(width * height * 4);
  let previous = Buffer.alloc(stride);
  for (let y = 0; y < height; y++) {
    const filter = raw[y * (stride + 1)];
    const line = Buffer.from(raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1)));
    for (let i = 0; i < stride; i++) {
      const left = i >= channels ? line[i - channels] : 0;
      const up = previous[i];
      const corner = i >= channels ? previous[i - channels] : 0;
      const paeth = () => {
        const p = left + up - corner;
        const [a, b, c] = [Math.abs(p - left), Math.abs(p - up), Math.abs(p - corner)];
        return a <= b && a <= c ? left : b <= c ? up : corner;
      };
      const add = [0, left, up, (left + up) >> 1, paeth()][filter];
      line[i] = (line[i] + add) & 0xff;
    }
    for (let x = 0; x < width; x++) {
      for (let c = 0; c < 4; c++) {
        out[(y * width + x) * 4 + c] = c < channels ? line[x * channels + c] : 255;
      }
    }
    previous = line;
  }
  return { width, height, pixels: out };
}

/** The share of pixels of the slide area that differ between two screenshots of it. */
function changed(before, after) {
  const [a, b] = [decodePng(before), decodePng(after)];
  let differing = 0;
  for (let i = 0; i < a.pixels.length; i += 4) {
    const delta =
      Math.abs(a.pixels[i] - b.pixels[i]) +
      Math.abs(a.pixels[i + 1] - b.pixels[i + 1]) +
      Math.abs(a.pixels[i + 2] - b.pixels[i + 2]);
    if (delta > 24) differing++;
  }
  return differing / (a.width * a.height);
}

/** Fails the check with `why`, after writing the page's screenshot when asked to. */
async function fail(page, why) {
  if (args.shot) writeFileSync(args.shot, await page.screenshot());
  throw new Error(why);
}

/** The marks the page put on the browser's performance timeline. */
const marks = (page) =>
  page.evaluate(() => performance.getEntriesByType("mark").map((m) => m.name));

/** Waits until the page marks its first slide drawn, then for its faces, at most `timeoutMs`. */
async function drawn(page) {
  const started = Date.now();
  while (Date.now() - started < timeoutMs) {
    const names = await marks(page);
    if (names.includes("slideglance-faces-settled")) return true;
    if (names.includes("slideglance-deck-drawn") && Date.now() - started > timeoutMs / 2) {
      return true;
    }
    await page.waitForTimeout(200);
  }
  return (await marks(page)).includes("slideglance-deck-drawn");
}

/** A page of the viewer, loaded, its errors collected into `errors` and the files it could not
 * fetch into `missing`. A font file the font folder lacks is the folder's, not the page's: the
 * page draws without it and names it in its status line, so it is reported, not failed. */
async function open(browser, origin, errors, missing) {
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
  page.on("pageerror", (e) => errors.push(`page exception: ${e.message}`));
  page.on("console", (m) => {
    // A failed fetch is reported by its response below, with its address.
    if (m.type() === "error" && !m.text().startsWith("Failed to load resource")) {
      errors.push(`page error: ${m.text()}`);
    }
  });
  page.on("response", (r) => {
    if (r.ok()) return;
    const path = new URL(r.url()).pathname;
    if (path.startsWith("/fonts/") || path === "/favicon.ico") missing.push(path);
    else errors.push(`${path}: ${r.status()}`);
  });
  await page.goto(`${origin}/index.html`);
  await page.waitForSelector("canvas");
  return page;
}

/** Picks `file` through the open button's menu and its file row. The first frame the app draws
 * holds the button; clicks before it reach nothing, so the check clicks until a picker opens. */
async function pick(page, file) {
  for (let attempt = 0; attempt < 120; attempt++) {
    const chooser = page.waitForEvent("filechooser", { timeout: 1_000 }).catch(() => undefined);
    await page.mouse.click(OPEN_BUTTON.x, OPEN_BUTTON.y);
    await page.waitForTimeout(150);
    await page.mouse.click(MENU_ROWS.file.x, MENU_ROWS.file.y);
    const opened = await chooser;
    if (!opened) continue;
    const kind = await opened.element().evaluate((input) => input.dataset.open);
    if (kind !== "file") await fail(page, `the menu's file row opened the ${kind} picker`);
    if (opened.isMultiple()) await fail(page, "the file picker takes several files");
    await opened.setFiles(file);
    return;
  }
  await fail(page, "the open button's menu never opened the file picker");
}

/** Drops `file` on the page's canvas as a browser drop of one file does. */
async function drop(page, file) {
  // A file input of the check's own hands the file to the page; the drop carries it.
  await page.evaluate(() => {
    const input = document.createElement("input");
    input.type = "file";
    input.id = "check-drop";
    input.hidden = true;
    document.body.append(input);
  });
  await page.setInputFiles("#check-drop", file);
  await page.evaluate(() => {
    const transfer = new DataTransfer();
    transfer.items.add(document.querySelector("#check-drop").files[0]);
    const canvas = document.querySelector("canvas");
    for (const type of ["dragenter", "dragover", "drop"]) {
      const event = new DragEvent(type, { dataTransfer: transfer, bubbles: true, cancelable: true });
      canvas.dispatchEvent(event);
    }
  });
}

/** Runs one way of opening `pptx` on a fresh page and checks its first slide is drawn. */
async function check(browser, origin, way, act) {
  const errors = [];
  const missing = [];
  const page = await open(browser, origin, errors, missing);
  // The empty page, once its first frame is up.
  await page.waitForTimeout(1_500);
  const before = await page.screenshot({ clip: SLIDE_AREA });
  await act(page);
  if (!(await drawn(page))) await fail(page, `${way}: the page never drew the presentation`);
  const after = await page.screenshot({ clip: SLIDE_AREA });
  const share = changed(before, after);
  if (share < 0.2) await fail(page, `${way}: the slide area changed in ${share} of its pixels`);
  if (errors.length) await fail(page, `${way}: ${errors.join("; ")}`);
  if (args.shot) writeFileSync(args.shot.replace(/\.png$/, `-${way}.png`), await page.screenshot());
  await page.close();
  return { way, file: basename(pptx), changed: Math.round(share * 100) / 100, missing };
}

const server = await serve(args.dist, args.fonts);
const origin = `http://127.0.0.1:${server.address().port}`;
let browser;
try {
  browser = await chromium.launch({
    executablePath: args.chrome ?? DEFAULT_CHROME,
    args: RENDER_ARGS,
  });
  const results = [];
  const ways = [
    ["picked", (page) => pick(page, pptx)],
    ["dropped", (page) => drop(page, pptx)],
  ];
  // Each way is checked on its own page, so one that fails leaves the other's answer.
  for (const [way, act] of ways) {
    try {
      results.push({ ok: true, ...(await check(browser, origin, way, act)) });
    } catch (e) {
      results.push({ ok: false, way, why: e.message });
      process.exitCode = 1;
    }
  }
  console.log(JSON.stringify(results, null, 2));
} catch (e) {
  console.error(e.message);
  process.exitCode = 1;
} finally {
  await browser?.close();
  server.close();
}
