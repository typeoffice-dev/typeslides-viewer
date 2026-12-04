// Checks that a page whose viewer cannot start says so instead of staying blank: the page folder
// is copied with its module replaced by bytes that are no WebAssembly, loaded in headless Chrome
// and in WebKit, and the startup message must show with a reason. The page also must load its
// script without an import map, which iPadOS before 16.4 lacks.
//
//   npm ci && node startup.mjs --dist <page folder> --fonts <font folder> [--chrome <binary>]

import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { chromium, webkit } from "playwright-core";

import { DEFAULT_CHROME, RENDER_ARGS, serve } from "../web-first-paint/page.mjs";

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, arg, i, all) => {
    if (arg.startsWith("--")) pairs.push([arg.slice(2), all[i + 1]]);
    return pairs;
  }, []),
);
for (const required of ["dist", "fonts"]) {
  if (!args[required]) throw new Error(`--${required} is required`);
}

const problems = [];
if (readFileSync(join(args.dist, "index.html"), "utf8").includes("importmap")) {
  problems.push("index.html uses an import map");
}

const broken = mkdtempSync(join(tmpdir(), "typeslides-web-startup-"));
let server;
try {
  cpSync(args.dist, broken, { recursive: true, dereference: false, verbatimSymlinks: true });
  const module = join(broken, "typeslides-viewer-web_bg.wasm");
  writeFileSync(module, "this is no WebAssembly module");
  for (const copy of [".br", ".gz"]) rmSync(module + copy, { force: true });
  server = await serve(broken, args.fonts);
  const url = `http://127.0.0.1:${server.address().port}/index.html`;
  for (const [name, engine, options] of [
    ["chromium", chromium, { executablePath: args.chrome ?? DEFAULT_CHROME, args: RENDER_ARGS }],
    ["webkit", webkit, {}],
  ]) {
    const browser = await engine.launch(options);
    try {
      const page = await browser.newPage();
      page.on("console", (m) => process.env.DEBUG && console.error(name, m.text()));
      await page.goto(url);
      const shown = await page
        .waitForSelector("#startup-failure:not([hidden])", { timeout: 60_000 })
        .then(() => true)
        .catch(() => false);
      if (!shown) {
        const state = await page.evaluate(() => {
          const box = document.getElementById("startup-failure");
          return { hidden: box.hidden, size: [box.offsetWidth, box.offsetHeight], body: document.body.innerText.slice(0, 120) };
        });
        problems.push(`${name}: the page shows no startup message: ${JSON.stringify(state)}`);
        continue;
      }
      const text = await page.textContent("#startup-failure");
      const reason = (await page.textContent("#startup-reason")).trim();
      if (!text.includes("TypeSlides Viewer")) problems.push(`${name}: the message names no viewer: ${text}`);
      if (!reason) problems.push(`${name}: the message gives no reason`);
    } finally {
      await browser.close();
    }
  }
} catch (e) {
  problems.push(e.message);
} finally {
  server?.close();
  rmSync(broken, { recursive: true, force: true });
}
console.log(JSON.stringify({ ok: problems.length === 0, problems }, null, 2));
if (problems.length) process.exitCode = 1;
