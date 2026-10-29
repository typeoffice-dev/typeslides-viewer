// Hiding slides on the desktop (viewer.md 「슬라이드 숨기기」): the slide list's menu on slide 2
// hides it, which is written into its source (the slide element gets `hidden`), drawn faded in
// 「여러 슬라이드」 and skipped by the show; 「숨긴 슬라이드 표시」 in the menu bar plays it in its
// place; slides picked with ⌘ in the list are hidden and shown again together from the menu
// bar, and the sources are then as they were written.

import { spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { StepError } from "./app.mjs";
import { DECK_NAME, KEY_CODES, chords, check, label, menu, position, settle, start, using, waitPosition, tile } from "./helpers.mjs";

const TEXT_REASON =
  "the mockup is HTML in Chrome's text renderer and the app draws Selawik and Noto Sans CJK in egui: glyph shapes and word widths differ";

/// The menu bar row of command `id`, under its own name.
function row(ctx, id) {
  return label(ctx, id);
}

/// The centre of the slide list's row of slide `n`, in screen points.
async function listRow(app, n) {
  const node = await app.waitFor(tile(n), `the slide list's row ${n}`);
  const [x, y, w, h] = node.frame;
  return [x + w / 2, y + h / 2];
}

/// Holds the presentation folder's write lock from another process, as a program writing the
/// presentation does; answers a function that lets it go.
function holdLock(deck) {
  const script = [
    "import fcntl, os, sys",
    "os.makedirs(sys.argv[1] + '/.slideglance', exist_ok=True)",
    "f = open(sys.argv[1] + '/.slideglance/lock', 'a+')",
    "fcntl.flock(f, fcntl.LOCK_EX | fcntl.LOCK_NB)",
    "f.truncate(0); f.write(f'{os.getpid()}\\ne2e-writer\\n'); f.flush()",
    "print('held', flush=True)",
    "sys.stdin.read()",
  ].join("\n");
  const child = spawn("python3", ["-I", "-c", script, deck], { stdio: ["pipe", "pipe", "inherit"] });
  const held = new Promise((resolve, reject) => {
    child.stdout.once("data", () => resolve());
    child.once("exit", (code) => reject(new StepError(`the lock holder exited (${code})`)));
  });
  return { held, release: () => child.stdin.end() };
}

/// The slide the show stands on, as its slide area names it to a screen reader
/// (「슬라이드 n」), or null before it is drawn.
async function showSlide(ctx, app) {
  const head = ctx.t("viewer-slides-shown", { number: 0 }).replace(/0$/, "");
  for (const node of await app.all({ role: "AXButton", contains: head })) {
    const m = (node.title || node.description || "").match(/^\D*(\d+)$/);
    if (m) return Number(m[1]);
  }
  return null;
}

/// Plays the show from the beginning and moves it on, one press at a time, until it leaves
/// slide 1 (the cover's transition and steps take the first presses), then ends it and checks
/// the slide it stood on, which the normal view shows after it.
async function nextInShow(ctx, app, expected, what) {
  const start = chords(ctx, "from-start")[0];
  await app.waitFor(tile(1), "slide 1 in the list");
  await app.press(tile(1), 0, "slide 1 in the list");
  await waitPosition(ctx, app, 1);
  await app.key(start.code, start.mods, "「처음부터」");
  // The keys go to the show once its window has taken the whole screen: pressed while the
  // window still grows into it, they wait behind the change.
  await app.until("the show on the whole screen", async () => {
    const w = await app.window();
    return w.ok && w.frame[2] > 1600;
  }, 30000);
  await app.until("the show on slide 1", async () => (await showSlide(ctx, app)) === 1, 15000);
  let at = 1;
  for (let presses = 1; presses <= 8 && at === 1; presses++) {
    await app.key(KEY_CODES.ArrowRight, [], "「다음」 in the show");
    await settle();
    at = await showSlide(ctx, app);
  }
  await app.key(KEY_CODES.Escape, [], "「쇼 마침」");
  const after = await app.until("the normal view after the show", async () => (await position(ctx, app))?.[0], 15000);
  check(at !== 1, `${what}: the show never left slide 1`);
  check(at === expected && after === expected, `${what}: the show left slide 1 for slide ${at}, the normal view then shows ${after}`);
}

export const hidingScenarios = [
  {
    id: "desktop/hide-slides",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      const results = join(deck, "slides/results.tsx");
      const charts = join(deck, "slides/charts.tsx");
      const written = [readFileSync(results, "utf8"), readFileSync(charts, "utf8")];
      try {
        await using(await start(ctx, { args: [deck] }), async (app) => {
          await waitPosition(ctx, app, 1);
          const menuRow = (id) => ({ role: "AXButton", name: label(ctx, id) });

          // Another program writing the folder: nothing changes and the bar says why.
          const lock = holdLock(deck);
          try {
            await lock.held;
            await app.key(KEY_CODES.PageDown, [], "slide 2");
            await waitPosition(ctx, app, 2);
            await menu(app, row(ctx, "hide-slide"));
            const failed = ctx.t("viewer-hide-failed", { reason: "" }).trim();
            await app.waitFor({ role: "AXStaticText", contains: failed.slice(0, 12) }, "the bar 「슬라이드를 숨기거나 표시하지 못했습니다」");
            await settle();
            const locked = await app.capture(join(ctx.evidence, "desktop-hide-locked.png"));
            await ctx.compare(ctx.rec, locked, "뷰어 · 슬라이드를 숨기지 못함", { regions: [[0, 0, 1600, 73]], reason: `${TEXT_REASON}; the toolbar alone (the bar's words are read from the window above), the frame's slides being the example deck's` });
            check(!readFileSync(results, "utf8").includes("hidden"), "slide 2's source is untouched while another program writes");
          } finally {
            lock.release();
          }

          // The list's menu on slide 2 picks it and offers 「슬라이드 숨기기」 alone.
          const [x, y] = await listRow(app, 2);
          await app.pointer(x, y);
          await app.pointer(x, y, true, "a secondary press on slide 2 in the list", true);
          await app.waitFor(menuRow("hide-slide"), `the menu row 「${label(ctx, "hide-slide")}」`);
          if (await app.find(menuRow("unhide-slide"))) throw new StepError("the menu offers 「숨기기 취소」 for a slide the show plays");
          await settle();
          const shot = await app.capture(join(ctx.evidence, "desktop-hide-menu.png"));
          await ctx.compare(ctx.rec, shot, "뷰어 · 슬라이드 목록 바로 가기 메뉴", { regions: [[0, 0, 1600, 73]], reason: `${TEXT_REASON}; the toolbar alone, the frame's slides being the example deck's` });
          await app.press(menuRow("hide-slide"), 0, `the menu row 「${label(ctx, "hide-slide")}」`);
          await app.until("slide 2's source to say hidden", async () => readFileSync(results, "utf8").includes("<Slide hidden"));

          // Its menu now offers 「숨기기 취소」 in that place.
          const [hx, hy] = await listRow(app, 2);
          await app.pointer(hx, hy);
          await app.pointer(hx, hy, true, "a secondary press on the hidden slide 2", true);
          await app.waitFor(menuRow("unhide-slide"), `the menu row 「${label(ctx, "unhide-slide")}」`);
          await settle();
          const hiddenMenu = await app.capture(join(ctx.evidence, "desktop-hide-hidden-menu.png"));
          await ctx.compare(ctx.rec, hiddenMenu, "뷰어 · 숨긴 슬라이드 바로 가기 메뉴", { regions: [[0, 0, 1600, 73]], reason: `${TEXT_REASON}; the toolbar alone, the frame's slides being the example deck's` });
          await app.key(KEY_CODES.Escape, [], "closing the menu");

          // 「여러 슬라이드」 names it hidden.
          await menu(app, row(ctx, "sorter"));
          await app.waitFor({ role: "AXGroup", name: ctx.t("viewer-slide-hidden", { number: 2 }) }, "slide 2 named hidden in 「여러 슬라이드」");
          await settle();
          const sorter = await app.capture(join(ctx.evidence, "desktop-hide-sorter.png"));
          ctx.rec.notes.push(`sorter with slide 2 hidden: ${sorter}`);
          await menu(app, row(ctx, "normal"));
          await waitPosition(ctx, app, 2, "slide 2 still shown in the normal view");

          // The show skips it; with 「숨긴 슬라이드 표시」 on, it plays it in its place.
          await nextInShow(ctx, app, 3, "the show past slide 1 stands on slide 3");
          // On in the settings' 「슬라이드 쇼」, off
          // from the menu bar.
          await menu(app, ctx.ko.get("viewer-command-settings.menu"));
          await app.waitFor({ role: "AXRadioButton", name: ctx.t("viewer-settings-section-show") }, "the settings' 「슬라이드 쇼」");
          await app.press({ role: "AXRadioButton", name: ctx.t("viewer-settings-section-show") });
          const checkbox = await app.waitFor({ role: "AXCheckBox", contains: ctx.t("viewer-settings-show-hidden") }, "the checkbox 「숨긴 슬라이드 표시」");
          const boxMatch = { role: "AXCheckBox", name: checkbox.title };
          await settle();
          // Kept as evidence: the frame 「뷰어 · 설정 · 슬라이드 쇼」 draws the section's other rows,
          // which wait for their own task.
          await app.capture(join(ctx.evidence, "desktop-hide-setting.png"));
          await app.press(boxMatch, 0, "the checkbox 「숨긴 슬라이드 표시」");
          await app.press({ role: "AXRadioButton", name: ctx.t("viewer-settings-back") }, 0, "the settings' 「돌아가기」");
          await nextInShow(ctx, app, 2, "with the hidden slides shown, the show past slide 1 stands on slide 2");
          await menu(app, row(ctx, "show-hidden"));
          await nextInShow(ctx, app, 3, "with the setting off again, the show skips slide 2");

          // Slides 2 and 3 picked with ⌘: both hidden, then both shown again.
          const [x2, y2] = await listRow(app, 2);
          await app.pointer(x2, y2);
          await app.pointer(x2, y2, true, "a press on slide 2");
          const [x3, y3] = await listRow(app, 3);
          await app.pointer(x3, y3);
          await app.pointer(x3, y3, true, "a ⌘ press on slide 3", false, ["cmd"]);
          await menu(app, row(ctx, "hide-slide"));
          await app.until("slide 3's source to say hidden", async () => readFileSync(charts, "utf8").includes("<Slide hidden"));
          await menu(app, row(ctx, "unhide-slide"));
          await app.until("both sources as written", async () =>
            readFileSync(results, "utf8") === written[0] && readFileSync(charts, "utf8") === written[1]);
          check(readFileSync(results, "utf8") === written[0], "slide 2's source is as it was written");
        });
      } catch (e) {
        throw e instanceof StepError ? e : new StepError(String(e?.message ?? e));
      }
    },
  },
];
