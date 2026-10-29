// A presentation's builds and its place on the desktop, as a person meets them (viewer.md
// 「상태와 문구」 빌드와 오류, 바깥 변경, 글꼴): the first build running, a source that does not
// build and is fixed, one that breaks after it built, a presentation without slides, a slide that
// cannot be drawn, the folder or the file moved away, the program writing the presentation, and
// slides drawn in a font installed on the machine.

import { execFileSync, spawn } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { DECK_NAME, check, position, settle, start, using, waitPosition } from "./helpers.mjs";

/// The bars and the title bar of the window, which every frame shares.
const BARS = [
  [0, 0, 1600, 73],
  [0, 973, 1600, 27],
];
/// The message bar strip at the top of the slide area, with the bars.
const BARS_AND_MESSAGE = [...BARS, [252, 73, 1348, 44]];
/// The slide area's middle, where a notice stands.
const NOTICE = [[252, 300, 1348, 260]];

const TEXT_REASON =
  "the mockup is HTML in Chrome's text renderer and the app draws Selawik and Noto Sans CJK in egui: glyph shapes and word widths differ";

/// Replaces `from` with `to` once in the file `path`, failing when it is not there.
function edit(path, from, to) {
  const text = readFileSync(path, "utf8");
  check(text.includes(from), `${path} has no ${JSON.stringify(from)}: the deck changed under the scenario`);
  writeFileSync(path, text.replace(from, to));
}

/// The quarterly deck's motion slide (6) given a geometry its schema does not list: the deck
/// does not build, and the error stands on slide 6.
const BREAK = ['geometry="rect" fill={{ scheme: "accent2" }}', 'geometry="no-such-geometry" fill={{ scheme: "accent2" }}'];
const BROKEN = ["slides", "motion.tsx"];
/// A second value the schema refuses on the same slide: the frame's list holds two errors.
const BREAK_TOO = ['geometry="ellipse" fill={{ scheme: "accent3" }}', 'geometry="no-such-oval" fill={{ scheme: "accent3" }}'];

/// Starts a process that holds the write lock of the presentation folder `deck` as a writer
/// holds it (`flock`, then its pid and `program` written), until it is killed; resolves once
/// the lock is held.
async function holdLock(deck, program) {
  const dir = join(deck, ".slideglance");
  mkdirSync(dir, { recursive: true });
  const script = `
import fcntl, os, sys, time
f = open(sys.argv[1], "w")
fcntl.flock(f, fcntl.LOCK_EX)
f.write("pid %d\\nprogram %s\\n" % (os.getpid(), sys.argv[2]))
f.flush()
print("held", flush=True)
time.sleep(600)
`;
  const child = spawn("python3", ["-I", "-c", script, join(dir, "lock"), program], { stdio: ["ignore", "pipe", "inherit"] });
  await new Promise((resolve, reject) => {
    child.stdout.once("data", resolve);
    child.once("exit", (code) => reject(new Error(`the lock holder ended (${code})`)));
  });
  return child;
}

/// Rewrites the PPTX `file` in place so its slide `n` fills its first shape with a preset
/// colour no table holds: the file reads, and that slide cannot be drawn.
function breakSlide(file, n) {
  const script = `
import sys, zipfile
path, part = sys.argv[1], "ppt/slides/slide%s.xml" % sys.argv[2]
with zipfile.ZipFile(path) as z:
    parts = [(i.filename, z.read(i.filename)) for i in z.infolist()]
out = []
for name, data in parts:
    if name == part:
        text = data.decode("utf-8")
        at = text.index("<p:spPr>") + len("<p:spPr>")
        text = text[:at] + '<a:solidFill><a:prstClr val="noSuchColour"/></a:solidFill>' + text[at:]
        data = text.encode("utf-8")
    out.append((name, data))
with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
    for name, data in out:
        z.writestr(name, data)
`;
  execFileSync("python3", ["-I", "-c", script, file, String(n)]);
}

