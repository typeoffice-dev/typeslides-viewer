// Time and memory of the release desktop binary on the builder's feature deck (plan 04 C5, V25):
// the first paint, the memory the viewer holds while a person scrolls the slide list and the
// sorter, steps through every slide and plays the whole show, and the time the memory takes to
// come back to its idle size. Each scenario holds its numbers to the plan's targets
// (idle 600 MB, peak 900 MB, back to idle within 2 minutes) and records them in its notes.
//
// Memory is the physical footprint `footprint(1)` reports, the figure Activity Monitor shows as
// the app's memory; the resident size is recorded beside it.

import { execFileSync } from "node:child_process";
import { copyFileSync } from "node:fs";
import { loadavg } from "node:os";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { readPng } from "../lib/png.mjs";
import { mainNumber } from "./app.mjs";
import { SCREENCAPTURE } from "./capture.mjs";
import { menuRow } from "./commands.mjs";
import { DECK_NAME, KEY_CODES, check, menu, position, settle, start, using, waitPosition } from "./helpers.mjs";
import { changed } from "./window.mjs";

/// The plan's targets (04-viewer/plan.md C5), in MB and ms.
export const IDLE_MB = 600;
export const PEAK_MB = 900;
export const BACK_TO_IDLE_MS = 120000;

/// The slide area of the window the first paint is read in, in points.
const SLIDE_AREA = [252, 117, 1348, 856];

/// The viewer's memory now, in MB: its physical footprint and its resident size.
export function memory(pid) {
  const text = execFileSync("/usr/bin/footprint", ["-p", String(pid)], { encoding: "utf8", timeout: 30000 });
  const m = text.match(/Footprint:\s*([\d.]+)\s*(KB|MB|GB)/);
  if (!m) throw new Error(`footprint printed no figure for ${pid}: ${text.slice(0, 200)}`);
  const unit = { KB: 1 / 1024, MB: 1, GB: 1024 }[m[2]];
  const rss = Number(execFileSync("/bin/ps", ["-o", "rss=", "-p", String(pid)], { encoding: "utf8" }).trim()) / 1024;
  return { footprint: Number(m[1]) * unit, rss };
}

/// The categories the process's footprint is made of, the largest first: `[name, MB]`.
export function categories(pid, top = 6) {
  const text = execFileSync("/usr/bin/footprint", ["-p", String(pid)], { encoding: "utf8", timeout: 30000 });
  const rows = [];
  for (const line of text.split("\n")) {
    const m = line.match(/^\s*([\d.]+)\s*(KB|MB|GB|B)\s+([\d.]+)\s*(KB|MB|GB|B)\s+([\d.]+)\s*(KB|MB|GB|B)\s+\d+\s+(.+?)\s*$/);
    if (!m) continue;
    const unit = { KB: 1 / 1024, MB: 1, GB: 1024, B: 1 / 1048576 };
    rows.push([m[7], Number(m[1]) * unit[m[2]] + Number(m[3]) * unit[m[4]]]);
  }
  return rows.sort((a, b) => b[1] - a[1]).slice(0, top);
}

/// CPU seconds the process has used.
function cpu(pid) {
  const out = execFileSync("/bin/ps", ["-o", "time=", "-p", String(pid)], { encoding: "utf8" }).trim();
  const [m, s] = out.split(":");
  return Number(m) * 60 + Number(s);
}

const median = (xs) => [...xs].sort((a, b) => a - b)[Math.floor(xs.length / 2)];
const mb = (x) => `${x.toFixed(0)} MB`;

/// Keeps the highest footprint seen while the scenario runs, sampling every `every` ms, with the
/// phase it was in and what the footprint was made of at that moment.
class Peak {
  constructor(pid, every = 400) {
    this.pid = pid;
    this.top = { footprint: 0, rss: 0 };
    this.phase = "start";
    this.at = null;
    this.highs = [];
    this.stopped = false;
    this.done = (async () => {
      while (!this.stopped) {
        try {
          const now = memory(pid);
          if (now.footprint > this.top.footprint + 25) {
            // A new high: what it is made of is read while it stands.
            this.at = {
              phase: this.phase,
              footprint: now.footprint,
              categories: categories(pid, 8),
            };
            this.highs.push(`${this.phase} ${mb(now.footprint)}`);
          }
          this.top = { footprint: Math.max(this.top.footprint, now.footprint), rss: Math.max(this.top.rss, now.rss) };
        } catch {
          // The process ended between two samples.
        }
        await sleep(every);
      }
    })();
  }

  async stop() {
    this.stopped = true;
    await this.done;
    return { ...this.top, at: this.at, highs: this.highs };
  }
}

/// Whether the status bar reads a slide position: the deck is built. One node is looked for
/// rather than the whole tree walked, which takes seconds with a long slide list.
async function shown(ctx, app) {
  const head = ctx.t("viewer-slide-position").split("{")[0];
  const node = await app.find({ role: "AXStaticText", contains: head });
  return /\d+\s*\/\s*\d+/.test(node?.value ?? "");
}

