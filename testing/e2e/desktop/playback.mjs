// The slide show plays its steps and transitions (viewer.md 「보기」 슬라이드 쇼, plan V19): the
// release binary on the builder's playback VRT deck (testing/vrt/cases/playback-authoring), its
// window captured while an animation and a transition play, each capture held to the
// playback's own frames and to PowerPoint's movie frames the playback VRT compares with, and
// the show standing still asking for no frames.
//
// A capture's time is not the app's to tell: the show plays by its own clock, and a capture of
// a window takes tens of ms. So each capture is held to the playback's frames of the same
// change every 20 ms (rendered by the builder's `typeslides render --at` and `--transition`, the
// playback the viewer draws through), the nearest of which names its time; the capture must
// match that frame within the tolerance below, its time must fall inside the capture's own
// window of time, and the capture whose time is nearest each of the VRT's positions is held to
// PowerPoint's movie frame there under the VRT's own reason, with the distance in time named.
//
// The builder's CLI is the lane's (run.mjs: TYPESLIDES_CLI, else a build in the builder checkout
// this workspace builds against). The viewer's window is tagged sRGB, so the system converts it to the display as it
// converts PowerPoint's; each capture is converted back to sRGB through the display profile it
// carries (`sips --matchTo`) before it is compared, as PowerPoint's captures are.

import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { BUILD_CASES, buildDeck, buildFaults, inkOf } from "../lib/builds.mjs";
import { readPng } from "../lib/png.mjs";
import { StepError, mainNumber } from "./app.mjs";
import { RAW_FORMAT, SCREENCAPTURE } from "./capture.mjs";
import { entries } from "./commands.mjs";
import { DECK_NAME, KEY_CODES, attempts, check, settle, start, using } from "./helpers.mjs";

/// The cell the pictures are compared in, in points, and the mean channel difference over the
/// slide's cells a capture may keep from the playback's frame nearest it: the capture is drawn
/// at the screen's scale and the frame at the slide's own, so edges average differently; 3
/// levels of 255 (measured below 1.5 on still slides).
const CELL = 8;
const OWN_TOLERANCE = 3;

/// The share of cells past 24 levels a capture may differ from PowerPoint's frame at the VRT
/// position nearest its time, within 30 ms of it: the VRT holds the playback to that frame within its rows
/// (testing/vrt/playback.tsv), and a capture stands up to half the frame spacing (10 ms) plus
/// the capture's own distance from the position away from it.
const POWERPOINT_TOLERANCE = 0.06;

/// The share of a core the idle show may use: the window waits for input and draws nothing.
const IDLE_CPU = 0.02;

/// CPU seconds the process `pid` has used.
function cpu(pid) {
  const out = execFileSync("/bin/ps", ["-o", "time=", "-p", String(pid)], { encoding: "utf8" }).trim();
  const [m, s] = out.split(":");
  return Number(m) * 60 + Number(s);
}

/// The mean colour of every `cell`-point cell of the part `rect` (points, [x, y, w, h]) of
/// `image` drawn at `scale` pixels a point.
export function cells(image, scale, rect, cell) {
  const [rx, ry, rw, rh] = rect;
  const cols = Math.floor(rw / cell);
  const rows = Math.floor(rh / cell);
  const means = new Float64Array(cols * rows * 3);
  for (let r = 0; r < rows; r++) {
    for (let c = 0; c < cols; c++) {
      const x0 = Math.round((rx + c * cell) * scale);
      const y0 = Math.round((ry + r * cell) * scale);
      const x1 = Math.round((rx + (c + 1) * cell) * scale);
      const y1 = Math.round((ry + (r + 1) * cell) * scale);
      let n = 0;
      const sum = [0, 0, 0];
      for (let y = y0; y < Math.min(y1, image.height); y++) {
        for (let x = x0; x < Math.min(x1, image.width); x++) {
          const i = (y * image.width + x) * 4;
          for (let k = 0; k < 3; k++) sum[k] += image.data[i + k];
          n++;
        }
      }
      for (let k = 0; k < 3; k++) means[(r * cols + c) * 3 + k] = sum[k] / Math.max(n, 1);
    }
  }
  return means;
}

/// The mean channel difference of two cell grids, and the share of cells past `strong` levels.
export function difference(a, b, strong = 24) {
  let sum = 0;
  let past = 0;
  const n = a.length / 3;
  for (let i = 0; i < n; i++) {
    let most = 0;
    for (let k = 0; k < 3; k++) {
      const d = Math.abs(a[i * 3 + k] - b[i * 3 + k]);
      sum += d;
      most = Math.max(most, d);
    }
    if (most > strong) past++;
  }
  return { mean: sum / (n * 3), share: past / n };
}

/// The slide's place in a window of `size` points showing it fitted, as the show does.
function fitted(size, slide) {
  const s = Math.min(size[0] / slide[0], size[1] / slide[1]);
  const w = slide[0] * s;
  const h = slide[1] * s;
  return [(size[0] - w) / 2, (size[1] - h) / 2, w, h];
}

/// The profile captures are converted to.
const SRGB = "/System/Library/ColorSync/Profiles/sRGB Profile.icc";
/// The morph lasts 2 s and the window is captured about once a second on this machine, so the
/// capture nearest the middle frame lands at the morph's middle in only some attempts: the
/// measurement is taken again until one does.
const MORPH_ATTEMPTS = 6;

/// How often the playback's captures are taken again when none fell inside the fade (see `show-playback`).
const PLAYBACK_ATTEMPTS = 8;

const rawCapture = (file) => `${file}.raw.${RAW_FORMAT}`;

/// The window's pixels, written beside `file` in `RAW_FORMAT` (an uncompressed TIFF takes a third
/// of the time a PNG takes to write, so more captures fall inside a short change); `toSrgb` makes
/// `file` of it.
function grab(number, file) {
  // A window being moved, covered or redrawn has no image for a moment: the capture is tried
  // again, a bounded number of times, before it fails.
  for (let tries = 1; ; tries++) {
    try {
      execFileSync(SCREENCAPTURE, ["-x", "-o", "-t", RAW_FORMAT, `-l${number}`, rawCapture(file)], { timeout: 20000 });
      return;
    } catch (e) {
      if (tries >= 4) throw e;
      Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 250 * tries);
    }
  }
}

/// [`grab`] that, when the window gives no image in its own tries, brings the viewer to the front
/// again (the lane's own process), reads the window's number anew and tries again, at most
/// `RECAPTURES` times; the retries are counted in the scenario's notes.
const RECAPTURES = 5;
async function grabAgain(ctx, app, number, file) {
  let current = number;
  for (let retry = 0; ; retry++) {
    try {
      grab(current, file);
      if (retry > 0) ctx.rec.notes.push(`${retry} capture retr${retry === 1 ? "y" : "ies"} after "could not create image from window" (window ${number}, then ${current})`);
      return current;
    } catch (e) {
      if (retry >= RECAPTURES) throw e;
      await app.ensureFront(`capture retry ${retry + 1}`);
      const w = await app.window();
      current = mainNumber(w.windows) ?? current;
      await sleep(300);
    }
  }
}

