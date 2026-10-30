// The parts of the feature list the lane reads itself: the frames of the editor mockup's
// 「뷰어」, 「뷰어 웹」, 「뷰어 태블릿」 and 「뷰어 휴대폰」 groups (the mockup page, read in headless Chrome) and the plan's tasks
// with whether each is ticked. The commands and viewer.md's states are read by the viewer
// crate's test (tests/e2e_features.rs), which holds the whole list to coverage.json.

import { readFileSync } from "node:fs";

/// The frame names of the 「뷰어」, 「뷰어 웹」, 「뷰어 태블릿」 and 「뷰어 휴대폰」 groups of every mockup page in `pages`, each
/// once, in the first page's order and then the others'.
export async function mockupFrames(browser, pages) {
  const names = [];
  const page = await browser.newPage();
  try {
    for (const file of pages) {
      await page.goto(`file://${file}`);
      // SCREEN_ORDER is the mockup template's list of every screen, in its order.
      const order = await page.evaluate(() =>
        // eslint-disable-next-line no-undef
        SCREEN_ORDER.filter((n) => /^뷰어( 웹| 태블릿| 휴대폰)? · /.test(n)),
      );
      for (const name of order) if (!names.includes(name)) names.push(name);
    }
  } finally {
    await page.close();
  }
  return names;
}

/// The plan's tasks: `V12` → whether its box is ticked (`- [x] V12.`).
export function planTasks(planMd) {
  const tasks = new Map();
  for (const m of readFileSync(planMd, "utf8").matchAll(/^- \[( |x)\] (V\d+[a-z]?)\./gm)) {
    tasks.set(m[2], m[1] === "x");
  }
  return tasks;
}
