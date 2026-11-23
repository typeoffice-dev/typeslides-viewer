// What the desktop scenarios share beyond the app: the window at the viewer.md size, the
// command table's shortcuts as macOS key codes, and the reads every scenario makes (the status
// bar's slide position, the window title, the message bar).

import { execFileSync } from "node:child_process";
import { setTimeout as sleep } from "node:timers/promises";
import { App, StepError } from "./app.mjs";

/// The name the scenarios give their copy of the quarterly deck: the mockup's presentation,
/// so the title bar, the export's file name and the window title read as the frames do.
export const DECK_NAME = "분기 보고";

/// Words a frame draws as an example that this run cannot draw alike: the frame's slide
/// position (「슬라이드 3/5」 of its five-slide deck), zoom (「86%」) and version, and its zoom
/// control's 「−」 and 「+」, which the app publishes as the buttons 「축소」 and 「확대」.
export const EXAMPLE_WORDS = [
  /^슬라이드 \d+\/\d+$/,
  /^\d+%$/,
  "−+",
  "−",
  "+",
  /^버전 \d/,
  // A recent row's location and date: the frame's are its examples, the app's this run's.
  /^~\//,
  /^(오늘|어제)/,
  /^\d+월 \d+일$/,
];

/// The settings sections a later task adds with its behaviour (plan V28): 보기 (V10), 슬라이드
/// 쇼 (V17), 글꼴 (V29).
export const LATER_SECTIONS = ["보기", "슬라이드 쇼", "글꼴"];

/// The settings page's side menu: its rows stand lower than the frame's, which lists the
/// sections later tasks add (LATER_SECTIONS); the rows are pressed by name in the scenarios.
export const SIDE_MENU = [0, 33, 200, 967];

/// The window viewer.md measures its screens in, which the mockup frames draw (points).
export const WINDOW = [1600, 1000];

/// The status bar's indicators after 「한국어」 (「글꼴 대체 n」, 「이 컴퓨터의 글꼴 n」), in frame points:
/// they follow the fonts the scenario's deck asks for and this machine installs, which the
/// frame's example deck does not draw, so a frame that shows none masks them.
export const STATUS_INDICATORS = [135, 973, 330, 27];

/// macOS virtual key codes of the egui keys the command table uses.
export const KEY_CODES = {
  A: 0, B: 11, C: 8, E: 14, F: 3, G: 5, I: 34, L: 37, N: 45, O: 31, P: 35, Q: 12, T: 17, U: 32, V: 9, W: 13, Z: 6, Delete: 117,
  // The number row is not in order: 5 is 23 and 6 is 22.
  Num1: 18, Num2: 19, Num3: 20, Num4: 21, Num5: 23, Num6: 22, Num7: 26, Num8: 28, Num9: 25,
  Comma: 43, Slash: 44, Minus: 27, Plus: 24, Equals: 24, Backtick: 50,
  Enter: 36, Escape: 53, Space: 49, Backspace: 51,
  ArrowLeft: 123, ArrowRight: 124, ArrowDown: 125, ArrowUp: 126,
  Home: 115, End: 119, PageUp: 116, PageDown: 121,
};

/// The command `id`'s row of the table.
export function command(ctx, id) {
  const row = ctx.commands.commands.find((c) => c.id === id);
  if (!row) throw new Error(`no command ${id} in the table`);
  return row;
}

/// The command's name, in the language the app shows (`lang`: "ko" or "en").
export function label(ctx, id, lang = "ko") {
  const strings = lang === "en" ? ctx.en : ctx.ko;
  return strings.get(command(ctx, id).label);
}

/// The key chords of command `id` as { code, mods } the driver posts.
export function chords(ctx, id) {
  return command(ctx, id)
    .inputs.filter((i) => typeof i === "object")
    .map((c) => {
      const code = KEY_CODES[c.key];
      if (code === undefined) throw new Error(`no key code for ${c.key}`);
      const mods = [];
      if (c.command) mods.push("cmd");
      if (c.alt) mods.push("alt");
      if (c.shift) mods.push("shift");
      return { code, mods, key: c.key };
    });
}

