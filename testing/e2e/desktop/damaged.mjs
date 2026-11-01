// Opening a damaged PPTX file, a binary presentation and a file from before PowerPoint 97 on the
// desktop, and hiding a slide of a signed file (viewer.md 「열기」, 「슬라이드 숨기기」): the damaged
// file named on the command line asks before it is repaired in 「프레젠테이션 복구」, 「취소」
// keeps the start page, 「복구」 opens the slides and a bar says so; a `.ppt` opens as a PPTX file
// does; a file from before PowerPoint 97 is refused with its sentence; and hiding a slide of a
// signed file writes the slide, drops the signature and says so (desktop/package_decks.py writes
// the damaged, signed and old decks).

import { execFileSync } from "node:child_process";
import { copyFileSync, readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { BARS, BARS_AND_MESSAGE, TEXT_REASON } from "./opening.mjs";
import { DECK_NAME, check, dialogRect, label, menu, position, settle, start, title, using, waitPosition } from "./helpers.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));

/// The file the frames name.
const FILE = "2026 사업계획";

/// A deck of `kind` (desktop/package_decks.py) written from the feature deck's PPTX as `name`
/// in a new scratch folder.
function packageDeck(ctx, kind, folder, name) {
  const file = join(ctx.folder(folder), name);
  execFileSync("python3", ["-I", join(HERE, "package_decks.py"), kind, ctx.decks.featurePptx, file], { stdio: "pipe" });
  return file;
}

/// Waits for 「프레젠테이션 복구」 and checks that it names the file.
async function asked(ctx, app) {
  await app.waitFor({ role: "AXStaticText", value: ctx.t("viewer-repair-question", { name: `${FILE}.pptx` }) }, "「프레젠테이션 복구」", 60000);
}

/// The dialog's 「복구」, the last one published (the bar and the toolbar have none).
async function repair(ctx, app) {
  const button = { role: "AXButton", name: ctx.t("viewer-repair-do") };
  await app.press(button, (await app.all(button)).length - 1);
}

/// The names of the entries of the package `file`.
function entries(file) {
  return execFileSync("unzip", ["-Z1", file], { encoding: "utf8" }).split("\n").filter(Boolean);
}

export const damagedScenarios = [
  {
    id: "desktop/open-damaged",
    async run(ctx) {
      const file = packageDeck(ctx, "damaged", "damaged", `${FILE}.pptx`);
      const before = readFileSync(file);
      await using(await start(ctx, { args: [file] }), async (app) => {
        await asked(ctx, app);
        await settle();
        let shot = await app.capture(join(ctx.evidence, "desktop-repair.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 복구", {
          regions: [...BARS, await dialogRect(app)],
          reason: `${TEXT_REASON}; the bars and the dialog only (the start page under it is held by desktop/start-page)`,
        });
        // 「취소」 keeps the start page.
        await app.press({ role: "AXButton", name: ctx.t("viewer-repair-cancel") });
        await app.waitGone({ role: "AXStaticText", value: ctx.t("viewer-repair-question", { name: `${FILE}.pptx` }) }, "the question to close on 「취소」");
        check((await title(app)) === ctx.t("viewer-window-title"), `「취소」 left ${await title(app)}`);
      });
      await using(await start(ctx, { args: [file] }), async (app) => {
        await asked(ctx, app);
        await repair(ctx, app);
        await app.until("the slides", async () => (await position(ctx, app))?.[1] > 1, 60000);
        const expected = ctx.t("viewer-window-title-open", { name: FILE });
        check((await title(app)) === expected, `the window title is ${await title(app)}, not ${expected}`);
        const done = ctx.t("viewer-repair-done", { name: `${FILE}.pptx` });
        await app.waitFor({ role: "AXStaticText", value: done }, `the bar 「${done}」`);
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-repaired.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 복구함", {
          regions: BARS_AND_MESSAGE,
          reason: `${TEXT_REASON}; the bars and the message bar only (the body is V10's)`,
        });
      });
      check(Buffer.compare(before, readFileSync(file)) === 0, "opening the damaged file changed it");
    },
  },
  {
    id: "desktop/open-binary",
    async run(ctx) {
      // A binary presentation opens as a PPTX file does, read-only and with no question.
      const folder = ctx.folder("binary");
      const file = join(folder, `${DECK_NAME}.ppt`);
      copyFileSync(join(HERE, "../../../crates/slideglance-viewer/tests/fixtures/binary/text_shapes.ppt"), file);
      const before = readFileSync(file);
      await using(await start(ctx, { args: [file] }), async (app) => {
        await app.until("the slides of the binary presentation", async () => (await position(ctx, app))?.[1] >= 1, 60000);
        const expected = ctx.t("viewer-window-title-open", { name: DECK_NAME });
        check((await title(app)) === expected, `the window title is ${await title(app)}, not ${expected}`);
        check(!(await app.find({ role: "AXStaticText", value: ctx.t("viewer-repair-title") })), "a binary presentation asked to be repaired");
      });
      check(Buffer.compare(before, readFileSync(file)) === 0, "opening the binary presentation changed it");
      check(JSON.stringify(readdirSync(folder)) === JSON.stringify([`${DECK_NAME}.ppt`]), "opening the binary presentation wrote beside it");

      // A file from before PowerPoint 97 is refused with its sentence, and the start page stays.
      const old = packageDeck(ctx, "old", "old-format", `${FILE}.ppt`);
      await using(await start(ctx, { args: [old] }), async (app) => {
        const reason = ctx.t("viewer-reason-old-format");
        const bar = ctx.t("viewer-open-pptx", { reason });
        await app.waitFor({ role: "AXStaticText", value: bar }, `the bar 「${bar}」`, 60000);
        check((await title(app)) === ctx.t("viewer-window-title"), `the refusal left ${await title(app)}`);
      });
    },
  },
  {
    id: "desktop/hide-signed",
    async run(ctx) {
      const file = packageDeck(ctx, "signed", "signed", `${FILE}.pptx`);
      check(entries(file).includes("_xmlsignatures/sig1.xml"), "the signed deck holds no signature");
      await using(await start(ctx, { args: [file] }), async (app) => {
        await app.until("the slides", async () => (await position(ctx, app))?.[1] > 1, 60000);
        await waitPosition(ctx, app, 1);
        await menu(app, label(ctx, "hide-slide"));
        const warning = ctx.t("viewer-signature-dropped");
        await app.waitFor({ role: "AXStaticText", value: warning }, `the bar 「${warning}」`, 60000);
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-hide-signed.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 서명을 제거함", {
          regions: [BARS[0]],
          reason: `${TEXT_REASON}; the title bar and the toolbar alone (the bar's words are read from the window above), the frame's slides being the example deck's`,
        });
        check(!entries(file).some((n) => n.startsWith("_xmlsignatures/")), "the signature is still in the file");
        const slide = execFileSync("unzip", ["-p", file, "ppt/slides/slide1.xml"], { encoding: "utf8" });
        check(/<p:sld [^>]*show="0"/.test(slide), "the slide's state is not written into the file");
      });
    },
  },
];
