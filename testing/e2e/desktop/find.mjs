// Finding on the slides, the shortcuts sheet and the narrow window, on the desktop.

import { mkdirSync, writeFileSync } from "node:fs";
import { seedMockupRecents } from "./opening.mjs";
import { join } from "node:path";
import { StepError } from "./app.mjs";
import { DECK_NAME, FRAME_SLIDE, KEY_CODES, check, chords, command, label, menu, settle, start, using, waitPosition, tile, STATUS_INDICATORS } from "./helpers.mjs";

const TEXT_REASON =
  "the mockup is HTML in Chrome's text renderer and the app draws Selawik and Noto Sans CJK in egui: glyph shapes and word widths differ (1.7% measured on the start page against its own frame)";

/// The find field's 「n/N」 beside it, as [n, N], or null.
async function hit(app) {
  const all = await app.all({ role: "AXStaticText" });
  for (const node of all) {
    const m = (node.value ?? "").match(/^(\d+)\/(\d+)$/);
    if (m) return [Number(m[1]), Number(m[2])];
  }
  return null;
}

/// The menu row name of `id`.
function row(ctx, id) {
  for (const m of ctx.commands.menuBar) {
    for (const r of m.rows) if (r.command === id) return ctx.ko.get(r.label ?? command(ctx, id).label);
  }
  throw new Error(`no menu row for ${id}`);
}