/// Starts the viewer in `home` (a scratch folder made when absent) with `args`, sized to the
/// viewer.md window.
export async function start(ctx, { home, args = [], size = WINDOW, env } = {}) {
  // Launching again right after an app stopped can be refused by the system once: a person
  // opens it again, so the launch is tried up to three times.
  let app;
  for (let tries = 1; !app; tries++) {
    try {
      app = await App.start({ lane: ctx.lane, home: home ?? ctx.folder("home"), args, env });
    } catch (e) {
      if (tries >= 3) throw e;
      await settle(3000);
    }
  }
  if (size) await app.resize(size[0], size[1]);
  return app;
}

/// Runs `body` with the app and stops the app however `body` ends.
export async function using(app, body) {
  try {
    return await body(app);
  } finally {
    await app.stop();
  }
}

/// Waits until the viewer's window is wider than `minWidth` points and keeps its frame over
/// two reads `hold` ms apart, and returns the window as read last: a show takes the screen in an
/// animation, and a frame read in its middle puts every pointer position computed from it
/// elsewhere on the settled window.
export async function settledWindow(app, minWidth, hold = 600) {
  let last = null;
  return app.until("the window to stand on its frame", async () => {
    const now = await app.window();
    if (!now.ok || now.frame[2] <= minWidth) {
      last = null;
      return null;
    }
    const same = last && last.every((v, i) => v === now.frame[i]);
    last = now.frame;
    if (!same) await sleep(hold);
    return same ? now : null;
  }, 30000);
}

/// Runs `body(n)` for attempt n = 1, 2, ... of `tries` and returns its result; a step that fails
/// (a StepError) in an attempt before the last is noted and the body runs again. For a
/// measurement whose moment the machine's load can miss (a capture of an animation's middle):
/// the failures of every attempt are in the scenario's notes, and the last one is thrown.
export async function attempts(ctx, what, tries, body) {
  for (let n = 1; ; n++) {
    try {
      return await body(n);
    } catch (e) {
      if (!(e instanceof StepError) || n >= tries) throw e;
      ctx.rec.notes.push(`${what}: attempt ${n} of ${tries} failed (${e.message}); measured again`);
    }
  }
}

/// The status bar's 「슬라이드 n/N」 as [n, N], or null.
export async function position(ctx, app) {
  // The first text that reads as the position: the reading view's title (「슬라이드 쇼 - [이름]」)
  // starts with the same word.
  const head = ctx.t("viewer-slide-position").split("{")[0];
  for (const node of await app.all({ role: "AXStaticText", contains: head })) {
    const m = (node.value ?? "").match(/(\d+)\s*\/\s*(\d+)/);
    if (m) return [Number(m[1]), Number(m[2])];
  }
  return null;
}

/// The slide the mockup frames show of their example presentation (ctx.decks.frame, run.mjs).
export const FRAME_SLIDE = 3;

/// Steps the window from the first slide to the frames' slide with ↓, as a person would.
export async function toFrameSlide(ctx, app) {
  await waitPosition(ctx, app, 1);
  for (let n = 1; n < FRAME_SLIDE; n++) await app.key(KEY_CODES.ArrowDown);
  await waitPosition(ctx, app, FRAME_SLIDE, "the frames' slide");
}

/// Waits until the slide position is `n` (of any count).
export async function waitPosition(ctx, app, n, what) {
  return app.until(what ?? `slide ${n}`, async () => (await position(ctx, app))?.[0] === n);
}

/// The window's title as the title bar publishes it (name and state).
export async function title(app) {
  const w = await app.window();
  return w.title;
}

/// The slide list's row of slide `n`: its name is the number, followed by its states (「숨김」,
/// 「방금 바뀜」 and the rest) after a comma when it has any.
export function tile(n) {
  return { role: "AXGroup", lead: String(n) };
}