/// The window's pixels as fast as the system gives them: no text of the window is read, as
/// `App.capture` does. `null` when the window has no image yet.
async function look(app, file) {
  const w = await app.window();
  const number = w.ok ? mainNumber(w.windows) : null;
  if (!number) return null;
  try {
    execFileSync(SCREENCAPTURE, ["-x", "-o", `-l${number}`, file], { timeout: 10000 });
  } catch {
    // The window has no image yet: the next turn asks again.
    return null;
  }
  const image = readPng(file);
  return { image, scale: image.width / w.frame[2], frame: w.frame };
}

/// A first paint: the time from the launch until the slide area of the window shows what it
/// shows once settled, read from captures taken as fast as the system gives them, and until the
/// slide position is published (the build ended).
async function firstPaint(ctx, name) {
  const dir = ctx.folder(`perf-${name}`);
  const file = join(dir, `${DECK_NAME}.pptx`);
  copyFileSync(ctx.decks.featurePptx, file);
  const began = Date.now();
  return using(await start(ctx, { args: [file], size: null }), async (app) => {
    const opened = Date.now() - began;
    let positioned = null;
    let last = null;
    let since = null;
    let calm = 0;
    const until = Date.now() + 90000;
    while (Date.now() < until) {
      const at = Date.now() - began;
      const shot = await look(app, join(dir, "now.png"));
      if (shot) {
        // The first capture of the state the window ends in: the last that differed from the one
        // before it, or the first.
        if (!last || changed(shot, last, SLIDE_AREA) >= 0.002) {
          since = at;
          calm = 0;
        } else {
          calm += 1;
        }
        last = shot;
      }
      if (positioned === null && (await shown(ctx, app))) positioned = Date.now() - began;
      if (positioned !== null && calm >= 3) break;
    }
    return { window: opened, built: positioned, slide: since, cpu: cpu(app.pid), memory: memory(app.pid) };
  });
}

/// Presses `code` `n` times, `every` ms apart.
async function press(app, code, n, every, mods = []) {
  for (let i = 0; i < n; i++) {
    await app.key(code, mods);
    await sleep(every);
  }
}

/// The slides of the deck, one at a time in the normal view, with the footprint after each is
/// drawn: the slides that take the most memory to draw.
async function slideCosts(ctx, app, count, settleMs) {
  const rows = [];
  let before = memory(app.pid).footprint;
  for (let n = 1; n <= count; n++) {
    if (n > 1) await app.key(KEY_CODES.ArrowDown);
    await sleep(settleMs);
    const now = memory(app.pid).footprint;
    rows.push({ n, footprint: now, delta: now - before });
    before = now;
  }
  return rows;
}

