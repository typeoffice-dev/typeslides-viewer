// The viewer's end-to-end lane: the feature list checks, then the desktop scenarios (the
// release binary through the macOS accessibility tree) and the web scenarios (the page in
// headless Chrome through Playwright), each timed. See README.md.
//
//   node run.mjs --binary <release slideglance-viewer> --dist <web page folder>
//                --fonts <app font set> --mockup <ui-mockup.html> [--mockup ...]
//                [--plan <plan.md>] [--out <dir>] [--take-focus]
//                [--only features|desktop|web] [--scenario <id prefix>[,<id prefix>...]] [--write-frames]

import { execFileSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { cpus, loadavg } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";
import { EXAMPLE_WORDS, LATER_SECTIONS, setSystemDark, systemDark } from "./desktop/helpers.mjs";
import { desktopLane } from "./desktop/lane.mjs";
import { desktopScenarios } from "./desktop/scenarios.mjs";
import { compareBlocks } from "./lib/compare.mjs";
import { compareTexts } from "./lib/layout.mjs";
import { mockupFrames, planTasks } from "./lib/features.mjs";
import { Mockup } from "./lib/mockup.mjs";
import { readStrings, text } from "./lib/strings.mjs";
import { normalViewScenarios } from "./web/normal-view.mjs";
import { webScenarios } from "./web/scenarios.mjs";
import { touchScenarios } from "./web/touch.mjs";
import { touchDrawScenarios } from "./web/touch-draw.mjs";
import { showFrameScenarios } from "./web/show-frames.mjs";
import { selectScenarios as webSelectScenarios } from "./web/select.mjs";
import { hidingScenarios as webHidingScenarios } from "./web/hiding.mjs";
import { imeHangulScenarios } from "./web/ime-hangul.mjs";
import { failedSlideScenarios } from "./web/failed-slide.mjs";
import { waitingSlideScenarios } from "./web/waiting-slide.mjs";
import { lineWipeScenarios } from "./web/line-wipe.mjs";
import { skippedElementScenarios } from "./web/skipped-element.mjs";
import { fontsKeptScenarios } from "./web/fonts-kept.mjs";
import { logConsoleScenarios } from "./web/log-console.mjs";
import { drawWebScenarios } from "./web/draw.mjs";
import { inkWebScenarios } from "./web/ink.mjs";
import { pptxExportScenarios } from "./web/pptx-export.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(HERE, "../..");

function options(argv) {
  const out = { mockup: [] };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (!a.startsWith("--")) continue;
    const name = a.slice(2);
    if (name === "write-frames") {
      out.writeFrames = true;
    } else if (name === "take-focus") {
      out.takeFocus = true;
    } else if (name === "mockup") {
      out.mockup.push(resolve(argv[++i]));
    } else {
      out[name] = argv[++i];
    }
  }
  return out;
}

const opts = options(process.argv.slice(2));
const CHROME = opts.chrome ?? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const out = resolve(opts.out ?? join(ROOT, "target", "e2e"));
const results = [];
let failed = 0;
/// Each mockup frame a scenario held its capture to, with its result.
const frames = [];
let failedFrames = 0;
/// The desktop lane's apps, stopped however the lane ends (Playwright stops its browser on
/// these signals itself).
const live = { lane: null, dark: null };
for (const signal of ["SIGINT", "SIGTERM", "SIGHUP"]) {
  process.on(signal, () => {
    live.lane?.close();
    try {
      if (live.dark !== null) setSystemDark(live.dark);
    } catch (e) {
      console.log(`⚠ the system appearance could not be put back; set it by hand: ${e.message.split("\n")[0]}`);
    }
    process.exit(1);
  });
}

