// Checks which online videos the embedding lets a deck play in a frame, in headless Chrome. The
// deck (online-video-deck, exported to a PPTX) names four online videos, one in each quarter of
// its slide, each started by a press: a provider of the built-in list, a host it does not hold, a
// plain http address and a subdomain of a provider. Checked:
//
// - by default (`options.onlineVideo` absent) no frame is made, whatever the deck names, and each
//   press is told as a press on a hyperlink with the video's address;
// - no frame is made and no link is told before a press;
// - with `onlineVideo: true` the two https videos of the built-in providers get a frame, the
//   other host and the http address do not;
// - with `onlineVideo: { origins: [host] }` only the hosts listed play, with their subdomains;
// - a frame has exactly the attributes the viewer gives it (sandbox without a pair of rights the
//   page cannot prove safe, `referrerpolicy="no-referrer"`, a limited `allow`, no `srcdoc`) and
//   stands in a layer the host namespaces, inside the canvas's parent.
//
//   npm ci && node online.mjs --dist <page folder> --fonts <app font folder> --deck <online-video pptx> \
//       [--chrome <binary>]
//
// The page is build.sh's output. The page's own origin is never allowed to play (an https address
// of the page); that rule is the viewer's `online_video` unit tests', since the check's page is
// http.

import { copyFileSync } from "node:fs";
import { join } from "node:path";

import { chromium } from "playwright-core";

import { DEFAULT_CHROME, RENDER_ARGS, serve } from "../web-first-paint/page.mjs";

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, arg, i, all) => {
    if (arg.startsWith("--")) pairs.push([arg.slice(2), all[i + 1]]);
    return pairs;
  }, []),
);
for (const required of ["dist", "fonts", "deck"]) {
  if (!args[required]) throw new Error(`--${required} is required`);
}
copyFileSync(args.deck, join(args.dist, "online.pptx"));

const failures = [];
const check = (ok, what) => {
  console.log(`${ok ? "✔" : "✖"} ${what}`);
  if (!ok) failures.push(what);
};

/** Where each video stands on the slide, in cm of the 33.867 by 19.05 cm slide. */
const VIDEOS = {
  provider: { x: 1, y: 1, w: 14, h: 7.5, src: "https://player.vimeo.com/video/76979871" },
  other: { x: 18, y: 1, w: 14, h: 7.5, src: "https://videos.example.org/clip" },
  plain: { x: 1, y: 10, w: 14, h: 7.5, src: "http://player.vimeo.com/video/2" },
  subdomain: { x: 18, y: 10, w: 14, h: 7.5, src: "https://www.youtube-nocookie.com/embed/abc" },
};

const server = await serve(args.dist, args.fonts);
const base = `http://127.0.0.1:${server.address().port}`;
const browser = await chromium.launch({
  executablePath: args.chrome ?? DEFAULT_CHROME,
  args: RENDER_ARGS,
});

/** The frames a show of the deck makes and the links it tells when each video is pressed, under `options`. */
async function shown(options) {
  const page = await browser.newPage({ viewport: { width: 700, height: 500 } });
  await page.goto(`${base}/hosted.html`);
  await page.waitForFunction(() => window.pageReady, null, { timeout: 120_000 });
  await page.evaluate(([o]) => window.start({ onlineVideo: o }, "online.pptx"), [options]);
  await page.evaluate(() => {
    window.links = [];
    window.typeslides.view.onEvent((event) => event.type === "link" && window.links.push(event.target));
    window.typeslides.view.run("from-start");
  });
  await page.waitForTimeout(1500);
  const before = await page.evaluate(() => document.querySelectorAll("iframe").length + window.links.length);
  check(before === 0, `nothing plays and no link is told before a press (${before})`);
  const rect = await page.evaluate(() => {
    const r = document.getElementById("a").getBoundingClientRect();
    return { left: r.left, top: r.top, width: r.width, height: r.height };
  });
  for (const v of Object.values(VIDEOS)) {
    await page.mouse.click(
      rect.left + ((v.x + v.w / 2) / 33.867) * rect.width,
      rect.top + ((v.y + v.h / 2) / 19.05) * rect.height,
    );
    await page.waitForTimeout(400);
  }
  const frames = await page.evaluate(() =>
    [...document.querySelectorAll("iframe")].map((f) => ({
      src: f.getAttribute("src"),
      sandbox: f.getAttribute("sandbox"),
      referrerpolicy: f.getAttribute("referrerpolicy"),
      allow: f.getAttribute("allow"),
      srcdoc: f.hasAttribute("srcdoc"),
      className: f.className,
      layer: f.parentElement?.className,
      container: f.parentElement?.parentElement === document.getElementById("a").parentElement,
    })),
  );
  const links = await page.evaluate(() => window.links);
  await page.close();
  return { frames, links: links.sort() };
}

const names = (frames) => frames.map((f) => f.src).sort();
const provider = (n) => VIDEOS[n].src;
const same = (a, b) => JSON.stringify(a) === JSON.stringify([...b].sort());
const every = Object.values(VIDEOS).map((v) => v.src);

try {
  const none = await shown(undefined);
  check(none.frames.length === 0, `by default no frame is made (${none.frames.length})`);
  check(same(none.links, every), `and every press is told as a link: ${none.links}`);

  const off = await shown(false);
  check(off.frames.length === 0, "onlineVideo: false makes no frame");

  const providers = await shown(true);
  check(
    same(names(providers.frames), [provider("provider"), provider("subdomain")]),
    `onlineVideo: true makes frames for the two providers only: ${names(providers.frames)}`,
  );
  check(
    same(providers.links, [provider("other"), provider("plain")]),
    `and tells the other two as links: ${providers.links}`,
  );

  const other = await shown({ origins: ["videos.example.org"] });
  check(
    same(names(other.frames), [provider("other")]),
    `a listed host plays and the providers do not: ${names(other.frames)}`,
  );

  const unlisted = await shown({ origins: ["example.com"] });
  check(unlisted.frames.length === 0, `a host that is not listed makes no frame (${unlisted.frames.length})`);

  const frame = providers.frames[0];
  check(frame?.sandbox === "allow-scripts allow-same-origin allow-presentation", `the sandbox: ${frame?.sandbox}`);
  check(frame?.referrerpolicy === "no-referrer", `the referrer policy: ${frame?.referrerpolicy}`);
  check(frame?.allow === "autoplay; encrypted-media; picture-in-picture", `allow: ${frame?.allow}`);
  check(frame?.srcdoc === false, "no srcdoc");
  check(frame?.className === "typeslides-media-frame slideglance-media-frame", `the frame's class: ${frame?.className}`);
  check(frame?.layer === "typeslides-media-layer slideglance-media-layer" && frame?.container, "the frame stands in the namespaced layer inside the canvas's parent");
} finally {
  await browser.close();
  server.close();
}
if (failures.length) {
  console.error(`${failures.length} check(s) failed`);
  process.exit(1);
}
console.log("all checks passed");
