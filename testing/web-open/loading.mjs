// Runs the web page's loading checks (../e2e/web/loading.mjs) on their own, outside the lane.
//
//   npm ci && node loading.mjs --dist <page folder> --fonts <font folder> [--chrome <binary>]
//                              [--seconds <download time>]

import { chromium } from "playwright-core";

import { loadingProblems } from "../e2e/web/loading.mjs";
import { DEFAULT_CHROME, RENDER_ARGS } from "../web-first-paint/page.mjs";

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, arg, i, all) => {
    if (arg.startsWith("--")) pairs.push([arg.slice(2), all[i + 1]]);
    return pairs;
  }, []),
);
for (const required of ["dist", "fonts"]) {
  if (!args[required]) throw new Error(`--${required} is required`);
}
const browser = await chromium.launch({ executablePath: args.chrome ?? DEFAULT_CHROME, args: RENDER_ARGS });
let problems;
try {
  problems = await loadingProblems({
    browser,
    dist: args.dist,
    fonts: args.fonts,
    seconds: Number(args.seconds ?? 4),
  });
} finally {
  await browser.close();
}
console.log(JSON.stringify({ ok: problems.length === 0, problems }, null, 2));
if (problems.length) process.exitCode = 1;