/// The mockup frames' example presentation made from a copy of the quarterly deck in `dir`:
/// five slides in one section 「실적」, the fourth hidden, the third (its notes and its comment)
/// the one the frames show (FRAME_SLIDE in desktop/helpers.mjs). Only the copy's deck.tsx and the
/// hidden slide's file are rewritten; the slides themselves are the quarterly deck's.
function frameDeck(quarterly, dir) {
  cpSync(quarterly, dir, { recursive: true });
  writeFileSync(
    join(dir, "deck.tsx"),
    `import { Presentation, Section } from "@slideglance/components";
import { CorporateMaster } from "./masters/corporate";
import Cover from "./slides/cover";
import Summary from "./slides/summary";
import Results from "./slides/results";
import Charts from "./slides/charts";
import Plan from "./slides/plan";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <CorporateMaster />
    <Section name="실적">
      <Cover />
      <Summary />
      <Results />
      <Charts />
      <Plan />
    </Section>
  </Presentation>
);
`,
  );
  const charts = join(dir, "slides", "charts.tsx");
  const source = readFileSync(charts, "utf8");
  const hidden = source.replace('<Slide layout="title-content" key="charts">', '<Slide layout="title-content" key="charts" show={false}>');
  if (hidden === source) throw new Error("the quarterly deck's charts slide changed: the frame deck cannot hide it");
  writeFileSync(charts, hidden);
  return dir;
}

/// The decks the scenarios use: the builder's feature deck (folder and PPTX) and the
/// quarterly deck, found through the builder checkout this workspace builds against.
function builderRoot() {
  if (opts.builder) return resolve(opts.builder);
  const metadata = JSON.parse(
    execFileSync(process.env.CARGO ?? "cargo", ["metadata", "--format-version", "1", "--offline"], {
      cwd: ROOT,
      encoding: "utf8",
      maxBuffer: 1 << 28,
    }),
  );
  const model = metadata.packages.find((p) => p.name === "slideglance-model");
  return resolve(dirname(model.manifest_path), "../..");
}

/// The builder's CLI the playback scenario renders with: SLIDEGLANCE_SG, else a build in the
/// builder checkout's target folder.
function findSg(builder) {
  const named = process.env.SLIDEGLANCE_SG;
  if (named) {
    if (!existsSync(named)) throw new Error(`SLIDEGLANCE_SG names ${named}, which does not exist`);
    return resolve(named);
  }
  const target = join(builder, "target");
  const found = ["release", "debug"].map((p) => join(target, p, "sg")).find((p) => existsSync(p));
  if (!found) return null;
  // A build older than the checkout's last commit that can change it draws what an earlier
  // builder drew, and its frames are then the wrong reference for the app the lane runs: it is
  // refused. A commit of documents only (docs/, Markdown files, .plans/) changes no build: cargo
  // finds the CLI fresh and leaves it as it was.
  const committed = Number(
    execFileSync("git", ["-C", builder, "log", "-1", "--format=%ct", "--", ".", ":(exclude)docs", ":(exclude)*.md", ":(exclude).plans"], { encoding: "utf8" }).trim(),
  );
  if (statSync(found).mtimeMs / 1000 < committed) {
    throw new Error(`${found} is older than ${builder}'s last commit that changes a build: run \`cargo build --release -p slideglance-cli\` there or set SLIDEGLANCE_SG`);
  }
  return found;
}

/// How long one desktop scenario may take before the lane ends it (`--scenario-timeout`, ms).
const SCENARIO_TIMEOUT_MS = Number(opts["scenario-timeout"] ?? 600000);
/// The viewers of earlier runs found at the start, with their pids and command lines.
const strayed = [];

/// Runs the desktop scenario `s` and, however it ends (passed, failed or out of time), ends every
/// viewer it left running: a scenario starts none that outlives it.
async function desktopScenario(shared, lane, s) {
  const scoped = lane.scope();
  await scenario(s.id, async (rec) => {
    let timer;
    const timeout = new Promise((_, reject) => {
      timer = setTimeout(() => {
        scoped.aborted = true;
        reject(new Error(`the scenario ran past ${SCENARIO_TIMEOUT_MS} ms and was ended`));
      }, SCENARIO_TIMEOUT_MS);
    });
    try {
      const running = s.run({ ...shared, lane: scoped, rec });
      // A scenario that is ended while it still waits fails later, on its own: that is not news.
      running.catch(() => {});
      await Promise.race([running, timeout]);
    } finally {
      clearTimeout(timer);
      scoped.aborted = true;
      // What the scenario opened outside the viewer (a player's documents) is closed too.
      try {
        await s.cleanup?.();
      } catch (e) {
        rec.notes.push(`the scenario's cleanup failed: ${e.message.split("\n")[0]}`);
      }
      const left = await lane.sweep();
      for (const { pid, command } of left) {
        rec.notes.push(`left running, ended by the lane: pid ${pid}: ${command}`);
        console.log(`⚠ ${s.id} left a viewer running, ended: pid ${pid}: ${command}`);
      }
    }
  });
}