export const findScenarios = [
  {
    id: "desktop/find",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await waitPosition(ctx, app, 1);
        const field = { role: "AXTextField", name: label(ctx, "find") };
        // ⌘F and the menu row give the field the keyboard.
        for (const give of [() => app.key(chords(ctx, "find")[0].code, ["cmd"]), () => menu(app, row(ctx, "find"))]) {
          await app.focus(tile(1)).catch(() => undefined);
          await give();
          await app.until("the find field to take the keyboard", async () => (await app.find(field))?.focused === true);
        }
        // No hits yet: the result commands are disabled.
        for (const id of ["next-result", "previous-result"]) {
          const node = await app.find({ role: "AXMenuItem", name: row(ctx, id) });
          check(node?.enabled === false, `「${row(ctx, id)}」 is enabled before a search`);
        }
        await app.set(field, "분기");
        await app.key(KEY_CODES.Enter);
        const [first, count] = await app.until("the search's hits", () => hit(app));
        check(count >= 2, `「분기」 found ${count} hits on the quarterly deck`);
        ctx.rec.notes.push(`「분기」: ${count} hits`);
        // Each way to the next and the previous hit.
        let at = first;
        for (const c of chords(ctx, "next-result")) {
          await app.key(c.code, c.mods);
          at = (at % count) + 1;
          await app.until(`hit ${at} after ⌘G`, async () => (await hit(app))?.[0] === at);
        }
        await menu(app, row(ctx, "next-result"));
        at = (at % count) + 1;
        await app.until(`hit ${at} after the menu row`, async () => (await hit(app))?.[0] === at);
        for (const c of chords(ctx, "previous-result")) {
          await app.key(c.code, c.mods);
          at = ((at - 2 + count) % count) + 1;
          await app.until(`hit ${at} after ⇧⌘G`, async () => (await hit(app))?.[0] === at);
        }
        await menu(app, row(ctx, "previous-result"));
        at = ((at - 2 + count) % count) + 1;
        await app.until(`hit ${at} after the menu row`, async () => (await hit(app))?.[0] === at);
        // Return in the field goes to the next hit of the same text.
        await app.focus(field);
        await app.key(KEY_CODES.Enter);
        at = (at % count) + 1;
        await app.until(`hit ${at} after Return`, async () => (await hit(app))?.[0] === at);
        await settle();
        await app.capture(join(ctx.evidence, "desktop-find.png"));
        // A text found nowhere.
        await app.set(field, "찾을수없는낱말");
        await app.key(KEY_CODES.Enter);
        await app.waitFor({ role: "AXStaticText", value: ctx.t("viewer-find-none") }, "「결과 없음」");
        for (const id of ["next-result", "previous-result"]) {
          const node = await app.find({ role: "AXMenuItem", name: row(ctx, id) });
          check(node?.enabled === false, `「${row(ctx, id)}」 is enabled with no hits`);
        }
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-find-none.png"));
        ctx.rec.notes.push(`no-result capture ${shot.file} (the frame 「뷰어 · 찾기 결과 없음」 waits for V12)`);
      });
    },
  },
  {
    id: "desktop/shortcut-sheet",
    async run(ctx) {
      // Over the open presentation the frame's title bar names.
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await waitPosition(ctx, app, 1);
        await app.key(chords(ctx, "shortcuts")[0].code, chords(ctx, "shortcuts")[0].mods);
        await app.waitFor({ role: "AXStaticText", value: label(ctx, "shortcuts") });
        // The cards publish their group names as headings and each command as a row named by it.
        const texts = (await app.texts()).map((t) => t.text);
        // The sheet lists exactly the desktop table's commands that have an input, by group.
        const want = [];
        for (const group of ["Presentation", "View", "Show"]) {
          const rows = ctx.commands.commands.filter((c) => c.group === group && c.inputs.length > 0);
          if (rows.length === 0) continue;
          want.push(ctx.t(`viewer-group-${group.toLowerCase()}`));
          for (const r of rows) want.push(ctx.ko.get(r.label));
        }
        const heading = texts.indexOf(label(ctx, "shortcuts"));
        // The sheet's texts after its heading: group names, then each row's name and keys.
        const names = texts.slice(heading + 1).filter((v, i, a) => want.includes(v) || !a);
        const missing = want.filter((w) => !names.includes(w));
        check(missing.length === 0, `the sheet lacks ${JSON.stringify(missing)}`);
        const order = want.map((w) => names.indexOf(w));
        check(order.every((v, i) => i === 0 || v > order[i - 1]), "the sheet lists the rows out of the table's order");
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-shortcuts.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 키보드", { reason: TEXT_REASON });
        await app.key(KEY_CODES.Escape);
        await app.waitGone({ role: "AXStaticText", value: label(ctx, "shortcuts") }, "the sheet to close on Esc");
        await waitPosition(ctx, app, 1, "the presentation after Esc");
      });
    },
  },
  {
    id: "desktop/narrow-window",
    async run(ctx) {
      // The smallest window the viewer opens, 800 x 600: the start page of 「뷰어 · 작은 창의
      // 시작 쪽」, then the toolbar's stages that Korean and English reach at that width.
      const home = ctx.folder("home-narrow");
      const { names } = seedMockupRecents(ctx, home);
      await using(await start(ctx, { home, size: [800, 600] }), async (app) => {
        await app.waitFor({ role: "AXButton", name: names[2] });
        const frame = (await app.window()).frame;
        check(frame[2] === 800 && frame[3] === 600, `the window is ${frame[2]} x ${frame[3]}`);
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-small-start.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 작은 창의 시작 쪽", {
          size: [800, 600],
          // The location column names the scratch folders, not the mockup's ~/Decks, and the
          // date column the times this run opened them, not the mockup's.
          mask: [[380, 250, 220, 120]],
          ignore: [/^(오늘|어제)/, /^\d+월 \d+일$/],
          reason: `${TEXT_REASON}; the location column is left out and the dates are this run's`,
        });
        // Narrower than the smallest window is refused by the window itself.
        await app.resize(600, 500);
        const after = (await app.window()).frame;
        check(after[2] >= 800 && after[3] >= 600, `the window went to ${after[2]} x ${after[3]}, under 800 x 600`);
      });
      // The frames' presentation, at the slide they show (its notes, its section header).
      const deck = ctx.copy(ctx.decks.frame, DECK_NAME);
      for (const lang of ["ko", "en"]) {
        const h = ctx.folder(`home-narrow-${lang}`);
        const dir = join(h, "Library", "Application Support", "SlideGlance");
        mkdirSync(dir, { recursive: true });
        writeFileSync(join(dir, "language.json"), JSON.stringify({ schema: 1, language: lang }));
        const strings = lang === "en" ? ctx.en : ctx.ko;
        await using(await start(ctx, { home: h, args: [deck] }), async (app) => {
          await app.waitFor({ role: "AXStaticText", contains: strings.get("viewer-slide-position").split("{")[0] });
          for (let n = 1; n < FRAME_SLIDE; n++) await app.key(KEY_CODES.ArrowDown);
          const stages = [];
          let previous = null;
          // The find field's width in the widest window, which a narrowed field is under.
          let fieldWidth = null;
          for (let width = 1600; width >= 800; width -= 50) {
            await app.resize(width, 700);
            await settle(250);
            const stage = await toolbarStage(app, strings, ctx, fieldWidth);
            if (fieldWidth === null) {
              fieldWidth = (await toolbarRow(app, strings, ctx)).find((n) => n.role === "AXTextField")?.frame[2] ?? null;
            }
            if (stage !== previous) stages.push([stage, width]);
            previous = stage;
            // No toolbar item leaves the window.
            const w = (await app.window()).frame;
            for (const n of await toolbarRow(app, strings, ctx)) {
              if (n.frame[0] + n.frame[2] > w[0] + w[2] + 1) throw new StepError(`「${n.title}」 leaves the window at ${width}`);
            }
          }
          ctx.rec.notes.push(`${lang} stages (widest width each first shows): ${stages.map(([s, w]) => `${s}@${w}`).join(", ")}`);
          const order = ["full", "icons", "find-narrow", "find-button", "more"];
          const seen = stages.map(([s]) => order.indexOf(s));
          check(seen.every((v, i) => i === 0 || v > seen[i - 1]), `the ${lang} stages come out of order: ${JSON.stringify(stages)}`);
          // Pinned buttons stay in the row at the narrowest window.
          for (const id of ["open", "settings"]) {
            check(await app.find({ role: "AXButton", name: strings.get(command(ctx, id).label) }), `「${id}」 left the toolbar at 800`);
          }
          if (lang === "ko") {
            // 「뷰어 · 좁은 창」: the 1024-point window, the right group's names hidden.
            await app.resize(1024, 1000);
            await settle(600);
            const shot = await app.capture(join(ctx.evidence, "desktop-narrow-1024.png"));
            await ctx.compare(ctx.rec, shot, "뷰어 · 좁은 창", {
              size: [1024, 1000],
              regions: [[0, 0, 1024, 73], [0, 973, 1024, 27]],
              // The zoom slider stands at this deck's fit, not the frame's example 75 %.
              mask: [STATUS_INDICATORS, [770, 973, 190, 27]],
              // The same words in a 1024 window's fewer blocks: 4.6% measured.
              tolerance: 0.05,
              reason: `${TEXT_REASON}; the title bar, the toolbar and the status bar only (the body is V10's)`,
            });
          }
          if (stages.some(([s]) => s === "more")) {
            await app.press({ role: "AXButton", name: strings.get("look-toolbar-more") });
            await app.waitFor({ role: "AXMenuItem" }, "the 「더 보기」 menu");
          }
        });
      }
    },
  },
];

