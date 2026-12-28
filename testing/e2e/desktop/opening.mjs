// Opening a presentation on the desktop, as a person does it: the start page and its open
// dialog, a presentation folder and a PPTX file named on the command line, the recent list,
// and every way a choice is refused (viewer.md 「상태와 문구」 열기).

import { execFileSync } from "node:child_process";
import { chmodSync, copyFileSync, mkdirSync, readFileSync, readdirSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { changed } from "./window.mjs";
import { DECK_NAME, SIDE_MENU, check, label, menu, position, previewsDrawn, settle, start, title, toFrameSlide, using, waitPosition, waitText, STATUS_INDICATORS } from "./helpers.mjs";

/// The bars and the title bar of the window, which every frame shares; the body under them is
/// the normal view V10 builds.
export const BARS = [
  [0, 0, 1600, 73],
  [0, 973, 1600, 27],
];
/// The message bar strip at the top of the slide area, with the bars.
export const BARS_AND_MESSAGE = [...BARS, [252, 73, 1348, 44]];

export const TEXT_REASON =
  "the mockup is HTML in Chrome's text renderer and the app draws Selawik and Noto Sans CJK in egui: glyph shapes and word widths differ (measured 1.7% on the start page against its own frame, 4.8% against the nearest other frame)";

/// The seconds since the epoch, `days` days ago at `hour`:`minute` local time.
function opened(days, hour, minute) {
  const d = new Date();
  d.setDate(d.getDate() - days);
  d.setHours(hour, minute, 0, 0);
  return Math.floor(d.getTime() / 1000);
}

/// Writes the recent list of the app data under `home`.
function seedRecent(home, entries) {
  const dir = join(home, "Library", "Application Support", "TypeSlides");
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, "recent.json"), JSON.stringify({ schema: 1, entries }));
}

/// The open dialog the window shows is the system's (a sheet): it is up, then cancelled.
async function openDialogShownAndCancelled(app, how) {
  const sheet = await app.waitFor({ role: "AXSheet" }, `the open dialog after ${how}`);
  check(sheet, `no open dialog after ${how}`);
  // The sheet's last button cancels it, whatever language the system names it in.
  const buttons = await app.all({ role: "AXButton", under: { role: "AXSheet" } });
  const cancel = buttons.find((b) => ["Cancel", "취소"].includes(b.title));
  check(cancel, `the open dialog has no cancel button (${buttons.map((b) => b.title).join(", ")})`);
  await app.press({ role: "AXButton", name: cancel.title, under: { role: "AXSheet" } });
  await app.waitGone({ role: "AXSheet" }, `the open dialog to close after ${how}`);
}

/// The mockup's three recent presentations (「분기 보고」 today at 2:20 PM, 「제품 소개」
/// yesterday, 「2026 사업계획」 a week ago) as copies of the quarterly deck, listed in the
/// recent list of `home`, or the `copies` an earlier call made; returns their names and folders.
export function seedMockupRecents(ctx, home, copies) {
  const names = ["분기 보고", "제품 소개", "2026 사업계획"];
  const decks = copies ?? names.map((n) => ctx.copy(ctx.decks.quarterly, n));
  seedRecent(home, [
    { path: decks[0], kind: "folder", opened: opened(0, 14, 20) },
    { path: decks[1], kind: "folder", opened: opened(1, 10, 0) },
    { path: decks[2], kind: "folder", opened: opened(7, 9, 0) },
  ]);
  return { names, decks };
}

