// Checks the accessibility driver's input guard: for an app that is not in front, no pointer,
// click, button, drag, path or scroll event leaves the driver, and the request fails saying why;
// a gesture refused after its press posts only the release of that press.
// The driver runs in its dry mode (SLIDEGLANCE_E2E_DRY), which never posts: an event the guard
// let through would only be written as a "would post" line, so the test cannot reach the screen.
// Run with `node --test testing/e2e/desktop/input-guard.test.mjs` (it compiles the driver).
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));

/// Answers each request of `requests` from the dry driver over the process `pid` (with `env`
/// added), and the lines it wrote to standard error.
async function ask(pid, requests, env = {}) {
  const dir = mkdtempSync(join(tmpdir(), "sg-input-guard-"));
  try {
    const binary = join(dir, "ax-driver");
    execFileSync("swiftc", ["-O", join(HERE, "ax-driver.swift"), "-o", binary]);
    const child = spawn(binary, [String(pid)], {
      env: { ...process.env, SLIDEGLANCE_E2E_DRY: "1", ...env },
      stdio: ["pipe", "pipe", "pipe"],
    });
    let out = "";
    let err = "";
    child.stdout.on("data", (d) => (out += d));
    child.stderr.on("data", (d) => (err += d));
    child.stdin.end(requests.map((r) => `${JSON.stringify(r)}\n`).join(""));
    await new Promise((done) => child.on("close", done));
    return { answers: out.trim().split("\n").map((l) => JSON.parse(l)), stderr: err };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

test("no session event is posted for an app that is not in front", async () => {
  // A process that has no window and is never in front stands for an app that lost its window
  // or the front.
  const absent = spawn("/bin/sleep", ["60"]);
  try {
    const requests = [
      { op: "pointer", x: 400, y: 300, click: true },
      { op: "pointer", x: 400, y: 300, click: false },
      { op: "clicks", x: 400, y: 300, count: 2 },
      { op: "button", x: 400, y: 300, down: true },
      { op: "drag", x: 400, y: 300, x2: 500, y2: 400 },
      { op: "path", points: [[400, 300], [450, 350]] },
      { op: "scroll", x: 400, y: 300, events: [{ unit: "line", dy: -1 }] },
    ];
    const { answers, stderr } = await ask(absent.pid, requests);
    assert.equal(answers.length, requests.length);
    for (const [i, a] of answers.entries()) {
      assert.equal(a.ok, false, `${requests[i].op} was answered ok`);
      assert.match(a.error ?? "", /not the app under test/, `${requests[i].op}: ${a.error}`);
    }
    assert.doesNotMatch(stderr, /would post/, stderr);
  } finally {
    absent.kill();
  }
});

test("a drag refused after its press lets the button go at the last point and posts nothing else", async () => {
  const absent = spawn("/bin/sleep", ["60"]);
  try {
    // Three checks pass (the gesture, its move, its press); the first drag event is refused.
    const { answers, stderr } = await ask(
      absent.pid,
      [{ op: "drag", x: 400, y: 300, x2: 500, y2: 400, steps: 4 }],
      { SLIDEGLANCE_E2E_DRY_FRONT: "3" },
    );
    assert.equal(answers[0].ok, false);
    assert.match(answers[0].error ?? "", /lost the front/);
    const posted = stderr.trim().split("\n").map((l) => l.replace(/ at .*/, ""));
    assert.deepEqual(posted, ["would post drag move", "would post drag down", "would post release after a refusal"]);
    assert.match(stderr, /release after a refusal at 400(\.0)?,300/);
  } finally {
    absent.kill();
  }
});