/// The toolbar row's buttons and field: the nodes level with its 「처음부터」 button, or with
/// 「열기」's second button (the toolbar's; the first is the title bar's) when 「처음부터」 is in
/// the 「더 보기」 menu.
async function toolbarRow(app, strings, ctx) {
  const open = strings.get(command(ctx, "open").label);
  const opens = await app.all({ role: "AXButton", name: open });
  const top = opens[1]?.frame?.[1];
  if (top === undefined) throw new StepError("no toolbar 「열기」");
  const nodes = [...(await app.all({ role: "AXButton" })), ...(await app.all({ role: "AXTextField" }))];
  return nodes.filter((n) => n.frame && Math.abs(n.frame[1] - top) < 6);
}

/// Which narrow-window stage the toolbar is at (viewer.md 「창 구성」 좁은 창): every name shown,
/// names hidden (icon only), the find field narrowed, the find field as its button, or buttons
/// in 「더 보기」.
async function toolbarStage(app, strings, ctx, fieldWidth) {
  const row = await toolbarRow(app, strings, ctx);
  if (row.some((n) => n.title === strings.get("look-toolbar-more"))) return "more";
  const field = row.find((n) => n.role === "AXTextField");
  if (!field) return "find-button";
  if (fieldWidth !== null && field.frame[2] < fieldWidth - 4) return "find-narrow";
  // A button drawn as its icon alone is 30 points wide; 「설정」 always is.
  const iconOnly = row.filter((n) => n.role === "AXButton" && n.frame[2] <= 34).length;
  return iconOnly > 1 ? "icons" : "full";
}
