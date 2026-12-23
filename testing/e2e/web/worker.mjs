// A worker of the web scenarios (lib/pool.mjs): its own browser, its own server a page at a time
// (web/page.mjs) and its own evidence folder under the run's `workers/`. What a scenario leaves
// there is moved to the run's evidence folder by the lane, in the scenarios' order.

import { mkdirSync } from "node:fs";
import { join } from "node:path";

import { launchBrowser, sharedContext } from "../lib/context.mjs";
import { moveFiles, rewritePaths } from "../lib/pool.mjs";
import { recordOf } from "../lib/record.mjs";
import { webList } from "./list.mjs";

export async function open(data, slot) {
  const browser = await launchBrowser(data.chrome);
  const evidence = join(data.work, `w${slot}`);
  mkdirSync(evidence, { recursive: true });
  const frames = [];
  let made = 0;
  let prefix = "";
  const shared = sharedContext({
    browser,
    builder: data.builder,
    decks: data.decks,
    scratch: data.scratch,
    evidence,
    frames,
    mockupFiles: data.mockup,
    binary: data.binary,
    prefix: () => `${prefix}-${String(++made).padStart(2, "0")}`,
    layout: data.layout,
  });
  const list = new Map(webList().map((s) => [s.id, s]));
  return {
    async run(item, index) {
      const s = list.get(item.id);
      prefix = `web-${String(index + 1).padStart(3, "0")}`;
      made = 0;
      const from = frames.length;
      const record = await recordOf(item.id, (rec) => s.run({ ...shared, rec, dist: data.dist, fonts: data.fonts }));
      moveFiles(evidence, join(data.work, "items", String(index)));
      return rewritePaths({ record, frames: frames.slice(from) }, [[evidence, data.evidence]]);
    },
    close: () => browser.close(),
  };
}
