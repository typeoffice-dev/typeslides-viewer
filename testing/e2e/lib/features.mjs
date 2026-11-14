// The parts of the feature list the lane reads itself: the frames of the editor mockup's
// 「뷰어」, 「뷰어 웹」, 「뷰어 태블릿」 and 「뷰어 휴대폰」 groups (the mockup page, read in headless Chrome) and the plan's tasks
// with whether each is ticked. The commands and viewer.md's states are read by the viewer
// crate's test (tests/e2e_features.rs), which holds the whole list to coverage.json. Another
// app's lane reads its own frames and tasks with its own `keep` and `pattern`.

import { readFileSync } from "node:fs";

/// The viewer's frames: the 「뷰어」, 「뷰어 웹」, 「뷰어 태블릿」 and 「뷰어 휴대폰」 groups.
export const VIEWER_FRAMES = /^뷰어( 웹| 태블릿| 휴대폰)? · /;

/// The viewer plan's task lines: `- [x] V12.` (group 1 the tick, group 2 the task).
export const VIEWER_TASKS = /^- \[( |x)\] (V\d+[a-z]?)\./gm;

/// The frame names `keep` selects (the viewer's groups unless given) of every mockup page in
/// `pages`, each once, in the first page's order and then the others'.
export async function mockupFrames(browser, pages, keep = (name) => VIEWER_FRAMES.test(name)) {
  const names = [];
  const page = await browser.newPage();
  try {
    for (const file of pages) {
      await page.goto(`file://${file}`);
      // SCREEN_ORDER is the mockup template's list of every screen, in its order.
      // eslint-disable-next-line no-undef
      const order = await page.evaluate(() => SCREEN_ORDER);
      for (const name of order) if (keep(name) && !names.includes(name)) names.push(name);
    }
  } finally {
    await page.close();
  }
  return names;
}

/// The plan's tasks, each with whether its box is ticked, read with `pattern` (a global regular
/// expression whose group 1 is the tick and group 2 the task; the viewer plan's unless given):
/// `V12` → whether `- [x] V12.` is ticked.
export function planTasks(planMd, pattern = VIEWER_TASKS) {
  const tasks = new Map();
  for (const m of readFileSync(planMd, "utf8").matchAll(pattern)) {
    tasks.set(m[2], m[1] === "x");
  }
  return tasks;
}
