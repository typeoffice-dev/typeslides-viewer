// The viewer's end-to-end lane: the feature list checks, then the desktop scenarios (the
// release binary through the macOS accessibility tree) and the web scenarios (the page in
// headless Chrome through Playwright), each timed. See README.md.
//
//   node run.mjs --binary <release typeslides-viewer> --dist <web page folder>
//                --fonts <app font set> --mockup <ui-mockup.html> [--mockup ...]
//                [--plan <plan.md>] [--out <dir>] [--take-focus]
//                [--only features|desktop|web] [--scenario <id prefix>[,<id prefix>...]] [--write-frames]

import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { desktopLane } from "./desktop/lane.mjs";
import { desktopScenarios } from "./desktop/scenarios.mjs";
import { builderRoot, launchBrowser, scenarioDecks, sharedContext, ROOT } from "./lib/context.mjs";
import { mockupFrames, planTasks } from "./lib/features.mjs";
import { moveFiles, runPool, workerCount } from "./lib/pool.mjs";
import { crashedRecord, recordLine, recordOf } from "./lib/record.mjs";
import { webList } from "./web/list.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));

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
const out = resolve(opts.out ?? join(ROOT, "target", "e2e"));
const results = [];
/// Each mockup frame a scenario held its capture to, with its result.
const frames = [];
/// The desktop lane's apps, stopped however the lane ends (Playwright stops its browser on
/// these signals itself).
const live = { lane: null };
for (const signal of ["SIGINT", "SIGTERM", "SIGHUP"]) {
  process.on(signal, () => {
    live.lane?.close();
    process.exit(1);
  });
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

/// Whether the run takes the scenario `id` (`--scenario`).
function selected(id) {
  return !opts.scenario || opts.scenario.split(",").some((p) => id.startsWith(p));
}

function report(record) {
  results.push(record);
  console.log(recordLine(record));
}

async function scenario(id, fn) {
  if (selected(id)) report(await recordOf(id, fn));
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

/// Runs the web scenarios through `--workers` worker processes (by the machine's cores and free
/// memory unless named); records, frames and evidence are those a run of one worker writes, in the
/// scenarios' order.
async function webScenariosSideBySide(web, shared, builder, decks, scratch) {
  const items = web.filter((s) => selected(s.id)).map((s) => ({ id: s.id, alone: s.alone }));
  if (!items.length) return;
  const workers = workerCount(opts.workers);
  const work = join(out, "workers");
  rmSync(work, { recursive: true, force: true });
  console.log(`ℹ ${items.length} web scenarios, ${workers} side by side`);
  await runPool({
    module: new URL("./web/worker.mjs", import.meta.url),
    data: {
      chrome: opts.chrome,
      builder,
      decks,
      scratch,
      work,
      evidence: shared.evidence,
      mockup: opts.mockup,
      binary: opts.binary,
      dist: resolve(opts.dist),
      fonts: resolve(opts.fonts),
      layout: shared.layout,
    },
    items,
    workers,
    onResult(index, result, log) {
      if (log) console.log(log);
      moveFiles(join(work, "items", String(index)), shared.evidence);
      if (result.crashed) return report(crashedRecord(items[index].id, result.crashed));
      report(result.record);
      frames.push(...result.frames);
    },
  });
  rmSync(work, { recursive: true, force: true });
}

async function main() {
  mkdirSync(out, { recursive: true });
  const browser = await launchBrowser(opts.chrome);
  const builder = builderRoot(opts.builder);
  const scratch = join(out, "scratch");
  rmSync(scratch, { recursive: true, force: true });
  mkdirSync(scratch, { recursive: true });
  const decks = scenarioDecks(builder, scratch);
  let made = 0;
  const shared = sharedContext({
    browser,
    builder,
    decks,
    scratch,
    evidence: join(out, "evidence"),
    frames,
    mockupFiles: opts.mockup,
    binary: opts.binary,
    prefix: () => String(++made).padStart(3, "0"),
  });
  mkdirSync(shared.evidence, { recursive: true });
  const desktop = desktopScenarios();
  const web = webList();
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
        try {
          for (const s of desktop) await desktopScenario(shared, lane, s);
        } finally {
          lane.close();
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
      await webScenariosSideBySide(web, shared, builder, decks, scratch);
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
      }
    }
  }
  const failed = results.filter((r) => r.result === "fail").length;
  const failedFrames = frames.filter((f) => f.result === "fail").length;
  const total = results.reduce((a, r) => a + r.ms, 0);
  writeFileSync(join(out, "results.json"), `${JSON.stringify({ total_ms: total, results, frames }, null, 2)}\n`);
  for (const f of frames.filter((x) => x.result === "fail")) console.log(`✖ ${f.id} (${f.scenario})\n    ${f.error}`);
  console.log(
    `${results.length - failed}/${results.length} scenarios and ${frames.length - failedFrames}/${frames.length} frames passed in ${Math.round(total / 1000)} s; results in ${join(out, "results.json")}`,
  );
  process.exitCode = failed || failedFrames ? 1 : 0;
}

await main();
