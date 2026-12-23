// The pool of lib/pool.mjs: results in the items' order whatever finishes first, the items that
// must run alone after the others and never beside one, a worker that ends under an item
// replaced, and a shared file name left as a run of one worker leaves it.

import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { pathToFileURL } from "node:url";

import { moveFiles, rewritePaths, runPool, schedule, workerCount } from "./pool.mjs";

const RUNNER = `
import { appendFileSync } from "node:fs";
let trace;
export async function open(data) {
  trace = data.trace;
  return {
    async run(item) {
      appendFileSync(trace, "start " + item.name + "\\n");
      await new Promise((done) => setTimeout(done, item.ms));
      if (item.ends) process.exit(3);
      appendFileSync(trace, "end " + item.name + "\\n");
      console.log("ran " + item.name);
      return { name: item.name };
    },
    async close() {},
  };
}
`;

async function run(items, workers) {
  const dir = mkdtempSync(join(tmpdir(), "pool-test-"));
  try {
    const module = join(dir, "runner.mjs");
    writeFileSync(module, RUNNER);
    const trace = join(dir, "trace");
    const results = [];
    await runPool({
      module: pathToFileURL(module),
      data: { trace },
      items,
      workers,
      onResult: (index, result, log) => results.push({ index, result, log }),
    });
    return { results, trace: readFileSync(trace, "utf8").trim().split("\n") };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

test("results come in the items' order, whatever finishes first", async () => {
  const items = [
    { name: "a", ms: 400 },
    { name: "b", ms: 10 },
    { name: "c", ms: 10 },
    { name: "d", ms: 10 },
  ];
  const { results } = await run(items, 2);
  assert.deepEqual(
    results.map((r) => [r.index, r.result.name, r.log]),
    items.map((s, i) => [i, s.name, `ran ${s.name}`]),
  );
});

test("an item that runs alone runs after the others, with nothing beside it", async () => {
  const items = [
    { name: "alone", ms: 50, alone: "a reason" },
    { name: "a", ms: 100 },
    { name: "b", ms: 100 },
  ];
  const { results, trace } = await run(items, 2);
  assert.deepEqual(trace.slice(-2), ["start alone", "end alone"]);
  assert.deepEqual(
    results.map((r) => r.index),
    [0, 1, 2],
  );
});

test("a worker that ends under an item is replaced and the rest run", async () => {
  const items = [
    { name: "a", ms: 10 },
    { name: "ends", ms: 10, ends: true },
    { name: "b", ms: 10 },
    { name: "c", ms: 10 },
  ];
  const { results } = await run(items, 1);
  assert.match(results[1].result.crashed, /exit 3/);
  assert.deepEqual(
    results.filter((r) => r.index !== 1).map((r) => r.result.name),
    ["a", "b", "c"],
  );
});

test("one worker runs the items in their own order", () => {
  const items = [{ name: "a", alone: "x" }, { name: "b" }];
  assert.deepEqual(
    schedule(items, 1).together.map((e) => e.index),
    [0, 1],
  );
});

test("the worker count is held by the cores and by the memory", () => {
  assert.equal(workerCount(undefined, { cores: 16, available: 100000, perWorker: 1000 }), 4);
  assert.equal(workerCount(undefined, { cores: 16, available: 2500, perWorker: 1000 }), 2);
  assert.equal(workerCount(undefined, { cores: 2, available: 100, perWorker: 1000 }), 1);
  assert.equal(workerCount("3"), 3);
  assert.throws(() => workerCount("0"));
});

test("a file two items write ends as the later item left it", () => {
  const dir = mkdtempSync(join(tmpdir(), "pool-files-"));
  try {
    for (const [item, text] of [["0", "first"], ["1", "second"]]) {
      mkdirSync(join(dir, item, "sub"), { recursive: true });
      writeFileSync(join(dir, item, "sub", "shot.png"), text);
    }
    moveFiles(join(dir, "0"), join(dir, "out"));
    moveFiles(join(dir, "1"), join(dir, "out"));
    assert.equal(readFileSync(join(dir, "out", "sub", "shot.png"), "utf8"), "second");
    assert.deepEqual(rewritePaths({ error: "see /w/0/x.png", n: [1, "/w/0/y"] }, [["/w/0", "/out"]]), { error: "see /out/x.png", n: [1, "/out/y"] });
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
