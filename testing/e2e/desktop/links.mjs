// Links pressed in the slide show (viewer.md 「하이퍼링크와 동작」): the frame deck exported to
// PPTX with the builder's CLI and written once per link with its third slide covered by a clear
// rectangle that runs it (desktop/link_decks.py). The slide show runs on a display added for the
// scenario, 1600 x 900 points as the mockup draws a whole screen, so each screen is held to its
// frame as it stands: the pointer over a link, the slide a slide jump and a custom show reach,
// the questions before a file or another presentation opens and the notices for what is not run
// or not opened. A link to a presentation plays it as a show of its own, unasked (viewer.md
// 「연결된 프레젠테이션」).

import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { StepError } from "./app.mjs";
import { DECK_NAME, KEY_CODES, label, settle, start, toFrameSlide, using } from "./helpers.mjs";
import { SCREEN } from "./presenter.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));

/// What a show frame's slide differs by: the app renders the frame deck, the mockup draws its
/// own HTML picture of the same slide.
const SLIDE_REASON =
  "the slide is the frame deck as the app renders it, the mockup's an HTML drawing of the same slide: shapes, text and the chart differ by their renderers";


/// The paths a dialog shows: this run's deck folder, where the frames show their example's.
const PATHS = [/^\//, /^찾아본 위치: /];

/// The app data the scenario starts the viewer with: the slide show on the added display and no
/// presenter view, so 「현재 슬라이드부터」 puts the show there alone.
export function seedSettings(home) {
  const dir = join(home, "Library", "Application Support", "TypeSlides");
  mkdirSync(dir, { recursive: true });
  writeFileSync(
    join(dir, "settings.json"),
    JSON.stringify({ schema: 1, appearance: "light", show_display: { named: "TypeSlides E2E" }, presenter_view: false }),
  );
}

/// The window of the show standing on the added display.
function showWindow(app) {
  return app.until("the slide show on the added display", async () => {
    // A window on the whole of a display brings a title bar strip above it, which is no window.
    const all = (await app.windows()).filter((x) => x.bounds[1] >= 0 && x.bounds[3] > 40);
    const w = all.find((x) => Math.abs(x.bounds[2] - SCREEN[0]) < 2 && Math.abs(x.bounds[3] - SCREEN[1]) < 2);
    return all.length === 1 && w ? w : null;
  }, 15000);
}


/// Starts the viewer on the link deck `name` in `home`, goes to the third slide and starts the
/// show there; runs `body` with the app and the show's window.
export async function onLink(ctx, home, decks, name, body) {
  await using(await start(ctx, { home, args: [join(decks, `${name}.pptx`)] }), async (app) => {
    await toFrameSlide(ctx, app);
    await app.key(KEY_CODES.Enter, ["cmd"], "「현재 슬라이드부터」");
    const win = await showWindow(app);
    await settle(1500);
    await body(app, win);
  });
}

/// The centre of the window `win`, where the link's rectangle stands.
export function centre(win) {
  const [x, y, w, h] = win.bounds;
  return [x + w / 2, y + h / 2];
}

/// How many times a press is given before the link is held not to answer, and how long each is
/// waited for: a press can be spent while the machine is loaded (the window takes the button
/// down and up before it has seen the pointer over the link), and a person presses again.
const PRESSES = 3;
const PRESS_WAIT_MS = 8000;

/// Presses at the screen point `at` and waits for the node `match`, pressing again when it has
/// not come in `PRESS_WAIT_MS`; every press beyond the first is noted.
export async function pressUntil(ctx, app, at, match, what) {
  for (let n = 1; ; n++) {
    await app.pointer(at[0], at[1], true, "a press on the link");
    try {
      return await app.waitFor(match, what, PRESS_WAIT_MS);
    } catch (e) {
      if (n >= PRESSES) throw e;
      ctx.rec.notes.push(`press ${n} for ${what} was not answered in ${PRESS_WAIT_MS} ms; pressed again`);
    }
  }
}

/// Presses the link (the slide's middle) and waits for `text`.
async function pressLink(ctx, app, win, text) {
  return pressUntil(ctx, app, centre(win), { role: "AXStaticText", contains: text }, `「${text}」 after the press`);
}

/// Holds the dialog over the show to its frame by its words: every text the frame's dialog
/// draws is published by the app (the paths are this run's). Their places are not held: the
/// dialog is the window's one dialog host (typecore-look DialogHost), centred on the screen
/// with its own heights, where the frame's scrim sets its card 33 to 83 pt higher; that host's
/// placement is held by its own frames (「뷰어 · PDF로 내보내기」 and the rest).
async function holdDialog(ctx, app, win, frame, slug) {
  await settle(400);
  const shot = await app.captureWindow(win, join(ctx.evidence, `desktop-link-${slug}.png`));
  const words = (await ctx.mockup.texts(frame)).map((t) => t.text);
  const shown = shot.texts.map((t) => t.text);
  const dialogWords = words.filter((w) => /[가-힣]/.test(w) && !PATHS.some((p) => p.test(w)) && /니다|까\?|확인|취소|열기|위치:/.test(w));
  const missing = dialogWords.filter((w) => !shown.some((s) => s.includes(w)));
  ctx.rec.notes.push(`「${frame}」 dialog words: ${dialogWords.length - missing.length}/${dialogWords.length} shown`);
  if (missing.length) throw new StepError(`「${frame}」: the dialog does not show ${JSON.stringify(missing)}`);
}

/// Holds the show to its frame, the slide compared as its two renderers draw it.
async function holdShow(ctx, app, win, frame, slug, mask = []) {
  // The frames draw the show without its bars, which hide while the pointer rests; the slide
  // is captured once they have.
  await app.waitGone({ role: "AXButton", name: label(ctx, "next") }, "the show's bars hiding", 20000);
  await settle(600);
  // The slide's words are the deck's, published by the slide as the app reads it: the slide is
  // held by its pixels.
  const shot = { ...(await app.captureWindow(win, join(ctx.evidence, `desktop-link-${slug}.png`))), texts: undefined };
  await ctx.compare(ctx.rec, shot, frame, {
    size: SCREEN,
    mask,
    reason: SLIDE_REASON,
    tolerance: 0.25,
  });
}

/// Presses the dialog's button `name` and waits for the dialog to go.
export async function answer(ctx, app, name, gone) {
  await app.press({ role: "AXButton", name });
  await app.waitGone({ role: "AXStaticText", contains: gone }, "the dialog closed");
}

/// The link decks (desktop/link_decks.py) in the scenario's folder `name`, and the frame deck
/// they are made of.
export function writeDecks(ctx, name) {
  if (!ctx.cli) throw new StepError(ctx.cliMissing);
  const decks = ctx.folder(name);
  const frame = ctx.copy(ctx.decks.frame, DECK_NAME);
  const pptx = join(decks, `${DECK_NAME}.pptx`);
  execFileSync(ctx.cli, ["export", frame, pptx], { env: { ...process.env, TYPECORE_FONTS: ctx.lane.fonts }, stdio: "pipe" });
  execFileSync("python3", ["-I", join(HERE, "link_decks.py"), pptx, decks], { stdio: "pipe" });
  return { decks, pptx };
}

export const linkScenarios = [
  {
    id: "desktop/show-links",
    async run(ctx) {
      const display = await ctx.lane.addDisplay(SCREEN[0], SCREEN[1]);
      try {
        const { decks, pptx } = writeDecks(ctx, "link-decks");
        // The presentations the linked decks name: the frame deck itself, and bytes no package
        // holds.
        copyFileSync(pptx, join(decks, "연간 계획.pptx"));
        mkdirSync(join(decks, "손상됨"));
        writeFileSync(join(decks, "손상됨", "연간 계획.pptx"), "not a package");
        copyFileSync(join(decks, "deep-1.pptx"), join(decks, "깊이 1.pptx"));
        copyFileSync(join(decks, "deep-2.pptx"), join(decks, "깊이 2.pptx"));
        copyFileSync(pptx, join(decks, "깊이 3.pptx"));
        const home = ctx.folder("home-links");
        seedSettings(home);
        const t = (id, args) => ctx.t(id, args);

        // A slide jump: the pointing hand over it, then the fifth slide; back goes to the slide
        // before it in the show's order (the fourth is hidden: the third).
        await onLink(ctx, home, decks, "jump", async (app, win) => {
          const [x, y] = centre(win);
          await app.pointer(x, y, false, "the pointer over the link");
          // The system draws the pointer outside the window: the frame's hand is left out.
          await holdShow(ctx, app, win, "뷰어 · 슬라이드 쇼 · 링크 위의 포인터", "pointer", [[1260, 610, 60, 70]]);
          await pressUntil(ctx, app, [x, y], { role: "AXButton", name: t("viewer-slides-shown", { number: 5 }) }, "the fifth slide after the jump");
          await holdShow(ctx, app, win, "뷰어 · 슬라이드 쇼 · 링크로 이동한 뒤", "jumped");
          await app.key(KEY_CODES.ArrowLeft);
          await app.waitFor({ role: "AXButton", name: t("viewer-slides-shown", { number: 3 }) }, "back to the slide before the fifth in the show's order");
          await app.key(KEY_CODES.Escape);
        });

        // A custom show with return: its slide, then back where the link was.
        await onLink(ctx, home, decks, "custom", async (app, win) => {
          const [x, y] = centre(win);
          await pressUntil(ctx, app, [x, y], { role: "AXButton", name: t("viewer-slides-shown", { number: 5 }) }, "the custom show's slide");
          await holdShow(ctx, app, win, "뷰어 · 슬라이드 쇼 · 맞춤 쇼 링크", "custom");
          await app.key(KEY_CODES.ArrowRight);
          await app.waitFor({ role: "AXButton", name: t("viewer-slides-shown", { number: 3 }) }, "back on the slide that held the link after the custom show");
          await app.key(KEY_CODES.Escape);
        });

        // What is not run: a program, a macro, an object's action.
        for (const [name, title, frameName] of [
          ["program", "viewer-link-program-title", "뷰어 · 슬라이드 쇼 · 프로그램 링크"],
          ["macro", "viewer-link-macro-title", "뷰어 · 슬라이드 쇼 · 매크로 링크"],
          ["verb", "viewer-link-verb-title", "뷰어 · 슬라이드 쇼 · 개체 동작 링크"],
        ]) {
          await onLink(ctx, home, decks, name, async (app, win) => {
            await pressLink(ctx, app, win, t(title));
            await holdDialog(ctx, app, win, frameName, name);
            await answer(ctx, app, t("viewer-link-ok"), t(title));
            await app.waitFor({ role: "AXButton", name: t("viewer-slides-shown", { number: 3 }) }, "the show where it was");
            await app.key(KEY_CODES.Escape);
          });
        }

        // A file: asked first with its whole path; opened, it is not there.
        await onLink(ctx, home, decks, "file", async (app, win) => {
          await pressLink(ctx, app, win, t("viewer-link-file-title"));
          await holdDialog(ctx, app, win, "뷰어 · 슬라이드 쇼 · 파일 링크 확인", "file");
          await answer(ctx, app, t("viewer-link-open"), t("viewer-link-file-title"));
          await app.waitFor({ role: "AXStaticText", contains: t("viewer-link-missing-title") }, "the file not found");
          await holdDialog(ctx, app, win, "뷰어 · 슬라이드 쇼 · 링크 대상 없음", "missing");
          await answer(ctx, app, t("viewer-link-ok"), t("viewer-link-missing-title"));
          await app.key(KEY_CODES.Escape);
        });

        // Another presentation: asked first, its slide named; cancelled.
        await onLink(ctx, home, decks, "presentation", async (app, win) => {
          await pressLink(ctx, app, win, t("viewer-link-presentation-title"));
          await holdDialog(ctx, app, win, "뷰어 · 슬라이드 쇼 · 다른 프레젠테이션 링크 확인", "presentation");
          await answer(ctx, app, t("viewer-link-cancel"), t("viewer-link-presentation-title"));
          await app.key(KEY_CODES.Escape);
        });

        // A presentation the show plays: no question, its show on its first slide over the show,
        // Escape back on the slide that held the link.
        await onLink(ctx, home, decks, "linked", async (app, win) => {
          const [x, y] = centre(win);
          await pressUntil(ctx, app, [x, y], { role: "AXButton", name: t("viewer-slides-shown", { number: 1 }) }, "the linked presentation's first slide");
          await app.waitGone({ role: "AXStaticText", contains: t("viewer-link-presentation-title") }, "no question before it plays");
          await app.key(KEY_CODES.Escape);
          await app.waitFor({ role: "AXButton", name: t("viewer-slides-shown", { number: 3 }) }, "back on the slide that held the link");
          await app.key(KEY_CODES.Escape);
        });

        // A presentation that cannot be read: told, and the show stays where it was.
        await onLink(ctx, home, decks, "linked-unreadable", async (app, win) => {
          await pressLink(ctx, app, win, t("viewer-link-unreadable-title"));
          await holdDialog(ctx, app, win, "뷰어 · 슬라이드 쇼 · 연결된 프레젠테이션 열 수 없음", "linked-unreadable");
          await answer(ctx, app, t("viewer-link-ok"), t("viewer-link-unreadable-title"));
          await app.waitFor({ role: "AXButton", name: t("viewer-slides-shown", { number: 3 }) }, "the show where it was");
          await app.key(KEY_CODES.Escape);
        });

        // Two linked shows deep, the link of the deepest one is told and opens nothing.
        await onLink(ctx, home, decks, "linked-deep", async (app, win) => {
          const [x, y] = centre(win);
          for (const depth of [1, 2]) {
            await pressUntil(ctx, app, [x, y], { role: "AXButton", name: t("viewer-slides-shown", { number: 3 }) }, `the linked show ${depth} deep on its third slide`);
            await settle(1500);
          }
          await pressLink(ctx, app, win, t("viewer-link-depth-title"));
          await holdDialog(ctx, app, win, "뷰어 · 슬라이드 쇼 · 연결된 쇼 깊이", "linked-depth");
          await answer(ctx, app, t("viewer-link-ok"), t("viewer-link-depth-title"));
          for (let i = 0; i < 3; i++) await app.key(KEY_CODES.Escape);
        });

        // Refused before the file system is asked: a kind not opened, a place not opened.
        for (const [name, title, frameName] of [
          ["kind", "viewer-link-kind-title", "뷰어 · 슬라이드 쇼 · 열지 않는 파일"],
          ["remote", "viewer-link-remote-title", "뷰어 · 슬라이드 쇼 · 열지 않는 위치"],
        ]) {
          await onLink(ctx, home, decks, name, async (app, win) => {
            await pressLink(ctx, app, win, t(title));
            await holdDialog(ctx, app, win, frameName, name);
            await answer(ctx, app, t("viewer-link-ok"), t(title));
            await app.key(KEY_CODES.Escape);
          });
        }
      } finally {
        await display.stop();
      }
    },
  },
];
