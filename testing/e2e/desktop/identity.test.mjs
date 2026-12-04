// Checks that the driver keeps one app's lane apart from another's: the command lines, the
// designated requirement, the frame list and the plan's tasks each follow the identity or the
// pattern given, and the viewer's stay what they were. Run with
// `node --test testing/e2e/desktop/identity.test.mjs`.
import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

import { VIEWER, designatedRequirement, isLaneViewer, mockupFrames, planTasks } from "../driver.mjs";

const OTHER = { ...VIEWER, bundleName: "Other App E2E", bundleId: "dev.example.other.e2e", executable: "other-app", records: "others", shipped: null };

const viewerLine = "/x/scratch/desktop/TypeSlides Viewer E2E.app/Contents/MacOS/typeslides-viewer --deck a";
const otherLine = "/x/scratch/desktop/Other App E2E.app/Contents/MacOS/other-app";

test("the viewer's lane knows its own command lines and the shipped bundle it makes", () => {
  assert.ok(isLaneViewer(viewerLine));
  assert.ok(isLaneViewer("/x/scratch/001-bundle/TypeSlides Viewer.app/Contents/MacOS/typeslides-viewer"));
  assert.ok(!isLaneViewer(otherLine));
});

test("another app's lane knows its command lines and never the viewer's", () => {
  assert.ok(isLaneViewer(otherLine, OTHER));
  assert.ok(!isLaneViewer(viewerLine, OTHER));
  assert.ok(!isLaneViewer("/x/scratch/001-bundle/TypeSlides Viewer.app/Contents/MacOS/typeslides-viewer", OTHER));
});

test("the designated requirement names the identity's bundle identifier", () => {
  assert.match(designatedRequirement("ABCD"), /identifier "dev\.typeoffice\.typeslides\.viewer\.e2e"/);
  assert.match(designatedRequirement("ABCD", OTHER.bundleId), /identifier "dev\.example\.other\.e2e" and certificate leaf = H"abcd"/);
});

test("the frame list keeps the groups it is asked for", async () => {
  const order = ["뷰어 · 기본", "리본과 창 · 홈", "뷰어 웹 · 기본", "파일과 문서 · 열기"];
  const browser = {
    async newPage() {
      return { async goto() {}, async evaluate() { return order; }, async close() {} };
    },
  };
  assert.deepEqual(await mockupFrames(browser, ["a.html"]), ["뷰어 · 기본", "뷰어 웹 · 기본"]);
  assert.deepEqual(await mockupFrames(browser, ["a.html"], (n) => !n.startsWith("뷰어")), ["리본과 창 · 홈", "파일과 문서 · 열기"]);
});

test("the plan's tasks follow the pattern given", () => {
  const dir = mkdtempSync(join(tmpdir(), "e2e-identity-"));
  try {
    const plan = join(dir, "plan.md");
    writeFileSync(plan, "- [x] V12. done\n- [ ] V13a. open\n  - [ ] ED0.7 E2E lane\n  - [x] ED0.1 Editor host\n");
    assert.deepEqual([...planTasks(plan)], [["V12", true], ["V13a", false]]);
    assert.deepEqual([...planTasks(plan, /^\s*- \[( |x)\] (ED\d+\.\d+[a-z]?) /gm)], [["ED0.7", false], ["ED0.1", true]]);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
