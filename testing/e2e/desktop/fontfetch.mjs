// Fetching a font group on the user's confirmation on the desktop (viewer.md 「상태와 문구」
// 글꼴): the app reads only the essential groups from its own folder, a presentation that needs
// the Japanese Gothic group asks before anything is fetched, 「받기」 fetches it from the mirror
// the app data names and the slide is drawn, a fetch the mirror cannot answer fails with
// 「다시 시도」, a show asks first, and 설정 › 글꼴 lists the groups.

import { createReadStream, mkdirSync, readFileSync, statSync, symlinkSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { KEY_CODES, check, position, settle, start, using } from "./helpers.mjs";
import { openSettings } from "./settings.mjs";

/// The deck's name in the scenarios.
const NAME = "분기 보고";

/// The message bar under the toolbar at the viewer.md window: its icon with the words before
/// the deck's own numbers and names, and its buttons at the right end, which frame and capture
/// share.
const BAR_START = [260, 81, 230, 40];
const BAR_END = [1140, 81, 132, 40];
/// The settings page's font group table at the viewer.md window.
const TABLE = [[260, 380, 960, 95]];

/// The settings page's side menu and title at the viewer.md window.
const SIDE_AND_TITLE = [[260, 60, 960, 50], [0, 200, 208, 60]];
/// A text that gives a download address: the frames give the repository's, the scenarios' mirror
/// answers with its own.
const ADDRESS_TEXT = /https?:\/\/|GitHub의|에서 받습니다|에서 받는 중|에서 일본어|에서 받지 못했습니다|^미러 /;

const TEXT_REASON =
  "the mockup is HTML in Chrome's text renderer and the app draws Selawik and Noto Sans CJK in egui: glyph shapes and word widths differ";

/// The files of the app font set's groups as `fonts.lock` lists them: file name → { group,
/// essential }.
function lockGroups(lock) {
  const files = {};
  let entry = null;
  for (const line of readFileSync(lock, "utf8").split("\n")) {
    if (line.trim() === "[[file]]") {
      entry = {};
      continue;
    }
    const m = line.match(/^(\w+)\s*=\s*"?([^"]*)"?\s*$/);
    if (!entry || !m) continue;
    entry[m[1]] = m[2];
    if (entry.file && entry.group && "bytes" in entry && entry.family !== undefined) {
      files[entry.file] = { group: entry.group, essential: entry.essential === "true" };
    }
  }
  return files;
}

/// A folder in `dir` holding the essential groups of the app font set in `fonts`, linked: the
/// app's own folder as a packaged app ships it.
function shippedFonts(ctx, dir) {
  const lock = join(ctx.decks.quarterly, "..", "..", "..", "fonts", "fonts.lock");
  const shipped = join(dir, "shipped-fonts");
  mkdirSync(shipped, { recursive: true });
  for (const [file, { essential }] of Object.entries(lockGroups(lock))) {
    if (essential) symlinkSync(join(ctx.lane.fonts, file), join(shipped, file));
  }
  return shipped;
}

/// The quarterly deck copied as `NAME` with a line of its second slide in Noto Sans JP: only
/// that slide needs the Japanese Gothic group.
function japaneseDeck(ctx) {
  const deck = ctx.copy(ctx.decks.quarterly, NAME);
  const results = join(deck, "slides", "results.tsx");
  const text = readFileSync(results, "utf8");
  const line = "<P level={1}>신규 고객 수 증가</P>";
  check(text.includes(line), "the quarterly deck's results slide changed");
  writeFileSync(
    results,
    text.replace(
      line,
      '<P level={1}><R font={{ latin: "Noto Sans JP", ea: "Noto Sans JP" }} lang="ja-JP">新規顧客数の増加</R></P>',
    ),
  );
  return deck;
}