/// Waits `seconds` at most for every preview the window shows (the slide list's rows and the
/// sorter's) to be drawn: a preview's name is its number and its states, and none may name the
/// pending state (「그리는 중」). The slide rows are a document region for the pixels, so this is
/// what holds them drawn. Answers the names read last.
export async function previewsDrawn(ctx, app, seconds = 10) {
  const pending = ctx.t("viewer-slides-state-pending");
  let names = [];
  const read = async () => {
    const out = [];
    const walk = (n) => {
      const name = [n.title, n.description].find((s) => typeof s === "string" && /^\d+(,|$)/.test(s));
      if (n.role === "AXGroup" && name && n.frame?.[2] > 0) out.push(name);
      for (const c of n.children ?? []) walk(c);
    };
    for (const root of (await app.tree()).roots ?? []) walk(root);
    return out;
  };
  try {
    return await app.until("every slide preview drawn", async () => {
      names = await read();
      return names.length > 0 && !names.some((name) => name.includes(pending)) ? names : null;
    }, seconds * 1000);
  } catch (e) {
    const waiting = names.filter((name) => name.includes(pending));
    throw new StepError(`after ${seconds} s, ${waiting.length} of ${names.length} previews wait to be drawn: ${waiting.join(" · ")}`);
  }
}

/// Waits for a static text that is exactly `value`.
export function waitText(app, value, what, ms) {
  return app.waitFor({ role: "AXStaticText", value }, what ?? `the text 「${value}」`, ms);
}

/// Presses the menu bar row named `name` (the rows are pressed through accessibility, so the
/// menu never opens on screen).
export function menu(app, name) {
  return app.press({ role: "AXMenuItem", name }, 0, `the menu row 「${name}」`);
}

/// Whether the toolbar or bar button `name` is enabled; fails when there is none.
export async function enabled(app, name, role = "AXButton") {
  const node = await app.find({ role, name });
  if (!node) throw new StepError(`no ${role} 「${name}」`);
  return node.enabled !== false;
}

/// Waits until the app data file `name` reads as JSON that `holds` accepts (a change is saved
/// on the frame after it), and returns it.
export function waitData(app, name, holds, what) {
  return app.until(what ?? `${name} to be saved`, () => {
    const text = app.appData(name);
    if (!text) return null;
    try {
      const value = JSON.parse(text);
      return holds(value) ? value : null;
    } catch {
      return null;
    }
  }, 10000);
}

/// Fails with `message` unless `condition`.
export function check(condition, message) {
  if (!condition) throw new StepError(message);
}

/// The rectangle of the dialog the window shows, in window points; null when none is up.
export async function dialogRect(app) {
  const w = (await app.window()).frame;
  const d = await app.find({ role: "AXWindow", under: { role: "AXGroup" } });
  if (!d?.frame) return null;
  return [d.frame[0] - w[0], d.frame[1] - w[1], d.frame[2], d.frame[3]];
}

/// Lets the window draw the frame after a step before it is captured.
export async function settle(ms = 400) {
  await sleep(ms);
}

/// Runs the System Events appearance script `script`. System Events can be reported as not
/// running (-600) between two uses: it is started again and the script run again before the
/// failure is given.
function appearance(script) {
  for (let tries = 1; ; tries++) {
    try {
      return execFileSync("/usr/bin/osascript", ["-e", script], { stdio: ["ignore", "pipe", "pipe"] }).toString().trim();
    } catch (e) {
      if (tries >= 5) throw e;
      try {
        execFileSync("/usr/bin/open", ["-g", "-a", "System Events"], { stdio: "pipe" });
      } catch {
        // The next try reports what is wrong.
      }
      Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 1000 * tries);
    }
  }
}

/// The system's appearance: whether macOS draws dark (System Events' appearance preferences).
export function systemDark() {
  return appearance('tell application "System Events" to tell appearance preferences to get dark mode') === "true";
}

export function setSystemDark(dark) {
  appearance(`tell application "System Events" to tell appearance preferences to set dark mode to ${dark}`);
}