/// The capture `file` converted to sRGB through the profile it carries.
export function toSrgb(file) {
  const raw = rawCapture(file);
  if (existsSync(raw)) {
    // A capture `grab` made: converted to a PNG in sRGB, and the capture dropped.
    execFileSync("/usr/bin/sips", ["-s", "format", "png", "--matchTo", SRGB, raw, "--out", file], { stdio: "ignore" });
    rmSync(raw, { force: true });
    return;
  }
  execFileSync("/usr/bin/sips", ["--matchTo", SRGB, file], { stdio: "ignore" });
}

/// The mean colour of the part `rect` (fractions of the slide [x, y, w, h]) of the slide
/// `slide` (points) in a capture.
function region(image, scale, slide, rect) {
  const [x, y, w, h] = rect;
  const part = [slide[0] + x * slide[2], slide[1] + y * slide[3], w * slide[2], h * slide[3]];
  const means = cells(image, scale, part, Math.min(part[2], part[3]));
  return [means[0], means[1], means[2]];
}

const far = (a, b) => Math.max(...a.map((v, i) => Math.abs(v - b[i])));

/// The settled picture of every step of the first `slides` slides of the deck `source`, as typeslides
/// draws them ten seconds into each step: `states.get("<slide>:<step>")` is the picture's hash,
/// `steps.get(slide)` the slide's step count (typeslides names it when a step past the last is asked).
/// Two steps with the same hash change no pixel once their animations end.
function settledSteps(ctx, source, slides, folder) {
  const cli = ctx.cli;
  check(cli, ctx.cliMissing);
  mkdirSync(folder, { recursive: true });
  const pptx = join(folder, "deck.pptx");
  execFileSync(cli, ["export", source, pptx], { stdio: "pipe" });
  const steps = new Map();
  for (let n = 1; n <= slides; n++) {
    try {
      execFileSync(cli, ["render", pptx, "--out", join(folder, "probe"), "--format", "png", "--at", `${n},9999,0`], { stdio: "pipe" });
    } catch (e) {
      const m = /has (\d+) step/.exec(String(e.stderr ?? e.message));
      if (m) steps.set(n, Number(m[1]));
      else if (/no slide|slide \d+ is not/i.test(String(e.stderr ?? ""))) break;
      else throw e;
    }
  }
  const args = [];
  for (const [n, count] of steps) for (let k = 0; k < count; k++) args.push("--at", `${n},${k},10000`);
  const out = join(folder, "settled");
  rmSync(out, { recursive: true, force: true });
  execFileSync(cli, ["render", pptx, "--out", out, "--format", "png", ...args], { stdio: "pipe", maxBuffer: 1 << 28 });
  const states = new Map();
  for (const file of readdirSync(out)) {
    const m = /^slide-(\d+)-step-(\d+)-10000ms\.png$/.exec(file);
    if (m) states.set(`${m[1]}:${m[2]}`, createHash("sha256").update(readFileSync(join(out, file))).digest("hex"));
  }
  return { steps, states };
}

/// Gives 「처음부터」 again and again until the show takes the screen, then 「다음」 twelve times.
/// The count of presses the app received and the step each reached is proven by the viewer's
/// own log of the show (the presses are the app's, one step each); this checks what the window
/// draws: after each press the window settles, and its picture differs from the settled picture
/// before it, except where typeslides draws the two steps the show stands between identically (a step
/// whose animation ends where the step before ended), where it equals it.
async function showAndStep(ctx, app, name, evidence, source) {
  const began = Date.now();
  await app.until(`the show of ${name} started as soon as it opened`, async () => {
    await app.key(KEY_CODES.Enter, ["cmd", "shift"]);
    const w = await app.window();
    return w.ok && w.frame[2] > 1600;
  }, 60000);
  ctx.rec.notes.push(`${name}: the show took the screen ${Date.now() - began} ms after the launch`);
  // The window takes the screen in an animation; the picture is read once it stands.
  await settle(name.endsWith("-quick") ? 0 : 1500);
  const whole = (shot) => cells(shot.image, shot.scale, [0, 0, shot.frame[2], shot.frame[3]], CELL);
  const plan = settledSteps(ctx, source, 14, join(evidence, `${name}-typeslides`));
  const slideShown = async (from) => {
    for (let n = from; n < from + 4; n++) {
      if (await app.find({ role: "AXImage", name: ctx.t("viewer-slides-shown", { number: n }) })) return n;
    }
    return null;
  };
  // The picture the window stands at once it has stopped changing (the tools bar hides on its
  // own a few seconds in), at most `ms`.
  const settled = async (file, ms) => {
    let last = await app.capture(join(evidence, file));
    const end = Date.now() + ms;
    while (Date.now() < end) {
      await sleep(400);
      const next = await app.capture(join(evidence, file));
      if (difference(whole(next), whole(last)).share === 0) return next;
      last = next;
    }
    throw new StepError(`${name}: the window never stood still (${file})`);
  };
  let before = await settled(`${name}-0.png`, 20000);
  let at = { slide: (await slideShown(1)) ?? 1, step: 0 };
  for (let n = 1; n <= 12; n++) {
    await app.key(KEY_CODES.Space, [], "「다음」");
    const pressed = Date.now();
    const after = await settled(`${name}-${n}.png`, 20000);
    const shown = await slideShown(at.slide);
    const now = shown === null ? null : { slide: shown, step: shown === at.slide ? at.step + 1 : 0 };
    const was = plan.states.get(`${at.slide}:${at.step}`);
    const will = now && plan.states.get(`${now.slide}:${now.step}`);
    const changed = difference(whole(after), whole(before)).share > 0;
    if (was && will && was === will) {
      // The step changes no pixel once it has played: the settled window is the settled one before.
      check(!changed, `${name}: 「다음」 ${n} changed the picture though typeslides draws step ${now.step} of slide ${now.slide} as step ${at.step} of slide ${at.slide}`);
      ctx.rec.notes.push(`${name}: 「다음」 ${n} (slide ${now.slide}, step ${now.step}) draws the picture of the step before, as typeslides does`);
    } else {
      check(changed, `${name}: the slide drawn after 「다음」 ${n} (slide ${now?.slide ?? "?"}, step ${now?.step ?? "?"})`);
    }
    ctx.rec.notes.push(`${name}: 「다음」 ${n} settled ${Date.now() - pressed} ms after the press`);
    if (now) at = now;
    before = after;
  }
  await app.key(KEY_CODES.Escape, [], "Esc");
}

/// The canvas's test deck with `count` slides after its own of six large panels that glow and
/// soften at their edges, each coming in by a slow fade: slides whose picture takes long to
/// draw at a full screen's size, as the viewer test `show_after_open` builds them.
function glowingFadeDeck(ctx, name, count) {
  const deck = join(ctx.folder(name), name);
  cpSync(join(ctx.viewerRoot, "crates", "typeslides-canvas", "tests", "deck"), deck, { recursive: true });
  let slides = "";
  // Each slide its own colour, so a change between two of them shows.
  const fills = ["#4472C4", "#70AD47", "#C00000", "#7030A0"];
  for (let i = 0; i < count; i++) {
    let shapes = "";
    for (let j = 0; j < 6; j++) {
      const [x, y] = [1 + (j % 3) * 11, 3 + Math.floor(j / 3) * 8];
      shapes += `      <Shape key="panel-${j}" frame={{ x: "${x}cm", y: "${y}cm", width: "10cm", height: "7cm" }} geometry="roundRect" fill="${fills[i % fills.length]}" line="none" spPr={{ effectLst: { glow: { rad: "18pt", srgbClr: { val: "FFC000", alpha: { val: "60%" } } }, softEdge: { rad: "10pt" } } }} />\n`;
    }
    slides += `    <Slide layout="title-content" key="glow-${i}" transition={{ fade: true, spd: "slow" }}>\n${shapes}    </Slide>\n`;
  }
  writeFileSync(join(deck, "deck.tsx"), `import { Presentation, Shape, Slide } from "@typeslides/components";
import { CorporateMaster } from "./masters/corporate";
import Words from "./slides/words";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <CorporateMaster />
    <Words />
${slides}  </Presentation>
);
`);
  return deck;
}

