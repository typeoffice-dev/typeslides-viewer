// The picture of a mockup frame (lib/mockup.mjs) holds the frame's window alone: the frame stands
// under the lines that tell of it, which are no whole number of points high.
// Run with `node --test testing/e2e/lib/mockup.test.mjs`.

import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";

import { chromium } from "playwright-core";

import { DEFAULT_CHROME } from "../../web-first-paint/page.mjs";
import { Mockup } from "./mockup.mjs";

// The points the words over each frame take.
const OVER = { "under whole lines": 10, "under lines a little higher": 10.4, "under lines nearly a point higher": 10.8 };

const PAGE = `<!doctype html>
<style>
  body, p { margin: 0; }
  .stage { padding: 0 16px 32px; overflow: hidden; }
  .scaler { width: 40px; }
  .window { height: 20px; background: rgb(196, 62, 28); }
</style>
<p></p>
<div class="stage"></div>
<script>
  const OVER = ${JSON.stringify(OVER)};
  const SCREEN_ORDER = Object.keys(OVER);
  function show(name) {
    document.querySelector("p").style.height = OVER[name] + "px";
    document.querySelector(".stage").innerHTML = '<div class="scaler"><div class="window"></div></div>';
  }
</script>
`;

let browser;
let folder;

before(async () => {
  folder = mkdtempSync(join(tmpdir(), "mockup-test-"));
  writeFileSync(join(folder, "page.html"), PAGE);
  browser = await chromium.launch({ executablePath: DEFAULT_CHROME, headless: true, args: ["--disable-gpu"] });
});

after(async () => {
  await browser?.close();
  rmSync(folder, { recursive: true, force: true });
});

test("the picture of a frame holds its window alone, whatever the height of the lines over it", async () => {
  const mockup = new Mockup(browser, [join(folder, "page.html")]);
  for (const name of Object.keys(OVER)) {
    const image = await mockup.draw(name, 2, join(folder, "frame.png"));
    assert.deepEqual([image.width, image.height], [80, 40], name);
    const channels = image.data.length / (image.width * image.height);
    for (const row of [0, image.height - 1]) {
      const at = row * image.width * channels;
      assert.deepEqual([...image.data.slice(at, at + 3)], [196, 62, 28], `${name}, row ${row}`);
    }
  }
  await mockup.close();
});
