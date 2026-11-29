// The normal view's panes and marks on the desktop: the notes pane folded and opened from each
// entry of 「노트」, the zoomed slide with its scroll bars, the find's results list with a notes
// hit and Esc, the comments pane and a thread pressed, 「방금 바뀜」 after a change from outside,
// the 「보기」 settings, and the sorter's frame.

import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { entries, menuRow, waitShown, zoom } from "./commands.mjs";
import { DECK_NAME, FRAME_SLIDE, KEY_CODES, SIDE_MENU, check, chords, label, menu, settle, start, systemDark, toFrameSlide, using, waitData, waitPosition, STATUS_INDICATORS } from "./helpers.mjs";

const TEXT_REASON =
  "the mockup is HTML in Chrome's text renderer and the app draws Selawik and Noto Sans CJK in egui: glyph shapes and word widths differ (1.7% measured on the start page against its own frame)";

/// The title bar, the toolbar and the status bar of the 1600 × 1000 window (viewer.md 「치수」 창).
const BARS = [[0, 0, 1600, 73], [0, 973, 1600, 27]];

/// Why the slides themselves are left out: the frames draw the mockup's own example slides,
/// the window draws the frame deck's.
const CONTENT_REASON = `${TEXT_REASON}; the slide area and the previews hold the frame deck's slides, not the mockup's example ones, so the bars and the panes are compared`;

/// The notes pane, by its name.
function notesPane(ctx) {
  return { name: ctx.t("viewer-notes-pane-name") };
}

/// The find field.
function findField(ctx) {
  return { role: "AXTextField", name: label(ctx, "find") };
}

/// Searches `text` from the find field.
async function search(ctx, app, text) {
  await app.set(findField(ctx), text);
  await app.focus(findField(ctx));
  await app.key(KEY_CODES.Enter);
}

/// The notes ink of each theme (viewer.md 「색」 노트 글자), as [r, g, b].
const NOTES_INK = { light: [0x00, 0x00, 0x00], dark: [0xff, 0xff, 0xff] };

/// The pixel of the notes pane in `shot` farthest from the pane's background (its top left
/// corner inside the edge), with that background: the core of a glyph.
function notesInk(shot, pane) {
  const { image, scale, frame } = shot;
  const left = Math.round((pane.frame[0] - frame[0]) * scale) + 4;
  const top = Math.round((pane.frame[1] - frame[1]) * scale) + 4;
  const right = Math.round((pane.frame[0] - frame[0] + pane.frame[2]) * scale) - 4;
  const bottom = Math.round((pane.frame[1] - frame[1] + pane.frame[3]) * scale) - 4;
  const at = (x, y) => [0, 1, 2].map((i) => image.data[(y * image.width + x) * 4 + i]);
  const background = at(left, top);
  let farthest = background;
  let best = -1;
  for (let y = top; y < bottom; y++) {
    for (let x = left; x < right; x++) {
      const p = at(x, y);
      const d = p.reduce((sum, v, i) => sum + (v - background[i]) ** 2, 0);
      if (d > best) [best, farthest] = [d, p];
    }
  }
  return { background, farthest };
}

