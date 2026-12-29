// Document variants on the desktop (viewer.md 「문서 변형」): the frames' presentation with a
// size and a language axis in its config shows the variant bar under the toolbar; picking 「A4
// 유인물」 and 「English」 builds the presentation in them for this window, leaves its files as
// written, and the PDF export says it exports the variant viewed and writes portrait A4 pages.

import { mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { pick } from "./settings.mjs";
import { BEHIND_DIALOG, DECK_NAME, check, dialogRect, label, settle, start, toFrameSlide, using } from "./helpers.mjs";

const TEXT_REASON =
  "the mockup is HTML in Chrome's text renderer and the app draws Selawik and Noto Sans CJK in egui: glyph shapes and word widths differ";
/// The title bar and the toolbar, and the variant bar under them, in frame points.
const BARS = [
  [0, 0, 1600, 73],
  [0, 73, 1600, 36],
];

/// The deck folder's files and their contents, to tell that a pick wrote nothing.
function written(deck) {
  const out = new Map();
  const walk = (dir) => {
    for (const name of readdirSync(dir)) {
      const path = join(dir, name);
      if (statSync(path).isDirectory()) walk(path);
      else if (!path.endsWith("/.typeslides/lock")) out.set(path, readFileSync(path).toString("base64"));
    }
  };
  walk(deck);
  return out;
}

/// The first page's MediaBox of the PDF at `file`: [width, height] in points.
function mediaBox(file) {
  const m = readFileSync(file).toString("latin1").match(/\/MediaBox\s*\[\s*([\d.]+)\s+([\d.]+)\s+([\d.]+)\s+([\d.]+)\s*\]/);
  return m ? [Number(m[3]) - Number(m[1]), Number(m[4]) - Number(m[2])] : null;
}

export const variantsScenarios = [
  {
    id: "desktop/variants",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.frame, DECK_NAME, "문서");
      const config = join(deck, ".typeslides/config.json");
      const settings = JSON.parse(readFileSync(config, "utf8"));
      settings.variants = {
        size: [{ id: "a4", label: "A4 유인물", width: "21cm", height: "29.7cm" }],
        language: [
          { id: "en", label: "English", lang: "en-US" },
          { id: "ja", label: "日本語", lang: "ja-JP" },
        ],
      };
      writeFileSync(config, JSON.stringify(settings, null, 2));
      const before = written(deck);
      const axis = (key, value) => ctx.t("viewer-variants-axis-label", { axis: ctx.t(key), value });
      const deflt = ctx.t("app-variants-default");
      // The frames' slides are laid out in fonts of the presentation and the app, while this
      // presentation's bullets name Arial, which macOS installs: 설정 › 글꼴 leaves the installed
      // fonts out, so the export has none to tell of.
      const home = ctx.folder("home-variants");
      const data = join(home, "Library", "Application Support", "TypeSlides");
      mkdirSync(data, { recursive: true });
      writeFileSync(join(data, "settings.json"), JSON.stringify({ schema: 1, appearance: "light", installed_fonts: false }));
      await using(await start(ctx, { home, args: [deck] }), async (app) => {
        await toFrameSlide(ctx, app);
        // The axes with options, each at its default; the audience axis has none.
        await app.waitFor({ role: "AXPopUpButton", contains: axis("viewer-variants-axis-size", deflt) }, "「크기: 기본」");
        await app.waitFor({ role: "AXPopUpButton", contains: axis("viewer-variants-axis-language", deflt) }, "「언어: 기본」");
        check(!(await app.find({ role: "AXPopUpButton", contains: ctx.t("viewer-variants-axis-audience") })), "the audience axis has no options and no dropdown");
        await app.waitFor({ role: "AXStaticText", value: ctx.t("viewer-variants-note") }, "the bar's note");

        // The language list open, as the frame draws it.
        const language = await app.find({ role: "AXPopUpButton", contains: ctx.t("viewer-variants-axis-language") });
        await app.press({ role: "AXPopUpButton", name: language.title });
        await app.waitFor({ role: "AXMenuItem", name: "English" }, "the list's 「English」");
        await settle();
        let shot = await app.capture(join(ctx.evidence, "desktop-variants-open.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 문서 변형 보기", {
          regions: BARS,
          reason: `${TEXT_REASON}; the bars only: the frame places its list by hand (left 404, top 142) where the app opens it under its box, whose items are read from the window above`,
        });
        await app.press({ role: "AXMenuItem", name: "English" });
        await app.waitFor({ role: "AXPopUpButton", contains: axis("viewer-variants-axis-language", "English") }, "「언어: English」", 60000);
        await pick(app, ctx.t("viewer-variants-axis-size"), "A4 유인물");
        await app.waitFor({ role: "AXPopUpButton", contains: axis("viewer-variants-axis-size", "A4 유인물") }, "「크기: A4 유인물」", 60000);
        await settle();
        const after = written(deck);
        check(after.size === before.size && [...before].every(([p, b]) => after.get(p) === b), "a pick changed the presentation's files");

        // The export says what it exports and writes the variant's pages.
        await app.press({ role: "AXButton", name: label(ctx, "export-pdf") });
        await app.waitFor({ role: "AXTextField", name: ctx.t("viewer-pdf-file-name") }, "the export dialog");
        const line = ctx.t("viewer-pdf-variant", { names: "A4 유인물 · English" });
        await app.waitFor({ role: "AXStaticText", value: line }, `「${line}」`);
        await settle();
        shot = await app.capture(join(ctx.evidence, "desktop-variants-export.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · PDF로 내보내기 · 문서 변형", {
          regions: [BARS[0], await dialogRect(app)],
          ignore: [...BEHIND_DIALOG, /^보는 문서 변형/, /^언어: /, /^크기: /],
          reason: `${TEXT_REASON}; the toolbar and the dialog only; the frame names one variant (English), this run two`,
        });
        const saved = `${DECK_NAME}.pdf`;
        await app.set({ role: "AXTextField", name: ctx.t("viewer-pdf-file-name") }, saved);
        await app.press({ role: "AXButton", name: ctx.t("viewer-pdf-run") });
        const file = join(dirname(deck), saved);
        const done = ctx.t("app-pdf-done", { file: saved, folder: "문서" });
        await app.waitFor({ role: "AXStaticText", value: done }, `「${done}」`, 60000);
        const box = mediaBox(file);
        check(box && box[1] > box[0] && Math.abs(box[0] - 595.3) < 2, `the PDF's page is ${box}, not portrait A4`);
        await app.press({ role: "AXButton", name: ctx.t("viewer-pdf-close") });
      });
    },
  },
];
