// The window kept where it was left, a writer editing the presentation while the viewer
// shows it, and several windows (viewer.md 「상태의 소유와 한도」 창 크기와 위치, 「바깥 변경」,
// 「실시간 편집 경로」, 「여러 창」).

import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { compareBlocks } from "../lib/compare.mjs";
import { alive } from "./app.mjs";
import { DECK_NAME, chords, check, menu, settle, start, using, waitPosition } from "./helpers.mjs";

/// The app menu's 「종료」 row: the system's, its name carrying the app's.
async function quitRow(ctx, app) {
  const head = ctx.t("viewer-menu-quit").split("{")[0].trim();
  const rows = await app.all({ role: "AXMenuItem" });
  return rows.find((r) => (r.title ?? "").endsWith(head) || (r.title ?? "").includes(head))?.title;
}

/// The share of `region` (window points) that differs between two captures.
export function changed(a, b, region) {
  return compareBlocks(a.image, a.scale, b.image, b.scale, {
    size: [a.frame[2], a.frame[3]],
    cell: 4,
    channel: 8,
    regions: [region],
  }).share;
}

export const windowScenarios = [
  {
    id: "desktop/window-place",
    async run(ctx) {
      const home = ctx.folder("home-place");
      const place = [120, 90, 1200, 760];
      await using(await start(ctx, { home, size: [place[2], place[3]] }), async (app) => {
        await app.move(place[0], place[1]);
        await settle(600);
        const f = (await app.window()).frame;
        check(f.join() === place.join(), `the window stands at ${f} after the move`);
        const quit = await quitRow(ctx, app);
        check(quit, "no 「종료」 row in the app menu");
        await app.quit(quit);
      });
      const kept = JSON.parse(readFileSync(join(home, "Library", "Application Support", "TypeSlides", "viewer-window.json"), "utf8"));
      ctx.rec.notes.push(`viewer-window.json: ${JSON.stringify(kept)}`);
      await using(await start(ctx, { home, size: null }), async (app) => {
        await settle(600);
        const f = (await app.window()).frame;
        check(
          f.every((v, i) => Math.abs(v - place[i]) <= 1),
          `the window opened at ${f}, not where it was left (${place})`,
        );
      });
    },
  },
  {
    id: "desktop/writer-edits",
    async run(ctx) {
      // A writer edits the presentation folder the viewer shows (here a file edit, as an
      // editor's save or an agent's write lands): the shown slide and its thumbnail are drawn
      // again, the other slides are left as they were, and an edit to another slide changes
      // only that slide's thumbnail.
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await waitPosition(ctx, app, 1);
        await settle(800);
        // The page and the notes under it, without the row above them, where the bar that tells of the
        // changed file comes a few frames before the page is drawn again.
        const area = [252, 110, 1348, 863];
        const thumbs = (await app.all({ role: "AXGroup" })).filter((g) => /^\d+$/.test(g.title ?? ""));
        const w = (await app.window()).frame;
        const thumb = (n) => {
          const t = thumbs.find((g) => g.title === String(n));
          return [t.frame[0] - w[0], t.frame[1] - w[1], t.frame[2], t.frame[3]];
        };
        const before = await app.capture(join(ctx.evidence, "desktop-writer-before.png"));
        // The shown slide's title.
        const cover = join(deck, "slides", "cover.tsx");
        writeFileSync(cover, readFileSync(cover, "utf8").replace("SlideGlance 2 분기 보고", "E2E로 바꾼 제목"));
        const wrote = Date.now();
        let after;
        await app.until("the shown slide drawn again", async () => {
          after = await app.capture(join(ctx.evidence, "desktop-writer-after.png"));
          return changed(before, after, area) > 0.002;
        }, 15000);
        const ms = Date.now() - wrote;
        ctx.rec.notes.push(`the edited slide was on the screen ${ms} ms after the write (poll every capture)`);
        check(changed(before, after, thumb(1)) > 0.002, "the edited slide's thumbnail was not drawn again");
        for (const n of [2, 3]) {
          check(changed(before, after, thumb(n)) === 0, `slide ${n}'s thumbnail changed with an edit to slide 1`);
        }
        // Another slide's edit: its thumbnail alone.
        const plan = join(deck, "slides", "results.tsx");
        writeFileSync(plan, readFileSync(plan, "utf8").replace("<Title>분기 실적</Title>", "<Title>E2E 실적</Title>"));
        let third;
        await app.until("slide 2's thumbnail drawn again", async () => {
          third = await app.capture(join(ctx.evidence, "desktop-writer-other.png"));
          return changed(after, third, thumb(2)) > 0.002;
        }, 15000);
        check(changed(after, third, area) === 0, "the shown slide changed with an edit to slide 2");
        check(changed(after, third, thumb(3)) === 0, "slide 3's thumbnail changed with an edit to slide 2");
        await waitPosition(ctx, app, 1, "the viewer still on slide 1");
      });
    },
  },
  {
    id: "desktop/windows",
    async run(ctx) {
      // Each presentation in a window of its own; 「새 창」 copies the window in front at its
      // place; 「다음 창」; closing one window leaves the others working; with the last closed
      // the app runs on with its menu bar; the Dock's reopen opens the start page, whose recent
      // row's 「새 창에서 열기」 opens the presentation beside it.
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      const pptx = ctx.copy(ctx.decks.featurePptx, "feature-deck.pptx");
      const shots = [];
      const shoot = async (app, name) => {
        for (const [n, w] of (await app.windows()).entries()) {
          shots.push(app.captureNumber(w.number, join(ctx.evidence, `desktop-windows-${name}-${n + 1}.png`)));
        }
      };
      const count = async (app, n, what) => {
        await app.until(what ?? `${n} windows`, async () => (await app.windows()).length === n, 30000);
      };
      // The light theme the mockup's frames draw, whatever the system's appearance.
      const home = ctx.folder("home-windows");
      const data = join(home, "Library", "Application Support", "TypeSlides");
      mkdirSync(data, { recursive: true });
      writeFileSync(join(data, "settings.json"), JSON.stringify({ schema: 1, appearance: "light" }));
      await using(await start(ctx, { home, args: [deck, pptx], size: null }), async (app) => {
        await count(app, 2, "a window for each presentation given");
        const want = [ctx.t("app-window-title-open", { name: "feature-deck" }), ctx.t("app-window-title-open", { name: DECK_NAME })].sort().join();
        let titles;
        await app.until("each window titled by its presentation", async () => {
          titles = (await app.windows()).map((w) => w.name).sort();
          return titles.join() === want;
        }, 60000).catch(() => check(false, `the windows are titled ${JSON.stringify(titles)}`));
        await waitPosition(ctx, app, 1);
        await settle(1500);
        await shoot(app, "two");

        // The menu bar follows the window in front, whose presentation may still be opening.
        const newWindow = { role: "AXMenuItem", name: ctx.t("viewer-command-new-window") };
        await app.until("「새 창」 enabled", async () => (await app.find(newWindow))?.enabled !== false, 30000);
        await menu(app, ctx.t("viewer-command-new-window"));
        await count(app, 3, "a third window from 「새 창」");
        let all;
        await app.until("the new window titled by its presentation", async () => {
          all = await app.windows();
          return all.every((w) => w.name !== ctx.t("viewer-window-title"));
        }, 60000);
        const twinsOf = (windows) => windows.filter((w) => windows.filter((o) => o.name === w.name).length === 2);
        let twins = twinsOf(all);
        check(twins.length === 2, `「새 창」 made no second window of one presentation: ${JSON.stringify(all.map((w) => w.name))}`);
        // The window opens through the system's opening animation, which grows it into its place.
        await app.until("the new window at the place of the one it copies", async () => {
          twins = twinsOf(await app.windows());
          return twins.length === 2 && twins[0].bounds.join() === twins[1].bounds.join();
        }, 5000).catch(() => undefined);
        check(twins[0].bounds.join() === twins[1].bounds.join(), `the new window stands at ${twins[0].bounds}, the one it copies at ${twins[1].bounds}`);
        const rows = await app.all({ role: "AXMenuItem" });
        for (const w of all) {
          check(rows.filter((r) => r.title === w.name).length >= 1, `the window list has no row 「${w.name}」`);
        }
        await settle(1500);
        await shoot(app, "new-window");

        await menu(app, ctx.t("viewer-command-next-window"));
        await settle();
        const close = chords(ctx, "close-window")[0];
        await app.key(close.code, close.mods);
        await count(app, 2, "two windows after ⌘W closed one");
        // The window left in front keeps working: its slide list steps to slide 2.
        const next = chords(ctx, "next-slide")[0];
        await app.key(next.code, next.mods);
        await settle(800);
        await shoot(app, "closed-one");
        await app.key(close.code, close.mods);
        await count(app, 1);
        await app.key(close.code, close.mods);
        await count(app, 0, "no window after the last ⌘W");
        check(alive(app.pid), "the app ended with its last window");
        const open = await app.find({ role: "AXMenuItem", name: ctx.ko.get("viewer-command-open.menu") });
        check(open && open.enabled !== false, "「열기…」 is not enabled with no window");
        ctx.rec.notes.push("with no window the app runs on, its menu bar enabled as the start page's (「뷰어 · 창 없음」)");

        // The Dock's reopen: the start page.
        execFileSync("/usr/bin/open", ["-a", ctx.lane.app]);
        await count(app, 1, "the start page after the Dock's reopen");
        await app.waitFor({ role: "AXStaticText", value: ctx.t("look-start-title") });
        await app.resize(1600, 1000);
        await settle(800);
        const row = await app.find({ role: "AXButton", name: DECK_NAME });
        check(row, `no recent row 「${DECK_NAME}」`);
        // The menu opens at the pointer: the point of the row where the frame draws it.
        const win = (await app.window()).frame;
        const [px, py] = [win[0] + 470, Math.max(row.frame[1] + 2, Math.min(win[1] + 250, row.frame[1] + row.frame[3] - 2))];
        await app.pointer(px, py, false);
        await app.pointer(px, py, true, "secondary click on the recent row", true);
        const item = ctx.t("viewer-command-open-in-new-window");
        await app.waitFor({ contains: item }, "the row's shortcut menu");
        const shot = await app.capture(join(ctx.evidence, "desktop-windows-row-menu.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 시작 쪽 · 새 창에서 열기", {
          regions: [[0, 33, 1600, 280]],
          reason: "the start page's heading and recent rows with the row menu; the rows are this lane's recent list, not the frame's examples, and the menu stands at the pointer, which the frame puts at an example point",
          ignore: [item, "분기 보고", "제품 소개", "2026 사업계획", "~/Decks/quarterly", "~/Decks/product", "~/Decks/plan-2026", "오늘 오후 2:20", "어제", "10월 14일"],
        });
        await app.press({ contains: item }, 0, `「${item}」`);
        await count(app, 2, "the start page and the presentation beside it");
        check(
          (await app.windows()).some((w) => w.name === ctx.t("viewer-window-title")),
          "the start page did not stay",
        );
        await settle(1500);
        await shoot(app, "open-in-new-window");
      });
      ctx.rec.notes.push(`captures: ${shots.length}`);
    },
  },
];