export const normalScenarios = [
  {
    id: "desktop/notes-ink",
    async run(ctx) {
      // In each theme the notes' words are drawn in that theme's notes ink, whatever colour the
      // notes state (the frame deck's notes are dark text from the notes master).
      // The dark theme is the system's: the machine that runs the lane keeps it dark.
      check(systemDark(), "the system's appearance is not dark: the dark notes ink cannot be drawn without changing it");
      for (const theme of ["light", "dark"]) {
        const deck = ctx.copy(ctx.decks.frame, DECK_NAME);
        const home = ctx.folder(`home-notes-${theme}`);
        const data = join(home, "Library", "Application Support", "SlideGlance");
        mkdirSync(data, { recursive: true });
        writeFileSync(join(data, "settings.json"), JSON.stringify({ schema: 1, appearance: theme === "dark" ? "system" : "light" }));
        await using(await start(ctx, { home, args: [deck] }), async (app) => {
          await toFrameSlide(ctx, app);
          const pane = await app.waitFor(notesPane(ctx), "the notes pane, open with the presentation");
          await settle(1500);
          const shot = await app.capture(join(ctx.evidence, `desktop-notes-ink-${theme}.png`));
          const { background, farthest } = notesInk(shot, pane);
          ctx.rec.notes.push(`${theme}: notes ink ${farthest} on ${background}`);
          // The display's colour management moves each channel by a few steps.
          const near = farthest.every((v, i) => Math.abs(v - NOTES_INK[theme][i]) <= 12);
          check(near, `${theme}: the notes' words are ${farthest}, not the notes ink ${NOTES_INK[theme]}`);
        });
      }
    },
  },
  {
    id: "desktop/notes-pane",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.frame, DECK_NAME);
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await toFrameSlide(ctx, app);
        await app.waitFor(notesPane(ctx), "the notes pane, open with the presentation");
        await app.waitFor({ name: ctx.t("viewer-notes-resize-name") }, "the pane's resize edge");
        // Every entry of 「노트」 folds the pane and opens it again.
        for (const entry of entries(ctx, "notes")) {
          await entry.give(app);
          await app.waitGone(notesPane(ctx), `the pane folded by ${entry.how}`);
          await entry.give(app);
          await app.waitFor(notesPane(ctx), `the pane opened by ${entry.how}`);
        }
        await entries(ctx, "notes")[0].give(app);
        await app.waitGone(notesPane(ctx));
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-notes-folded.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 노트 창 접음", { regions: BARS, reason: CONTENT_REASON });
        // The sorter has no notes pane: 「노트」 is disabled there.
        await menu(app, menuRow(ctx, "sorter"));
        await waitShown(ctx, app, "Sorter");
        const row = await app.find({ role: "AXMenuItem", name: menuRow(ctx, "notes") });
        check(row?.enabled === false, "「노트」 is enabled in the sorter");
      });
    },
  },
  {
    id: "desktop/zoom-scroll",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.frame, DECK_NAME);
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await toFrameSlide(ctx, app);
        const zoomIn = chords(ctx, "zoom-in")[0];
        await app.until("200 %", async () => {
          const z = await zoom(ctx, app);
          if (z === 200) return true;
          await app.key(zoomIn.code, zoomIn.mods);
          return false;
        });
        const bars = await app.until("the two scroll bars", async () => {
          const all = await app.all({ role: "AXScrollBar" });
          return all.length >= 2 ? all : null;
        });
        ctx.rec.notes.push(`${bars.length} scroll bars at 200 %`);
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-zoomed-200.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 확대", {
          reason: `${CONTENT_REASON}; at 200 % the frame's example slide reaches into the toolbar's band, so the status bar alone is compared`,
          regions: [[0, 973, 1600, 27]],
          mask: [STATUS_INDICATORS],
        });
        // The zoom stays on another slide; 「창에 맞춤」 takes the bars away.
        await app.key(KEY_CODES.ArrowDown);
        await waitPosition(ctx, app, FRAME_SLIDE + 1);
        check((await zoom(ctx, app)) === 200, "the zoom changed with the slide");
        const fit = chords(ctx, "zoom-fit")[0];
        await app.key(fit.code, fit.mods);
        await app.waitGone({ role: "AXScrollBar" }, "no scroll bar on a fitted slide");
      });
    },
  },
  {
    id: "desktop/find-results",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.frame, DECK_NAME);
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await toFrameSlide(ctx, app);
        await app.key(chords(ctx, "find")[0].code, chords(ctx, "find")[0].mods);
        await search(ctx, app, "매출");
        const list = { role: "AXList", name: ctx.t("viewer-find-results-name") };
        await app.waitFor(list, "the results list");
        const rows = await app.all({ role: "AXGroup", under: list });
        ctx.rec.notes.push(`「매출」: ${rows.length} rows`);
        // A badge of hits on the slide list's tiles.
        const badged = (await app.all({ contains: ctx.t("viewer-slides-state-hits", { count: 1 }).split(/\d/)[0] })).length;
        check(badged > 0, "no slide list tile names its hits");
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-find-results.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 슬라이드에서 찾기", {
          regions: [[0, 0, 900, 73], [0, 973, 1600, 27]],
          mask: [STATUS_INDICATORS],
          // The status bar's slide position and zoom are the frame deck's (4.4% measured).
          tolerance: 0.05,
          reason: `${CONTENT_REASON}; the find field's count and the results list hold the deck's own hits`,
        });
        // A hit in the notes: its row names the notes, and it opens a folded notes pane.
        await entries(ctx, "notes")[0].give(app);
        await app.waitGone(notesPane(ctx));
        await search(ctx, app, "전년 대비");
        const notesRow = ctx.t("viewer-find-result-notes", { number: FRAME_SLIDE });
        await app.waitFor({ contains: notesRow }, `the row 「${notesRow}」`);
        await app.waitFor(notesPane(ctx), "the notes pane opened by the notes hit");
        // Esc closes the find: the list and the count go.
        await app.key(KEY_CODES.Escape);
        await app.key(KEY_CODES.Escape);
        await app.waitGone(list, "the results list after Esc");
        // A text found nowhere.
        await search(ctx, app, "영업 손실");
        await app.waitFor({ role: "AXStaticText", value: ctx.t("viewer-find-none") }, "「결과 없음」");
        check(!(await app.find(list)), "a results list with no result");
        await settle();
        const none = await app.capture(join(ctx.evidence, "desktop-find-none-frame.png"));
        await ctx.compare(ctx.rec, none, "뷰어 · 찾기 결과 없음", { regions: BARS, reason: CONTENT_REASON });
      });
    },
  },
  {
    id: "desktop/comments",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.frame, DECK_NAME);
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await waitPosition(ctx, app, 1);
        const pane = { name: ctx.t("viewer-comments-close") };
        for (const entry of entries(ctx, "comments")) {
          await entry.give(app);
          await app.waitFor(pane, `the comments pane opened by ${entry.how}`);
          await entry.give(app);
          await app.waitGone(pane, `the comments pane closed by ${entry.how}`);
        }
        await entries(ctx, "comments")[0].give(app);
        await app.waitFor(pane);
        // The quarterly deck's comment on its results slide, with its author and its reply.
        // The thread is named by its author, date, place and text (its role is the selectable
        // row's, which macOS publishes by its selected state).
        const thread = { contains: "김지원, " };
        const node = await app.waitFor(thread, "the thread of 김지원");
        check(`${node.title ?? ""}${node.description ?? ""}`.includes("12%는 잠정치인가요?"), "the thread names its text");
        await app.press(thread);
        await waitPosition(ctx, app, FRAME_SLIDE, "the thread's slide");
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-comments.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 메모 창", {
          regions: BARS,
          mask: [STATUS_INDICATORS],
          reason: `${CONTENT_REASON}; the frame's threads and authors are its own examples`,
        });
        await app.press(pane);
        await app.waitGone(pane, "the pane closed by its close button");
      });
    },
  },
  {
    // The animation display (viewer.md 「보기」 애니메이션 표시): the quarterly deck's motion slide
    // (the sixth) carries ten effects, each shape an order tag, the pane lists them in order, a
    // row pressed selects its shape and the command turns the display on and off from the menu
    // bar and from the status bar's 「애니메이션」.
    id: "desktop/animations",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await waitPosition(ctx, app, 1);
        // The status bar's button stands only where the slide has animations.
        const status = { role: "AXButton", name: ctx.ko.get("viewer-command-animations.status") };
        check(!(await app.find(status)), "「애니메이션」 stands on a slide with no animation");
        for (let n = 1; n < 6; n++) await app.key(KEY_CODES.ArrowDown);
        await waitPosition(ctx, app, 6, "the motion slide");
        await app.waitFor(status, "「애니메이션」 on the motion slide");
        const pane = { name: ctx.t("viewer-animations-close") };
        for (const entry of entries(ctx, "animations")) {
          await entry.give(app);
          await app.waitFor(pane, `the animation pane opened by ${entry.how}`);
          await entry.give(app);
          await app.waitGone(pane, `the animation pane closed by ${entry.how}`);
        }
        await entries(ctx, "animations")[0].give(app);
        await app.waitFor(pane);
        const rows = await app.all({ contains: "번째 효과" });
        check(rows.length === 10, `the motion slide lists ${rows.length} effects, not 10`);
        // A shape with no words and no name is called by its number as the file has it.
        check(
          !rows.some((r) => /도형 \d{1,3},\d{3}/.test(`${r.title ?? ""}${r.description ?? ""}`)),
          "a shape's number is grouped like a quantity",
        );
        const tags = await app.all({ contains: "애니메이션 1단계" });
        check(tags.length >= 1, "no order tag names click step 1");
        await settle(400);
        const open = await app.capture(join(ctx.evidence, "desktop-animations.png"));
        await ctx.compare(ctx.rec, open, "뷰어 · 애니메이션 표시", {
          regions: BARS,
          mask: [STATUS_INDICATORS],
          reason: `${CONTENT_REASON}; the frame's rows are its own example`,
        });
        // 「모두 재생」 plays the slide on the canvas. While it plays the window repaints every frame
        // and the accessibility tree answers only once the play has ended, so the play is read from
        // a capture taken as the button is pressed (the canvas leaves the editing picture) and from
        // the tree after it: the button is back.
        const playAll = { name: ctx.t("viewer-animations-play-all") };
        const playFrom = { name: ctx.t("viewer-animations-play-from") };
        const pixels = (shot) => createHash("sha256").update(shot.image.data).digest("hex");
        const idle = pixels(open);
        await app.press(playAll);
        const playing = await app.capture(join(ctx.evidence, "desktop-animations-playing.png"));
        check(pixels(playing) !== idle, "the canvas draws the play, not the editing picture");
        await ctx.compare(ctx.rec, playing, "뷰어 · 애니메이션 표시 · 재생 중", {
          regions: BARS,
          mask: [STATUS_INDICATORS],
          reason: `${CONTENT_REASON}; the frame's rows and moment are its own example`,
        });
        await app.waitFor(playAll, "「모두 재생」 once the play has ended", 60000);
        // Escape ends a play before its end.
        const started = Date.now();
        await app.press(playAll);
        await app.key(KEY_CODES.Escape);
        await app.waitFor(playAll, "「모두 재생」 after Escape", 60000);
        check(Date.now() - started < 3000, `Escape left the play running for ${Date.now() - started} ms`);
        // A row pressed selects its effect: the button becomes 「재생 시작」 and plays from that effect.
        await app.press({ contains: "9번째 효과" });
        await app.waitFor(playFrom, "「재생 시작」 once an effect is selected");
        await app.press(playFrom);
        const from = await app.capture(join(ctx.evidence, "desktop-animations-from.png"));
        check(pixels(from) !== idle, "the canvas draws the play from the selected effect");
        await app.waitFor(playFrom, "「재생 시작」 once the play has ended", 60000);
        // The row's own menu offers 「재생 시작」 as well.
        const row = await app.waitFor({ contains: "9번째 효과" });
        const [rx, ry] = [row.frame[0] + row.frame[2] / 2, row.frame[1] + row.frame[3] / 2];
        // The pane's own button carries the same name while an effect is selected: the menu's
        // row is the second of the two.
        await app.pointer(rx, ry);
        for (let tries = 1; ; tries++) {
          await app.pointer(rx, ry, true, "a secondary press on a row", true);
          try {
            await app.until("the row menu's 「재생 시작」", async () => (await app.all(playFrom)).length >= 2, 4000);
            break;
          } catch (e) {
            if (tries >= 4) throw e;
          }
        }
        await app.press(playFrom, 1, "the row menu's 「재생 시작」");
        const menu = await app.capture(join(ctx.evidence, "desktop-animations-menu.png"));
        check(pixels(menu) !== idle, "the canvas draws the play from the row menu");
        await app.waitFor(playFrom, "「재생 시작」 once the menu's play has ended", 60000);
        await app.press({ contains: "10번째 효과" });
        await settle(400);
        await app.press(pane);
        await app.waitGone(pane, "the pane closed by its close button");
        // A slide with no animation: the display, turned on from the menu bar, says so.
        for (let n = 1; n < 6; n++) await app.key(KEY_CODES.ArrowUp);
        await waitPosition(ctx, app, 1, "the first slide");
        await entries(ctx, "animations").find((e) => e.how.includes("menu row")).give(app);
        await app.waitFor({ role: "AXStaticText", value: ctx.t("viewer-animations-empty") }, "the empty animation pane");
        check((await app.all({ contains: "애니메이션 1단계" })).length === 0, "an order tag on a slide with no animation");
        const empty = await app.capture(join(ctx.evidence, "desktop-animations-empty.png"));
        await ctx.compare(ctx.rec, empty, "뷰어 · 애니메이션 표시 · 애니메이션 없음", {
          regions: BARS,
          mask: [STATUS_INDICATORS],
          reason: `${CONTENT_REASON}; the frame's slide is its own example`,
        });
        await app.press(pane);
        await app.waitGone(pane, "the empty pane closed");
      });
    },
  },
  {
    id: "desktop/changed-outside",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.frame, DECK_NAME);
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await toFrameSlide(ctx, app);
        const changed = ctx.t("viewer-slides-state-changed");
        const file = join(deck, "slides", "summary.tsx");
        const source = readFileSync(file, "utf8");
        const edited = source.replace("<Title>요약</Title>", "<Title>요약 정리</Title>");
        check(edited !== source, "the summary slide could not be edited");
        writeFileSync(file, edited);
        await app.waitFor({ contains: changed }, "「방금 바뀜」 on the changed slide's tile");
        const tile = await app.find({ contains: changed });
        ctx.rec.notes.push(`marked: ${tile.title ?? tile.description}`);
        await waitPosition(ctx, app, FRAME_SLIDE, "the slide shown stays");
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-changed-outside.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 바깥에서 바뀐 프레젠테이션", {
          regions: [[0, 0, 1600, 73]],
          reason: `${CONTENT_REASON}; the title bar and the toolbar only: the frame's message bar and its 「편집기에서 고치는 중」 indicator are V11b's`,
        });
        await app.waitGone({ contains: changed }, "the mark after its seconds", 10000);
      });
    },
  },
  {
    id: "desktop/settings-view",
    async run(ctx) {
      const home = ctx.folder("home-settings-view");
      const deck = ctx.copy(ctx.decks.frame, DECK_NAME);
      await using(await start(ctx, { home, args: [deck] }), async (app) => {
        await waitPosition(ctx, app, 1);
        await menu(app, ctx.ko.get("viewer-command-settings.menu"));
        await app.press({ role: "AXRadioButton", name: ctx.t("viewer-settings-section-view") });
        await app.waitFor({ contains: ctx.t("viewer-settings-show-notes") });
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-settings-view.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 설정 · 보기", {
          reason: `${TEXT_REASON}; the side menu is left out, the frame's listing every later section, and the page's head alone is compared: the check rows stand 31-35 pt lower than the frame's, the dropdown rows being the settings widget's height`,
          mask: [SIDE_MENU],
          regions: [[200, 33, 1400, 170]],
        });
        await app.press({ role: "AXCheckBox", contains: ctx.t("viewer-settings-show-notes") });
        await waitData(app, "settings.json", (v) => v.show_notes === false, "settings.json to hold the notes pane off");
        await app.press({ role: "AXCheckBox", contains: ctx.t("viewer-settings-open-comments") });
        await waitData(app, "settings.json", (v) => v.open_comments === true, "settings.json to open the comments pane");
      });
      // Opened again: no notes pane, the comments pane open.
      await using(await start(ctx, { home, args: [deck] }), async (app) => {
        await waitPosition(ctx, app, 1);
        await app.waitFor({ name: ctx.t("viewer-comments-close") }, "the comments pane at opening");
        check(!(await app.find(notesPane(ctx))), "the notes pane opened with 「발표자 노트 창 표시」 off");
      });
    },
  },
  {
    id: "desktop/sorter-frame",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.frame, DECK_NAME);
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await toFrameSlide(ctx, app);
        await menu(app, menuRow(ctx, "sorter"));
        await waitShown(ctx, app, "Sorter");
        await settle(800);
        const shot = await app.capture(join(ctx.evidence, "desktop-sorter-frame.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 여러 슬라이드", {
          regions: [[0, 0, 1600, 73]],
          reason: `${CONTENT_REASON}; the status bar is left out too: the frame deck has comments, so 「메모」 stands beside 「노트」`,
        });
      });
    },
  },
];
