// The font groups the page's user confirmed are kept in the browser's cache `slideglance-fonts`
// and read back when the page is read again, each file checked against the lock once more
// (viewer.md 「상태의 소유와 한도」 받은 글꼴): a file whose bytes are not the pinned file is
// dropped from the cache and fetched anew, and a file that is the pinned one is not fetched
// again. The page publishes no tree, so the bar that asks is read from its pixels as in
// `web/fonts-confirm`; the cache is read and written through the page's own `caches`.

import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { check } from "../desktop/helpers.mjs";
import { WebPage, usingPage } from "./page.mjs";
import { accentButton, infoBar, japaneseDeck } from "./scenarios.mjs";

/// The name of the browser's cache that keeps the confirmed groups.
const CACHE = "slideglance-fonts";

/// The paths of the files the cache holds, sorted.
function kept(web) {
  return web.page.evaluate(async (name) => {
    const cache = await caches.open(name);
    return (await cache.keys()).map((request) => new URL(request.url).pathname).sort();
  }, CACHE);
}

/// Waits until the cache holds `count` files, at most `ms`; the paths it holds then.
async function keptCount(web, count, ms) {
  const end = Date.now() + ms;
  let held = await kept(web);
  while (held.length !== count && Date.now() < end) {
    await sleep(250);
    held = await kept(web);
  }
  return held;
}

/// Opens the presentation that needs the Japanese Gothic group and goes to its second slide,
/// which needs the group's regular file.
async function opened(ctx, web) {
  await web.pickFolder(japaneseDeck(ctx));
  await web.waitMark("slideglance-faces-settled");
  await web.press("ArrowDown");
}

/// Opens that presentation and confirms the bar's 「받기」.
async function confirmed(ctx, web, file) {
  await opened(ctx, web);
  let shot = null;
  for (let i = 0; i < 100 && !(shot && infoBar(shot)); i++) {
    await sleep(200);
    shot = await web.shot(join(ctx.evidence, `web-${file}.png`));
  }
  const bar = shot && infoBar(shot);
  check(bar, "no confirmation bar");
  const button = accentButton(shot, bar);
  check(button, "the bar shows no 「받기」");
  await web.click(button.x, button.y);
}

export const fontsKeptScenarios = [
  {
    id: "web/fonts-kept",
    async run(ctx) {
      await usingPage(await WebPage.open(ctx), async (web) => {
        await confirmed(ctx, web, "fonts-kept-confirm");
        const files = await keptCount(web, 2, 120000);
        check(files.length === 2, `the cache holds ${files.join(", ")} after the group arrived`);
        // The presentation's slide needs the regular file; the bold one is the one that is spoiled.
        const whole = files.find((f) => f.includes("Regular"));
        const broken = files.find((f) => f !== whole);
        check(whole && broken, `the group's files are ${files.join(", ")}`);
        ctx.rec.notes.push(`kept: ${files.join(", ")}`);

        // One kept file is not the pinned file any longer.
        await web.page.evaluate(
          async ([name, path]) => {
            const cache = await caches.open(name);
            await cache.put(path, new Response(new Uint8Array([1, 2, 3, 4])));
          },
          [CACHE, broken],
        );

        // The page is read again: the kept files are read back and checked; the broken one is
        // dropped from the cache and the whole one is kept.
        web.fontRequests.length = 0;
        await web.page.reload();
        await web.page.locator("canvas").waitFor({ timeout: 60000 });
        const left = await keptCount(web, 1, 60000);
        check(
          left.length === 1 && left[0] === whole,
          `the cache holds ${left.join(", ")}: the copy that is not the pinned file stays or the whole one went`,
        );

        // The presentation that needs the group is opened again: its slide needs the regular
        // file, which was kept whole, so the page draws it with no bar and fetches nothing.
        await opened(ctx, web);
        let bar = null;
        for (let i = 0; i < 40 && !bar; i++) {
          await sleep(200);
          bar = infoBar(await web.shot(join(ctx.evidence, "web-fonts-kept-again.png")));
        }
        check(!bar, "the page asks to fetch the group again though its needed file was kept");
        const asked = web.fontRequests.map((r) => r.path);
        check(!asked.includes(whole), `the kept file was fetched again: ${asked.join(", ")}`);
        check(!asked.includes(broken), `the dropped file was fetched: ${asked.join(", ")}`);
        ctx.rec.notes.push(`fetched after the reload: ${asked.length} font files, none of the group`);
        const still = await kept(web);
        check(still.length === 1 && still[0] === whole, `the cache holds ${still.join(", ")} after the presentation opened`);
        if (web.errors.length) throw new Error(`the page reported ${web.errors.join("; ")}`);
      });
    },
  },
];