async function scenario(id, fn) {
  if (opts.scenario && !opts.scenario.split(",").some((p) => id.startsWith(p))) return;
  const started = Date.now();
  const load = Math.round((loadavg()[0] / cpus().length) * 100);
  const record = { id, load_percent: load, notes: [] };
  try {
    await fn(record);
    record.result = "pass";
  } catch (e) {
    record.result = "fail";
    record.error = e?.stack ?? String(e);
    failed++;
  }
  record.ms = Date.now() - started;
  results.push(record);
  const mark = record.result === "pass" ? "✔" : "✖";
  console.log(`${mark} ${id} ${record.ms} ms${record.error ? `\n    ${record.error.split("\n")[0]}` : ""}`);
}

/// The feature list's lane checks: the mockup frames the committed list holds, the scenarios
/// coverage.json names against the ones the lane carries, and every waiting task unticked.
async function features(browser, implemented) {
  await scenario("features/mockup-frames", async (rec) => {
    if (opts.mockup.length === 0) throw new Error("--mockup names no mockup page");
    const frames = await mockupFrames(browser, opts.mockup);
    const file = join(HERE, "mockup-frames.json");
    const written = `${JSON.stringify({ pages: opts.mockup.length, frames }, null, 2)}\n`;
    if (opts.writeFrames) writeFileSync(file, written);
    const committed = JSON.parse(readFileSync(file, "utf8")).frames;
    const missing = frames.filter((f) => !committed.includes(f));
    const gone = committed.filter((f) => !frames.includes(f));
    rec.notes.push(`${frames.length} frames`);
    if (missing.length || gone.length) {
      throw new Error(
        `mockup-frames.json differs from the mockup (--write-frames writes it): new ${JSON.stringify(missing)}, gone ${JSON.stringify(gone)}`,
      );
    }
  });
  await scenario("features/scenarios", async () => {
    const coverage = JSON.parse(readFileSync(join(HERE, "coverage.json"), "utf8"));
    const declared = Object.keys(coverage.scenarios);
    const absent = declared.filter((id) => !implemented.includes(id));
    const undeclared = implemented.filter((id) => !declared.includes(id));
    if (absent.length || undeclared.length) {
      throw new Error(
        `coverage.json names scenarios the lane lacks ${JSON.stringify(absent)}; the lane runs scenarios coverage.json lacks ${JSON.stringify(undeclared)}`,
      );
    }
  });
  await scenario("features/waiting-tasks", async (rec) => {
    if (!opts.plan) throw new Error("--plan names no plan.md");
    const tasks = planTasks(opts.plan);
    const coverage = JSON.parse(readFileSync(join(HERE, "coverage.json"), "utf8"));
    const wrong = [];
    for (const [item, task] of Object.entries(coverage.waiting)) {
      if (!tasks.has(task)) wrong.push(`${item}: ${task} is not a task of the plan`);
      else if (tasks.get(task)) wrong.push(`${item}: ${task} is ticked, so the item needs a scenario`);
    }
    const byTask = {};
    for (const task of Object.values(coverage.waiting)) byTask[task] = (byTask[task] ?? 0) + 1;
    rec.notes.push(`waiting by task ${JSON.stringify(byTask)}`);
    if (wrong.length) throw new Error(wrong.join("\n"));
  });
}

