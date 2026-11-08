// Checks `App.ensureFront` against a driver that answers as scripted: the viewer is brought
// forward again when another app holds the front, and a step fails by name when it does not
// come. Run with `node --test testing/e2e/desktop/front.test.mjs`.
import assert from "node:assert/strict";
import { test } from "node:test";

import { App, FRONT_RESTORE_MS } from "./app.mjs";

/// An App whose driver answers `front` from `fronts` in turn (the last one repeats) and records
/// the requests it was asked.
function app(fronts, { activates = true } = {}) {
  const a = Object.create(App.prototype);
  a.pid = 100;
  a.asked = [];
  let at = 0;
  let thief = true;
  a.driver = {
    async ask(request) {
      a.asked.push(request.op);
      if (request.op === "activate" && activates) thief = false;
      if (request.op === "front") {
        if (!thief) return { ok: true, pid: 100, name: "slideglance-viewer" };
        const now = fronts[Math.min(at++, fronts.length - 1)];
        return { ok: true, ...now };
      }
      return { ok: true };
    },
  };
  return a;
}

const viewer = { pid: 100, name: "slideglance-viewer" };
const other = { pid: 7, name: "Orca" };

test("the viewer in front is left alone", async () => {
  const a = app([viewer]);
  await a.ensureFront("a step");
  assert.deepEqual(a.asked, ["front"]);
});

test("another app in front is asked to give the front back before the step", async () => {
  const a = app([other]);
  await a.ensureFront("a step");
  assert.ok(a.asked.includes("activate"), "the viewer was not brought forward");
});

test("an app that keeps the front fails the step by its name", async () => {
  const a = app([other], { activates: false });
  await assert.rejects(a.ensureFront("a step"), /a step: Orca took the front from the viewer/);
}, { timeout: FRONT_RESTORE_MS + 5000 });

test("an app the scenario allowed is left in front", async () => {
  const a = app([{ pid: 9, name: "QuickTime Player" }]);
  a.allowFront("QuickTime Player");
  await a.ensureFront("a step");
  assert.deepEqual(a.asked, ["front"]);
});