export const buildScenarios = [
  {
    id: "desktop/build-building",
    async run(ctx) {
      // The feature deck folder takes long enough to build that its first build is seen: the
      // slide area says it is being made and the status line how far it has come.
      const deck = ctx.copy(ctx.decks.featureFolder, DECK_NAME);
      // The module counts a while before it returns the deck, so the first build is still
      // running when the window is read, however fast the machine builds.
      const entry = join(deck, "deck.tsx");
      writeFileSync(entry, `${readFileSync(entry, "utf8")}\nlet slow = 0;\nfor (let i = 0; i < 400000000; i++) slow += i % 7;\nexport const counted = slow;\n`);
      await using(await start(ctx, { args: [deck] }), async (app) => {
        const title = ctx.t("viewer-making-title");
        await app.waitFor({ role: "AXStaticText", contains: title }, `「${title}」`, 30000);
        const shot = await app.capture(join(ctx.evidence, "desktop-build-building.png"));
        ctx.rec.notes.push("the first build's notice was on the screen");
        await ctx.compare(ctx.rec, shot, "뷰어 · 프레젠테이션을 빌드하는 중", {
          regions: [BARS[0]],
          reason: `${TEXT_REASON}; the title bar and the toolbar only: the status line and the hatched list follow the build's step, which moves while it is captured`,
        });
        await app.until("the slides", async () => (await position(ctx, app))?.[1] > 1, 120000);
        check(!(await app.find({ role: "AXStaticText", contains: title })), "the notice stayed after the build");
      });
    },
  },
  {
    id: "desktop/build-failed",
    async run(ctx) {
      // A source that does not build: the notice and its list of errors, 「오류 n」 in the status
      // bar; fixed, the folder watched builds it and the slides are shown.
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      const slide = join(deck, ...BROKEN);
      edit(slide, ...BREAK);
      edit(slide, ...BREAK_TOO);
      await using(await start(ctx, { args: [deck] }), async (app) => {
        const title = ctx.t("viewer-slides-build-failed-title");
        await app.waitFor({ role: "AXStaticText", contains: title }, `「${title}」`, 60000);
        const errors = ctx.t("viewer-status-errors", { count: 2 });
        await app.waitFor({ role: "AXStaticText", contains: errors }, `「${errors}」`);
        check((await app.texts()).some((t) => t.text.startsWith("슬라이드 6")), "no error is placed on slide 6");
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-build-failed.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 빌드하지 못한 프레젠테이션", {
          regions: BARS,
          reason: `${TEXT_REASON}; the bars only: the frame's errors are the example deck's`,
        });
        edit(slide, BREAK[1], BREAK[0]);
        edit(slide, BREAK_TOO[1], BREAK_TOO[0]);
        await waitPosition(ctx, app, 1);
      });
    },
  },
  {
    id: "desktop/build-broken",
    async run(ctx) {
      // A deck that built breaks: its slides stay and the bar names the slide being fixed.
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await waitPosition(ctx, app, 1);
        edit(join(deck, ...BROKEN), ...BREAK);
        const details = ctx.t("viewer-refresh-details");
        await app.waitFor({ role: "AXButton", name: details }, "the bar's 「자세히」", 30000);
        const texts = (await app.texts()).map((t) => t.text);
        check(texts.some((t) => t.startsWith("슬라이드 6") && t.includes("고치는 중이라")), `the bar names no slide: ${texts.join(" | ")}`);
        check((await position(ctx, app))?.[1] === 7, "the slides built before did not stay");
      });
    },
  },
  {
    id: "desktop/build-no-slides",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      writeFileSync(
        join(deck, "deck.tsx"),
        `import { Presentation } from "@slideglance/components";
import { CorporateMaster } from "./masters/corporate";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <CorporateMaster />
  </Presentation>
);
`,
      );
      await using(await start(ctx, { args: [deck] }), async (app) => {
        const title = ctx.t("viewer-slides-empty-title");
        await app.waitFor({ role: "AXStaticText", contains: title }, `「${title}」`, 60000);
        const at = ctx.t("viewer-slide-position", { number: 0, count: 0 });
        await app.waitFor({ role: "AXStaticText", contains: at }, `「${at}」`);
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-build-no-slides.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 슬라이드 없는 프레젠테이션", {
          regions: [...BARS, ...NOTICE],
          reason: `${TEXT_REASON}; the bars and the notice`,
        });
      });
    },
  },
  {
    id: "desktop/build-slide-failed",
    async run(ctx) {
      // The PPTX's third slide cannot be drawn: its place holds the card with why, the others
      // draw, and a show moves past it.
      const file = join(ctx.folder("slide-failed"), `${DECK_NAME}.pptx`);
      copyFileSync(ctx.decks.featurePptx, file);
      breakSlide(file, 3);
      await using(await start(ctx, { args: [file] }), async (app) => {
        await app.until("the PPTX slides", async () => (await position(ctx, app))?.[1] > 3, 60000);
        await app.press({ role: "AXGroup", name: "3" });
        await waitPosition(ctx, app, 3);
        const card = await app.waitFor({ role: "AXImage", contains: "그리지 못했습니다" }, "the card in the slide's place", 30000);
        ctx.rec.notes.push(`card: ${card.title ?? card.description}`);
        await settle(800);
        const shot = await app.capture(join(ctx.evidence, "desktop-slide-failed.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 그리지 못한 슬라이드", {
          regions: BARS,
          reason: `${TEXT_REASON}; the bars only: the frame's slides are the example deck's`,
        });
        await app.press({ role: "AXGroup", name: "4" });
        await waitPosition(ctx, app, 4);
      });
    },
  },
  {
    id: "desktop/build-folder-gone",
    async run(ctx) {
      // The folder moved away: the bar with 「다시 열기…」, the slides kept; back, the bar goes.
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      const moved = `${deck}-옮김`;
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await waitPosition(ctx, app, 1);
        renameSync(deck, moved);
        const sentence = ctx.t("viewer-external-folder-missing-message");
        await app.waitFor({ role: "AXStaticText", contains: sentence }, `the bar 「${sentence}」`, 30000);
        await app.waitFor({ role: "AXButton", name: ctx.t("viewer-external-reopen") });
        check((await position(ctx, app))?.[1] === 7, "the slides drawn before did not stay");
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-folder-gone.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 프레젠테이션 폴더가 없어짐", {
          regions: BARS_AND_MESSAGE,
          reason: `${TEXT_REASON}; the bars and the message bar only`,
        });
        renameSync(moved, deck);
        await app.waitGone({ role: "AXStaticText", contains: sentence }, "the bar to go once the folder is back", 30000);
      });
    },
  },
  {
    id: "desktop/build-pptx-gone",
    async run(ctx) {
      const folder = ctx.folder("pptx-gone");
      const file = join(folder, `${DECK_NAME}.pptx`);
      const kept = join(folder, "kept.pptx");
      copyFileSync(ctx.decks.featurePptx, file);
      copyFileSync(file, kept);
      await using(await start(ctx, { args: [file] }), async (app) => {
        await app.until("the PPTX slides", async () => (await position(ctx, app))?.[1] > 1, 60000);
        rmSync(file);
        const sentence = ctx.t("viewer-external-pptx-missing-message");
        await app.waitFor({ role: "AXStaticText", contains: sentence }, `the bar 「${sentence}」`, 30000);
        await app.waitFor({ role: "AXButton", name: ctx.t("viewer-external-reopen") });
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-pptx-gone.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · PPTX 파일이 없어짐", {
          regions: BARS_AND_MESSAGE,
          reason: `${TEXT_REASON}; the bars and the message bar only`,
        });
        renameSync(kept, file);
        await app.waitGone({ role: "AXStaticText", contains: sentence }, "the bar to go once the file is back", 30000);
      });
    },
  },
  {
    id: "desktop/build-writer",
    async run(ctx) {
      // The editor holds the folder's write lock: 「편집기에서 고치는 중」 while it does.
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      const holder = await holdLock(deck, "slideglance");
      try {
        await using(await start(ctx, { args: [deck] }), async (app) => {
          await waitPosition(ctx, app, 1);
          const editing = ctx.t("viewer-status-editing", { name: ctx.t("viewer-status-editor-name") });
          await app.waitFor({ role: "AXStaticText", contains: editing }, `「${editing}」`, 30000);
          holder.kill("SIGKILL");
          // The lock goes with the process; the file left behind names no holder.
          writeFileSync(join(deck, ".slideglance", "lock"), "");
          await app.waitGone({ role: "AXStaticText", contains: editing }, "the writer's name to go", 30000);
        });
      } finally {
        holder.kill("SIGKILL");
      }
    },
  },
  {
    id: "desktop/build-installed-fonts",
    async run(ctx) {
      // A face the app set lacks, installed in the user's fonts folder, draws the deck's body
      // text: 「이 컴퓨터의 글꼴 1」 and its popover; 「설정에서 끄기」 opens 설정 › 글꼴, and
      // turning the setting off draws without it.
      const home = ctx.folder("home-installed");
      const fonts = join(home, "Library", "Fonts");
      mkdirSync(fonts, { recursive: true });
      copyFileSync(ctx.decks.restrictedFont, join(fonts, "DejaVuSans.ttf"));
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      edit(join(deck, "theme.ts"), 'minorFont: { latin: { typeface: "Calibri" }', 'minorFont: { latin: { typeface: "DejaVu Sans" }');
      await using(await start(ctx, { home, args: [deck] }), async (app) => {
        await waitPosition(ctx, app, 1);
        const prefix = ctx.t("viewer-status-fonts-installed", { count: 0 }).replace(/\s*0$/, "");
        // The deck's slides drawn ahead read the installed face; a capture tells what showed
        // when they never do.
        let name;
        try {
          const indicator = await app.waitFor({ role: "AXButton", contains: prefix }, `「${prefix} n」`, 30000);
          name = indicator.title || indicator.description;
          ctx.rec.notes.push(`indicator: ${name}`);
        } catch (e) {
          await app.capture(join(ctx.evidence, "desktop-installed-fonts-missing.png"));
          ctx.rec.notes.push(`texts: ${(await app.texts()).map((t) => t.text).join(" | ")}`);
          throw e;
        }
        await app.press({ role: "AXButton", name });
        const title = ctx.t("viewer-fonts-installed-title");
        await app.until(`the popover 「${title}」`, async () => (await app.texts()).some((t) => t.text === title));
        const rows = (await app.texts()).map((t) => t.text).filter((t) => t.startsWith("DejaVu Sans"));
        check(rows.length > 0, "the popover names no DejaVu Sans");
        ctx.rec.notes.push(`rows: ${rows.join(" | ")}`);
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-installed-fonts.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 이 컴퓨터의 글꼴", {
          regions: BARS,
          // Measured 5.8%: the deck also draws 「글꼴 대체 n」, which the frame does not, and the
          // machine's own Arial answers beside DejaVu Sans.
          tolerance: 0.07,
          reason: `${TEXT_REASON}; the bars only: the frame's rows are the example deck's fonts`,
        });
        const off = ctx.t("viewer-fonts-installed-turn-off");
        await app.press({ contains: off });
        const setting = ctx.t("viewer-settings-installed-fonts");
        await app.waitFor({ contains: setting }, `the setting 「${setting}」`);
        await app.press({ contains: setting });
        await app.press({ contains: ctx.t("viewer-settings-back") });
        await app.waitGone({ role: "AXButton", name }, "the indicator to go with the installed fonts off", 60000);
      });
    },
  },
];
