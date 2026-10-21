// The window kept where it was left, and a writer editing the presentation while the viewer
// shows it (viewer.md 「상태의 소유와 한도」 창 크기와 위치, 「바깥 변경」, 「실시간 편집 경로」).

import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { compareBlocks } from "../lib/compare.mjs";
import { DECK_NAME, check, settle, start, using, waitPosition } from "./helpers.mjs";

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
      const kept = JSON.parse(readFileSync(join(home, "Library", "Application Support", "SlideGlance", "viewer-window.json"), "utf8"));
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
        const area = [252, 73, 1348, 900];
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
];
