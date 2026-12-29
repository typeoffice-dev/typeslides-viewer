// 「PDF로 내보내기」 on the desktop: the dialog from each entry, the export and its bar, the
// overwrite question, a folder that cannot be written and 「다시 시도」 (viewer.md 「PDF로
// 내보내기」). 「Finder에서 보기」 and 「열기」 are checked present and not pressed: they hand the
// file to the Finder and the system's PDF app, which would take the screen.

import { chmodSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { BEHIND_DIALOG, DECK_NAME, check, chords, command, dialogRect, label, menu, settle, start, toFrameSlide, using, waitPosition, STATUS_INDICATORS } from "./helpers.mjs";

const TEXT_REASON =
  "the mockup is HTML in Chrome's text renderer and the app draws Selawik and Noto Sans CJK in egui: glyph shapes and word widths differ (1.7% measured on the start page against its own frame)";
const BARS = [
  [0, 0, 1600, 73],
  [0, 973, 1600, 27],
];
const MESSAGE = [252, 73, 1348, 44];

/// The pages of the PDF at `file`.
function pages(file) {
  const text = readFileSync(file).toString("latin1");
  return (text.match(/\/Type\s*\/Page(?![s\w])/g) ?? []).length;
}

/// `face` (a TrueType file) with its OS/2 fsType set to 0x0002: restricted license
/// embedding, which a PDF must not embed.
function restricted(face) {
  const bytes = Buffer.from(face);
  const tables = bytes.readUInt16BE(4);
  for (let i = 0; i < tables; i++) {
    const record = 12 + 16 * i;
    if (bytes.toString("latin1", record, record + 4) === "OS/2") {
      bytes.writeUInt16BE(0x0002, bytes.readUInt32BE(record + 8) + 8);
      return bytes;
    }
  }
  throw new Error("the face has no OS/2 table");
}

function menuRow(ctx, id) {
  for (const m of ctx.commands.menuBar) {
    for (const r of m.rows) if (r.command === id) return ctx.ko.get(r.label ?? command(ctx, id).label);
  }
  return null;
}

async function openDialog(ctx, app, give, how) {
  await give();
  await app.waitFor({ role: "AXTextField", name: ctx.t("viewer-pdf-file-name") }, `the export dialog after ${how}`);
}

export const pdfScenarios = [
  {
    id: "desktop/pdf-export",
    async run(ctx) {
      // The frames' presentation in a folder 「문서」, the one their bars name: five slides,
      // the fourth hidden, so a PDF without hidden slides has four pages.
      const deck = ctx.copy(ctx.decks.frame, DECK_NAME, "문서");
      const folder = dirname(deck);
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await toFrameSlide(ctx, app);
        // The dialog from the toolbar, the menu row and ⇧⌘E, each cancelled.
        const gives = [
          ["the toolbar", () => app.press({ role: "AXButton", name: label(ctx, "export-pdf") })],
          ["the menu row", () => menu(app, menuRow(ctx, "export-pdf"))],
          ["⇧⌘E", () => app.key(chords(ctx, "export-pdf")[0].code, chords(ctx, "export-pdf")[0].mods)],
        ];
        for (const [how, give] of gives) {
          await openDialog(ctx, app, give, how);
          await app.press({ role: "AXButton", name: ctx.t("viewer-pdf-cancel") }, 0, `「취소」 after ${how}`);
          await app.waitGone({ role: "AXTextField", name: ctx.t("viewer-pdf-file-name") }, `the dialog to close after ${how}`);
        }
        await openDialog(ctx, app, gives[0][1], gives[0][0]);
        const name = await app.find({ role: "AXTextField", name: ctx.t("viewer-pdf-file-name") });
        check(name.value === `${DECK_NAME}.pdf`, `the file name starts as ${name.value}`);
        const location = `${ctx.t("viewer-pdf-location")}: ${basename(folder)}`;
        check(await app.find({ role: "AXButton", name: location }), `the location is not the presentation's folder 「${location}」`);
        await app.waitFor({ role: "AXCheckBox", contains: ctx.t("viewer-pdf-hidden", { count: 0 }).split("(")[0].trim() });
        // The second and the third slide name Arial for their bullets, which the app font set
        // lacks and macOS installs. The sentence is read behind the slides it names.
        const installed = ctx.t("viewer-pdf-installed", { name: "Arial" }).split("}").at(-1).trim();
        await app.waitFor({ role: "AXStaticText", contains: installed }, `「${installed}」`, 30000);
        await settle();
        let shot = await app.capture(join(ctx.evidence, "desktop-pdf-dialog.png"));
        const rect = await dialogRect(app);
        await ctx.compare(ctx.rec, shot, "뷰어 · PDF로 내보내기", {
          regions: [...BARS, rect],
          mask: [STATUS_INDICATORS],
          // The frame's example names slides and a font of its own.
          ignore: [...BEHIND_DIALOG, /^슬라이드 1 · 3은 이 컴퓨터에 설치된 글꼴/],
          reason: `${TEXT_REASON}; the bars and the dialog only (the body under it is V10's)`,
        });
        // Export under the name the frames' bars name, typed in as a person would.
        const saved = `${DECK_NAME}.pdf`;
        await app.set({ role: "AXTextField", name: ctx.t("viewer-pdf-file-name") }, saved);
        await app.press({ role: "AXButton", name: ctx.t("viewer-pdf-run") });
        const done = ctx.t("app-pdf-done", { file: saved, folder: basename(folder) });
        await app.waitFor({ role: "AXStaticText", value: done }, `「${done}」`, 60000);
        for (const key of ["app-pdf-reveal", "app-pdf-open"]) {
          await app.waitFor({ role: "AXButton", name: ctx.t(key) }, `the bar's 「${ctx.t(key)}」`);
        }
        const file = join(folder, saved);
        check(readFileSync(file).subarray(0, 5).toString() === "%PDF-", "the saved file is not a PDF");
        check(pages(file) === 4, `the PDF has ${pages(file)} pages for the 4 shown of 5 slides`);
        await settle();
        shot = await app.capture(join(ctx.evidence, "desktop-pdf-done.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · PDF 내보내는 중과 완료", {
          regions: [...BARS, MESSAGE],
          // The frame draws the export's progress beside its bar; this export of 4 pages ends
          // before a capture, and desktop/pdf-progress reads the progress on the feature deck.
          ignore: [/^PDF로 내보내는 중/],
          reason: `${TEXT_REASON}; the bars and the message bar only; the frame's progress is read in desktop/pdf-progress`,
        });
        await app.press({ role: "AXButton", name: ctx.t("viewer-pdf-close") });
        // The same name again: the question, 「취소」 leaves the file, 「바꾸기」 replaces it.
        const before = statSync(file).mtimeMs;
        for (const answer of ["viewer-pdf-cancel", "viewer-pdf-replace"]) {
          await openDialog(ctx, app, gives[2][1], gives[2][0]);
          await app.set({ role: "AXTextField", name: ctx.t("viewer-pdf-file-name") }, saved);
          await app.press({ role: "AXButton", name: ctx.t("viewer-pdf-run") });
          const asked = ctx.t("viewer-pdf-exists", { file: saved, folder: basename(folder) });
          await app.waitFor({ role: "AXStaticText", value: ctx.t("viewer-pdf-exists-title") }, "the overwrite question");
          await app.waitFor({ role: "AXStaticText", value: asked }, `「${asked}」`);
          if (answer === "viewer-pdf-cancel") {
            await settle();
            shot = await app.capture(join(ctx.evidence, "desktop-pdf-exists.png"));
            const q = await dialogRect(app);
            await ctx.compare(ctx.rec, shot, "뷰어 · PDF 덮어쓰기 확인", {
              regions: [...BARS, q],
              mask: [STATUS_INDICATORS],
              ignore: BEHIND_DIALOG,
              reason: `${TEXT_REASON}; the bars and the question only`,
            });
          }
          // The question's own 「취소」 is the last one published (the dialog under it has one).
          const cancels = await app.all({ role: "AXButton", name: ctx.t(answer) });
          await app.press({ role: "AXButton", name: ctx.t(answer) }, cancels.length - 1);
          if (answer === "viewer-pdf-cancel") {
            await app.waitGone({ role: "AXStaticText", value: ctx.t("viewer-pdf-exists-title") });
            check(statSync(file).mtimeMs === before, "「취소」 changed the file");
            const left = await app.find({ role: "AXButton", name: ctx.t("viewer-pdf-cancel") });
            if (left) await app.press({ role: "AXButton", name: ctx.t("viewer-pdf-cancel") });
          } else {
            await app.waitFor({ role: "AXStaticText", value: done }, "the bar after 「바꾸기」", 60000);
            await app.until("the file replaced", async () => statSync(file).mtimeMs > before);
            await app.press({ role: "AXButton", name: ctx.t("viewer-pdf-close") });
          }
        }
        // A folder that cannot be written: the failure bar, nothing left behind, 「다시 시도」.
        const listed = readdirSync(folder).sort();
        chmodSync(folder, 0o555);
        try {
          await openDialog(ctx, app, gives[1][1], gives[1][0]);
          await app.set({ role: "AXTextField", name: ctx.t("viewer-pdf-file-name") }, "막힌.pdf");
          await app.press({ role: "AXButton", name: ctx.t("viewer-pdf-run") });
          const failed = ctx.t("app-pdf-failure", { reason: ctx.t("app-pdf-cause-write-denied") });
          await app.waitFor({ role: "AXStaticText", value: failed }, `「${failed}」`, 60000);
          await app.waitFor({ role: "AXButton", name: ctx.t("app-pdf-retry") });
          check(JSON.stringify(readdirSync(folder).sort()) === JSON.stringify(listed), "the failed export left a file");
          await settle();
          shot = await app.capture(join(ctx.evidence, "desktop-pdf-failed.png"));
          await ctx.compare(ctx.rec, shot, "뷰어 · PDF 내보내기 실패", {
            regions: [...BARS, MESSAGE],
            // The frame's example cause is a slide's effect; this one is the folder, read above.
            ignore: [/^PDF를 만들지 못했습니다/],
            reason: `${TEXT_REASON}; the bars and the message bar only; the bar's sentence is held above, its cause being this run's`,
          });
        } finally {
          chmodSync(folder, 0o755);
        }
        await app.press({ role: "AXButton", name: ctx.t("app-pdf-retry") });
        await app.waitFor({ role: "AXStaticText", value: ctx.t("app-pdf-done", { file: "막힌.pdf", folder: basename(folder) }) }, "the bar after 「다시 시도」", 60000);
        check(pages(join(folder, "막힌.pdf")) === 4, "「다시 시도」 wrote another PDF than the settings asked");
      });
    },
  },
  {
    id: "desktop/pdf-progress",
    async run(ctx) {
      // The feature deck is long enough that the export's progress is seen in the status bar,
      // while the view keeps answering.
      const deck = ctx.copy(ctx.decks.featureFolder, "feature-deck");
      const folder = dirname(deck);
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await waitPosition(ctx, app, 1, "the feature deck's first slide");
        await app.press({ role: "AXButton", name: label(ctx, "export-pdf") });
        await app.waitFor({ role: "AXTextField", name: ctx.t("viewer-pdf-file-name") });
        await app.press({ role: "AXButton", name: ctx.t("viewer-pdf-run") });
        const head = ctx.t("viewer-status-exporting").split("{")[0];
        const progress = await app.waitFor({ role: "AXStaticText", contains: head }, "the export's progress", 30000);
        ctx.rec.notes.push(`progress seen: 「${progress.value}」`);
        // The view answers while it exports: the next slide.
        await app.key(125);
        await waitPosition(ctx, app, 2, "the next slide during the export");
        const doneHead = ctx.t("app-pdf-done", { file: "feature-deck.pdf", folder: basename(folder) });
        await app.waitFor({ role: "AXStaticText", value: doneHead }, "the export's bar", 300000);
        check(readFileSync(join(folder, "feature-deck.pdf")).subarray(0, 5).toString() === "%PDF-", "no PDF saved");
      });
    },
  },
  {
    id: "desktop/pdf-partly",
    async run(ctx) {
      // The titles set in a face whose OS/2 fsType forbids embedding (the builder's DejaVu
      // Sans fixture, so marked, in the presentation's fonts folder): the PDF draws their
      // glyphs as outlines only, and the bar says which pages lost their text layer.
      const deck = ctx.copy(ctx.decks.frame, DECK_NAME, "문서");
      const folder = dirname(deck);
      mkdirSync(join(deck, "fonts"), { recursive: true });
      writeFileSync(join(deck, "fonts", "DejaVuSans.ttf"), restricted(readFileSync(ctx.decks.restrictedFont)));
      const theme = join(deck, "theme.ts");
      const source = readFileSync(theme, "utf8");
      check(source.includes('typeface: "Calibri Light"'), "the quarterly deck's theme changed: its heading face is not where the scenario sets it");
      writeFileSync(theme, source.replace('typeface: "Calibri Light"', 'typeface: "DejaVu Sans"'));
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await toFrameSlide(ctx, app);
        await app.press({ role: "AXButton", name: label(ctx, "export-pdf") });
        await app.waitFor({ role: "AXTextField", name: ctx.t("viewer-pdf-file-name") });
        await app.press({ role: "AXButton", name: ctx.t("viewer-pdf-run") });
        const head = ctx.t("app-pdf-done-partly", { file: `${DECK_NAME}.pdf`, folder: basename(folder), reason: "" }).trim();
        const bar = await app.waitFor({ role: "AXStaticText", contains: head }, "the bar of a PDF saved with a part left out", 60000);
        const outlines = ctx.t("app-pdf-left-out-text", { pages: "" }).trim();
        check(bar.value.includes(outlines), `the bar 「${bar.value}」 does not name the text drawn as outlines`);
        ctx.rec.notes.push(`the bar: 「${bar.value}」`);
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-pdf-partly.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · PDF 일부 내용을 빼고 저장", {
          regions: [...BARS, MESSAGE],
          // The frame's example loses glyphs on pages 3 and 5 and an SVG picture on page 4: the
          // sentence after the file name is the deck's, as are the status bar's indicators.
          mask: [STATUS_INDICATORS, [580, 73, 820, 44]],
          ignore: [/^「분기 보고\.pdf」 파일을 문서 폴더에 저장했습니다\. /],
          reason: `${TEXT_REASON}; the bars and the message bar only; the bar's sentence is held above, its losses being this deck's`,
        });
      });
    },
  },
];
