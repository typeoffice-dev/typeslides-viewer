// Checks `App.ensureFront` against a driver that answers as scripted: a step fails by the name of
// the app in front, and the viewer is never brought forward again (the app in front is a
// person's). Run with `node --test testing/e2e/desktop/front.test.mjs`.
import assert from "node:assert/strict";
import { test } from "node:test";

import { App } from "./app.mjs";

/// An App whose driver answers `front` with `now` and records the requests it was asked.
function app(now) {
  const a = Object.create(App.prototype);
  a.pid = 100;
  a.asked = [];
  a.driver = {
    async ask(request) {
      a.asked.push(request.op);
      return request.op === "front" ? { ok: true, ...now } : { ok: true };
    },
  };
  return a;
}

const viewer = { pid: 100, name: "typeslides-viewer" };
const other = { pid: 7, name: "Orca" };

test("the viewer in front is left alone", async () => {
  const a = app(viewer);
  await a.ensureFront("a step");
  assert.deepEqual(a.asked, ["front"]);
});

test("another app in front fails the step by its name and is not asked for the front", async () => {
  const a = app(other);
  await assert.rejects(a.ensureFront("a step"), /a step: Orca is in front, not the viewer: nothing was posted/);
  assert.deepEqual(a.asked, ["front"]);
});

// The chrome of a window behind another is drawn darker and its names faded, so a picture held to
// the mockup is of the window in front.
test("a window behind another app's is not captured", async () => {
  const a = app(other);
  await assert.rejects(a.capture("behind.png"), /capture: Orca is in front, not the viewer/);
  assert.deepEqual(a.asked, ["front"]);
});

test("an app the scenario allowed is left in front", async () => {
  const a = app({ pid: 9, name: "QuickTime Player" });
  a.allowFront("QuickTime Player");
  await a.ensureFront("a step");
  assert.deepEqual(a.asked, ["front"]);
});
