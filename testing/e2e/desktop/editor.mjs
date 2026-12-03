// 「편집기에서 열기」 (viewer.md 「상태와 문구」 빌드와 오류): the page of a presentation that did
// not build offers the editor app only when it is installed, hands it the folder that is open when
// pressed, and says so when the editor does not take it. The editor is a separate private app, so a
// stand-in app that records the folders it is handed (fake-editor.swift) is installed in the
// scratch HOME's Applications folder, where the viewer looks for an installed app.

import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { check, settle, start, using } from "./helpers.mjs";
import { commandLine } from "./registry.mjs";
import { BARS_AND_MESSAGE } from "./opening.mjs";
import { fileURLToPath } from "node:url";
import { dirname } from "node:path";

const HERE = dirname(fileURLToPath(import.meta.url));
const DECK_NAME = "분기 보고";
const EDITOR_APP = "SlideGlance Editor.app";
const TEXT_REASON =
  "the mockup is HTML in Chrome's text renderer and the app draws Selawik and Noto Sans CJK in egui: glyph shapes and word widths differ";

/// The quarterly deck with two shapes of its motion slide given a geometry its schema does not
/// list: it does not build, and the frame's 「오류 2」 stands in its status bar.
const BREAKS = [
  ['geometry="rect" fill={{ scheme: "accent2" }}', 'geometry="no-such-geometry" fill={{ scheme: "accent2" }}'],
  ['geometry="ellipse" fill={{ scheme: "accent3" }}', 'geometry="no-such-oval" fill={{ scheme: "accent3" }}'],
];

function brokenDeck(ctx) {
  const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
  const slide = join(deck, "slides", "motion.tsx");
  let text = readFileSync(slide, "utf8");
  for (const [from, to] of BREAKS) {
    check(text.includes(from), `${slide} has no ${JSON.stringify(from)}: the deck changed under the scenario`);
    text = text.replace(from, to);
  }
  writeFileSync(slide, text);
  return deck;
}

/// `path` resolved and composed, as the system writes a Hangul name decomposed.
const resolved = (path) => realpathSync(path).normalize("NFC");

/// The stand-in editors this run installed, by the path of the executable inside each bundle.
const installed = new Set();

/// Ends the stand-in editors this scenario installed that are still running: a stand-in that was
/// started but never handed a folder (the scenario failed before its press reached it) does not
/// end by itself at once. Each pid is ended after its command line has been read back as one of
/// the executables the scenario installed, so no other program is touched.
async function stopEditors() {
  const listed = execFileSync("/bin/ps", ["-axo", "pid=,command="], { encoding: "utf8", maxBuffer: 1 << 26 });
  for (const line of listed.split("\n")) {
    const m = line.match(/^\s*(\d+)\s+(.*)$/);
    if (!m || ![...installed].some((executable) => m[2].startsWith(executable))) continue;
    const pid = Number(m[1]);
    const command = commandLine(pid);
    if (command === null || ![...installed].some((executable) => command.startsWith(executable))) continue;
    try {
      process.kill(pid, "SIGKILL");
    } catch (e) {
      if (e.code !== "ESRCH") throw e;
    }
  }
}

/// The stand-in editor app at `<home>/Applications/SlideGlance Editor.app`, which writes the
/// folders it is handed to `log`.
function installEditor(ctx, home, log) {
  const binary = join(ctx.lane.scratch, "fake-editor");
  if (!existsSync(binary)) execFileSync("swiftc", ["-O", join(HERE, "fake-editor.swift"), "-o", binary]);
  const app = join(home, "Applications", EDITOR_APP);
  installed.add(join(app, "Contents", "MacOS", "fake-editor"));
  mkdirSync(join(app, "Contents", "MacOS"), { recursive: true });
  copyFileSync(binary, join(app, "Contents", "MacOS", "fake-editor"));
  writeFileSync(
    join(app, "Contents", "Info.plist"),
    `<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>fake-editor</string>
<key>CFBundleIdentifier</key><string>dev.typeoffice.typeslides.editor.e2e</string>
<key>CFBundleName</key><string>SlideGlance Editor</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSEnvironment</key><dict><key>EDITOR_LOG</key><string>${log}</string></dict>
<key>CFBundleDocumentTypes</key><array><dict>
<key>CFBundleTypeName</key><string>Folder</string>
<key>CFBundleTypeRole</key><string>Editor</string>
<key>LSItemContentTypes</key><array><string>public.folder</string></array>
</dict></array>
</dict></plist>
`,
  );
  execFileSync("codesign", ["--force", "--sign", "-", app]);
  return app;
}

export const editorScenarios = [
  {
    id: "desktop/editor-open",
    // Whatever the scenario ended with, no stand-in editor it installed is left running.
    cleanup: stopEditors,
    async run(ctx) {
      const title = ctx.t("viewer-slides-build-failed-title");
      const open = ctx.t("viewer-slides-open-in-editor");

      // No editor installed: the page has no button.
      await using(await start(ctx, { home: ctx.folder("home-no-editor"), args: [brokenDeck(ctx)] }), async (app) => {
        await app.waitFor({ role: "AXStaticText", contains: title }, `「${title}」`, 60000);
        await settle();
        check(!(await app.find({ role: "AXButton", name: open })), "the page offers the editor with none installed");
      });

      // An editor installed: the button stands under the hint, and a press hands it the folder.
      const home = ctx.folder("home-editor");
      const log = join(ctx.folder("editor-log"), "handed.txt");
      installEditor(ctx, home, log);
      const deck = brokenDeck(ctx);
      await using(await start(ctx, { home, args: [deck] }), async (app) => {
        await app.waitFor({ role: "AXStaticText", contains: title }, `「${title}」`, 60000);
        await app.waitFor({ role: "AXButton", name: open }, `the button 「${open}」`);
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-build-failed-editor.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 빌드하지 못한 프레젠테이션 · 편집기에서 열기", {
          regions: BARS_AND_MESSAGE,
          reason: `${TEXT_REASON}; the bars only: the frame's errors are the example deck's`,
        });
        await app.press({ role: "AXButton", name: open }, 0, `the button 「${open}」`);
        await app.until("the editor was handed the folder", async () => existsSync(log), 30000);
        const handed = readFileSync(log, "utf8").trim().split("\n");
        check(handed.length === 1, `the editor was handed ${handed.length} folders`);
        check(resolved(handed[0]) === resolved(deck), `the editor was handed ${handed[0]}, not ${deck}`);
        check(!(await app.find({ role: "AXStaticText", contains: ctx.t("viewer-editor-open-failed", { name: DECK_NAME }) })), "a bar says the hand-over failed");
      });

      // An editor that does not take the folder: an error bar names the presentation.
      const failing = ctx.folder("home-editor-failing");
      mkdirSync(join(failing, "Applications", EDITOR_APP), { recursive: true });
      await using(await start(ctx, { home: failing, args: [brokenDeck(ctx)] }), async (app) => {
        await app.waitFor({ role: "AXButton", name: open }, `the button 「${open}」`, 60000);
        await app.press({ role: "AXButton", name: open }, 0, `the button 「${open}」`);
        const sentence = ctx.t("viewer-editor-open-failed", { name: DECK_NAME });
        await app.waitFor({ role: "AXStaticText", contains: sentence }, `the bar 「${sentence}」`, 30000);
        await app.waitFor({ role: "AXStaticText", contains: title }, "the page of the failure stayed");
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-editor-failed.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 편집기에서 열지 못함", {
          regions: BARS_AND_MESSAGE,
          reason: `${TEXT_REASON}; the bars and the message bar only`,
        });
      });
    },
  },
];
