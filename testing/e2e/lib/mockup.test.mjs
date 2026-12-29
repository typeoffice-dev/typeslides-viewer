// The picture of a mockup frame (lib/mockup.mjs) holds the frame's window alone: the frame stands
// under the lines that tell of it, which are no whole number of points high, and in the middle of
// the page's room.
// Run with `node --test testing/e2e/lib/mockup.test.mjs`.

import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";

import { chromium } from "playwright-core";

import { DEFAULT_CHROME } from "../../web-first-paint/page.mjs";
import { Mockup } from "./mockup.mjs";

// The points the words over each frame take, and those beside it.
const ROOM = {
  "at whole points": [10, 5],
  "under lines a little higher": [10.4, 5],
  "under lines nearly a point higher": [10.8, 5],
  "a little further right": [10, 5.3],
  "nearly a point further right": [10, 5.9],
  "between two points down and across": [10.6, 5.6],
};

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
  const ROOM = ${JSON.stringify(ROOM)};
  const SCREEN_ORDER = Object.keys(ROOM);
  function show(name) {
    const [over, beside] = ROOM[name];
    document.querySelector("p").style.height = over + "px";
    document.querySelector(".stage").innerHTML = '<div class="scaler"><div class="window"></div></div>';
    document.querySelector(".scaler").style.marginLeft = beside + "px";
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

test("the picture of a frame holds its window alone, wherever the page stands it", async () => {
  const mockup = new Mockup(browser, [join(folder, "page.html")]);
  for (const name of Object.keys(ROOM)) {
    const image = await mockup.draw(name, 2, join(folder, "frame.png"));
    assert.deepEqual([image.width, image.height], [80, 40], name);
    const channels = image.data.length / (image.width * image.height);
    for (const [x, y] of [[0, 0], [image.width - 1, 0], [0, image.height - 1], [image.width - 1, image.height - 1]]) {
      const at = (y * image.width + x) * channels;
      assert.deepEqual([...image.data.slice(at, at + 3)], [196, 62, 28], `${name}, at ${x}, ${y}`);
    }
  }
  await mockup.close();
});