export const perfScenarios = [
  {
    id: "desktop/perf-first-paint",
    async run(ctx) {
      const runs = [];
      for (let i = 0; i < 3; i++) runs.push(await firstPaint(ctx, `first-${i}`));
      const slide = median(runs.map((r) => r.slide ?? Infinity));
      for (const [i, r] of runs.entries()) {
        ctx.rec.notes.push(
          `first paint run ${i + 1}: window ${r.window} ms, deck built ${r.built} ms, slide drawn ${r.slide} ms after the launch, ${r.cpu.toFixed(1)} s of CPU, ${mb(r.memory.footprint)} (rss ${mb(r.memory.rss)}), load ${loadavg()[0].toFixed(1)}`,
        );
      }
      ctx.rec.notes.push(`first paint of the feature deck, median of ${runs.length}: ${slide} ms`);
      check(Number.isFinite(slide), "the slide was never drawn");
      check(slide <= FIRST_PAINT_MS, `the first slide took ${slide} ms, past ${FIRST_PAINT_MS} ms`);
    },
  },
  {
    id: "desktop/perf-slides",
    async run(ctx) {
      const file = join(ctx.folder("perf-slides"), `${DECK_NAME}.pptx`);
      copyFileSync(ctx.decks.featurePptx, file);
      await using(await start(ctx, { args: [file] }), async (app) => {
        const [, count] = await app.until("the deck built", () => position(ctx, app), 120000);
        await settle(6000);
        const rows = await slideCosts(ctx, app, count, 700);
        const top = [...rows].sort((a, b) => b.footprint - a.footprint).slice(0, 12);
        ctx.rec.notes.push(`slides by footprint when drawn: ${top.map((r) => `${r.n}: ${mb(r.footprint)} (${r.delta >= 0 ? "+" : ""}${r.delta.toFixed(0)})`).join(", ")}`);
        ctx.rec.notes.push(`footprint first ${mb(rows[0].footprint)}, last ${mb(rows[rows.length - 1].footprint)}`);
      });
    },
  },
  {
    id: "desktop/perf-memory",
    async run(ctx) {
      const file = join(ctx.folder("perf-memory"), `${DECK_NAME}.pptx`);
      copyFileSync(ctx.decks.featurePptx, file);
      await using(await start(ctx, { args: [file] }), async (app) => {
        let spent = 0;
        const note = (what) => {
          peak.phase = `after ${what}`;
          const m = memory(app.pid);
          const parts = categories(app.pid).map(([name, size]) => `${name} ${mb(size)}`);
          const used = cpu(app.pid);
          ctx.rec.notes.push(
            `${what}: ${mb(m.footprint)} (rss ${mb(m.rss)}), ${(used - spent).toFixed(1)} s of CPU since the note before; ${parts.join(", ")}`,
          );
          spent = used;
          return m;
        };
        const peak = new Peak(app.pid);
        try {
          const [, count] = await app.until("the deck built", () => position(ctx, app), 120000);
          check(count >= 200, `the feature deck has ${count} slides`);
          await settle(8000);
          const idle = note("idle, first slide drawn");

          peak.phase = "scrolling the list";
          // The slide list: from the top to the last slide and back, the way a person scrolls it.
          await app.key(KEY_CODES.End);
          await waitPosition(ctx, app, count, "the last slide");
          await settle(1500);
          for (let i = 0; i < 4; i++) {
            await press(app, KEY_CODES.PageUp, 12, 120);
            await press(app, KEY_CODES.PageDown, 12, 120);
          }
          note("after scrolling the list");

          peak.phase = "scrolling the sorter";
          // The sorter: every thumbnail asked for.
          await menu(app, menuRow(ctx, "sorter"));
          await settle(1500);
          await app.key(KEY_CODES.Home);
          await press(app, KEY_CODES.PageDown, 30, 250);
          await press(app, KEY_CODES.PageUp, 30, 250);
          await settle(2000);
          note("after scrolling the sorter");

          peak.phase = "stepping through every slide";
          // The normal view: every slide in turn.
          await menu(app, menuRow(ctx, "normal"));
          await app.key(KEY_CODES.Home);
          await waitPosition(ctx, app, 1, "the first slide");
          for (let n = 2; n <= count; n++) {
            await app.key(KEY_CODES.ArrowDown);
            await sleep(60);
          }
          await settle(1500);
          note("after stepping through every slide");

          peak.phase = "starting the show";
          // The show: from the start through every step of every slide.
          await app.until("the show on the whole screen", async () => {
            await app.key(KEY_CODES.Enter, ["cmd", "shift"]);
            const w = await app.window();
            return w.ok && w.frame[2] > 1600;
          }, 60000);
          await settle(1500);
          peak.phase = "the show's steps";
          const used = cpu(app.pid);
          let steps = 0;
          let ended = false;
          for (; steps < SHOW_STEPS && !ended; steps++) {
            peak.phase = `the show's step ${steps}`;
            await app.key(KEY_CODES.Space);
            await sleep(SHOW_STEP_MS);
            // The last click ends the show: the window leaves the whole screen.
            if (steps % 10 === 9) ended = !((await app.window()).frame[2] > 1600);
          }
          peak.phase = "the show's end";
          ctx.rec.notes.push(
            `the show: ${steps} steps used ${(cpu(app.pid) - used).toFixed(1)} s of CPU${ended ? ", then it ended" : ""}`,
          );
          const screen = (await app.window()).frame;
          ctx.rec.notes.push(`the show's window: ${screen[2]} x ${screen[3]} points`);
          note("in the show after its steps");
          if (!ended) await app.key(KEY_CODES.Escape);
          await app.until("the window back from the show", async () => {
            const w = await app.window();
            return w.ok && w.frame[2] <= 1600;
          }, 30000);
          const after = note("right after the show");

          // Back to idle: the footprint settles to what the first slide held, within 2 minutes.
          const from = Date.now();
          let now = after;
          while (Date.now() - from < BACK_TO_IDLE_MS && now.footprint > IDLE_MB) {
            await sleep(5000);
            now = memory(app.pid);
          }
          const back = Date.now() - from;
          const top = await peak.stop();
          ctx.rec.notes.push(`new highs: ${top.highs.join("; ")}`);
          if (top.at) {
            ctx.rec.notes.push(
              `the peak stood ${top.at.phase}: ${mb(top.at.footprint)}; ${top.at.categories.map(([n, v]) => `${n} ${mb(v)}`).join(", ")}`,
            );
          }
          ctx.rec.notes.push(
            `peak ${mb(top.footprint)} (rss ${mb(top.rss)}); back to ${mb(now.footprint)} ${back} ms after the show; idle before ${mb(idle.footprint)}`,
          );
          check(idle.footprint <= IDLE_MB, `idle ${mb(idle.footprint)}, past ${IDLE_MB} MB`);
          check(top.footprint <= PEAK_MB, `peak ${mb(top.footprint)}, past ${PEAK_MB} MB`);
          check(now.footprint <= IDLE_MB, `${mb(now.footprint)} ${back} ms after the show, past ${IDLE_MB} MB`);
        } finally {
          await peak.stop();
        }
      });
    },
  },
];

/// The first paint the lane holds the feature deck to, in ms; measured below.
const FIRST_PAINT_MS = 30000;
/// The show's steps and the pause between two.
const SHOW_STEPS = 400;
const SHOW_STEP_MS = Number(process.env.PERF_STEP_MS ?? 150);
