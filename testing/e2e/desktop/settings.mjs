// Settings, about and licenses on the desktop: every shown setting reaches what it sets and is
// kept in the app data; the language switch redraws the window's words; the about page and the
// licenses page (viewer.md 「정보 쪽」, the 「뷰어 · 설정 · …」 frames).

import { execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { seedMockupRecents } from "./opening.mjs";
import { TITLE } from "../lib/select.mjs";
import { DECK_NAME, KEY_CODES, SIDE_MENU, check, label, menu, settle, start, systemDark, using, waitData, waitPosition } from "./helpers.mjs";

export const TEXT_REASON =
  "the mockup is HTML in Chrome's text renderer and the app draws Selawik and Noto Sans CJK in egui: glyph shapes and word widths differ (1.7% measured on the start page against its own frame)";

function appData(home) {
  const dir = join(home, "Library", "Application Support", "TypeSlides");
  mkdirSync(dir, { recursive: true });
  return dir;
}

export async function openSettings(ctx, app, section) {
  await menu(app, ctx.ko.get("viewer-command-settings.menu"));
  await app.waitFor({ role: "AXRadioButton", name: ctx.t("app-settings-section-general") });
  if (section) await app.press({ role: "AXRadioButton", name: ctx.t(section) });
}

/// Picks `item` in the dropdown named `name`, which the window names with the value it shows:
/// 「슬라이드: 모든 슬라이드」 is not 「인쇄 모양: 슬라이드」.
export async function pick(app, name, item) {
  const button = await app.until(`the dropdown 「${name}」`, async () => {
    const lists = await app.all({ role: "AXPopUpButton", contains: `${name}: ` });
    return lists.find((b) => b.title.startsWith(`${name}: `)) ?? null;
  });
  await app.press({ role: "AXPopUpButton", name: button.title });
  await app.waitFor({ role: "AXMenuItem", name: item }, `the item 「${item}」`);
  await app.press({ role: "AXMenuItem", name: item });
}

/// The colour of the capture's pixel at `x`, `y` in points, as `#rrggbb`.
function pixel(shot, x, y) {
  const { image, scale } = shot;
  const at = (Math.round(y * scale) * image.width + Math.round(x * scale)) * 4;
  return "#" + [0, 1, 2].map((i) => image.data[at + i].toString(16).padStart(2, "0")).join("");
}

// Which theme a toolbar pixel reads as: the chrome of each theme (viewer.md 「색」 크롬, light
// `#F3F3F3`, or `#E5E5E5` in a window behind another, dark `#212121`) as the capture holds it after
// the display's colour management, which moves each channel by a few steps; read in the toolbar's
// empty middle.
const TOOLBAR_GAP = [1100, 52];
function themeOf(hex) {
  const grey = parseInt(hex.slice(1, 3), 16);
  return grey >= 0xc8 ? "light" : grey <= 0x40 ? "dark" : "neither";
}

/// Waits until the window's toolbar is drawn in `theme`'s chrome, capturing it each time.
async function waitTheme(app, file, theme, what) {
  const end = Date.now() + 10000;
  let seen;
  while (Date.now() < end) {
    const shot = await app.capture(file);
    seen = pixel(shot, ...TOOLBAR_GAP);
    if (themeOf(seen) === theme) return shot;
    await settle(200);
  }
  throw new Error(`${what}: the toolbar stays ${seen}, not the ${theme} chrome`);
}

export const settingsScenarios = [
  {
    id: "desktop/settings-language",
    async run(ctx) {
      const home = ctx.folder("home-language");
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      await using(await start(ctx, { home, args: [deck] }), async (app) => {
        await waitPosition(ctx, app, 1);
        await openSettings(ctx, app);
        await settle();
        let shot = await app.capture(join(ctx.evidence, "desktop-settings-general.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 설정 · 일반", {
          reason: `${TEXT_REASON}; the side menu is left out: the frame lists every later section (보기, 슬라이드 쇼, 글꼴, 접근성), which this build adds as each task builds it`,
          mask: [SIDE_MENU],
        });
        const language = await app.waitFor({ role: "AXPopUpButton", contains: ctx.t("viewer-settings-language") });
        await app.press({ role: "AXPopUpButton", name: language.title });
        await app.waitFor({ role: "AXMenuItem", name: "English" });
        await settle();
        shot = await app.capture(join(ctx.evidence, "desktop-settings-language-list.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 설정 · 표시 언어 목록", {
          reason: `${TEXT_REASON}; the side menu is left out as above`,
          mask: [SIDE_MENU],
        });
        await app.press({ role: "AXMenuItem", name: "English" });
        // The window's words follow at once, and the choice is kept.
        await app.waitFor({ role: "AXRadioButton", name: ctx.en.get("app-settings-section-general") }, "the settings in English");
        await app.waitFor({ role: "AXStaticText", value: ctx.en.get("app-settings-language-restart") }, "the bar naming the dialogs' language, in English");
        await app.press({ role: "AXRadioButton", name: ctx.en.get("app-settings-back") });
        await app.waitFor({ role: "AXButton", name: label(ctx, "open", "en") }, "the toolbar in English");
        await waitData(app, "language.json", (v) => v.language === "en", "language.json to hold English");
      });
      await using(await start(ctx, { home, args: [deck] }), async (app) => {
        await app.waitFor({ role: "AXButton", name: label(ctx, "open", "en") }, "the toolbar in English after a restart");
        await menu(app, ctx.en.get("viewer-command-settings.menu"));
        const button = await app.waitFor({ role: "AXPopUpButton", contains: ctx.en.get("viewer-settings-language") });
        await app.press({ role: "AXPopUpButton", name: button.title });
        const head = ctx.en.get("app-settings-language-system").split("{")[0];
        const row = await app.waitFor({ role: "AXMenuItem", contains: head }, "the system language row");
        await app.press({ role: "AXMenuItem", name: row.title });
        await app.waitFor({ role: "AXRadioButton", name: ctx.t("app-settings-back") }, "the settings back in the system language (Korean)");
        // The words follow at once; the open and save dialogs follow at the next start, which the
        // information bar says in the new language.
        await app.waitFor({ role: "AXStaticText", value: ctx.t("app-settings-language-restart") }, "the bar naming the dialogs' language");
        await settle();
        const changed = await app.capture(join(ctx.evidence, "desktop-settings-language-changed.png"));
        await ctx.compare(ctx.rec, changed, "뷰어 · 설정 · 표시 언어를 바꿈", {
          reason: `${TEXT_REASON}; the side menu is left out as above`,
          mask: [SIDE_MENU],
        });
        await app.press({ role: "AXRadioButton", name: ctx.t("app-settings-back") });
        await app.waitFor({ role: "AXButton", name: label(ctx, "open") }, "the toolbar back in the system language (Korean)");
        await waitData(app, "language.json", (v) => v.language === null || v.language === undefined, "language.json to hold the system language");
      });
    },
  },
  {
    id: "desktop/settings-general",
    async run(ctx) {
      const home = ctx.folder("home-general");
      const decks = ["하나", "둘", "셋", "넷", "다섯", "여섯", "일곱"].map((n) => ctx.copy(ctx.decks.quarterly, n));
      const t = Math.floor(Date.now() / 1000);
      writeFileSync(
        join(appData(home), "recent.json"),
        JSON.stringify({ schema: 1, entries: decks.map((path, i) => ({ path, kind: "folder", opened: t - i * 60 })) }),
      );
      await using(await start(ctx, { home }), async (app) => {
        await app.waitFor({ role: "AXButton", name: "일곱" }, "seven recent rows");
        // The recent count: five rows.
        await openSettings(ctx, app);
        await pick(app, ctx.t("viewer-settings-recent-count"), "5");
        await waitData(app, "settings.json", (v) => v.recent_count === 5, "settings.json to hold the recent count 5");
        await app.press({ role: "AXRadioButton", name: ctx.t("app-settings-back") });
        await app.waitFor({ role: "AXButton", name: "다섯" });
        check(!(await app.find({ role: "AXButton", name: "여섯" })), "the start page shows a sixth row with the count at 5");
        // Start with the last presentation.
        await openSettings(ctx, app);
        await pick(app, ctx.t("look-startup"), ctx.t("viewer-settings-startup-last"));
        await waitData(app, "settings.json", (v) => v.startup === "last-presentation", "settings.json to hold the last presentation at start");
      });
      await using(await start(ctx, { home }), async (app) => {
        await waitPosition(ctx, app, 1, "the last presentation opened at start");
        const w = await app.window();
        check(w.title === ctx.t("app-window-title-open", { name: "하나" }), `started with ${w.title}`);
        // Clearing the list.
        await openSettings(ctx, app);
        await pick(app, ctx.t("look-startup"), ctx.t("app-settings-startup-start-page"));
        await app.press({ role: "AXButton", name: ctx.t("look-recent-clear") });
        await waitData(app, "recent.json", (v) => v.entries.length === 0, "「목록 지우기」 to empty recent.json");
      });
      await using(await start(ctx, { home }), async (app) => {
        await app.waitFor({ role: "AXStaticText", value: ctx.t("panels-recent-none") }, "the empty recent list after clearing it");
      });
    },
  },
  {
    // viewer.md 「색」 테마: the window follows the system's appearance until 「어둡게 모드 끄기」 is
    // turned on, which draws it light; the choice is kept in settings.json and at the next start.
    // The system's appearance is never changed here: the machine that runs the lane keeps it
    // dark, which draws the dark frames; that the window follows the system as it changes is the
    // kittest the_theme_follows_the_systems_until_one_is_chosen.
    id: "desktop/settings-theme",
    async run(ctx) {
      check(systemDark(), "the system's appearance is not dark: the dark frames cannot be drawn without changing it");
      const home = ctx.folder("home-theme");
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      const shot = (name) => join(ctx.evidence, `desktop-theme-${name}.png`);
      const data = join(home, "Library", "Application Support", "TypeSlides");
      mkdirSync(data, { recursive: true });
      writeFileSync(join(data, "settings.json"), JSON.stringify({ schema: 1, appearance: "system" }));
      const toggle = async (app, what) => {
        const box = await app.waitFor({ role: "AXCheckBox", contains: ctx.t("look-dark-mode-off") }, "the checkbox 「어둡게 모드 끄기」");
        await app.press({ role: "AXCheckBox", name: box.title }, 0, what);
      };
      const { names } = seedMockupRecents(ctx, home);
      await using(await start(ctx, { home }), async (app) => {
        for (const n of names) await app.waitFor({ role: "AXButton", name: n }, `the recent row 「${n}」`);
        await settle();
        const s = await waitTheme(app, shot("start-dark"), "dark", "the start page in the system's dark theme");
        // As 「뷰어 · 프레젠테이션 없음」 is held (desktop/recent-list).
        await ctx.compare(ctx.rec, s, "뷰어 · 어둡게 · 프레젠테이션 없음", {
          mask: [[880, 360, 480, 140]],
          reason: `${TEXT_REASON}; the location column is left out, its folders being this lane's scratch`,
        });
      });
      await using(await start(ctx, { home, args: [deck] }), async (app) => {
        await waitPosition(ctx, app, 1);
        let s = await waitTheme(app, shot("normal-dark"), "dark", "the normal view in the system's dark theme");
        // As 「뷰어 · 기본」 is held (desktop/open-folder): the title bar, the toolbar and the
        // status bar, the body being V10's.
        await ctx.compare(ctx.rec, s, "뷰어 · 어둡게 · 기본", {
          regions: [
            [0, 0, 1600, 73],
            [0, 973, 1600, 27],
          ],
          // Light glyphs on the dark chrome leave more anti-aliased blocks than dark ones on
          // the light chrome: 9.1% measured, the bars' colours equal.
          tolerance: 0.1,
          reason: `${TEXT_REASON}; only the title bar, the toolbar and the status bar are compared, the slide list, the slide area and the notes pane being V10's`,
        });
        // 「어둡게 모드 끄기」 turned on draws the window light at once.
        await openSettings(ctx, app);
        await toggle(app, "「어둡게 모드 끄기」 on");
        await waitData(app, "settings.json", (v) => v.appearance === "light", "settings.json to hold the light theme");
        await waitTheme(app, shot("forced-light"), "light", "「어둡게 모드 끄기」 on");
        // Turned off, the window follows the system's dark appearance again.
        await toggle(app, "「어둡게 모드 끄기」 off");
        await waitData(app, "settings.json", (v) => v.appearance === "system", "settings.json to follow the system");
        await settle();
        s = await waitTheme(app, shot("settings-dark"), "dark", "「어둡게 모드 끄기」 off");
        await ctx.compare(ctx.rec, s, "뷰어 · 어둡게 · 설정 · 일반", {
          reason: `${TEXT_REASON}; the side menu is left out as in 「뷰어 · 설정 · 일반」`,
          mask: [SIDE_MENU],
        });
        // On again, kept for the restart below.
        await toggle(app, "「어둡게 모드 끄기」 on again");
        await waitData(app, "settings.json", (v) => v.appearance === "light", "settings.json to hold the light theme again");
      });
      // The choice is kept: a restart starts light.
      await using(await start(ctx, { home, args: [deck] }), async (app) => {
        await waitPosition(ctx, app, 1);
        await waitTheme(app, shot("restart-light"), "light", "the kept 「어둡게 모드 끄기」 after a restart");
        await openSettings(ctx, app);
        await toggle(app, "「어둡게 모드 끄기」 off after the restart");
        await waitData(app, "settings.json", (v) => v.appearance === "system", "settings.json to follow the system again");
      });
    },
  },
  {
    id: "desktop/settings-pdf",
    async run(ctx) {
      const home = ctx.folder("home-pdf");
      mkdirSync(join(home, "Documents"), { recursive: true });
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      await using(await start(ctx, { home, args: [deck] }), async (app) => {
        await waitPosition(ctx, app, 1);
        await openSettings(ctx, app, "viewer-settings-section-pdf");
        await app.waitFor({ role: "AXPopUpButton", contains: ctx.t("app-settings-pdf-folder") });
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-settings-pdf.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 설정 · PDF 내보내기", {
          reason: `${TEXT_REASON}; the side menu is left out, the frame's listing every later section`,
          mask: [SIDE_MENU],
        });
        // Each location the dialog starts at, and the hidden slides' first value.
        const where = [
          ["app-settings-pdf-folder-documents", "Documents"],
          ["viewer-settings-pdf-folder-beside", basename(dirname(deck))],
        ];
        for (const [key, folder] of where) {
          await pick(app, ctx.t("app-settings-pdf-folder"), ctx.t(key));
          await app.press({ role: "AXRadioButton", name: ctx.t("app-settings-back") });
          await app.press({ role: "AXButton", name: label(ctx, "export-pdf") });
          const location = `${ctx.t("viewer-pdf-location")}: ${folder}`;
          await app.waitFor({ role: "AXButton", name: location }, `the dialog's location 「${folder}」 for 「${ctx.t(key)}」`);
          await app.press({ role: "AXButton", name: ctx.t("viewer-pdf-cancel") });
          await openSettings(ctx, app, "viewer-settings-section-pdf");
        }
        const hidden = await app.waitFor({ role: "AXCheckBox", contains: ctx.t("viewer-settings-pdf-hidden") });
        await app.press({ role: "AXCheckBox", name: hidden.title });
        await waitData(app, "settings.json", (v) => v.pdf_hidden === true, "settings.json to hold the hidden slides on");
        await app.press({ role: "AXRadioButton", name: ctx.t("app-settings-back") });
        await app.press({ role: "AXButton", name: label(ctx, "export-pdf") });
        const box = await app.waitFor({ role: "AXCheckBox", contains: ctx.t("viewer-pdf-hidden", { count: 0 }).split("(")[0].trim() });
        check(box.value === "1", "the dialog's 「숨긴 슬라이드 포함」 does not start from the setting");
        await app.press({ role: "AXButton", name: ctx.t("viewer-pdf-cancel") });
        ctx.rec.notes.push("「내보낸 뒤 파일 열기」 is not switched on: it opens the system's PDF app, which takes the screen");
      });
    },
  },
  {
    // 「접근성」: what a screen reader is told of the slides, the motion setting the show
    // follows and when the focus ring is drawn (viewer.md 「설정」 접근성). Each choice is kept
    // in settings.json, and the cover's title is read from the slide only while the first row is
    // on.
    id: "desktop/settings-accessibility",
    async run(ctx) {
      const home = ctx.folder("home-accessibility");
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      await using(await start(ctx, { home, args: [deck] }), async (app) => {
        await waitPosition(ctx, app, 1);
        await openSettings(ctx, app, "app-settings-section-accessibility");
        await app.waitFor({ role: "AXPopUpButton", contains: ctx.t("viewer-settings-a11y-motion") });
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-settings-accessibility.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 설정 · 접근성", {
          reason: `${TEXT_REASON}; the side menu is left out, the frame's listing every later section`,
          mask: [SIDE_MENU],
        });
        for (const [key, value] of [
          ["app-settings-a11y-motion-reduce", "reduce"],
          ["app-settings-a11y-motion-play", "play"],
          ["app-settings-a11y-motion-system", "system"],
        ]) {
          await pick(app, ctx.t("viewer-settings-a11y-motion"), ctx.t(key));
          await waitData(app, "settings.json", (v) => v.motion === value, `settings.json to hold the motion 「${ctx.t(key)}」`);
        }
        // The cover's title is read from the slide while the setting is on, and only then.
        const title = { role: "AXStaticText", value: TITLE };
        const announce = await app.waitFor({ role: "AXCheckBox", contains: ctx.t("viewer-settings-a11y-announce") });
        check(announce.value === "1", "「화면 읽기 프로그램에 슬라이드 내용 알리기」 does not start on");
        await app.key(KEY_CODES.Escape);
        await app.waitFor(title, "the cover's title read from the slide");
        await openSettings(ctx, app, "app-settings-section-accessibility");
        await app.press({ role: "AXCheckBox", name: announce.title });
        await waitData(app, "settings.json", (v) => v.announce === false, "settings.json to hold the slide content not told");
        await app.key(KEY_CODES.Escape);
        await waitPosition(ctx, app, 1);
        await app.waitGone(title, "the cover's title no longer read");
        await openSettings(ctx, app, "app-settings-section-accessibility");
        await app.press({ role: "AXCheckBox", name: announce.title });
        await waitData(app, "settings.json", (v) => v.announce === true, "settings.json to hold the slide content told");
        const focus = await app.waitFor({ role: "AXCheckBox", contains: ctx.t("app-settings-a11y-focus") });
        check(focus.value === "0", "「키보드 포커스 항상 표시」 does not start off");
        await app.press({ role: "AXCheckBox", name: focus.title });
        await waitData(app, "settings.json", (v) => v.focus_always === true, "settings.json to hold the focus always shown");
      });
    },
  },
  {
    id: "desktop/about-licenses",
    async run(ctx) {
      // The clipboard is the person's: it is read before 「버전 정보 복사」 and put back after.
      const clipboard = execFileSync("pbpaste", { encoding: "utf8" });
      try {
        const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
        await using(await start(ctx, { args: [deck] }), async (app) => {
          await waitPosition(ctx, app, 1);
          // Where the side menu's 「정보」 stands on the settings page, for the web page.
          await openSettings(ctx, app);
          await settle();
          const general = await app.capture(join(ctx.evidence, "desktop-settings-for-web.png"));
          const row = await app.find({ role: "AXRadioButton", name: ctx.t("app-settings-section-about") });
          ctx.layout.about = {
            x: row.frame[0] - general.frame[0] + row.frame[2] / 2,
            y: row.frame[1] - general.frame[1] + row.frame[3] / 2,
            capture: general.file,
          };
          await app.press({ role: "AXRadioButton", name: ctx.t("app-settings-section-about") });
          const version = await app.waitFor({ role: "AXStaticText", contains: ctx.t("about-version").split("{")[0] });
          check(/\d+\.\d+/.test(version.value), `the about page shows 「${version.value}」`);
          await app.waitFor({ role: "AXStaticText", value: ctx.t("about-made-by") });
          await settle();
          let shot = await app.capture(join(ctx.evidence, "desktop-about.png"));
          await ctx.compare(ctx.rec, shot, "뷰어 · 설정 · 정보", { reason: `${TEXT_REASON}; the side menu is left out, the frame's listing every later section`, mask: [SIDE_MENU] });
          await app.press({ role: "AXButton", name: ctx.t("about-copy-info") });
          await app.waitFor({ role: "AXStaticText", contains: ctx.t("about-copied-message") });
          const copied = execFileSync("pbpaste", { encoding: "utf8" });
          check(copied.includes(version.value.replace(/^[^0-9]*/, "").split(" ")[0]), `the clipboard holds 「${copied}」`);
          await settle();
          shot = await app.capture(join(ctx.evidence, "desktop-about-copied.png"));
          await ctx.compare(ctx.rec, shot, "뷰어 · 설정 · 정보 · 버전 정보를 복사함", { reason: `${TEXT_REASON}; the side menu is left out, the frame's listing every later section`, mask: [SIDE_MENU] });
          // The licenses page and one license's text.
          await app.press({ role: "AXButton", name: ctx.t("about-open-source") });
          await app.waitFor({ role: "AXStaticText", value: ctx.t("about-licenses-heading") });
          // The list's rows are drawn as they scroll into view: its first rows are there.
          const rows = await app.all({ role: "AXRow" });
          check(rows.length >= 5, `the licenses list shows ${rows.length} rows`);
          const first = rows[0];
          check(/, /.test(first.title ?? ""), `the first row reads 「${first.title}」, not 「name, license」`);
          // The rows are the groups, then one row of the other libraries.
          const others = ctx.t("about-licenses-others").split("{")[0].trim();
          const last = rows.at(-1)?.title ?? "";
          check(last.startsWith(others), `the last row reads 「${last}」, not 「${others} n개」`);
          await settle();
          shot = await app.capture(join(ctx.evidence, "desktop-licenses.png"));
          await ctx.compare(ctx.rec, shot, "뷰어 · 설정 · 오픈 소스 라이선스", {
            reason: `${TEXT_REASON}; the side menu and the table's rows are left out: the rows are this build's dependencies, one per package, where the frame groups them by use (reported)`,
            mask: [SIDE_MENU, [200, 160, 1400, 840]],
          });
          await app.press({ role: "AXRow", name: first.title });
          // An open row shows each license text after the members it covers, as names and
          // versions joined by commas and a blank line (「ecolor 0.37.0, egui 0.37.0\n\nMIT …」).
          await app.until(`the license texts of 「${first.title}」`, async () =>
            (await app.all({ role: "AXStaticText" })).some((n) => /\S+ \d+\.\d+\S*\n\n\S/.test(n.value ?? "")),
          );
          await settle();
          shot = await app.capture(join(ctx.evidence, "desktop-license-text.png"));
          await ctx.compare(ctx.rec, shot, "뷰어 · 설정 · 라이선스 전문", {
            reason: `${TEXT_REASON}; the title bar and the page's heading line only: the text below is the first dependency's license, not the mockup's example`,
            regions: [[0, 0, 1600, 33], [200, 33, 1400, 90]],
          });
        });
      } finally {
        execFileSync("pbcopy", { input: clipboard });
      }
    },
  },
];
