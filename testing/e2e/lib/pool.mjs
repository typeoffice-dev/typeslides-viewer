// Scenarios run side by side in worker processes, their results handed back in the scenarios'
// order. A worker is a process, not a thread or one more page of this one: the runners call
// tools synchronously (the text recogniser, the deck CLI), which would hold up every page of one
// event loop. Each worker loads the runner's module (`pool-child.mjs`), opens its own browser,
// server and folders there, and runs the items it is sent; a run of one worker is the same code
// running the items one after the other in their order.
//
// The runner module exports `open(data, slot)`, which resolves to
// `{ run(item, index) -> result, close() }`; `data` and `result` must be plain JSON values.

import { execFileSync, fork } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, rmSync, statSync } from "node:fs";
import { availableParallelism, freemem } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const CHILD = join(dirname(fileURLToPath(import.meta.url)), "pool-child.mjs");

/** The memory a worker (a headless Chrome drawing on the CPU and its runner) is counted for. */
export const WORKER_MIB = 1200;

/** The memory the machine can give new processes, in MiB: what the system could reclaim on top
 * of the free pages, which `os.freemem()` alone leaves out on macOS. */
export function availableMiB(platform = process.platform) {
  if (platform === "darwin") {
    const report = execFileSync("vm_stat", { encoding: "utf8" });
    const size = Number(report.match(/page size of (\d+)/)?.[1] ?? 4096);
    const pages = (name) => Number(report.match(new RegExp(`Pages ${name}:\\s+(\\d+)`))?.[1] ?? 0);
    return Math.floor(((pages("free") + pages("inactive") + pages("speculative") + pages("purgeable")) * size) / 2 ** 20);
  }
  if (platform === "linux") {
    const kib = readFileSync("/proc/meminfo", "utf8").match(/^MemAvailable:\s+(\d+)/m)?.[1];
    if (kib) return Math.floor(Number(kib) / 1024);
  }
  return Math.floor(freemem() / 2 ** 20);
}

/** How many workers a run takes: `requested` when given, else one per four cores (a page is
 * drawn on the CPU by several threads) and no more than the memory holds. */
export function workerCount(requested, { cores = availableParallelism(), available = availableMiB(), perWorker = WORKER_MIB } = {}) {
  if (requested !== undefined) {
    const n = Number(requested);
    if (!Number.isInteger(n) || n < 1) throw new Error(`--workers ${requested} is not a count of at least 1`);
    return n;
  }
  return Math.max(1, Math.min(Math.floor(cores / 4), Math.floor(available / perWorker)));
}

/** The order the items are handed out in: by their own order, the ones that must run alone
 * (`alone`) after the others. With one worker nothing moves. */
export function schedule(items, workers) {
  const all = items.map((item, index) => ({ item, index }));
  if (workers === 1) return { together: all, alone: [] };
  return { together: all.filter(({ item }) => !item.alone), alone: all.filter(({ item }) => item.alone) };
}

/** Runs `items` through `workers` processes of the runner module at `module`, each opened with
 * `data`. `onResult(index, result, log)` is called once an item, in the items' order, with what
 * it printed. An item whose worker ended under it gets `{ crashed: <reason> }` as its result and
 * a new worker takes the rest. `signal` (an AbortSignal) ends every worker. */
export async function runPool({ module, data, items, workers, onResult, signal }) {
  const done = new Array(items.length);
  let next = 0;
  const flush = () => {
    while (next < items.length && done[next]) {
      onResult(next, done[next].result, done[next].log);
      next++;
    }
  };
  const live = new Set();
  const stop = () => {
    for (const child of live) child.kill("SIGTERM");
  };
  const end = () => {
    for (const child of live) child.kill("SIGKILL");
  };
  process.on("exit", end);
  signal?.addEventListener("abort", stop);
  const url = module instanceof URL ? module.href : pathToFileURL(module).href;

  /** A worker process, opened and ready; `ask` sends it a message and resolves to its answer,
   * rejecting when the process ends first. */
  async function start(slot) {
    const child = fork(CHILD, [url], { stdio: ["ignore", "inherit", "inherit", "ipc"] });
    live.add(child);
    let pending = null;
    let ended = null;
    child.on("message", (m) => pending?.resolve(m));
    const gone = new Promise((resolve) => {
      child.on("exit", (code, sig) => {
        live.delete(child);
        ended = `the worker ended (${sig ?? `exit ${code}`})`;
        pending?.reject(new Error(ended));
        resolve();
      });
    });
    const ask = (message) =>
      new Promise((resolve, reject) => {
        if (ended) return reject(new Error(ended));
        pending = { resolve, reject };
        child.send(message);
      });
    const opened = await ask({ type: "open", data, slot });
    if (opened.type === "failed") throw new Error(`a worker did not open: ${opened.error}`);
    return {
      ask,
      async close() {
        if (!ended) {
          child.send({ type: "close" });
          await gone;
        }
      },
      get ended() {
        return ended;
      },
    };
  }

  /** Runs the queue's items on one worker, replacing it when it ends under an item. */
  async function drain(queue, slot) {
    let worker = null;
    try {
      while (queue.length && !signal?.aborted) {
        const { item, index } = queue.shift();
        worker ??= await start(slot);
        try {
          const answer = await worker.ask({ type: "run", item, index });
          done[index] = { result: answer.result, log: answer.log };
        } catch (e) {
          done[index] = { result: { crashed: e.message }, log: "" };
          if (!worker.ended) throw e;
          worker = null;
        }
        flush();
      }
    } finally {
      await worker?.close();
    }
  }

  try {
    const { together, alone } = schedule(items, workers);
    await Promise.all(Array.from({ length: Math.min(workers, together.length) }, (_, slot) => drain(together, slot)));
    await drain(alone, 0);
  } finally {
    stop();
    signal?.removeEventListener("abort", stop);
    process.removeListener("exit", end);
  }
}

/** Moves every file under `from` into `to`, one already there replaced: what a scenario of a
 * worker's folder leaves in the run's folder, applied in the scenarios' order, so a name two
 * scenarios write ends as it does when they run one after the other. */
export function moveFiles(from, to) {
  if (!existsSync(from)) return;
  mkdirSync(to, { recursive: true });
  for (const name of readdirSync(from)) {
    const source = join(from, name);
    const target = join(to, name);
    if (statSync(source).isDirectory()) {
      moveFiles(source, target);
      continue;
    }
    try {
      renameSync(source, target);
    } catch (e) {
      if (e.code !== "EXDEV") throw e;
      cpSync(source, target);
      rmSync(source);
    }
  }
}

/** `value` with every occurrence of each `[from, to]` pair's `from` in its strings replaced: a
 * result names the files of its worker's folder, which stand under the run's folder. */
export function rewritePaths(value, pairs) {
  if (typeof value === "string") return pairs.reduce((text, [from, to]) => text.replaceAll(from, to), value);
  if (Array.isArray(value)) return value.map((v) => rewritePaths(v, pairs));
  if (value && typeof value === "object") return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, rewritePaths(v, pairs)]));
  return value;
}