/// A mirror of the app font set in `fonts` on a free port, sending each file in parts of
/// 256 KiB every 40 ms so a fetch stays under way for a few seconds, or answering 404 to
/// every file while `missing()` holds; every path asked for is in `asked`.
async function mirror(fonts, missing = () => false) {
  const asked = [];
  const server = createServer((request, response) => {
    const name = decodeURIComponent(new URL(request.url, "http://x").pathname).split("/").pop();
    asked.push(name);
    const file = join(fonts, name);
    let size;
    try {
      size = statSync(file).size;
    } catch {
      size = undefined;
    }
    if (missing() || size === undefined) {
      response.writeHead(404).end();
      return;
    }
    response.writeHead(200, { "content-type": "font/otf", "content-length": size });
    const stream = createReadStream(file, { highWaterMark: 256 * 1024 });
    stream.on("data", (part) => {
      stream.pause();
      response.write(part);
      setTimeout(() => stream.resume(), 40);
    });
    stream.on("end", () => response.end());
  });
  await new Promise((done) => server.listen(0, "127.0.0.1", done));
  return { server, asked, url: `http://127.0.0.1:${server.address().port}/fonts` };
}

/// A home folder whose app data names `url` as the mirror the groups are fetched from.
function homeWithMirror(ctx, name, url) {
  const home = ctx.folder(name);
  const data = join(home, "Library", "Application Support", "SlideGlance");
  mkdirSync(data, { recursive: true });
  writeFileSync(join(data, "font-origin.json"), JSON.stringify({ schema: 1, mirror: url }));
  return home;
}

/// Starts the viewer on the Japanese deck over the shipped fonts, with `home`.
async function opened(ctx, home, deck, shipped) {
  const app = await start(ctx, { home, args: [deck], env: { SLIDEGLANCE_FONTS: shipped } });
  await app.until("the presentation's slides", async () => (await position(ctx, app))?.[1] > 1, 60000);
  return app;
}

/// The text of the window that starts with the part of `id`'s text, filled from `args`,
/// before its first placeable the scenarios do not fill (a particle or a choice).
async function textOf(ctx, app, id, args) {
  const head = ctx.t(id, args).split("{")[0].trim();
  return (await app.texts()).find((t) => t.text.startsWith(head))?.text;
}

/// The window's text that holds every one of `parts`.
async function textWith(app, parts) {
  return (await app.texts()).find((t) => parts.every((p) => t.text.includes(p)))?.text;
}

/// Checks that `text` gives the mirror's whole base address (scheme, host, port and the folder,
/// ending in a slash) and names no file of the set.
function namesTheAddress(text, source, what) {
  const base = `${source.url}/`;
  check(text?.includes(base), `${what} does not give the address ${base}: ${text}`);
  check(!/\.otf/.test(text), `${what} names a file: ${text}`);
}

/// Whether the slide's card 「글꼴이 없어 슬라이드 n…」 stands in the window.
async function card(ctx, app, number) {
  return Boolean(await textOf(ctx, app, "viewer-fonts-missing-title", { number }));
}

