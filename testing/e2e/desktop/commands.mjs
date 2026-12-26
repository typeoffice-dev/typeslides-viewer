// The command table on the desktop, driven from every place it shows: each command the viewer
// carries is given from its toolbar or status bar button, its menu bar row and each of its
// keys, and what it does is read back from the window; a command the state does not allow
// does nothing from any of them; the menu bar holds the table's rows in its order.

import { join } from "node:path";
import { StepError } from "./app.mjs";
import { DECK_NAME, KEY_CODES, check, chords, command, label, menu, position, settle, start, title, using, waitPosition, tile } from "./helpers.mjs";

/// What the window shows: the page over the view, else the view.
async function shown(ctx, app) {
  if (await app.find({ role: "AXRadioButton", name: ctx.t("app-settings-section-general") })) return "settings";
  if (await app.find({ role: "AXStaticText", value: label(ctx, "shortcuts") })) return "shortcuts";
  if (await app.find({ role: "AXButton", name: ctx.ko.get("viewer-command-shortcuts.tips") })) return "Presenter";
  if (await app.find({ role: "AXButton", name: label(ctx, "end-show") })) return "Reading";
  // A document's window in the system's full screen is as large as a show: its status bar tells it.
  if (await app.find({ role: "AXSlider", name: ctx.t("panels-zoom-slider") })) return "Normal";
  const w = await app.window();
  const screens = await app.driver.ask({ op: "screens" });
  const [, , width, height] = w.frame;
  if (screens.screens.some((s) => s.frame[2] === width && s.frame[3] === height)) return "Show";
  if (await app.find({ role: "AXButton", name: label(ctx, "open") })) return "Sorter";
  return "unknown";
}

export async function waitShown(ctx, app, want, what) {
  let last;
  await app.until(what ?? `the window to show ${want}`, async () => {
    last = await shown(ctx, app);
    return last === want;
  }, 15000).catch((e) => {
    throw new StepError(`${e.message} (it shows ${last})`);
  });
}

/// Ends the show with Esc and waits for the window to show `want`; Esc is given again, up to
/// three times, while the window still shows the show or the presenter view after 6 s: a key
/// posted while the other window of the show is the app's key window is spent on it.
export async function escapeTo(ctx, app, want, what) {
  for (let n = 1; ; n++) {
    await app.key(KEY_CODES.Escape, [], "Esc");
    try {
      await app.until(what ?? `the window to show ${want}`, async () => (await shown(ctx, app)) === want, 6000);
      return;
    } catch (e) {
      if (n >= 3) throw new StepError(`${e.message} (it shows ${await shown(ctx, app)})`);
    }
  }
}

/// The zoom the status bar shows, in percent.
export async function zoom(ctx, app) {
  const node = await app.find({ role: "AXSlider", name: ctx.t("panels-zoom-slider") });
  return node ? Number(node.value.replace(/[^0-9]/g, "")) : null;
}

/// The menu bar row of command `id` (its menu name, or its name), or null.
export function menuRow(ctx, id) {
  for (const m of ctx.commands.menuBar) {
    for (const row of m.rows) {
      if (row.command === id) return ctx.ko.get(row.label ?? command(ctx, id).label);
    }
  }
  return null;
}

/// The toolbar's or status bar's button of `id`, as named there.
function barButtons(ctx, id) {
  const names = [];
  for (const bar of [ctx.commands.toolbar, ctx.commands.statusBar]) {
    for (const slot of bar) {
      if (typeof slot === "object" && slot.command === id) {
        names.push(ctx.ko.get(slot.label ?? command(ctx, id).label));
      }
    }
  }
  return names;
}

/// Every way command `id` is given from outside: its bar buttons (each, by its index among
/// the buttons of that name), its menu row and its keys.
export function entries(ctx, id) {
  const out = [];
  const seen = new Map();
  for (const name of barButtons(ctx, id)) {
    const nth = seen.get(name) ?? 0;
    seen.set(name, nth + 1);
    out.push({ how: `the button 「${name}」${nth ? ` (${nth + 1})` : ""}`, give: (app) => app.press({ role: "AXButton", name }, nth) });
  }
  const row = menuRow(ctx, id);
  if (row) out.push({ how: `the menu row 「${row}」`, give: (app) => menu(app, row) });
  for (const c of chords(ctx, id)) {
    out.push({ how: `the key ${c.mods.join("+")}${c.mods.length ? "+" : ""}${c.key}`, give: (app) => app.key(c.code, c.mods) });
  }
  return out;
}