/// Starts the viewer straight through LaunchServices, activated as the Finder and the Dock open
/// an app or in the background as `open -g` does, and reads the frontmost app every 100 ms for
/// `ms`: the pid, whether its window opened and when, if ever, it was in front.
async function launchWatched(ctx, activate, ms = 3000) {
  const home = ctx.folder("home-launch");
  const args = [ctx.lane.app, ...(activate ? ["--activate"] : []), "--env", `HOME=${home}`, "--env", `TYPECORE_FONTS=${ctx.lane.fonts}`];
  const pid = Number(execFileSync(ctx.lane.launcher, args, { encoding: "utf8" }).trim());
  ctx.lane.started.add(pid);
  const ask = (req) => JSON.parse(execFileSync(ctx.lane.driver, [String(pid)], { input: `${JSON.stringify(req)}\n`, encoding: "utf8" }));
  let window = false;
  let front = null;
  for (let t = 0; t < ms; t += 100) {
    await sleep(100);
    window ||= ask({ op: "window" }).ok;
    if (front === null && ask({ op: "front" }).pid === pid) front = t;
  }
  return { pid, window, front, ask };
}

export const openingScenarios = [
  {
    id: "desktop/launch-focus",
    async run(ctx) {
      // Started in the background (`open -g`), the viewer leaves the person's app in front; the
      // window still opens behind it.
      const person = ctx.lane.front();
      const quiet = await launchWatched(ctx, false);
      try {
        check(quiet.window, "the viewer started in the background opened no window");
        check(quiet.front === null, `the viewer started in the background came to the front after ${quiet.front} ms`);
      } finally {
        if (quiet.front !== null) quiet.ask({ op: "activate", pid: person.pid });
        process.kill(quiet.pid, "SIGKILL");
      }
      // Opened as the Finder and the Dock open it, LaunchServices brings it forward.
      const opened = await launchWatched(ctx, true);
      try {
        check(opened.front !== null, "the viewer opened as the Finder opens it did not come to the front");
        ctx.rec.notes.push(`opened as the Finder opens it, in front after ${opened.front} ms; started in the background, never in front over 3000 ms`);
      } finally {
        opened.ask({ op: "activate", pid: person.pid });
        process.kill(opened.pid, "SIGKILL");
      }
    },
  },
  {
    id: "desktop/start-page",
    async run(ctx) {
      const home = ctx.folder("home-start");
      await using(await start(ctx, { home }), async (app) => {
        check((await title(app)) === ctx.t("viewer-window-title"), `the window title is ${await title(app)}`);
        await waitText(app, ctx.t("look-start-title"));
        await waitText(app, ctx.t("panels-recent-none"));
        await app.waitFor({ role: "AXButton", name: ctx.t("look-start-browse") });
        // The commands a presentation needs are drawn disabled; 「열기」 and 「설정」 are not.
        for (const id of ["from-start", "from-current", "presenter", "normal", "sorter", "reading", "export-pdf"]) {
          const node = await app.find({ role: "AXButton", name: label(ctx, id) });
          check(node && node.enabled === false, `「${label(ctx, id)}」 is not disabled on the start page`);
        }
        const find = await app.find({ role: "AXTextField", name: label(ctx, "find") });
        check(find?.enabled === false, "the find field is not disabled on the start page");
        for (const id of ["open", "settings"]) {
          const node = await app.find({ role: "AXButton", name: label(ctx, id) });
          check(node && node.enabled !== false, `「${label(ctx, id)}」 is disabled on the start page`);
        }
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-start-page.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 최근 목록 없음", { reason: TEXT_REASON });
        // 「열기」 from the start page's button, the toolbar, the title bar, ⌘O and the menu.
        await app.press({ role: "AXButton", name: ctx.t("look-start-browse") });
        await openDialogShownAndCancelled(app, "「찾아보기…」");
        await app.press({ role: "AXButton", name: label(ctx, "open") }, 0);
        await openDialogShownAndCancelled(app, "the toolbar's 「열기」");
        await app.press({ role: "AXButton", name: label(ctx, "open") }, 1);
        await openDialogShownAndCancelled(app, "the title bar's 「열기」");
        await app.key(31, ["cmd"]);
        await openDialogShownAndCancelled(app, "⌘O");
        await menu(app, ctx.ko.get("viewer-command-open.menu"));
        await openDialogShownAndCancelled(app, "the menu row 「열기…」");
      });
    },
  },
  {
    id: "desktop/open-folder",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      const before = readdirSync(deck).sort();
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await waitPosition(ctx, app, 1);
        const [, count] = await position(ctx, app);
        check(count === 7, `the quarterly deck shows ${count} slides`);
        // Every preview the slide list shows is drawn while nothing is pressed and no other
        // slide is opened.
        await previewsDrawn(ctx, app, 10);
        const expected = ctx.t("app-window-title-open", { name: DECK_NAME });
        check((await title(app)) === expected, `the window title is ${await title(app)}, not ${expected}`);
        for (const id of ["from-start", "from-current", "presenter", "normal", "sorter", "reading", "export-pdf"]) {
          const node = await app.find({ role: "AXButton", name: label(ctx, id) });
          check(node && node.enabled !== false, `「${label(ctx, id)}」 is disabled with a presentation open`);
        }
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-open-folder.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 기본", {
          regions: BARS,
          reason: `${TEXT_REASON}; only the title bar, the toolbar and the status bar are compared, the slide list, the slide area and the notes pane being V10's`,
        });
      });
      check(JSON.stringify(readdirSync(deck).sort()) === JSON.stringify(before), "opening the folder wrote into it");
    },
  },
  {
    id: "desktop/open-pptx",
    async run(ctx) {
      const folder = ctx.folder("pptx");
      const file = join(folder, `${DECK_NAME}.pptx`);
      // A copy, so the builder's file is never the one opened.
      copyFileSync(ctx.decks.featurePptx, file);
      await using(await start(ctx, { args: [file] }), async (app) => {
        await app.until("the PPTX slides", async () => (await position(ctx, app))?.[1] > 1, 60000);
        const expected = ctx.t("app-window-title-open", { name: DECK_NAME });
        check((await title(app)) === expected, `the window title is ${await title(app)}, not ${expected}`);
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-open-pptx.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · PPTX 파일", {
          regions: BARS,
          reason: `${TEXT_REASON}; the title bar, the toolbar and the status bar only (the body is V10's)`,
        });
        // 「PPTX로 내보내기」 (⇧⌘S) is for a presentation opened from memory: a PPTX file is written
        // where it lives, so the key exports nothing and the file stays as it was.
        const bytes = readFileSync(file);
        await app.key(1, ["cmd", "shift"]);
        await settle(600);
        check(readFileSync(file).equals(bytes), "⇧⌘S changed the PPTX file");
      });
      check(JSON.stringify(readdirSync(folder)) === JSON.stringify([`${DECK_NAME}.pptx`]), "opening the PPTX wrote beside it");
    },
  },
  {
    id: "desktop/pptx-reimport",
    async run(ctx) {
      // Another program saves the PPTX the viewer shows (written beside it and moved over it,
      // as an app saves): viewer.md 「바깥에서 바뀜」 holds a PPTX file to 「파일이 수정되었습니다.」 ·
      // 「새로 고침」, and the press imports it again and draws again only the slide that changed.
      const folder = ctx.folder("pptx-saved");
      const file = join(folder, `${DECK_NAME}.pptx`);
      copyFileSync(ctx.decks.featurePptx, file);
      await using(await start(ctx, { args: [file] }), async (app) => {
        await app.until("the PPTX slides", async () => (await position(ctx, app))?.[1] > 1, 60000);
        await settle(800);
        const w = (await app.window()).frame;
        const thumbs = (await app.all({ role: "AXGroup" })).filter((g) => /^\d+$/.test(g.title ?? ""));
        const thumb = (n) => {
          const t = thumbs.find((g) => g.title === String(n));
          return [t.frame[0] - w[0], t.frame[1] - w[1], t.frame[2], t.frame[3]];
        };
        const area = [252, 73, 1348, 900];
        const before = await app.capture(join(ctx.evidence, "desktop-pptx-before.png"));
        const work = ctx.folder("pptx-edit");
        const slide = execFileSync("unzip", ["-p", file, "ppt/slides/slide1.xml"], { encoding: "utf8" });
        check(slide.includes("<a:t>Scripts set side by side</a:t>"), "the feature deck's first slide changed: its title is not where the scenario edits it");
        mkdirSync(join(work, "ppt", "slides"), { recursive: true });
        writeFileSync(join(work, "ppt", "slides", "slide1.xml"), slide.replace("<a:t>Scripts set side by side</a:t>", "<a:t>E2E로 바꾼 제목</a:t>"));
        const saved = join(work, "saved.pptx");
        copyFileSync(file, saved);
        execFileSync("zip", ["-q", saved, "ppt/slides/slide1.xml"], { cwd: work });
        renameSync(saved, file);
        const reload = ctx.t("app-refresh-reload");
        await app.waitFor({ role: "AXButton", name: reload }, "the bar 「파일이 수정되었습니다.」 · 「새로 고침」", 30000);
        await settle(800);
        const waiting = await app.capture(join(ctx.evidence, "desktop-pptx-changed.png"));
        check(changed(before, waiting, thumb(1)) === 0, "the changed slide was drawn again before 「새로 고침」");
        await ctx.compare(ctx.rec, waiting, "뷰어 · 바깥에서 바뀐 내용 · 반영 대기", {
          regions: BARS,
          reason: `${TEXT_REASON}; the title bar, the toolbar and the status bar only (the frame's slides are the example deck's)`,
        });
        await app.press({ role: "AXButton", name: reload });
        const wrote = Date.now();
        let after;
        await app.until("the changed slide drawn again", async () => {
          after = await app.capture(join(ctx.evidence, "desktop-pptx-after.png"));
          return changed(before, after, area) > 0.002;
        }, 30000);
        ctx.rec.notes.push(`the re-imported slide was on the screen ${Date.now() - wrote} ms after 「새로 고침」`);
        check(changed(before, after, thumb(1)) > 0.002, "the changed slide's thumbnail was not drawn again");
        for (const n of [2, 3]) check(changed(before, after, thumb(n)) === 0, `slide ${n}'s thumbnail changed with an edit to slide 1`);
        check(!(await app.find({ role: "AXButton", name: reload })), "the bar stayed after 「새로 고침」");
        await ctx.compare(ctx.rec, after, "뷰어 · 바깥에서 바뀐 내용 · 반영함", {
          regions: BARS,
          reason: `${TEXT_REASON}; the title bar, the toolbar and the status bar only (the frame's slides are the example deck's)`,
        });
        await ctx.compare(ctx.rec, after, "뷰어 · PPTX가 바뀌어 다시 가져옴", {
          regions: BARS,
          // The frame's 「방금 바뀜」 badge is V10's.
          ignore: ["방금 바뀜"],
          reason: `${TEXT_REASON}; the title bar, the toolbar and the status bar only (the body and its 「방금 바뀜」 are V10's)`,
        });
      });
    },
  },
  {
    id: "desktop/recent-list",
    async run(ctx) {
      const home = ctx.folder("home-recent");
      const { names, decks } = seedMockupRecents(ctx, home);
      await using(await start(ctx, { home }), async (app) => {
        for (const n of names) await app.waitFor({ role: "AXButton", name: n }, `the recent row 「${n}」`);
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-recent.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 프레젠테이션 없음", {
          // The location column names the scratch folders, not the mockup's ~/Decks.
          mask: [[880, 360, 480, 140]],
          reason: `${TEXT_REASON}; the location column is left out, its folders being this lane's scratch`,
        });
        // A row opens its presentation.
        await app.press({ role: "AXButton", name: names[1] });
        await waitPosition(ctx, app, 1);
        const expected = ctx.t("app-window-title-open", { name: names[1] });
        check((await title(app)) === expected, `the recent row opened ${await title(app)}`);
        // 「최근 사용한 파일 열기」 in the menu bar opens another.
        await menu(app, names[2]);
        await app.until("the third presentation", async () => (await title(app)) === ctx.t("app-window-title-open", { name: names[2] }));
      });
      // A presentation moved away is dropped from the list with its bar (the frame's 「제품 소개」).
      // The list is written again in the frame's order, which the openings above changed.
      rmSync(decks[1], { recursive: true, force: true });
      seedMockupRecents(ctx, home, decks);
      await using(await start(ctx, { home }), async (app) => {
        await app.press({ role: "AXButton", name: names[1] });
        await waitText(app, ctx.t("viewer-open-not-found-listed", { name: names[1] }));
        await app.waitFor({ role: "AXButton", name: ctx.t("app-open-other-folder") });
        await app.waitGone({ role: "AXButton", name: names[1] }, "the gone row to leave the list");
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-recent-gone.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 찾을 수 없는 최근 프레젠테이션", {
          mask: [[880, 360, 480, 140]],
          reason: `${TEXT_REASON}; the location column is left out`,
        });
        await app.press({ role: "AXButton", name: ctx.t("app-open-other-folder") });
        await openDialogShownAndCancelled(app, "「다른 폴더 열기…」");
      });
    },
  },
  {
    id: "desktop/opening-refused",
    async run(ctx) {
      const home = ctx.folder("home-refused");
      const deck = ctx.copy(ctx.decks.frame, DECK_NAME);
      const plain = ctx.folder("자료-parent");
      const notDeck = join(plain, "자료");
      mkdirSync(notDeck);
      writeFileSync(join(notDeck, "memo.txt"), "not a deck\n");
      const broken = join(ctx.folder("broken"), "깨진 파일.pptx");
      writeFileSync(broken, "this is not a zip package\n");
      // The frame's example: a folder 「quarterly」 the viewer cannot read.
      const locked = ctx.copy(ctx.decks.quarterly, "quarterly");
      const gone = join(ctx.folder("gone"), "옮긴 보고");
      const t = Math.floor(Date.now() / 1000);
      seedRecent(home, [
        { path: deck, kind: "folder", opened: t },
        { path: notDeck, kind: "folder", opened: t - 1 },
        { path: broken, kind: "pptx", opened: t - 2 },
        { path: locked, kind: "folder", opened: t - 3 },
        { path: gone, kind: "folder", opened: t - 4 },
      ]);
      chmodSync(locked, 0o000);
      try {
        await using(await start(ctx, { home, args: [deck] }), async (app) => {
          await toFrameSlide(ctx, app);
          const shown = ctx.t("app-window-title-open", { name: DECK_NAME });
          const cases = [
            ["자료", ctx.t("viewer-open-not-a-presentation-folder", { name: "자료" }), "app-open-other-folder", "뷰어 · 프레젠테이션이 아닌 폴더"],
            ["깨진 파일", ctx.t("viewer-open-pptx", { reason: "" }).trim(), "app-open-other-file", "뷰어 · PPTX를 읽을 수 없음"],
            ["quarterly", ctx.t("app-open-folder-unreadable", { name: "quarterly" }), "app-open-other-folder", "뷰어 · 읽을 수 없는 폴더"],
            ["옮긴 보고", ctx.t("viewer-open-not-found-listed", { name: "옮긴 보고" }), "app-open-other-folder", null],
          ];
          for (const [row, sentence, again, frame] of cases) {
            await menu(app, row);
            await app.waitFor({ role: "AXStaticText", contains: sentence }, `the bar 「${sentence}」`);
            await app.waitFor({ role: "AXButton", name: ctx.t(again) });
            // The presentation shown stays shown.
            check((await title(app)) === shown, `refusing 「${row}」 left ${await title(app)}`);
            if (frame) {
              await settle();
              const shot = await app.capture(join(ctx.evidence, `desktop-refused-${row}.png`));
              await ctx.compare(ctx.rec, shot, frame, {
                regions: BARS_AND_MESSAGE,
                reason: `${TEXT_REASON}; the bars and the message bar only (the body is V10's)`,
              });
            }
            await app.press({ role: "AXButton", name: ctx.t(again) });
            await openDialogShownAndCancelled(app, `「${ctx.t(again)}」`);
          }
          // The gone entry left the list: its menu row is no more.
          await app.waitGone({ role: "AXMenuItem", name: "옮긴 보고" });
        });
      } finally {
        chmodSync(locked, 0o755);
      }
      // A file that is neither, named on the command line after the presentation, as the frame
      // drops it on one: the presentation opens, then the file is refused over it.
      // The frame's example: a spreadsheet, neither a presentation folder nor a PPTX file.
      const text = join(ctx.folder("text"), "매출.xlsx");
      writeFileSync(text, "hello\n");
      await using(await start(ctx, { home: ctx.folder("home-refused-file"), args: [deck, text] }), async (app) => {
        const sentence = ctx.t("viewer-open-not-a-presentation", { name: basename(text) });
        await app.waitFor({ role: "AXStaticText", contains: sentence }, `the bar 「${sentence}」`);
        await app.waitFor({ role: "AXButton", name: ctx.t("app-open-other-file") });
        const shown = ctx.t("app-window-title-open", { name: DECK_NAME });
        check((await title(app)) === shown, `refusing the file left ${await title(app)}`);
        await toFrameSlide(ctx, app);
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-refused-file.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 열 수 없는 파일", {
          regions: BARS_AND_MESSAGE,
          reason: `${TEXT_REASON}; the bars and the message bar only (the body is V10's)`,
        });
      });
    },
  },
  {
    id: "desktop/finder-open",
    async run(ctx) {
      // The Finder's route (「다음으로 열기」, a double click): `open -a` hands the documents to
      // the running app as the system's open-documents event, never as its command line.
      const deck = ctx.copy(ctx.decks.frame, DECK_NAME);
      const other = ctx.copy(ctx.decks.frame, "제품 소개");
      const text = join(ctx.folder("finder-text"), "매출.xlsx");
      writeFileSync(text, "hello\n");
      await using(await start(ctx, { home: ctx.folder("home-finder") }), async (app) => {
        await app.waitFor({ role: "AXStaticText", value: ctx.t("look-start-title") });
        execFileSync("open", ["-a", ctx.lane.app, deck]);
        await app.until("the Finder's presentation", async () => (await title(app)) === ctx.t("app-window-title-open", { name: DECK_NAME }));
        await toFrameSlide(ctx, app);
        // A file that is neither: refused over the presentation shown.
        execFileSync("open", ["-a", ctx.lane.app, text]);
        const sentence = ctx.t("viewer-open-not-a-presentation", { name: basename(text) });
        await app.waitFor({ role: "AXStaticText", contains: sentence }, `the bar 「${sentence}」`);
        check((await title(app)) === ctx.t("app-window-title-open", { name: DECK_NAME }), `refusing the file left ${await title(app)}`);
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-finder-refused-file.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 열 수 없는 파일", {
          regions: BARS_AND_MESSAGE,
          reason: `${TEXT_REASON}; the bars and the message bar only (the body is V10's)`,
        });
        // Another presentation opened from the Finder takes the window's place.
        execFileSync("open", ["-a", ctx.lane.app, other]);
        await app.until("the second presentation", async () => (await title(app)) === ctx.t("app-window-title-open", { name: "제품 소개" }));
        // The documents went to the window that runs, not to a second instance of the app.
        const instances = execFileSync("pgrep", ["-f", join(ctx.lane.app, "Contents", "MacOS")], { encoding: "utf8" }).trim().split("\n");
        check(instances.length === 1, `the Finder's documents started ${instances.length} instances of the app`);
      });
    },
  },
  {
    id: "desktop/app-data-refused",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.frame, DECK_NAME);
      const cases = [
        ["recent.json", "{ not json", "viewer-recent-unread", "뷰어 · 최근 목록을 읽을 수 없음"],
        ["recent.json", JSON.stringify({ schema: 99, entries: [] }), "app-recent-newer", "뷰어 · 새 버전의 최근 목록"],
        // A settings file that does not read is answered with the defaults, which follow the
        // system's appearance: the window is as dark as the system, so these two are checked by
        // their bars alone and held to no (light) frame.
        ["settings.json", "{ not json", "app-settings-reset-message", null],
        ["settings.json", JSON.stringify({ schema: 99 }), "app-settings-reset-version-message", null],
      ];
      for (const [file, body, key, frame] of cases) {
        const home = ctx.folder("home-data");
        const dir = join(home, "Library", "Application Support", "TypeSlides");
        mkdirSync(dir, { recursive: true });
        writeFileSync(join(dir, file), body);
        await using(await start(ctx, { home }), async (app) => {
          await app.waitFor({ role: "AXStaticText", contains: ctx.t(key) }, `「${ctx.t(key)}」`);
          await settle();
          const shot = await app.capture(join(ctx.evidence, `desktop-data-${key}.png`));
          if (frame) await ctx.compare(ctx.rec, shot, frame, { reason: TEXT_REASON });
        });
      }
      // An app data folder that cannot be written: the recent list is not saved.
      for (const [key, frame, settings] of [
        ["viewer-recent-unsaved", "뷰어 · 최근 목록을 저장하지 못함", false],
        ["app-settings-unsaved-message", "뷰어 · 설정을 저장하지 못함", true],
      ]) {
        const home = ctx.folder("home-readonly");
        const dir = join(home, "Library", "Application Support", "TypeSlides");
        mkdirSync(dir, { recursive: true });
        // The settings stand there before the folder is closed: a start writes them where there are
        // none. The settings case picks the frame's 「10」 from a stored 5, so the pick is a change.
        const stored = { schema: 1, appearance: "light", ...(settings && { recent_count: 5 }) };
        writeFileSync(join(dir, "settings.json"), JSON.stringify(stored));
        chmodSync(dir, 0o555);
        try {
          // Opening a presentation would ask to save the recent list first, whose bar comes
          // before the settings' one: the settings case runs on the start page.
          await using(await start(ctx, { home, args: settings ? [] : [deck] }), async (app) => {
            if (!settings) await toFrameSlide(ctx, app);
            if (settings) {
              await menu(app, ctx.ko.get("viewer-command-settings.menu"));
              const count = await app.waitFor({ role: "AXPopUpButton", contains: ctx.t("viewer-settings-recent-count") });
              await app.press({ role: "AXPopUpButton", name: count.title });
              await app.press({ role: "AXMenuItem", name: "10" });
            }
            await app.waitFor({ role: "AXStaticText", contains: ctx.t(key) }, `「${ctx.t(key)}」`);
            await settle();
            const shot = await app.capture(join(ctx.evidence, `desktop-data-${key}.png`));
            await ctx.compare(ctx.rec, shot, frame, {
              regions: settings ? [[0, 33, 1600, 967]] : BARS_AND_MESSAGE,
              mask: settings ? [SIDE_MENU] : [STATUS_INDICATORS],
              // The bars and the one-line message bar alone, dense in text: 4.9% measured.
              tolerance: settings ? undefined : 0.05,
              reason: settings
                ? `${TEXT_REASON}; under the title bar (the frame's names a presentation this start page has not opened), the side menu left out, the frame's listing every later section`
                : `${TEXT_REASON}; the bars and the message bar only (the body is V10's)`,
            });
          });
        } finally {
          chmodSync(dir, 0o755);
        }
      }
    },
  },
];