export const fontFetchScenarios = [
  {
    id: "desktop/fonts-fetch",
    async run(ctx) {
      const dir = ctx.folder("fonts-fetch");
      const shipped = shippedFonts(ctx, dir);
      const deck = japaneseDeck(ctx);
      const source = await mirror(ctx.lane.fonts);
      try {
        const home = homeWithMirror(ctx, "fonts-fetch-home", source.url);
        await using(await opened(ctx, home, deck, shipped), async (app) => {
          // The second slide needs the Japanese Gothic group: the bar asks, nothing is fetched.
          await app.key(KEY_CODES.ArrowDown);
          const asking = await app.until("「글꼴 받기 확인」", () => textOf(ctx, app, "viewer-fonts-download-message"), 60000);
          ctx.rec.notes.push(`bar: ${asking}`);
          namesTheAddress(asking, source, "the confirmation bar");
          check(asking.includes("MB"), `the confirmation bar states no size: ${asking}`);
          await app.until("the slide's card", () => card(ctx, app, 2));
          await sleep(3000);
          check(source.asked.length === 0, `requests left unasked: ${source.asked.join(", ")}`);
          await settle();
          const shot = await app.capture(join(ctx.evidence, "desktop-fonts-confirm.png"));
          await ctx.compare(ctx.rec, shot, "뷰어 · 글꼴 받기 확인", {
            regions: [BAR_START, BAR_END],
            tolerance: 0.25,
            ignore: [ADDRESS_TEXT],
            reason: `${TEXT_REASON}; the message bar, whose slide numbers are this deck's and which gives the mirror's address where the frame gives the repository's (a longer sentence, so another line break)`,
          });
          // 「받기」 fetches the group from the mirror; the bar says how far it is.
          await app.press({ role: "AXButton", name: ctx.t("viewer-fonts-download") });
          const fetching = await app.until("「글꼴 받는 중」", () => textWith(app, [ctx.t("viewer-fonts-set-sans-jp"), "MB", "/"]), 20000);
          ctx.rec.notes.push(`fetching: ${fetching}`);
          namesTheAddress(fetching, source, "the bar while the group downloads");
          await settle(200);
          const under = await app.capture(join(ctx.evidence, "desktop-fonts-downloading.png"));
          await ctx.compare(ctx.rec, under, "뷰어 · 글꼴 받는 중", {
            regions: [[260, 81, 190, 40], [1190, 81, 82, 40]],
            tolerance: 0.25,
            ignore: [ADDRESS_TEXT],
            reason: `${TEXT_REASON}; the bar's progress and sizes are this fetch's, and it gives the mirror's address where the frame gives the repository's`,
          });
          await app.until("the slide drawn", async () => !(await card(ctx, app, 2)), 120000);
          const asked = [...new Set(source.asked)].sort();
          check(
            asked.length === 2 && asked.every((f) => f.startsWith("NotoSansCJKjp-")),
            `the fetch asked for ${asked.join(", ")}`,
          );
          check(!(await textOf(ctx, app, "viewer-status-fonts-missing")), "「받지 않은 글꼴 n」 stays");
        });
      } finally {
        source.server.close();
      }
    },
  },
  {
    id: "desktop/fonts-fetch-failed",
    async run(ctx) {
      const dir = ctx.folder("fonts-fetch-failed");
      const shipped = shippedFonts(ctx, dir);
      const deck = japaneseDeck(ctx);
      let missing = true;
      const source = await mirror(ctx.lane.fonts, () => missing);
      try {
        const home = homeWithMirror(ctx, "fonts-fetch-failed-home", source.url);
        await using(await opened(ctx, home, deck, shipped), async (app) => {
          await app.key(KEY_CODES.ArrowDown);
          await app.until("「글꼴 받기 확인」", () => textOf(ctx, app, "viewer-fonts-download-message"), 60000);
          await app.press({ role: "AXButton", name: ctx.t("viewer-fonts-download") });
          const failed = await app.until("the failure bar", () => textWith(app, [ctx.t("viewer-fonts-set-sans-jp"), ctx.t("viewer-reason-download-missing")]), 30000);
          ctx.rec.notes.push(`failure: ${failed}`);
          namesTheAddress(failed, source, "the failure bar");
          check(failed.includes("MB"), `the failure bar states no size: ${failed}`);
          await settle();
          const shot = await app.capture(join(ctx.evidence, "desktop-fonts-failed.png"));
          await ctx.compare(ctx.rec, shot, "뷰어 · 글꼴을 받지 못함", {
            regions: [[260, 81, 180, 40], BAR_END],
            tolerance: 0.25,
            ignore: [ADDRESS_TEXT],
            reason: `${TEXT_REASON}; the reason is the mirror's 404 where the frame shows a network failure, and the bar gives the mirror's address where the frame gives the repository's`,
          });
          // 「다시 시도」 asks the mirror again, which now answers.
          missing = false;
          await app.press({ role: "AXButton", name: ctx.t("viewer-fonts-retry") });
          await app.until("the slide drawn", async () => !(await card(ctx, app, 2)), 120000);
        });
      } finally {
        source.server.close();
      }
    },
  },
  {
    id: "desktop/fonts-fetch-show",
    async run(ctx) {
      const dir = ctx.folder("fonts-fetch-show");
      const shipped = shippedFonts(ctx, dir);
      const deck = japaneseDeck(ctx);
      const source = await mirror(ctx.lane.fonts);
      try {
        const home = homeWithMirror(ctx, "fonts-fetch-show-home", source.url);
        await using(await opened(ctx, home, deck, shipped), async (app) => {
          await app.key(KEY_CODES.ArrowDown);
          await app.until("「글꼴 받기 확인」", () => textOf(ctx, app, "viewer-fonts-download-message"), 60000);
          await app.key(KEY_CODES.ArrowDown);
          // 「처음부터」 asks first while the group is missing.
          await app.press({ role: "AXButton", name: ctx.t("viewer-command-from-start") });
          const title = ctx.t("viewer-fonts-confirm-title");
          await app.until("「받지 않은 글꼴이 있습니다」", async () => (await app.texts()).some((t) => t.text === title));
          const asked = await textWith(app, [ctx.t("viewer-fonts-set-sans-jp"), `${source.url}/`]);
          namesTheAddress(asked, source, "the question before the show");
          check(asked.includes("MB"), `the question states no size: ${asked}`);
          await settle();
          const shot = await app.capture(join(ctx.evidence, "desktop-fonts-question.png"));
          await ctx.compare(ctx.rec, shot, "뷰어 · 슬라이드 쇼 · 받지 않은 글꼴", {
            regions: [[395, 330, 300, 26]],
            tolerance: 0.15,
            reason: `${TEXT_REASON}; the dialog's title, the slide behind its buttons being this deck's`,
          });
          // 「그대로 시작」 starts the show; the slide that waits stands as a card on its black.
          await app.press({ role: "AXButton", name: ctx.t("viewer-fonts-confirm-start") });
          // The show starts on the first slide; the second, whose group is missing, stands as a
          // card. A key posted while the show still opens is lost, so it is posted until then.
          await app.until("the card in the show", async () => {
            if (await card(ctx, app, 2)) return true;
            await app.key(KEY_CODES.ArrowRight);
            await sleep(1500);
            return card(ctx, app, 2);
          }, 30000);
          await app.key(KEY_CODES.Escape);
          check(source.asked.length === 0, `the show fetched ${source.asked.join(", ")}`);
        });
      } finally {
        source.server.close();
      }
    },
  },
  {
    id: "desktop/fonts-settings",
    async run(ctx) {
      const dir = ctx.folder("fonts-settings");
      const shipped = shippedFonts(ctx, dir);
      const deck = japaneseDeck(ctx);
      const source = await mirror(ctx.lane.fonts);
      try {
        const home = homeWithMirror(ctx, "fonts-settings-home", source.url);
        await using(await opened(ctx, home, deck, shipped), async (app) => {
          await openSettings(ctx, app, "viewer-settings-section-fonts");
          const jp = ctx.t("viewer-fonts-set-row", { name: ctx.t("viewer-fonts-set-sans-jp"), family: "Noto Sans CJK JP" });
          await app.until("the group table", async () => (await app.texts()).some((t) => t.text.startsWith(jp)));
          // 「글꼴 받는 곳」 names the mirror font-origin.json gives, as its domain only.
          const mirrorName = ctx.t("viewer-fonts-place-mirror", { address: `${source.url}/` });
          const place = await app.until("the download source row", () => textWith(app, [mirrorName]));
          namesTheAddress(place, source, "the download source row");
          // 「받기」 on the Japanese Gothic row fetches it; its row then says 「받음」 with 「지우기」.
          const rows = await app.all({ role: "AXButton", name: ctx.t("viewer-fonts-download") });
          check(rows.length >= 7, `the table offers 「받기」 on ${rows.length} rows`);
          // The Japanese Gothic row is the first not included; a bar's 「받기」 would stand above it.
          await app.press({ role: "AXButton", name: ctx.t("viewer-fonts-download") }, rows.length - 7);
          await app.until("the group fetched", async () => (await app.all({ role: "AXButton", name: ctx.t("viewer-fonts-delete") })).length === 1, 120000);
          await settle();
          const shot = await app.capture(join(ctx.evidence, "desktop-settings-fonts.png"));
          await ctx.compare(ctx.rec, shot, "뷰어 · 설정 · 글꼴", {
            regions: SIDE_AND_TITLE,
            tolerance: 0.12,
            ignore: [ADDRESS_TEXT, /^글꼴 받는 곳$/, /^받는 주소$/],
            reason: `${TEXT_REASON}; the title and the menu row of this section only: the mirror's one address stands where the frame lists the repositories' seven, which moves the table (the rows are asserted in the scenario)`,
          });
          // 「지우기」 takes it away again.
          await app.press({ role: "AXButton", name: ctx.t("viewer-fonts-delete") });
          await app.until("the group deleted", async () => (await app.all({ role: "AXButton", name: ctx.t("viewer-fonts-delete") })).length === 0);
        });
      } finally {
        source.server.close();
      }
    },
  },
];