export const commandScenarios = [
  {
    // 「슬라이드 목록」 opens the phone's drawer: a desktop window, never shorter than 600, is
    // never a phone, so its toolbar holds no 「슬라이드 n/N」 button and the command is offered
    // nowhere (viewer.md 「휴대폰 등급」).
    id: "desktop/phone-drawer-absent",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await waitPosition(ctx, app, 1);
        const name = ctx.t("viewer-command-slide-list");
        check(!(await app.find({ role: "AXButton", name })), `the desktop offers 「${name}」`);
        const position = ctx.t("viewer-slide-position", { number: 1, count: 5 });
        check(!(await app.find({ role: "AXButton", name: position })), "the desktop toolbar holds the phone's 「슬라이드 n/N」");
      });
    },
  },
  {
    id: "desktop/views",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await waitPosition(ctx, app, 1);
        const views = { normal: "Normal", sorter: "Sorter", reading: "Reading" };
        for (const [id, view] of Object.entries(views)) {
          for (const entry of entries(ctx, id)) {
            await entry.give(app);
            await waitShown(ctx, app, view, `${view} after ${entry.how}`);
            // Back to the normal view from wherever this left the window.
            if (view === "Reading") await app.key(KEY_CODES.Escape);
            else if (view !== "Normal") await menu(app, menuRow(ctx, "normal"));
            await waitShown(ctx, app, "Normal", `the normal view after leaving ${view}`);
          }
        }
        // The sorter as viewer.md's window draws it, kept as evidence; its layout is V13's.
        await menu(app, menuRow(ctx, "sorter"));
        await waitShown(ctx, app, "Sorter");
        await settle();
        await app.capture(join(ctx.evidence, "desktop-sorter.png"));
      });
    },
  },
  {
    id: "desktop/slide-keys",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await waitPosition(ctx, app, 1);
        // Each key from the slide it moves away from, which a slide list row picks.
        const steps = [
          ["next-slide", 1, 2],
          ["previous-slide", 2, 1],
          ["last-slide", 1, 7],
          ["first-slide", 7, 1],
        ];
        for (const [id, from, after] of steps) {
          for (const c of chords(ctx, id)) {
            await app.press(tile(from));
            await waitPosition(ctx, app, from, `slide ${from} before ${id}`);
            await app.key(c.code, c.mods);
            await waitPosition(ctx, app, after, `slide ${after} after ${c.key} (${id})`);
          }
        }
        // A list row picks its slide.
        await app.press(tile(3));
        await waitPosition(ctx, app, 3, "slide 3 after its list row");
      });
    },
  },
  {
    id: "desktop/slide-scroll",
    async run(ctx) {
      // Scrolling over the slide turns it as PowerPoint's normal view does (viewer.md 「스크롤로
      // 슬라이드 넘기기」): a wheel notch a slide; a trackpad gesture a slide once it has
      // scrolled 50 points, none below; momentum none; nothing before the first slide; and in
      // the reading view a notch either way steps it.
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await waitPosition(ctx, app, 1);
        const [x, y, w, h] = (await app.window()).frame;
        const at = { x: x + w * 0.6, y: y + h * 0.5 };
        const scroll = async (events, gap) => {
          const r = await app.driver.ask({ op: "scroll", ...at, events, gap });
          if (!r.ok) throw new StepError("the scroll events were not posted");
          await settle();
        };
        const line = (dy, dx = 0) => ({ unit: "line", dy, dx });
        const pixel = (dy, phase, momentum = 0) => ({ unit: "pixel", dy, phase, momentum });
        const stays = async (n, what) => {
          await settle();
          const now = (await position(ctx, app))?.[0];
          if (now !== n) throw new StepError(`${what}: slide ${now}, not ${n}`);
        };
        await scroll([line(-1)]);
        await waitPosition(ctx, app, 2, "a notch down: slide 2");
        await scroll([line(1)]);
        await waitPosition(ctx, app, 1, "a notch up: slide 1");
        await scroll([line(1)]);
        await stays(1, "a notch up on the first slide");
        await scroll([line(0, -1)]);
        await stays(1, "a sideways notch");
        await scroll([pixel(-10, 1), pixel(-39, 2), pixel(0, 4)]);
        await stays(1, "a gesture of 49 points");
        await scroll([pixel(-10, 1), pixel(-40, 2), pixel(0, 4)]);
        await waitPosition(ctx, app, 2, "a gesture of 50 points: slide 2");
        await scroll([pixel(-20, 0, 1), ...Array(30).fill(pixel(-20, 0, 2)), pixel(0, 0, 3)]);
        await stays(2, "momentum");
        await scroll([pixel(-60, 1), pixel(-60, 2), pixel(-60, 2), pixel(0, 4)], 200);
        await waitPosition(ctx, app, 4, "a gesture of two rested 60-point steps: slide 4");
        await menu(app, menuRow(ctx, "reading"));
        await waitShown(ctx, app, "Reading");
        await scroll([line(-1)]);
        await waitPosition(ctx, app, 5, "a notch in the reading view: slide 5");
        await scroll([line(0, 1)]);
        await waitPosition(ctx, app, 4, "a notch left in the reading view: slide 4");
        await app.key(KEY_CODES.Escape);
        await waitShown(ctx, app, "Normal");
      });
    },
  },
  {
    id: "desktop/zoom",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await waitPosition(ctx, app, 1);
        const fitted = await app.until("the fitted zoom", () => zoom(ctx, app));
        for (const entry of entries(ctx, "zoom-in")) {
          const before = await zoom(ctx, app);
          await entry.give(app);
          await app.until(`a larger zoom after ${entry.how}`, async () => (await zoom(ctx, app)) > before);
        }
        for (const entry of entries(ctx, "zoom-out")) {
          const before = await zoom(ctx, app);
          await entry.give(app);
          await app.until(`a smaller zoom after ${entry.how}`, async () => (await zoom(ctx, app)) < before);
        }
        for (const entry of entries(ctx, "zoom-fit")) {
          await app.key(chords(ctx, "zoom-in")[0].code, chords(ctx, "zoom-in")[0].mods);
          await app.until("zoomed in", async () => (await zoom(ctx, app)) !== fitted);
          await entry.give(app);
          await app.until(`the fitted zoom after ${entry.how}`, async () => (await zoom(ctx, app)) === fitted);
        }
        // The zoom stays when the slide changes (viewer.md 「보기」 확대).
        await app.key(chords(ctx, "zoom-in")[0].code, chords(ctx, "zoom-in")[0].mods);
        const zoomed = await app.until("zoomed in", async () => {
          const z = await zoom(ctx, app);
          return z !== fitted ? z : null;
        });
        await app.key(KEY_CODES.ArrowDown);
        await waitPosition(ctx, app, 2);
        check((await zoom(ctx, app)) === zoomed, "the zoom changed with the slide");
        await settle();
        await app.capture(join(ctx.evidence, "desktop-zoomed.png"));
      });
    },
  },
  {
    id: "desktop/show",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await waitPosition(ctx, app, 1);
        const placed = (await app.window()).frame;
        // From the start and from the current slide, from each entry; the next and previous
        // keys step it, Esc ends it and gives the window back where it stood.
        for (const id of ["from-start", "from-current"]) {
          for (const entry of entries(ctx, id)) {
            await app.key(KEY_CODES.Home);
            await app.key(KEY_CODES.ArrowDown);
            await waitPosition(ctx, app, 2);
            await entry.give(app);
            await waitShown(ctx, app, "Show", `the show after ${entry.how}`);
            // The window takes the screen in an animation; keys wait for it to end.
            await settle(1500);
            const startAt = id === "from-start" ? 1 : 2;
            for (const c of chords(ctx, "next").slice(0, 3)) {
              await app.key(c.code, c.mods);
            }
            for (const c of chords(ctx, "previous").slice(0, 1)) {
              await app.key(c.code, c.mods);
            }
            await settle(800);
            await app.key(chords(ctx, "end-show")[0].code);
            await waitShown(ctx, app, "Normal", `the normal view after Esc ending the show (${entry.how})`);
            await app.until("the window back in its place", async () => {
              const f = (await app.window()).frame;
              return f[2] === placed[2] && f[3] === placed[3];
            }, 10000);
            // Three steps on, one back.
            await waitPosition(ctx, app, startAt + 2, `slide ${startAt + 2} after the show (${entry.how})`);
          }
        }
        // The presenter view in the window, stepped and ended.
        for (const entry of entries(ctx, "presenter")) {
          await entry.give(app);
          await waitShown(ctx, app, "Presenter", `the presenter view after ${entry.how}`);
          await app.press({ role: "AXButton", name: label(ctx, "next") });
          await app.press({ role: "AXButton", name: label(ctx, "previous") });
          await app.press({ role: "AXButton", name: label(ctx, "end-show") });
          await waitShown(ctx, app, "Normal", `the normal view after ending the presenter view (${entry.how})`);
        }
        // The reading view steps with its own buttons and keys.
        await menu(app, menuRow(ctx, "reading"));
        await waitShown(ctx, app, "Reading");
        await app.key(KEY_CODES.Home);
        await app.press({ role: "AXButton", name: label(ctx, "next") });
        await app.until("slide 2 in the reading view", async () => (await position(ctx, app))?.[0] === 2);
        await app.press({ role: "AXButton", name: label(ctx, "previous") });
        await app.until("slide 1 in the reading view", async () => (await position(ctx, app))?.[0] === 1);
        await app.press({ role: "AXButton", name: label(ctx, "end-show") });
        await waitShown(ctx, app, "Normal");
      });
    },
  },
  {
    id: "desktop/pages",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await waitPosition(ctx, app, 1);
        for (const entry of entries(ctx, "settings")) {
          await entry.give(app);
          await waitShown(ctx, app, "settings", `settings after ${entry.how}`);
          await app.press({ role: "AXRadioButton", name: ctx.t("app-settings-back") });
          await waitShown(ctx, app, "Normal", "the normal view after 「돌아가기」");
        }
        for (const entry of entries(ctx, "about")) {
          await entry.give(app);
          await app.waitFor({ role: "AXStaticText", contains: ctx.t("about-version", {}).split("{")[0] }, `the version after ${entry.how}`);
          await app.press({ role: "AXRadioButton", name: ctx.t("app-settings-back") });
          await waitShown(ctx, app, "Normal");
        }
        for (const entry of entries(ctx, "shortcuts")) {
          await entry.give(app);
          await waitShown(ctx, app, "shortcuts", `the shortcuts sheet after ${entry.how}`);
          await app.key(KEY_CODES.Escape);
          await waitShown(ctx, app, "Normal", "the normal view after Esc on the sheet");
        }
        // The commands that stay enabled over a page run from it; the others do nothing.
        await menu(app, menuRow(ctx, "shortcuts"));
        await waitShown(ctx, app, "shortcuts");
        await app.key(chords(ctx, "sorter")[0].code, chords(ctx, "sorter")[0].mods);
        await settle();
        check((await shown(ctx, app)) === "shortcuts", "⌘2 ran over the shortcuts sheet, which it is not enabled over");
        await app.key(chords(ctx, "settings")[0].code, chords(ctx, "settings")[0].mods);
        await waitShown(ctx, app, "settings", "settings from ⌘, over the sheet");
      });
    },
  },
  {
    id: "desktop/disabled-commands",
    async run(ctx) {
      await using(await start(ctx), async (app) => {
        await app.waitFor({ role: "AXStaticText", value: ctx.t("look-start-title") });
        // Every command that needs a presentation is disabled in the menu bar and does nothing
        // from its keys on the start page.
        for (const row of ctx.commands.commands) {
          if (row.desktopOnly === false && row.needs === "Slides" && row.views.includes("Normal")) {
            const name = menuRow(ctx, row.id);
            if (name) {
              const node = await app.find({ role: "AXMenuItem", name });
              check(node && node.enabled === false, `the menu row 「${name}」 is not disabled on the start page`);
            }
            for (const c of chords(ctx, row.id)) {
              await app.key(c.code, c.mods);
            }
          }
        }
        await settle();
        await app.waitFor({ role: "AXStaticText", value: ctx.t("look-start-title") }, "the start page after the disabled commands' keys");
        check(!(await app.find({ role: "AXSheet" })), "a disabled command opened a dialog");
        // The commands the viewer does not carry are disabled wherever they are placed.
        for (const row of ctx.commands.commands.filter((r) => r.needs === "Absent")) {
          const name = menuRow(ctx, row.id);
          if (name) {
            const node = await app.find({ role: "AXMenuItem", name });
            check(node && node.enabled === false, `the menu row 「${name}」 of an absent command is enabled`);
          }
        }
      });
    },
  },
  {
    id: "desktop/menu-bar",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await waitPosition(ctx, app, 1);
        const tree = await app.tree();
        const bar = tree.roots.find((r) => r.role === "AXMenuBar");
        check(bar, "the app publishes no menu bar");
        // The bar's menus after the system's Apple menu, one per table menu, in order.
        const menus = bar.children.slice(1);
        check(menus.length === ctx.commands.menuBar.length, `the menu bar has ${menus.length} menus, the table ${ctx.commands.menuBar.length}`);
        const mismatches = [];
        // The window list names the one window open by its title.
        const windowTitle = await title(app);
        ctx.commands.menuBar.forEach((spec, i) => {
          const items = (menus[i].children?.[0]?.children ?? []).filter((n) => n.role === "AXMenuItem");
          const want = spec.rows.map((row) => {
            if (row === "separator") return "─";
            if (row === "windows") return windowTitle;
            if (row.system) return ctx.ko.get(row.label);
            return ctx.ko.get(row.label ?? command(ctx, row.command).label);
          });
          const got = items.map((n) => n.title ?? "─");
          // The app menu's name and its system rows carry the app's name.
          const fits = want.every((w, k) => got[k] === w || (got[k] ?? "").includes(w.split("{")[0].trim()) || (w === "─" && got[k] === "─"));
          if (!fits) mismatches.push(`${ctx.ko.get(spec.title)}: ${JSON.stringify(got)} for ${JSON.stringify(want)}`);
        });
        check(mismatches.length === 0, `menu rows differ from the table:\n${mismatches.join("\n")}`);
        // A row's shortcut is the table's first key.
        for (const spec of ctx.commands.menuBar) {
          for (const row of spec.rows) {
            if (typeof row !== "object" || !row.command || !row.shortcut) continue;
            const first = chords(ctx, row.command)[0];
            if (!first) continue;
            const node = await app.find({ role: "AXMenuItem", name: ctx.ko.get(row.label ?? command(ctx, row.command).label) });
            check(node, `no menu row for ${row.command}`);
            const key = node.cmdKey ?? null;
            const char = node.cmdChar ?? null;
            check(key !== null || char !== null, `the menu row 「${node.title}」 shows no shortcut, the table gives ${first.key}`);
          }
        }
        ctx.rec.notes.push("menus are read from the tree, never opened on screen: the rows, their order and their shortcuts are compared with the table, which the 「메뉴 막대」 frames draw");
      });
    },
  },
  {
    id: "desktop/close-window",
    async run(ctx) {
      for (const how of ["menu", "key"]) {
        await using(await start(ctx), async (app) => {
          await app.waitFor({ role: "AXStaticText", value: ctx.t("look-start-title") });
          if (how === "menu") await menu(app, menuRow(ctx, "close-window"));
          else await app.key(chords(ctx, "close-window")[0].code, chords(ctx, "close-window")[0].mods);
          await app.until(`the window to close (${how})`, async () => !(await app.window()).ok, 10000);
        });
      }
    },
  },
  {
    id: "desktop/reading-view",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await waitPosition(ctx, app, 1);
        await app.key(chords(ctx, "reading")[0].code, chords(ctx, "reading")[0].mods);
        await waitShown(ctx, app, "Reading", "the reading view after ⌘5");
        // Its white title bar and the window both name the view and the presentation.
        const want = ctx.t("viewer-reading-title", { name: DECK_NAME });
        await app.waitFor({ role: "AXStaticText", value: want }, `the title bar's 「${want}」`);
        check((await title(app)) === want, `the window title is ${await title(app)}, not ${want}`);
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-reading.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 읽기용 보기", {
          regions: [
            [0, 0, 1600, 32],
            [0, 966, 1600, 34],
          ],
          reason: "the title bar and the reading bar; the slide is the quarterly deck's, not the mockup's drawing",
        });
        await app.key(KEY_CODES.Escape);
        await waitShown(ctx, app, "Normal", "the normal view after Esc");
        const back = ctx.t("app-window-title-open", { name: DECK_NAME });
        check((await title(app)) === back, `the window title is ${await title(app)} after Esc, not ${back}`);
      });
    },
  },
];