async function main() {
  mkdirSync(out, { recursive: true });
  const browser = await chromium.launch({
    executablePath: CHROME,
    headless: true,
    // A camera that draws a test pattern without asking, for the cameo, and media that plays
    // without a gesture, as the show's own press is.
    args: ["--use-fake-device-for-media-stream", "--use-fake-ui-for-media-stream", "--autoplay-policy=no-user-gesture-required"],
  });
  const builder = builderRoot();
  const scratch = join(out, "scratch");
  rmSync(scratch, { recursive: true, force: true });
  mkdirSync(scratch, { recursive: true });
  const ko = readStrings(ROOT, "ko");
  const en = readStrings(ROOT, "en");
  const mockup = new Mockup(browser, opts.mockup);
  const decks = {
    quarterly: join(builder, "testing", "decks", "quarterly"),
    featureFolder: join(builder, "testing", "feature-deck", "deck"),
    featurePptx: join(builder, "testing", "feature-deck", "feature-deck.pptx"),
    // A face the builder's tests use, which a scenario marks as not embeddable.
    restrictedFont: join(builder, "testing", "fixtures", "fonts", "DejaVuSans.ttf"),
  };
  for (const [name, path] of Object.entries(decks)) {
    if (!existsSync(path)) throw new Error(`deck ${name} is missing at ${path}`);
  }
  decks.frame = frameDeck(decks.quarterly, join(scratch, "frame-deck"));
  const commands = JSON.parse(readFileSync(join(HERE, "commands.json"), "utf8"));
  let made = 0;
  const shared = {
    ko,
    en,
    t: (id, args) => text(ko, id, args),
    commands,
    mockup,
    browser,
    decks,
    /// The builder's CLI, or the reason there is none.
    sg: findSg(builder),
    sgMissing: `no build of the builder's CLI: run \`cargo build --release -p slideglance-cli\` in ${builder} or set SLIDEGLANCE_SG to an sg binary`,
    /// A new empty folder of this lane's scratch.
    folder(name) {
      const dir = join(scratch, `${String(++made).padStart(3, "0")}-${name}`);
      mkdirSync(dir, { recursive: true });
      return dir;
    },
    /// A copy of a deck in a new scratch folder, under the name `as`; inside a folder named
    /// `parent` there when one is given (the folder a frame names, as 「문서」).
    copy(source, as, parent) {
      const dir = parent ? join(shared.folder(parent), parent) : shared.folder(as);
      const target = join(dir, as);
      cpSync(source, target, { recursive: true });
      return target;
    },
    evidence: join(out, "evidence"),
    /// Where the desktop lane found what the web page draws in the same place (the page has
    /// no tree to find it in).
    layout: {},
    viewerRoot: ROOT,
    /// The example that writes a copy of a PPTX encrypted with a password
    /// (crates/slideglance-viewer/examples/encrypt_pptx.rs), built beside the release binary.
    encryptPptx: opts.binary ? join(dirname(resolve(opts.binary)), "examples", "encrypt_pptx") : null,
    /// Holds a capture to mockup frame `frame` two ways. The words: every text the frame
    /// draws inside `regions` (less `mask` and `ignore`) is published by the app within 24
    /// points of where the frame puts it (lib/layout.mjs; the web page publishes no texts, so
    /// its captures are held by their pixels alone). The pixels: blocks of 4 points by their
    /// mean colour, the share that differs under `tolerance` (lib/compare.mjs). A whole window
    /// holds 3% (1.7% measured on the start page against its own frame, 4.8% against the
    /// nearest other frame); bars and dialogs alone, denser in text, hold 4% (2.2% measured on
    /// the start page's bars).
    ///
    /// `fit` = [x, y, width] holds a frame drawn on a slide (a show frame, 2560 x 1440 points) to
    /// the slide the capture shows at that place and width, in the capture's points: the frame is
    /// drawn at the capture's scale of it, and `regions`, `mask` and `ignore` rectangles stay in
    /// the frame's own points. `drawnWidth` is the width in CSS pixels the mockup page draws a frame
    /// of `size` at when that is not `size` itself (the show frames: 1600 for 2560).
    async compare(rec, shot, frame, { size = [1600, 1000], mask, regions, shift, tolerance, reason, ignore, part, fit, drawnWidth, cell = 4 }) {
      if (tolerance === undefined) {
        tolerance = regions ? 0.04 : 0.03;
      }
      const slug = frame.replace(/[^\p{L}\p{N}]+/gu, "-");
      // A show frame is a 2560 point screen the mockup page draws 1600 CSS pixels wide
      // (`drawnWidth`); `k` is the capture's points per frame point.
      const drawn = size[0] / (drawnWidth ?? size[0]);
      let k = 1;
      let texts = shot.texts;
      let textsOf = async (name) => (await mockup.texts(name)).map((t) => ({ ...t, rect: t.rect.map((v) => v * drawn) }));
      if (fit) {
        k = fit[2] / size[0];
        const rects = (list) => list?.map(([x, y, w, h]) => [x * k, y * k, w * k, h * k]);
        regions = rects(regions);
        mask = rects(mask);
        shift = [fit[0], fit[1]];
        size = [size[0] * k, size[1] * k];
        texts = shot.texts?.map((t) => ({ ...t, rect: [t.rect[0] - fit[0], t.rect[1] - fit[1], t.rect[2], t.rect[3]] }));
        textsOf = async (name) =>
          (await mockup.texts(name)).map((t) => ({ ...t, rect: t.rect.map((v) => v * k * drawn) }));
      }
      const reference = await mockup.draw(frame, shot.scale * k * drawn, join(shared.evidence, `${slug}.mockup.png`), part);
      const r = compareBlocks(shot.image, shot.scale, reference, shot.scale, {
        size,
        cell,
        channel: 24,
        mask,
        regions,
        shift,
        diff: join(shared.evidence, `${slug}.diff.png`),
      });
      const problems = [];
      if (texts) {
        // Left out of every frame: its example values and the settings sections later tasks
        // add (desktop/helpers.mjs).
        const always = [...EXAMPLE_WORDS, ...LATER_SECTIONS];
        const words = compareTexts(await textsOf(frame), texts, {
          regions,
          mask,
          ignore: [...always, ...(ignore ?? [])],
        });
        rec.notes.push(`「${frame}」 words: ${words.considered - words.missing.length - words.moved.length}/${words.considered} in place`);
        if (words.missing.length) problems.push(`the app does not show ${JSON.stringify(words.missing)}`);
        // What the app published, beside the capture, to read a missing or moved text against.
        if (words.missing.length || words.moved.length) {
          writeFileSync(join(shared.evidence, `${slug}.texts.json`), JSON.stringify(texts, null, 1));
        }
        if (words.moved.length) problems.push(`the app puts elsewhere ${JSON.stringify(words.moved)}`);
        if (words.spacing.length) problems.push(`lines stand apart otherwise ${JSON.stringify(words.spacing)}`);
      }
      rec.notes.push(`「${frame}」 pixels: ${(r.share * 100).toFixed(2)}% of ${r.compared} blocks differ (tolerance ${tolerance * 100}%: ${reason})`);
      if (r.share > tolerance) {
        problems.push(`${(r.share * 100).toFixed(2)}% of its blocks differ, past ${tolerance * 100}%`);
      }
      // A frame held is a result of its own, beside the scenario's steps, so a screen that
      // works but does not draw as its frame is told apart from one that does not work.
      frames.push({
        id: `frame/${frame}`,
        scenario: rec.id,
        result: problems.length ? "fail" : "pass",
        error: problems.length ? `the capture differs from 「${frame}」: ${problems.join("; ")}` : undefined,
        notes: rec.notes.slice(-2),
      });
      if (problems.length) failedFrames++;
    },
  };
  mkdirSync(shared.evidence, { recursive: true });
  const desktop = desktopScenarios();
  const web = [...webScenarios(), ...normalViewScenarios(), ...webSelectScenarios, ...webHidingScenarios, ...imeHangulScenarios, ...failedSlideScenarios, ...waitingSlideScenarios, ...lineWipeScenarios, ...skippedElementScenarios, ...fontsKeptScenarios, ...logConsoleScenarios, ...inkWebScenarios, ...drawWebScenarios, ...pptxExportScenarios, ...touchScenarios, ...touchDrawScenarios, ...showFrameScenarios];
  const implemented = [...desktop, ...web].map((s) => s.id);
  try {
    if (!opts.only || opts.only === "features") await features(browser, implemented);
    if (!opts.only || opts.only === "desktop") {
      // A covered window draws nothing, so the desktop scenarios bring the viewer in front of
      // the person's windows and take the keyboard: only when asked to.
      if (!opts.takeFocus) {
        await scenario("desktop/take-focus", () => {
          throw new Error("the desktop lane brings the viewer to the front and takes the keyboard; run it with --take-focus when nobody is working at this screen");
        });
      } else {
        if (!opts.binary) throw new Error("--binary names no release binary");
        const lane = desktopLane({
          binary: resolve(opts.binary),
          scratch: join(scratch, "desktop"),
          fonts: resolve(opts.fonts),
        });
        live.lane = lane;
        // A viewer an earlier lane left running holds a window that the scenarios would find
        // beside their own: it is reported by pid and command line and ended.
        for (const { pid, command } of lane.strays()) {
          console.log(`⚠ a viewer of an earlier run was still running, ended: pid ${pid}: ${command}`);
          strayed.push({ pid, command });
        }
        await lane.sweep();
        const before = lane.screen();
        // The mockup frames are light: the system is held light while the lane runs (a scenario
        // that turns it dark puts it back) and the person's appearance is restored after.
        live.dark = systemDark();
        if (live.dark) setSystemDark(false);
        try {
          for (const s of desktop) await desktopScenario(shared, lane, s);
        } finally {
          lane.close();
          if (live.dark) {
            try {
              setSystemDark(true);
            } catch (e) {
              // The results are still written: the person is told to set the appearance by hand.
              console.log(`⚠ the system appearance could not be put back to dark; set it by hand: ${e.message.split("\n")[0]}`);
            }
          }
          live.dark = null;
          console.log(`ℹ the viewer held the keyboard for ${lane.bursts.length} launches`);
        }
        // The person's windows and displays stand where they stood before the lane.
        await scenario("desktop/screen-unchanged", () => {
          const after = lane.screen();
          const moved = [];
          // Each display as its frame and scale, whatever order the driver wrote the keys in.
          const displays = (list) => JSON.stringify(list.map((d) => [d.frame, d.scale]));
          if (displays(before.screens) !== displays(after.screens)) {
            moved.push(`the displays went from ${JSON.stringify(before.screens)} to ${JSON.stringify(after.screens)}`);
          }
          for (const w of before.windows) {
            const now = after.windows.find((x) => x.number === w.number);
            if (now && JSON.stringify(now.bounds) !== JSON.stringify(w.bounds)) {
              moved.push(`${w.owner}'s window ${w.number} moved from ${w.bounds} to ${now.bounds}`);
            }
          }
          if (moved.length) throw new Error(moved.join("; "));
        });
      }
    }
    if (!opts.only || opts.only === "web") {
      if (!opts.dist) throw new Error("--dist names no web page folder");
      for (const s of web) {
        await scenario(s.id, (rec) =>
          s.run({ ...shared, rec, dist: resolve(opts.dist), fonts: resolve(opts.fonts) }),
        );
      }
    }
  } finally {
    await browser.close();
  }
  // A frame that `testing/frames/exceptions.json` leaves to this lane (kind `e2e`) is held to the
  // mockup by a capture of the app in this run: a whole run (no `--only`, no `--scenario`) with a
  // frame it compared nowhere fails.
  if (!opts.only && !opts.scenario) {
    const exceptions = JSON.parse(readFileSync(join(ROOT, "testing", "frames", "exceptions.json"), "utf8")).exceptions;
    const compared = new Set(frames.map((f) => f.id.replace(/^frame\//, "")));
    for (const [name, why] of Object.entries(exceptions)) {
      if (why.kind === "e2e" && !compared.has(name)) {
        frames.push({
          id: `frame/${name}`,
          scenario: why.scenario,
          result: "fail",
          error: `「${name}」 is left to this lane (testing/frames/exceptions.json) and no scenario compared it`,
        });
        failedFrames++;
      }
    }
  }
  const total = results.reduce((a, r) => a + r.ms, 0);
  writeFileSync(join(out, "results.json"), `${JSON.stringify({ total_ms: total, results, frames }, null, 2)}\n`);
  for (const f of frames.filter((x) => x.result === "fail")) console.log(`✖ ${f.id} (${f.scenario})\n    ${f.error}`);
  console.log(
    `${results.length - failed}/${results.length} scenarios and ${frames.length - failedFrames}/${frames.length} frames passed in ${Math.round(total / 1000)} s; results in ${join(out, "results.json")}`,
  );
  process.exitCode = failed || failedFrames ? 1 : 0;
}

await main();
