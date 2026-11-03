// 「PPTX로 내보내기」 on the web page (viewer.md 「PPTX로 내보내기」): a presentation opened from
// memory hands the browser its package with the kept ink written into it, and the information,
// warning and error bars say how it went. The page publishes no accessibility tree, so each bar
// is read out of a screenshot by the system's text recogniser (lib/ocr.mjs), and the package the
// browser received is read as a ZIP.

import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { DECK_NAME, check } from "../desktop/helpers.mjs";
import { holds } from "../lib/ocr.mjs";
import { readPng } from "../lib/png.mjs";
import { VIEWPORT, WebPage, usingPage } from "./page.mjs";
import { slideInArea } from "./normal-view.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));

/// The strip under the page bar and the toolbar where the page's message bar stands.
const BAR_STRIP = { x: 0, y: 72, width: VIEWPORT.width, height: 90 };

/// The entry names of the ZIP package `file`.
function entries(file) {
  return execFileSync("unzip", ["-Z1", file], { encoding: "utf8" }).split("\n").filter(Boolean);
}

/// Reads the message bar: its text, and the words of `want` that are missing from it.
async function readBar(web, ctx, slug, want) {
  const file = join(ctx.evidence, `web-pptx-${slug}.png`);
  await web.page.screenshot({ path: file, clip: BAR_STRIP });
  return holds(file, want);
}

/// Waits until the message bar reads all of `want`; fails with what it read.
async function waitBar(web, ctx, slug, want, ms = 30000) {
  const end = Date.now() + ms;
  let last;
  for (let i = 0; Date.now() < end; i++) {
    last = await readBar(web, ctx, slug, want);
    if (last.missing.length === 0) return;
    // The page draws a frame on an input: the pointer moves over the slide meanwhile, as a person's.
    await web.page.mouse.move(VIEWPORT.width / 2 + (i % 2), VIEWPORT.height - 120);
    await sleep(500);
  }
  throw new Error(`the bar does not read ${JSON.stringify(last.missing)}; it reads 「${last.text}」`);
}

/// Opens the PPTX file `file` in a new page and waits for its faces.
async function openFile(ctx, file) {
  const web = await WebPage.open(ctx);
  await web.pickFile(file);
  await web.waitMark("slideglance-faces-settled");
  await web.page.mouse.move(VIEWPORT.width / 2, VIEWPORT.height - 120);
  await sleep(1500);
  return web;
}

/// A stroke through the shares `points` of the slide `slide`.
async function stroke(page, slide, points) {
  const at = points.map(([x, y]) => ({
    x: slide.left + x * (slide.right - slide.left),
    y: slide.top + y * (slide.bottom - slide.top),
  }));
  await page.mouse.move(at[0].x, at[0].y);
  await page.mouse.down();
  for (const p of at.slice(1)) await page.mouse.move(p.x, p.y, { steps: 3 });
  await page.mouse.up();
  await sleep(800);
}

/// Draws one pen stroke in the normal view: the toolbar's 「그리기」 (the page's row under the page
/// bar, after the three views) opens the ink bar with the pen on.
async function ink(web, ctx, slug) {
  const clean = readPng((await web.shot(join(ctx.evidence, `web-pptx-${slug}-clean.png`))).file);
  const { slide } = slideInArea(clean, clean.width / VIEWPORT.width);
  await web.click(628, 61);
  await sleep(500);
  await stroke(web.page, slide, [[0.2, 0.3], [0.3, 0.32], [0.4, 0.3]]);
}

/// Gives ⇧⌘S and returns the package the browser received, written to a file.
async function exportPackage(web) {
  const download = web.page.waitForEvent("download", { timeout: 120000 });
  await web.press("Meta+Shift+S");
  const file = await download;
  return { name: file.suggestedFilename(), path: await file.path() };
}

/// A copy of the feature deck's PPTX of kind `kind` (desktop/package_decks.py) as `${DECK_NAME}.pptx`
/// in a new scratch folder.
function packageDeck(ctx, kind) {
  const file = join(ctx.folder(kind), `${DECK_NAME}.pptx`);
  execFileSync("python3", ["-I", join(HERE, "..", "desktop", "package_decks.py"), kind, ctx.decks.featurePptx, file], { stdio: "pipe" });
  return file;
}

/// The password the encrypted copy is given.
const PASSWORD = "tika2026";

export const pptxExportScenarios = [
  {
    // The package is named for the presentation and the bar says so.
    id: "web/pptx-export-done",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.featurePptx, `${DECK_NAME}.pptx`);
      await usingPage(await openFile(ctx, deck), async (web) => {
        await ink(web, ctx, "done");
        const received = await exportPackage(web);
        check(received.name === `${DECK_NAME}.pptx`, `the download is named ${received.name}`);
        check(entries(received.path).some((n) => n.startsWith("ppt/ink/")), "the package holds no ink part");
        await waitBar(web, ctx, "done", [ctx.t("viewer-pptx-downloaded", { file: `${DECK_NAME}.pptx` })]);
      });
    },
  },
  {
    // A package with a digital signature over the slides the ink changes: the signature is left out
    // of the package handed over, and the warning bar says so.
    id: "web/pptx-export-signature",
    async run(ctx) {
      const file = packageDeck(ctx, "signed");
      check(entries(file).includes("_xmlsignatures/sig1.xml"), "the signed deck holds no signature");
      await usingPage(await openFile(ctx, file), async (web) => {
        await ink(web, ctx, "signature");
        const received = await exportPackage(web);
        const names = entries(received.path);
        check(!names.some((n) => n.startsWith("_xmlsignatures/")), "the exported package still holds the signature");
        check(names.some((n) => n.startsWith("ppt/ink/")), "the package holds no ink part");
        await waitBar(web, ctx, "signature", [ctx.t("viewer-signature-dropped")]);
      });
    },
  },
  {
    // A package protected with a password is protected again with it at the export; a browser that
    // gives no random bytes for the new salts leaves the package unwritten, and the error bar says why.
    id: "web/pptx-export-failure",
    async run(ctx) {
      if (!ctx.encryptPptx) throw new Error("no encrypt_pptx example beside the release binary");
      const file = join(ctx.folder("encrypted"), `${DECK_NAME}.pptx`);
      execFileSync(ctx.encryptPptx, [ctx.decks.featurePptx, file, PASSWORD]);
      const web = await WebPage.open(ctx);
      await usingPage(web, async (web) => {
        await web.pickFile(file);
        // The dialog asks for the password; the field has the keyboard.
        await sleep(4000);
        await web.shot(join(ctx.evidence, "web-pptx-password.png"));
        await web.page.keyboard.type(PASSWORD);
        await web.page.keyboard.press("Enter");
        await web.waitMark("slideglance-faces-settled");
        await web.page.mouse.move(VIEWPORT.width / 2, VIEWPORT.height - 120);
        await sleep(1500);
        await ink(web, ctx, "failure");
        // The browser gives no random bytes from here on.
        await web.page.evaluate(() => {
          Object.defineProperty(Crypto.prototype, "getRandomValues", {
            configurable: true,
            value() {
              throw new Error("no random bytes");
            },
          });
        });
        const download = web.page.waitForEvent("download", { timeout: 8000 }).then(() => true, () => false);
        await web.press("Meta+Shift+S");
        check(!(await download), "a package was handed over though no random bytes were given");
        await waitBar(web, ctx, "failure", [ctx.t("viewer-pptx-failure", { reason: ctx.t("viewer-reason-no-random") })]);
      });
    },
  },
];
