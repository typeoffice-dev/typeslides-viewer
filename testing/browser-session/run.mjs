// Runs the session crate's browser tests (crates/typeslides-session/tests/browser.rs) in
// Chrome: wasm-bindgen-test-runner serves the test page (NO_HEADLESS=1), and Chrome, driven by
// playwright-core, opens it and reads the result the page prints.
// Usage: node run.mjs <test.wasm> [--filter <test name part>] [--chrome <path>]
//        [--chrome-arg=<switch>]...
import { spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
// The host functions the wasm module imports from "env" (the script engine's clock), the ones
// the web page ships; the test page's script imports them through the same rewrite
// scripts/build-web.sh makes.
const envScript = readFileSync(join(here, "../../apps/web/env.js"), "utf8");
const ENV_PATH = "/__typeslides_env.js";
const require = createRequire(join(here, "../e2e/package.json"));
const { chromium } = require("playwright-core");

const args = process.argv.slice(2);
const wasm = args[0];
const filterAt = args.indexOf("--filter");
const filter = filterAt >= 0 ? [args[filterAt + 1]] : [];
const chromeAt = args.indexOf("--chrome");
const chrome =
  chromeAt >= 0 ? args[chromeAt + 1] : "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
// The switches Chrome is started with besides the driver's own, one an option.
const ARG = "--chrome-arg=";
const switches = args.filter((arg) => arg.startsWith(ARG)).map((arg) => arg.slice(ARG.length));
const runner = process.env.WASM_BINDGEN_TEST_RUNNER ?? "wasm-bindgen-test-runner";
// How long the runner may take to serve the page: it rewrites the whole module first, which for a
// large one built without optimization takes several minutes.
const SERVE_MS = Number(process.env.BROWSER_TEST_SERVE_MS ?? 120_000);
// How long the page may take to report every test.
const PATIENCE_MS = Number(process.env.BROWSER_TEST_PATIENCE_MS ?? 1_800_000);

const server = spawn(runner, [wasm, ...filter], {
  env: { ...process.env, NO_HEADLESS: "1", WASM_BINDGEN_TEST_ADDRESS: "127.0.0.1:0" },
  detached: true,
  stdio: ["ignore", "pipe", "pipe"],
});
const stop = () => {
  try {
    process.kill(-server.pid, "SIGTERM");
  } catch {
    // The runner already ended.
  }
};
process.on("exit", stop);

let browser;
let code = 1;
// A run stopped from outside closes Chrome and the runner before it ends, as one that finishes.
for (const signal of ["SIGTERM", "SIGINT"]) {
  process.on(signal, async () => {
    try {
      await browser?.close();
    } finally {
      stop();
      process.exit(130);
    }
  });
}
try {
  const url = await new Promise((resolve, reject) => {
    let seen = "";
    const timer = setTimeout(() => reject(new Error(`the runner served nothing:\n${seen}`)), SERVE_MS);
    const read = (chunk) => {
      seen += chunk.toString();
      const found = seen.match(/https?:\/\/[0-9.]+:[0-9]+\S*/);
      if (found) {
        clearTimeout(timer);
        resolve(found[0]);
      }
    };
    server.stdout.on("data", read);
    server.stderr.on("data", read);
    server.on("exit", (status) => reject(new Error(`the runner ended (${status}):\n${seen}`)));
  });
  browser = await chromium.launch({ executablePath: chrome, headless: true, args: switches });
  const page = await browser.newPage();
  await page.route(`**${ENV_PATH}`, (route) =>
    route.fulfill({ contentType: "text/javascript", body: envScript }),
  );
  // The runner serves its generated script at /wasm-bindgen-test, without an extension.
  await page.route(/(\.js|\/wasm-bindgen-test)(\?.*)?$/, async (route) => {
    if (route.request().url().endsWith(ENV_PATH)) {
      return route.fallback();
    }
    const response = await route.fetch();
    const body = (await response.text()).replace(/from\s*(['"])env\1/g, `from "${ENV_PATH}"`);
    return route.fulfill({ response, body });
  });
  page.on("console", (message) => process.stdout.write(`console: ${message.text()}\n`));
  page.on("pageerror", (error) => process.stdout.write(`page error: ${error.message}\n`));
  await page.goto(url);
  const output = page.locator("#output");
  try {
    await output.filter({ hasText: /test result: (ok|FAILED)/ }).waitFor({ timeout: PATIENCE_MS });
  } finally {
    // What the page shows, whether or not the tests reported: a module that does not start
    // says why there.
    process.stdout.write(`${await page.locator("body").innerText()}\n`);
  }
  const text = await output.innerText();
  process.stdout.write(`${text}\n`);
  code = /test result: ok/.test(text) ? 0 : 1;
} catch (error) {
  process.stderr.write(`${error.stack ?? error}\n`);
} finally {
  await browser?.close();
  stop();
}
process.exit(code);