/// The longest the window may take to answer the accessibility tree while a fade between
/// slides slow to draw waits for them and plays: the drawing threads draw both slides, so the
/// window's thread only composes them, and answers within a second while the threads take
/// every core (965 ms measured). A raster of one such slide at a Retina screen's size on the
/// window's thread takes longer than the bound.
const ANSWER_BOUND = 2000;

export const playbackScenarios = [
  {
    id: "desktop/show-playback",
    async run(ctx) {
      const cli = ctx.cli;
      check(cli, ctx.cliMissing);
      const builder = join(dirname(ctx.decks.quarterly), "..", "..");
      const vrt = join(builder, "testing", "vrt", "cases", "playback-authoring");
      const dir = ctx.folder("playback");
      const deck = join(dir, "playback.pptx");
      copyFileSync(join(vrt, "deck.pptx"), deck);
      const evidence = join(ctx.evidence, "playback");
      mkdirSync(evidence, { recursive: true });

      // The playback's frames of slide 1's fade (its second click step) and of the push into
      // slide 2, every 20 ms, at the slide's own size.
      const refs = join(dir, "refs");
      const times = Array.from({ length: 51 }, (_, i) => i * 20);
      execFileSync(cli, [
        "render", deck, "--out", refs, "--format", "png", "--scale", "1",
        ...times.flatMap((t) => ["--at", `1,2,${t}`]),
        ...times.flatMap((t) => ["--transition", `2,${t}`]),
      ]);
      const ref = (name) => readPng(join(refs, name));
      const first = ref("slide-1-step-2-0ms.png");
      const slidePx = [first.width, first.height];

      // A capture takes 0.7 to 1.3 s on this machine and the fade lasts 1 s, so an attempt's first
      // capture sometimes comes after it: the measurement is made again, as the morph's is, and every
      // attempt's failure is in the notes.
      await attempts(ctx, "playback", PLAYBACK_ATTEMPTS, async () => using(await start(ctx, { args: [deck] }), async (app) => {
        await settle(1500);
        // 「처음부터」: the show takes the whole screen.
        await app.key(KEY_CODES.Enter, ["cmd", "shift"], "「처음부터」");
        await app.until("the show on the whole screen", async () => {
          const w = await app.window();
          return w.ok && w.frame[2] > 1600 ? w : null;
        });
        await settle(1500);
        const w = await app.window();
        let number = mainNumber(w.windows);
        check(number, "the show's window has no window number");
        const size = [w.frame[2], w.frame[3]];
        const slide = fitted(size, slidePx);

        // Standing still on slide 1 before its first click: no frame drawn.
        const idleFrom = cpu(app.pid);
        await sleep(3000);
        const idle = (cpu(app.pid) - idleFrom) / 3;
        ctx.rec.notes.push(`idle show: ${(idle * 100).toFixed(2)}% of a core over 3 s on slide 1 before its first click`);
        check(idle <= IDLE_CPU, `the idle show used ${(idle * 100).toFixed(1)}% of a core (frames drawn while nothing moves)`);

        // A burst of captures while a change plays, each with the window of time it was taken in.
        const burst = async (name, ms) => {
          const shots = [];
          const began = Date.now();
          while (Date.now() - began < ms) {
            const file = join(evidence, `${name}-${shots.length}.png`);
            const from = Date.now() - began;
            number = await grabAgain(ctx, app, number, file);
            shots.push({ file, from, to: Date.now() - began });
          }
          return shots;
        };
        // Click 1 (the appear), then click 2: the fade of slide 1's second step.
        await app.key(KEY_CODES.Space, [], "「다음」");
        await settle(300);
        await app.key(KEY_CODES.Space, [], "「다음」");
        // Slide 1 moves on by its own timing (advTm) right after the fade, so the push into
        // slide 2 runs while the fade's captures are still being taken: one burst covers both,
        // each capture taking about 700 ms, and each is given to the change whose frames it is
        // nearest (below).
        const busyFrom = cpu(app.pid);
        const played = await burst("play", 3800);
        const busy = (cpu(app.pid) - busyFrom) / 3.8;
        // The captures above make the window server redraw the window; their echo is let pass.
        await settle(3000);
        const seconds = [];
        for (let i = 0; i < 3; i++) {
          const from = cpu(app.pid);
          await sleep(1000);
          seconds.push(cpu(app.pid) - from);
        }
        const still = seconds.reduce((a, b) => a + b, 0) / 3;
        ctx.rec.notes.push(`playing: ${(busy * 100).toFixed(1)}% of a core; idle again on slide 2, by second: ${seconds.map((c) => `${(c * 100).toFixed(1)}%`).join(" ")}`);
        check(still <= IDLE_CPU, `the show used ${(still * 100).toFixed(1)}% of a core once the push ended`);

        // Each capture against the playback's frames of its change: the nearest names its time.
        const hold = (shots, names, label, keyed) => {
          const frames = names.map((n) => cells(ref(n), slidePx[0] / slide[2], [0, 0, slide[2], slide[3]], CELL));
          const out = [];
          for (const shot of shots) {
            toSrgb(shot.file);
            const image = readPng(shot.file);
            const scale = image.width / size[0];
            const own = cells(image, scale, slide, CELL);
            let best = null;
            frames.forEach((f, i) => {
              const d = difference(own, f);
              if (!best || d.mean < best.mean) best = { ...d, t: times[i] };
            });
            out.push({ ...shot, image, scale, own, best });
            ctx.rec.notes.push(`${label} capture at ${shot.from}-${shot.to} ms: nearest playback frame t ${best.t} ms, mean ${best.mean.toFixed(2)} levels, ${(best.share * 100).toFixed(2)}% of cells past 24`);
          }
          // Mid-change captures (not at the start or past the end) must match their frame.
          const mid = out.filter((s) => s.best.t > 0 && s.best.t < 1000);
          check(mid.length >= 1, `${label}: ${mid.length} captures fell inside the change`);
          for (const s of mid) {
            check(s.best.mean <= OWN_TOLERANCE, `${label}: the capture at ${s.from} ms differs from the playback's frame at ${s.best.t} ms by ${s.best.mean.toFixed(2)} levels`);
          }
          // A capture's time lies within the window it was taken in, give or take the frame the
          // key reached the app in and the frame on the screen (150 ms).
          for (const s of keyed ? mid : []) {
            check(
              s.best.t >= s.from - 150 && s.best.t <= s.to + 150,
              `${label}: the capture taken ${s.from}-${s.to} ms after the key shows the frame at ${s.best.t} ms`,
            );
          }
          const seen = mid.map((s) => s.best.t);
          check(seen.every((t, i) => i === 0 || t >= seen[i - 1]), `${label}: the captures' times run backwards: ${seen}`);
          return mid;
        };
        const fadeNames = times.map((t) => `slide-1-step-2-${t}ms.png`);
        const pushNames = times.map((t) => `transition-2-${t}ms.png`);
        const nearest = (names, own) =>
          Math.min(...names.map((n) => difference(own, cells(ref(n), slidePx[0] / slide[2], [0, 0, slide[2], slide[3]], CELL)).mean));
        const fade = [];
        const push = [];
        for (const shot of played) {
          toSrgb(shot.file);
          const image = readPng(shot.file);
          const own = cells(image, image.width / size[0], slide, CELL);
          (nearest(fadeNames, own) <= nearest(pushNames, own) ? fade : push).push(shot);
        }
        ctx.rec.notes.push(`burst: ${played.length} captures, ${fade.length} nearest the fade, ${push.length} nearest the push`);
        const fadeShots = hold(fade, fadeNames, "fade", true);
        const pushShots = hold(push, pushNames, "push", false);

        // PowerPoint's movie frames the VRT holds the playback to, at the capture nearest each.
        const powerpoint = (shots, prefix, label) => {
          const files = readdirSync(join(vrt, "playback")).filter((f) => f.startsWith(prefix));
          for (const f of files) {
            const at = Number(f.match(/-t(\d+)\.png$/)[1]);
            const near = shots.reduce((a, b) => (Math.abs(b.best.t - at) < Math.abs(a.best.t - at) ? b : a));
            const movie = readPng(join(vrt, "playback", f));
            const theirs = cells(movie, movie.width / slide[2], [0, 0, slide[2], slide[3]], CELL);
            const d = difference(near.own, theirs);
            const off = Math.abs(near.best.t - at);
            ctx.rec.notes.push(`${label} ${f}: the capture at t ${near.best.t} ms (${off} ms off) differs from PowerPoint's frame by ${d.mean.toFixed(2)} levels, ${(d.share * 100).toFixed(2)}% of cells past 24 (tolerance ${POWERPOINT_TOLERANCE * 100}%: the VRT row's reason, plus ${off} ms of motion)`);
            // Held only within 30 ms of the position: a push moves the whole slide, and 60 ms of it
            // moves 6 % of the cells by itself (measured: 6.25 % at 57 ms).
            if (off <= 30) {
              check(d.share <= POWERPOINT_TOLERANCE, `${label}: ${f} differs from the capture at ${near.best.t} ms in ${(d.share * 100).toFixed(1)}% of its cells`);
            }
          }
        };
        powerpoint(fadeShots, "s1-k2-t", "fade");
        powerpoint(pushShots, "s2-tr-t", "push");
        await app.key(KEY_CODES.Escape, [], "Esc");
      }));
    },
  },
  {
    // The builds by paragraph, word and chart series in the slide show (lib/builds.mjs).
    id: "desktop/show-builds",
    async run(ctx) {
      const builder = join(dirname(ctx.decks.quarterly), "..", "..");
      const faults = [];
      for (const it of BUILD_CASES) {
        const evidence = join(ctx.evidence, "show-builds", it.name);
        mkdirSync(evidence, { recursive: true });
        const deck = join(ctx.folder(`builds-${it.name}`), `${it.name}.pptx`);
        buildDeck(builder, it, deck);
        await using(await start(ctx, { args: [deck], size: null }), async (app) => {
          await settle(1500);
          await app.key(KEY_CODES.Enter, ["cmd", "shift"], "「처음부터」");
          await app.until("the show on the whole screen", async () => {
            const now = await app.window();
            return now.ok && now.frame[2] > 1600;
          });
          // The show's bars hide once the pointer has rested off them.
          const whole = await app.window();
          await app.pointer(whole.frame[0] + whole.frame[2] / 2, whole.frame[1] + whole.frame[3] / 2, false, "the pointer to the show's middle");
          const found = [];
          const read = async (step) => {
            // The effects of a press run for up to a few seconds.
            await settle(4000);
            const w = await app.window();
            check(w.ok && w.frame[2] > 1600, `the show left the whole screen before the capture ${step}`);
            const file = join(evidence, `${step}.png`);
            await grabAgain(ctx, app, mainNumber(w.windows), file);
            toSrgb(file);
            const image = readPng(file);
            const scale = image.width / w.frame[2];
            found.push(inkOf(image, fitted([w.frame[2], w.frame[3]], [16, 9]).map((v) => v * scale), it.stands));
          };
          await read("start");
          for (let n = 1; n <= it.clicks; n++) {
            await app.key(KEY_CODES.ArrowRight, [], "「다음」");
            await read(`press-${n}`);
          }
          await app.key(KEY_CODES.ArrowLeft, [], "「이전」");
          await read("back");
          await app.key(KEY_CODES.Escape, [], "Esc");
          ctx.rec.notes.push(`${it.name}: ink ${found.map((f) => (f.share * 100).toFixed(2)).join(", ")} %`);
          faults.push(...buildFaults(it, found));
        });
      }
      check(faults.length === 0, faults.join("; "));
    },
  },
  {
    // A colour effect (plan V18d): the playback VRT's colour deck (cases/playback-colours), whose
    // first slide changes a box's fill from blue to yellow on its click. The show draws the box
    // again in the colour the position gives it: a capture after the change matches the
    // playback's frame at its end, and not the box at rest.
    id: "desktop/show-colour",
    async run(ctx) {
      const cli = ctx.cli;
      check(cli, ctx.cliMissing);
      const builder = join(dirname(ctx.decks.quarterly), "..", "..");
      const dir = ctx.folder("colour");
      const deck = join(dir, "colours.pptx");
      // The slide moves on by its own timing 3 s in, so the end frame of the colour change stands
      // for 2 s; a capture takes 0.7 to 1.3 s, so the first one sometimes came after it. The slide
      // here waits 9 s, and the end frame stands for 8.
      execFileSync("python3", ["-I", "-c", `
import sys, zipfile
src, dst = sys.argv[1:3]
with zipfile.ZipFile(src) as z, zipfile.ZipFile(dst, "w", zipfile.ZIP_DEFLATED) as out:
    for item in z.infolist():
        data = z.read(item.filename)
        if item.filename == "ppt/slides/slide1.xml":
            text = data.decode("utf-8")
            assert 'advTm="3000"' in text, item.filename
            data = text.replace('advTm="3000"', 'advTm="9000"', 1).encode("utf-8")
        out.writestr(item, data)
`, join(builder, "testing", "vrt", "cases", "playback-colours", "deck.pptx"), deck]);
      const evidence = join(ctx.evidence, "colour");
      mkdirSync(evidence, { recursive: true });
      const refs = join(dir, "refs");
      execFileSync(cli, ["render", deck, "--out", refs, "--format", "png", "--scale", "1", "--at", "1,1,0", "--at", "1,1,1000"]);
      const before = readPng(join(refs, "slide-1-step-1-0ms.png"));
      const after = readPng(join(refs, "slide-1-step-1-1000ms.png"));
      const slidePx = [after.width, after.height];
      await attempts(ctx, "colour", 3, async () => using(await start(ctx, { args: [deck] }), async (app) => {
        await settle(1500);
        await app.key(KEY_CODES.Enter, ["cmd", "shift"], "「처음부터」");
        await app.until("the show on the whole screen", async () => {
          const w = await app.window();
          return w.ok && w.frame[2] > 1600 ? w : null;
        });
        await settle(1500);
        const w = await app.window();
        let number = mainNumber(w.windows);
        check(number, "the show's window has no window number");
        const size = [w.frame[2], w.frame[3]];
        const slide = fitted(size, slidePx);
        await app.key(KEY_CODES.Space, [], "「다음」");
        // The change lasts 1000 ms and the slide moves on 1000 ms after it ends: captures over
        // the second the end frame stands, the one nearest it kept.
        await sleep(800);
        const grid = (png) => cells(png, slidePx[0] / slide[2], [0, 0, slide[2], slide[3]], CELL);
        const end = grid(after);
        const rest = grid(before);
        // The end frame stands from 1000 ms after the press to 2000 ms, when the slide moves on
        // by a fade. The captures are taken first, one after the other, and converted after the
        // window has passed: a conversion between two captures takes longer than the frame
        // stands on a loaded machine.
        const files = [];
        const began = Date.now();
        while (Date.now() - began < 1500) {
          const file = join(evidence, `after-${files.length}.png`);
          number = await grabAgain(ctx, app, number, file);
          files.push(file);
        }
        let toEnd = null;
        let toRest = null;
        for (const file of files) {
          toSrgb(file);
          const image = readPng(file);
          const own = cells(image, image.width / size[0], slide, CELL);
          const d = difference(own, end);
          if (!toEnd || d.mean < toEnd.mean) {
            toEnd = d;
            toRest = difference(own, rest);
          }
        }
        ctx.rec.notes.push(`colour: ${files.length} captures in ${Date.now() - began} ms`);
        ctx.rec.notes.push(`colour: the capture differs from the playback's end frame by ${toEnd.mean.toFixed(2)} levels and from the box at rest by ${toRest.mean.toFixed(2)}`);
        // The screen's profile moves saturated colours by several levels, so the capture is held
        // nearer the end frame than the box at rest by a wide margin rather than to a bound.
        check(toEnd.mean * 4 <= toRest.mean, `colour: the capture is ${toEnd.mean.toFixed(2)} levels from the end frame and ${toRest.mean.toFixed(2)} from the box at rest`);
        await app.key(KEY_CODES.Escape, [], "Esc");
      }));
    },
  },
  {
    // A morph by word and a morph by letter (plan 07 S2): the playback VRT's morph deck
    // (cases/playback-morph): shown from slide 9, the show morphs "Alpha Bravo Charlie" into
    // "Charlie Alpha" by word; shown from slide 11, "STAR" into "RATS" by letter. The slide
    // before each morph moves on by itself (advTm 1 s, clicks off), so the morph of 2 s plays
    // about 2 s after the show starts; the captures cover the show's first 5 s, and the one
    // nearest the typeslides render of the morph's middle frame must be nearer that frame than either
    // slide at rest is.
    id: "desktop/show-morph-units",
    async run(ctx) {
      const cli = ctx.cli;
      check(cli, ctx.cliMissing);
      const builder = join(dirname(ctx.decks.quarterly), "..", "..");
      const dir = ctx.folder("morph");
      const deck = join(dir, "morph.pptx");
      const original = join(dir, "morph-original.pptx");
      copyFileSync(join(builder, "testing", "vrt", "cases", "playback-morph", "deck.pptx"), original);
      // The slide before each morph advances after 4 s instead of 1 s, so the morph of 2 s starts
      // late enough for the window to be on the whole screen and capturing, as the loaded machine's
      // window takes a while to get there and the captures come about once a second.
      execFileSync("python3", ["-I", "-c", `
import sys, zipfile
src, dst = sys.argv[1:3]
with zipfile.ZipFile(src) as z, zipfile.ZipFile(dst, "w", zipfile.ZIP_DEFLATED) as out:
    for item in z.infolist():
        data = z.read(item.filename)
        if item.filename in ("ppt/slides/slide9.xml", "ppt/slides/slide11.xml"):
            text = data.decode("utf-8")
            assert 'advTm="1000"' in text, item.filename
            data = text.replace('advTm="1000"', 'advTm="4000"', 1).encode("utf-8")
        if item.filename in ("ppt/slides/slide10.xml", "ppt/slides/slide12.xml"):
            # The morph lasts 6 s instead of 2: a capture takes 0.7 to 1.3 s on this machine, so a
            # window of 2 s holds one or two of them and only some attempts have one at its middle.
            text = data.decode("utf-8")
            assert 'p14:dur="2000"' in text and 'advTm="2000"' in text, item.filename
            data = text.replace('p14:dur="2000"', 'p14:dur="6000"', 1).replace('advTm="2000"', 'advTm="6000"', 1).encode("utf-8")
        out.writestr(item, data)
`, original, deck]);
      const evidence = join(ctx.evidence, "morph");
      mkdirSync(evidence, { recursive: true });
      const refs = join(dir, "refs");
      const fonts = { ...process.env, TYPECORE_FONTS: ctx.lane.fonts };
      // The frames of each morph at every half second of its 6 s, drawn from the deck the show plays.
      const MORPH_TIMES = Array.from({ length: 11 }, (_, i) => 500 + i * 500);
      execFileSync(cli, ["render", deck, "--out", refs, "--format", "png", "--scale", "1",
        ...MORPH_TIMES.flatMap((t) => ["--transition", "10", String(t), "--transition", "12", String(t)]),
        "--at", "9,0,0", "--at", "10,0,0", "--at", "11,0,0", "--at", "12,0,0"], { env: fonts });
      const ref = (name) => readPng(join(refs, `${name}.png`));
      // The deck's slides move on by their own timings, so each morph is shown from its own
      // slide and captured as it plays by itself.
      for (const [name, from, into] of [["by word", 9, 10], ["by letter", 11, 12]]) {
        await attempts(ctx, name, MORPH_ATTEMPTS, async () => using(await start(ctx, { args: [deck] }), async (app) => {
          await settle(1500);
          for (let k = 1; k < from; k++) await app.key(KEY_CODES.ArrowDown, [], "「다음 슬라이드」");
          await settle(800);
          await app.key(KEY_CODES.Enter, ["cmd"], "「현재 슬라이드부터」");
          const started = Date.now();
          const w = await app.until("the show on the whole screen", async () => {
            const now = await app.window();
            return now.ok && now.frame[2] > 1600 ? now : null;
          });
          let number = mainNumber(w.windows);
          check(number, "the show's window has no window number");
          const size = [w.frame[2], w.frame[3]];
          const mid = ref(`transition-${into}-3000ms`);
          const slidePx = [mid.width, mid.height];
          const slide = fitted(size, slidePx);
          const grid = (png) => cells(png, slidePx[0] / slide[2], [0, 0, slide[2], slide[3]], CELL);
          const frames = MORPH_TIMES.map((t) => grid(ref(`transition-${into}-${t}ms`)));
          const [before, after] = [grid(ref(`slide-${from}-step-0-0ms`)), grid(ref(`slide-${into}-step-0-0ms`))];
          // The captures are taken first and converted after the change: a whole-screen
          // capture converted in the loop takes longer than the morph lasts.
          const files = [];
          const began = Date.now();
          while (Date.now() - started < 13000) {
            const file = join(evidence, `${name}-${files.length}.png`);
            try {
              grab(number, file);
            } catch {
              // The system may replace the window that took the whole screen a moment after.
              number = mainNumber((await app.window()).windows);
              continue;
            }
            files.push(file);
          }
          ctx.rec.notes.push(`${name}: ${files.length} captures in ${Date.now() - began} ms`);
          // Each capture is given to the nearest of the frames typeslides draws of the morph; the captures inside the
          // morph are those nearer one of them than to either slide at rest.
          let best = null;
          let inside = 0;
          for (const file of files) {
            toSrgb(file);
            const image = readPng(file);
            const own = cells(image, image.width / size[0], slide, CELL);
            let nearest = null;
            frames.forEach((f, i) => {
              const d = difference(own, f);
              if (!nearest || d.mean < nearest.mean) nearest = { ...d, t: MORPH_TIMES[i] };
            });
            const [toBefore, toAfter] = [difference(own, before), difference(own, after)];
            // A capture of the morph is nearer one of its frames than either slide at rest; one of
            // a slide at rest (the outgoing before it, the incoming after it) is not.
            if (nearest.mean < toBefore.mean && nearest.mean < toAfter.mean) {
              inside++;
              if (!best || nearest.mean < best.toFrame.mean) best = { toFrame: nearest, toBefore, toAfter };
            }
          }
          ctx.rec.notes.push(`${name}: ${inside} of ${files.length} captures are nearer a frame of the morph than a slide at rest${best ? `; the nearest differs from the frame typeslides draws at ${best.toFrame.t} ms by ${best.toFrame.mean.toFixed(2)} levels, from the outgoing slide by ${best.toBefore.mean.toFixed(2)} and the incoming one by ${best.toAfter.mean.toFixed(2)}` : ""}`);
          check(inside >= 1, `${name}: no capture is nearer a frame of the morph typeslides draws than the slides at rest (${files.length} captures)`);
          await app.key(KEY_CODES.Escape, [], "Esc");
        }));
      }
    },
  },
  {
    // A shape trigger (plan V19): the playback VRT's slide-show deck (cases/playback-show), whose
    // first slide has one main click step (box 2 fades in) and a trigger sequence on the shape
    // 「trigger」 (box 4 turns by a quarter). The trigger is pressed through its button in the
    // accessibility tree after the main step: box 4 turns and the show stays on slide 1. The
    // animation pane names the shape over the effect it starts.
    id: "desktop/show-trigger",
    async run(ctx) {
      const builder = join(dirname(ctx.decks.quarterly), "..", "..");
      const dir = ctx.folder("trigger");
      const deck = join(dir, "show.pptx");
      copyFileSync(join(builder, "testing", "vrt", "cases", "playback-show", "deck.pptx"), deck);
      const evidence = join(ctx.evidence, "playback");
      mkdirSync(evidence, { recursive: true });
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await settle(1500);
        // The animation pane lists the trigger's effect under a heading that names its shape.
        const pane = { name: ctx.t("viewer-animations-close") };
        const [display] = entries(ctx, "animations");
        await display.give(app);
        await app.waitFor(pane, "the animation pane");
        await app.waitFor({ contains: "시작 옵션: trigger" }, "the heading of the trigger's effect");
        await app.capture(join(evidence, "trigger-pane.png"));
        await display.give(app);
        await app.waitGone(pane, "the animation pane closed");
        await app.key(KEY_CODES.Enter, ["cmd", "shift"], "「처음부터」");
        await app.until("the show on the whole screen", async () => {
          const w = await app.window();
          return w.ok && w.frame[2] > 1600 ? w : null;
        });
        await settle(1500);
        const w = await app.window();
        const size = [w.frame[2], w.frame[3]];
        // The window is read again for each capture: the system may replace the one that
        // took the whole screen a moment after it did, and a capture names the one shown.
        const shot = async (name) => {
          const now = await app.window();
          const number = mainNumber(now.windows);
          ctx.rec.notes.push(`${name} capture: window ${number} at ${JSON.stringify(now.frame)} among ${JSON.stringify((now.windows ?? []).filter((x) => x.onscreen).map((x) => [x.number, x.bounds]))}`);
          const file = join(evidence, `trigger-${name}.png`);
          grab(number, file);
          toSrgb(file);
          const image = readPng(file);
          return { image, scale: image.width / size[0] };
        };
        const slide = fitted(size, [16, 9]);
        const turned = [0.6, 0.35, 0.3, 0.3];
        const background = [0.02, 0.02, 0.05, 0.05];
        // The show's first frame can still be landing on a loaded machine: the slide is read
        // once two captures in a row agree.
        const steady = async (name) => {
          const end = Date.now() + 15000;
          let last = await shot(name);
          for (;;) {
            const now = await shot(name);
            const d = difference(cells(last.image, last.scale, slide, 40), cells(now.image, now.scale, slide, 40));
            if (d.share === 0) return now;
            check(Date.now() < end, `the show's first frame did not settle within 15 s: ${(d.share * 100).toFixed(0)}% of its cells still change`);
            last = now;
            await settle(300);
          }
        };
        const before = await steady("before");
        // The main click step first: the trigger plays after the slide's last main step too.
        await app.key(KEY_CODES.Space, [], "「다음」");
        await settle(1500);
        const stepped = await shot("stepped");
        // Box 4's region and the slide's background in both captures: a box that turned changes
        // the first only, another slide (its background is another) changes both.
        const read = (shot_) => ({ box: region(shot_.image, shot_.scale, slide, turned), ground: region(shot_.image, shot_.scale, slide, background) });
        const [was4, now4] = [read(before), read(stepped)];
        const moved4 = far(was4.box, now4.box);
        ctx.rec.notes.push(`the main step: box 4's region ${was4.box.map((v) => v.toFixed(0))} before, ${now4.box.map((v) => v.toFixed(0))} after (${moved4.toFixed(1)} apart); the background ${was4.ground.map((v) => v.toFixed(0))} before, ${now4.ground.map((v) => v.toFixed(0))} after`);
        check(moved4 < 8, `the main step moved box 4: ${moved4.toFixed(1)} levels (${far(was4.ground, now4.ground) >= 8 ? "the background changed too, so the show stood on another slide or another window was taken" : "the background did not change, so box 4 itself turned"})`);
        await app.waitFor({ role: "AXButton", name: "trigger" }, "the trigger shape's button");
        await app.press({ role: "AXButton", name: "trigger" }, 0, "the trigger shape's button");
        await settle(1500);
        const after = await shot("after");
        const moved = far(region(stepped.image, stepped.scale, slide, turned), region(after.image, after.scale, slide, turned));
        ctx.rec.notes.push(`box 4's region moved ${moved.toFixed(1)} levels after the trigger`);
        check(moved > 20, "the trigger did not turn box 4");
        const bg = region(after.image, after.scale, slide, background);
        const was = region(before.image, before.scale, slide, background);
        ctx.rec.notes.push(`background before ${was.map((v) => v.toFixed(0))}, after the trigger ${bg.map((v) => v.toFixed(0))}`);
        check(far(bg, was) < 8, "the trigger moved the show off slide 1");
        // The window is converted to the display: through its profile the background reads
        // the slide's own sRGB 3080D0 again.
        check(far(bg, [0x30, 0x80, 0xd0]) <= 3, `the background reads ${bg.map((v) => v.toFixed(0))} through the display profile, not 48,128,208`);
        await app.key(KEY_CODES.Escape, [], "Esc");
      });
    },
  },
  {
    // Trigger sequences a pointer starts (plan V18e): the playback VRT generator's pointer deck
    // (make_deck.py --pointer), whose first slide holds three white boxes over three black ones,
    // each black box turned by a quarter when the pointer moves onto the first white box, off the
    // second, and double clicks the third. The pointer is moved and clicked as a person's is, and
    // the show stays on slide 1.
    id: "desktop/show-pointer-triggers",
    async run(ctx) {
      const builder = join(dirname(ctx.decks.quarterly), "..", "..");
      const dir = ctx.folder("pointer-triggers");
      const deck = join(dir, "pointer.pptx");
      execFileSync("python3", ["-I", join(builder, "testing", "vrt", "playback", "make_deck.py"), deck, "--pointer"]);
      const evidence = join(ctx.evidence, "playback");
      mkdirSync(evidence, { recursive: true });
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await settle(1500);
        await app.key(KEY_CODES.Enter, ["cmd", "shift"], "「처음부터」");
        const w = await app.until("the show on the whole screen", async () => {
          const now = await app.window();
          return now.ok && now.frame[2] > 1600 ? now : null;
        });
        await settle(1500);
        const size = [w.frame[2], w.frame[3]];
        const slide = fitted(size, [16, 9]);
        const shot = async (name) => {
          const now = await app.window();
          const number = now.windows?.find((x) => x.onscreen)?.number ?? now.windows?.[0]?.number;
          const file = join(evidence, `pointer-${name}.png`);
          grab(number, file);
          toSrgb(file);
          const image = readPng(file);
          return { image, scale: image.width / size[0] };
        };
        // The deck's boxes in slide px of its 960 by 540 slide, as fractions of the slide.
        const box = ([x, y, bw, bh]) => [x / 960, y / 540, bw / 960, bh / 540];
        const sources = [[120, 80, 160, 120], [400, 80, 160, 120], [680, 80, 160, 120]].map(box);
        // The middle of each turned box's right end, which a quarter turn uncovers.
        const ends = [[260, 360, 20, 20], [540, 360, 20, 20], [820, 360, 20, 20]].map(box);
        const at = (r) => [w.frame[0] + slide[0] + (r[0] + r[2] / 2) * slide[2], w.frame[1] + slide[1] + (r[1] + r[3] / 2) * slide[3]];
        const empty = [w.frame[0] + slide[0] + slide[2] * 0.5, w.frame[1] + slide[1] + slide[3] * 0.95];
        await app.pointer(empty[0], empty[1], false, "the pointer onto an empty part of the slide");
        await settle(800);
        let before = await shot("before");
        const turned = async (k, name) => {
          await settle(1500);
          const after = await shot(name);
          const moved = far(region(before.image, before.scale, slide, ends[k]), region(after.image, after.scale, slide, ends[k]));
          ctx.rec.notes.push(`${name}: box ${k}'s end moved ${moved.toFixed(1)} levels`);
          check(moved > 20, `${name} did not turn box ${k}`);
          before = after;
        };
        const [x0, y0] = at(sources[0]);
        await app.pointer(x0, y0, false, "the pointer onto the first box");
        await turned(0, "over");
        const [x1, y1] = at(sources[1]);
        await app.pointer(x1, y1, false, "the pointer onto the second box");
        await settle(500);
        await app.pointer(empty[0], empty[1], false, "the pointer off the second box");
        await turned(1, "out");
        const [x2, y2] = at(sources[2]);
        await app.clicks(x2, y2, 2, "a double click on the third box");
        await turned(2, "double");
        const bg = region(before.image, before.scale, slide, [0.02, 0.9, 0.05, 0.05]);
        check(far(bg, [0x30, 0x80, 0xd0]) <= 3, `the show left slide 1: its background reads ${bg.map((v) => v.toFixed(0))}`);
        await app.key(KEY_CODES.Escape, [], "Esc");
      });
    },
  },
  {
    // The show tools bar appears and hides as PowerPoint for Mac's slide show controls do
    // (viewer.md 「보기」 슬라이드 쇼): shown at the show's start, hidden with the pointer once it
    // rests 3 s, not shown by a click that steps the show, shown by a pointer move and kept while
    // the pointer stands over it. The pointer is moved and clicked as a person's is (the driver's
    // `pointer`), and the window is captured in each state.
    id: "desktop/show-tools",
    async run(ctx) {
      const deck = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      const evidence = join(ctx.evidence, "show-tools");
      mkdirSync(evidence, { recursive: true });
      // The bar's 「다음」: the show screen has no other.
      const END = { role: "AXButton", name: "다음" };
      await using(await start(ctx, { args: [deck] }), async (app) => {
        await settle(1500);
        const opened = (await app.window()).frame;
        // The pointer rests on the slide area before the show, so the show's own pointer place
        // is no move.
        const middle = [opened[0] + opened[2] / 2, opened[1] + opened[3] / 2];
        await app.pointer(middle[0], middle[1], false, "the pointer to the window's middle");
        await settle(500);
        await app.key(KEY_CODES.Enter, ["cmd", "shift"], "「처음부터」");
        await app.waitFor(END, "the show tools at the show's start", 3000);
        const w = await app.until("the show on the whole screen", async () => {
          const now = await app.window();
          return now.ok && now.frame[2] > 1600 ? now : null;
        });
        const number = mainNumber(w.windows);
        check(number, "the show's window has no window number");
        // The window's number is read again for each capture.
        const shot = async (name) => {
          const now = await app.window();
          check(now.ok && now.frame[2] > 1600, `the show left the whole screen before the capture ${name}`);
          const file = join(evidence, `${name}.png`);
          await grabAgain(ctx, app, mainNumber(now.windows) ?? number, file);
          toSrgb(file);
          return readPng(file);
        };
        const centre = [w.frame[0] + w.frame[2] / 2, w.frame[1] + w.frame[3] / 2];
        const started = Date.now();
        await app.waitGone(END, "the show tools hidden once the pointer rested", 6000);
        ctx.rec.notes.push(`tools hidden ${Date.now() - started} ms after the show covered the screen`);
        const rested = await shot("rested");
        // A click where the pointer stands steps the show and leaves the bar hidden.
        // The show's first pointer place on its screen is where the pointer stood, no move;
        // the move after it is.
        await app.pointer(centre[0] - 4, centre[1], false, "the pointer onto the show");
        await app.pointer(centre[0], centre[1], false, "the pointer to the show's middle");
        await app.waitFor(END, "the show tools after the pointer moved", 2000);
        await app.waitGone(END, "the show tools hidden again", 6000);
        await app.pointer(centre[0], centre[1], true, "a click on the slide");
        await settle(1500);
        check(!(await app.find(END)), "a click showed the show tools");
        const clicked = await shot("clicked");
        const slide = fitted([w.frame[2], w.frame[3]], [16, 9]);
        const scale = rested.width / w.frame[2];
        const stepped = difference(cells(rested, scale, slide, CELL), cells(clicked, scale, slide, CELL));
        check(stepped.mean > 1, "the click did not step the show");
        // A pointer move shows the bar.
        await app.pointer(centre[0] + 40, centre[1] + 20, false, "a pointer move");
        const button = await app.waitFor(END, "the show tools after a pointer move", 2000);
        // Over the bar it stays past the idle time.
        await app.pointer(button.frame[0] + button.frame[2] / 2, button.frame[1] + button.frame[3] / 2, false, "the pointer onto the bar");
        await sleep(5000);
        check(await app.find(END), "the show tools hid under the pointer");
        await shot("hovered");
        // Off the bar, it hides once the pointer has rested.
        await app.pointer(centre[0], centre[1], false, "the pointer off the bar");
        const left = Date.now();
        await settle(2000);
        check(await app.find(END), "the show tools hid before the pointer rested 3 s");
        await app.waitGone(END, "the show tools hidden after the pointer left the bar", 4000);
        ctx.rec.notes.push(`tools hidden ${Date.now() - left} ms after the pointer left the bar`);
        await shot("left");
        await app.key(KEY_CODES.Escape, [], "Esc");
      });
    },
  },
  {
    // A slide show started the moment a presentation folder opens draws each slide it steps
    // to: 「처음부터」 is given again and again from the launch until the show takes the screen,
    // and each 「다음」 then changes the slide drawn. The builder's feature deck (many slides,
    // pictures, charts) and the small quarterly deck, each named on the command line; the
    // feature deck opened beside another presentation, in a second window; and the feature deck
    // opened from the start page's recent list.
    id: "desktop/show-after-open",
    async run(ctx) {
      const evidence = join(ctx.evidence, "show-after-open");
      mkdirSync(evidence, { recursive: true });
      const runs = [
        ["feature", [ctx.decks.featureFolder]],
        ["quarterly", [ctx.decks.quarterly]],
        ["second", [ctx.decks.quarterly, ctx.decks.featureFolder]],
        ["feature-quick", [ctx.decks.featureFolder]],
      ];
      for (const [name, sources] of runs) {
        const args = sources.map((source, i) => ctx.copy(source, `${name}-${i}`));
        // The show is the last window's: the second window of the pair holds the feature deck.
        const shown = args[args.length - 1];
        await using(await start(ctx, { args, size: null }), (app) => showAndStep(ctx, app, name, evidence, shown));
      }
      const home = ctx.folder("home-show-after-open");
      const recent = ctx.copy(ctx.decks.featureFolder, "recent-feature");
      const data = join(home, "Library", "Application Support", "TypeSlides");
      mkdirSync(data, { recursive: true });
      const entry = { path: recent, kind: "folder", opened: Math.floor(Date.now() / 1000) };
      writeFileSync(join(data, "recent.json"), JSON.stringify({ schema: 1, entries: [entry] }));
      // The window kept maximized, as the zoom button leaves it.
      const place = { x: 420, y: 180, width: 1100, height: 760, maximized: true };
      writeFileSync(join(data, "viewer-window.json"), JSON.stringify({ schema: 1, places: [place] }));
      await using(await start(ctx, { home, size: null }), async (app) => {
        await app.press({ role: "AXButton", name: "recent-feature" }, 0, "the recent row");
        await showAndStep(ctx, app, "recent", evidence, recent);
      });
    },
  },
  {
    // A slide show of slides slow to draw, each coming in by a slow fade: each 「다음」 changes
    // the slide drawn, and the window keeps answering while the fade waits for its slides and
    // plays.
    id: "desktop/show-transition-heavy",
    async run(ctx) {
      const evidence = join(ctx.evidence, "show-transition-heavy");
      mkdirSync(evidence, { recursive: true });
      const deck = glowingFadeDeck(ctx, "glowing-fade", 3);
      await using(await start(ctx, { args: [deck], size: null }), async (app) => {
        await settle(1500);
        await app.until("the show on the whole screen", async () => {
          await app.key(KEY_CODES.Enter, ["cmd", "shift"]);
          const w = await app.window();
          return w.ok && w.frame[2] > 1600;
        }, 60000);
        await settle(1500);
        const whole = (shot) => cells(shot.image, shot.scale, [0, 0, shot.frame[2], shot.frame[3]], CELL);
        // The picture a press is held to is one the window stands at: the show tools bar the
        // show starts with hides on its own a few seconds in, which would read as the slide
        // changing.
        const standing = async (name) => {
          let last = await app.capture(join(evidence, `${name}.png`));
          for (let k = 0; k < 20; k++) {
            await settle(500);
            const next = await app.capture(join(evidence, `${name}.png`));
            if (difference(whole(next), whole(last)).share === 0) return next;
            last = next;
          }
          throw new Error(`${name}: the window never stood still`);
        };
        let before = await standing("glowing-0");
        let slowest = 0;
        let slowestTree = 0;
        for (let n = 1; n <= 3; n++) {
          await app.key(KEY_CODES.Space, [], "「다음」");
          const pressed = Date.now();
          let after;
          let again = false;
          // The window answers throughout: each question to it is timed.
          await app.until(`the slide drawn after 「다음」 ${n}`, async () => {
            // A key the window did not read (one failed at the S4 gate with the slide still the
            // one before after 20 s at a load of 21 %, the two before it changed in 2.6 and 2.8 s) is
            // pressed again by a person once the show has stood 10 s on the slide: the window
            // names the slide it shows, so a press that only came late is not given twice.
            if (!again && Date.now() - pressed > 10000) {
              const shown = await app.find({ role: "AXImage", name: ctx.t("viewer-slides-shown", { number: n }) });
              if (shown) {
                again = true;
                ctx.rec.notes.push(`「다음」 ${n}: the show still stood on slide ${n} after 10 s; pressed again`);
                await app.key(KEY_CODES.Space, [], "「다음」 again");
              }
            }
            const asked = Date.now();
            const w = await app.window();
            slowest = Math.max(slowest, Date.now() - asked);
            check(w.ok, "the window answers during the fade");
            // The whole tree too, as a screen reader reads it while the show moves: it names the
            // slide the show stands on or the one it goes to.
            const read = Date.now();
            const tree = await app.tree();
            slowestTree = Math.max(slowestTree, Date.now() - read);
            const names = [ctx.t("viewer-slides-shown", { number: n }), ctx.t("viewer-slides-shown", { number: n + 1 })];
            const named = (node) => (node.role === "AXImage" && names.includes(node.title ?? node.description)) || (node.children ?? []).some(named);
            check((tree.roots ?? []).some(named), "the tree read during the fade names the slide shown");
            after = await app.capture(join(evidence, `glowing-${n}.png`));
            return difference(whole(after), whole(before)).share > 0;
            // Each question and capture takes seconds on a loaded machine, and the first changed
            // picture came 3 to 5 s after the press at a load of 85 to 105 %.
          }, 60000);
          ctx.rec.notes.push(`「다음」 ${n}: changed ${Date.now() - pressed} ms after the press`);
          // The slide drawn ahead stands once the fade ends.
          await settle(2500);
          before = await standing(`glowing-${n}-rest`);
        }
        ctx.rec.notes.push(`the slowest answer of the window during the fades: ${slowest} ms`);
        ctx.rec.notes.push(`the slowest read of the whole tree during the fades: ${slowestTree} ms`);
        check(slowest < ANSWER_BOUND, `the window took ${slowest} ms to answer during a fade`);
        check(slowestTree < ANSWER_BOUND, `the window took ${slowestTree} ms to answer its whole tree during a fade`);
        await app.key(KEY_CODES.Escape, [], "Esc");
      });
    },
  },
];
