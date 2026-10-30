// Checks the web page's loading display (viewer.md 「웹」 불러오는 중) in headless Chrome driven by
// Playwright. The page is served by a server of the check's own that sends the viewer module
// slowly, in pieces, so each stage stands long enough to be seen:
//
// - known: the module as it is, with its Content-Length: the stages go download, prepare,
//   start in that order, the percent rises to 100 and never past it, the bar is a progressbar
//   whose aria-valuenow follows it, the mark's bottom slab comes down as the percent rises,
//   the middle slab comes in with prepare and the top one with start, each slab only after the
//   one before it landed and the glance only after the top one landed, the bottom slab whole
//   (its notch filled) until the middle one landed, and the display (the
//   app's frame and the mark) is gone once the viewer drew its first frame, the app drawn in
//   its place;
// - compressed: the module gzip-compressed with no length: the bar divides by the module size
//   the build wrote into the page, and still reaches 100;
// - unknown: compressed, and the page holds no module size: the bar is indeterminate and the
//   text says the megabytes received;
// - each stage's text is the page text the build wrote for the page's language (en and ko);
// - look: in light and in dark the page takes viewer.md's colours for the loading display, and
//   with reduced motion the slabs and the indeterminate bar stand still;
// - paced: prepare and start in the same task and 1.5 s apart, the slabs still land in order.
//
// The lane's scenario `web/loading` runs it (scenarios.mjs), and `testing/web-open/loading.mjs`
// runs it on its own.

import { createReadStream, readFileSync, statSync } from "node:fs";
import { createServer } from "node:http";
import { extname, join, normalize, resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { gzipSync } from "node:zlib";

import { decodePng } from "../../web-first-paint/page.mjs";


const MODULE = "slideglance-viewer-web_bg.wasm";
const types = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript",
  ".wasm": "application/wasm",
  ".ttf": "font/ttf",
  ".otf": "font/otf",
  ".ttc": "font/collection",
};

/** A server of the page in `dist` (the font set in `fonts`) whose module is sent in `mode`
 * (known, compressed, unknown) over about `seconds`, in 64 KiB pieces. */
function serve({ dist, fonts, seconds }, mode) {
  const raw = readFileSync(join(dist, MODULE));
  const sent = mode === "known" ? raw : gzipSync(raw);
  const page = readFileSync(join(dist, "index.html"), "utf8");
  const shown = mode === "unknown" ? page.replace(/data-module-bytes="\d+"/, 'data-module-bytes=""') : page;
  const piece = 64 << 10;
  const pause = (seconds * 1000) / Math.ceil(sent.length / piece);
  const server = createServer(async (request, response) => {
    const path = decodeURIComponent(new URL(request.url, "http://x").pathname);
    if (path === `/${MODULE}`) {
      const headers = { "content-type": "application/wasm", "cache-control": "no-store" };
      if (mode === "known") headers["content-length"] = String(sent.length);
      else headers["content-encoding"] = "gzip";
      response.writeHead(200, headers);
      for (let at = 0; at < sent.length; at += piece) {
        if (!response.write(sent.subarray(at, at + piece))) {
          await new Promise((done) => response.once("drain", done));
        }
        await sleep(pause);
      }
      response.end();
      return;
    }
    if (path === "/" || path === "/index.html") {
      response.writeHead(200, { "content-type": types[".html"], "cache-control": "no-store" });
      response.end(shown);
      return;
    }
    const [root, rest] = path.startsWith("/fonts/") ? [fonts, path.slice(7)] : [dist, path.slice(1)];
    const file = normalize(join(root, rest));
    let size;
    try {
      size = file.startsWith(root) ? statSync(file).size : undefined;
    } catch {
      size = undefined;
    }
    if (size === undefined) {
      response.writeHead(404).end();
      return;
    }
    response.writeHead(200, {
      "content-type": types[extname(file)] ?? "application/octet-stream",
      "content-length": size,
      "cache-control": "no-store",
    });
    createReadStream(file).pipe(response);
  });
  return new Promise((done) => server.listen(0, "127.0.0.1", () => done(server)));
}

/** Records, from the start of the page, every change of the loading display. */
function record() {
  window.__loading = [];
  const note = () => {
    const box = document.getElementById("loading");
    const bar = document.getElementById("loading-bar");
    if (!box || !bar) return;
    const last = window.__loading[window.__loading.length - 1];
    const now = {
      at: performance.now(),
      hidden: box.hidden,
      stage: document.getElementById("loading-stage").textContent,
      amount: document.getElementById("loading-amount").textContent,
      value: bar.getAttribute("aria-valuenow"),
      unknown: bar.classList.contains("unknown"),
      role: bar.getAttribute("role"),
      canvas: !!document.querySelector("canvas"),
      fall: box.style.getPropertyValue("--fall"),
      classes: box.className,
      notch: getComputedStyle(document.getElementById("loading-notch")).visibility,
      // Where each slab stands (its transform, read without the transition) and whether it shows.
      slabs: ["bottom", "middle", "top"].map((name) => {
        const slab = document.getElementById(`sg-slab-${name}`);
        if (!slab) return null;
        const style = getComputedStyle(slab);
        return { opacity: Number(style.opacity), transform: style.transform };
      }),
    };
    if (!last || ["hidden", "stage", "amount", "value", "unknown", "fall", "classes"].some((k) => last[k] !== now[k])) {
      window.__loading.push(now);
    }
  };
  new MutationObserver(note).observe(document, { subtree: true, childList: true, attributes: true, characterData: true });
  document.addEventListener("DOMContentLoaded", note);
}

/** The page text the build wrote, for `language`. */
async function pageText(page, language) {
  return page.evaluate(
    (tag) => JSON.parse(document.getElementById("page-text").textContent).text[tag],
    language,
  );
}

/** viewer.md 「웹」 불러오는 중의 모양: the page, the stage text and the bar's track, light and dark. */
const LOOK = {
  light: ["rgb(245, 245, 245)", "rgb(36, 36, 36)", "rgb(222, 222, 222)"],
  dark: ["rgb(45, 45, 45)", "rgb(255, 255, 255)", "rgb(69, 69, 69)"],
};
/** The chrome grey of the app's page bar (viewer.md 「색」), light and dark. */
const CHROME = { light: 0xe5, dark: 0x21 };

async function check(opts, mode, locale, problems, look = {}) {
  const { browser, seconds } = opts;
  const scheme = look.colorScheme ?? "light";
  const say = (p) => problems.push(`${mode} ${locale} ${scheme}: ${p}`);
  const server = await serve(opts, mode);
  const context = await browser.newContext({
    viewport: { width: 1280, height: 800 },
    locale,
    colorScheme: scheme,
    reducedMotion: look.reducedMotion ?? "no-preference",
  });
  await context.addInitScript(record);
  const page = await context.newPage();
  try {
    await page.goto(`http://127.0.0.1:${server.address().port}/index.html`);
    await page.waitForFunction(() => document.getElementById("loading-stage")?.textContent, null, {
      timeout: 60_000,
    });
    const seen = await page.evaluate(() => {
      const style = (id) => getComputedStyle(document.getElementById(id));
      return {
        colours: [style("loading").backgroundColor, style("loading-stage").color, style("loading-bar").backgroundColor],
        sweep: getComputedStyle(document.querySelector("#loading-bar i")).animationName,
      };
    });
    if (JSON.stringify(seen.colours) !== JSON.stringify(LOOK[scheme])) say(`colours ${seen.colours}, not ${LOOK[scheme]}`);
    if (mode === "unknown") {
      const still = look.reducedMotion === "reduce";
      if (still && seen.sweep !== "none") say(`the bar moves with reduced motion: ${seen.sweep}`);
      if (!still && seen.sweep === "none") say("the indeterminate bar does not move");
    }
    // The reveal plays over a usable app: the mark still shows above the viewer's first frame,
    // and a press on the toolbar's 「열기」 reaches the canvas, not the display.
    await page.waitForFunction(() => document.getElementById("loading").classList.contains("glance"), null, {
      timeout: (seconds + 120) * 1000,
    });
    const reveal = await page.evaluate(() => {
      const z = (e) => getComputedStyle(e).zIndex;
      const canvas = document.querySelector("canvas");
      const r = document.getElementById("loading-mark").getBoundingClientRect();
      return {
        open: document.elementFromPoint(40, 60)?.tagName,
        mark: { x: r.x, y: r.y, width: r.width, height: r.height },
        // The display paints above the canvas the viewer appended after it only with a stack
        // level of its own above the canvas's.
        above: z(document.getElementById("loading")) !== "auto" && (z(canvas) === "auto" || Number(z(document.getElementById("loading"))) > Number(z(canvas))),
      };
    });
    // The mark is read over the glance's 0.8 s from the page's own screencast, whose frames
    // keep coming while a screenshot would wait behind a loaded machine.
    let coloured = 0;
    {
      const cdp = await page.context().newCDPSession(page);
      const frames = [];
      cdp.on("Page.screencastFrame", (f) => {
        frames.push(f.data);
        cdp.send("Page.screencastFrameAck", { sessionId: f.sessionId }).catch(() => undefined);
      });
      await cdp.send("Page.startScreencast", { format: "png", everyNthFrame: 1 });
      const end = Date.now() + 2000;
      while (Date.now() < end && frames.length < 12) {
        const hidden = await page.evaluate(() => document.getElementById("loading").hidden);
        if (hidden) break;
        await new Promise((r) => setTimeout(r, 50));
      }
      await cdp.send("Page.stopScreencast").catch(() => undefined);
      await cdp.detach().catch(() => undefined);
      for (const data of frames) {
        const image = decodePng(Buffer.from(data, "base64"));
        const k = image.width / 1280;
        let count = 0;
        for (let y = Math.round(reveal.mark.y * k); y < Math.round((reveal.mark.y + reveal.mark.height) * k); y++) {
          for (let x = Math.round(reveal.mark.x * k); x < Math.round((reveal.mark.x + reveal.mark.width) * k); x++) {
            const at = (y * image.width + x) * 4;
            const [r, g, b] = [image.pixels[at], image.pixels[at + 1], image.pixels[at + 2]];
            if (Math.max(r, g, b) - Math.min(r, g, b) > 40) count += 1;
          }
        }
        coloured = Math.max(coloured, count);
      }
    }
    // Under reduced motion the reveal is a cross-fade from its first moment, so only the press is checked.
    if (look.reducedMotion !== "reduce" && coloured < 50) say("the mark is not shown above the viewer's first frame during the reveal");
    if (!reveal.above) say("the loading display does not paint above the viewer's canvas during the reveal");
    if (reveal.open !== "CANVAS") say(`「열기」 cannot be pressed during the reveal: a press reaches ${reveal.open}`);
    await page.waitForFunction(() => document.getElementById("loading").hidden, null, {
      timeout: (seconds + 120) * 1000,
    });
    const log = await page.evaluate(() => window.__loading);
    const text = await pageText(page, locale.split("-")[0]);
    const stages = [];
    for (const entry of log) {
      if (entry.stage && stages[stages.length - 1] !== entry.stage) stages.push(entry.stage);
    }
    const wanted = ["download", "prepare", "start"].map((s) => text[`viewer-web-loading-${s}`]);
    if (JSON.stringify(stages) !== JSON.stringify(wanted)) say(`stages ${JSON.stringify(stages)}, not ${JSON.stringify(wanted)}`);
    if (log.some((e) => e.role !== "progressbar")) say("the bar is not a progressbar");
    const downloading = log.filter((e) => e.stage === wanted[0]);
    if (mode === "unknown") {
      if (!downloading.some((e) => e.unknown)) say("the bar is not indeterminate without a size");
      if (downloading.some((e) => e.value !== null)) say("an indeterminate bar carries a value");
      const unit = text["viewer-web-loading-received"].replace("{received}", "");
      if (!downloading.some((e) => e.amount.endsWith(unit.trim()) || e.amount.includes(unit.trim()))) {
        say(`no "${text["viewer-web-loading-received"]}" text while downloading`);
      }
    } else {
      const values = downloading.map((e) => Number(e.value)).filter((v) => !Number.isNaN(v));
      const rising = values.filter((v, i) => i === 0 || v >= values[i - 1]).length === values.length;
      if (values.length < 5) say(`only ${values.length} percent steps while downloading`);
      if (!rising) say(`the percent fell: ${values}`);
      if (Math.max(...values) > 100) say(`the percent passed 100: ${Math.max(...values)}`);
      const end = log.filter((e) => e.stage === wanted[1]).map((e) => Number(e.value));
      if (!end.includes(100)) say(`the bar is not full once downloaded: ${end}`);
      if (downloading.some((e) => e.unknown)) say("the bar is indeterminate though the size is known");
      // The bottom slab's way down is the percent: what is left to fall is 1 less the share.
      const off = downloading.filter((e) => e.value !== null && Math.abs(Number(e.fall) - (1 - Number(e.value) / 100)) > 0.011);
      if (off.length) say(`the bottom slab does not follow the percent: ${off.map((e) => `${e.value}%/${e.fall}`).slice(0, 3)}`);
    }
    // The middle slab shows only from prepare and the top one only from start.
    if (downloading.some((e) => e.slabs[1]?.opacity === 1)) say("the middle slab is in before prepare");
    if (log.filter((e) => e.stage !== wanted[2]).some((e) => e.slabs[2]?.opacity === 1)) say("the top slab is in before start");
    // The slabs land one after another: the middle one starts only once the bottom one is down,
    // the top one only once the middle one landed (`seated`), the glance only once the top one
    // landed; until the middle one landed the bottom slab is whole.
    const first = (name) => log.find((e) => e.classes.split(" ").includes(name));
    const [middle, seated, top, glance] = ["middle", "seated", "top", "glance"].map(first);
    if (!middle || !seated || !top || !glance) say(`a step of the mark never came: ${["middle", "seated", "top", "glance"].filter((n) => !first(n))}`);
    else {
      const flight = look.reducedMotion === "reduce" ? 0 : 550;
      if (top.at < seated.at) say("the top slab fell before the middle one landed");
      if (seated.at - middle.at < flight) say(`the middle slab counted as landed ${Math.round(seated.at - middle.at)} ms after it began to fall`);
      if (glance.at - top.at < flight) say(`the glance began ${Math.round(glance.at - top.at)} ms after the top slab began to fall`);
      const open = log.filter((e) => e.at < seated.at && e.notch !== "visible");
      if (open.length) say("the bottom slab shows its notch before the middle slab landed");
      if (log.some((e) => e.at >= seated.at && e.notch === "visible")) say("the notch stays filled after the middle slab landed");
    }
    if (look.reducedMotion === "reduce") {
      const moved = log.filter((e) => e.slabs.some((slab) => slab && slab.transform !== "none" && !/^matrix\(1, 0, 0, 1, 0, 0\)$/.test(slab.transform)));
      if (moved.length) say(`a slab is moved under reduced motion: ${moved[0].slabs.map((x) => x?.transform)}`);
    }
    const hidden = log.find((e) => e.hidden);
    if (!hidden) say("the loading display never hid");
    else if (!hidden.canvas) say("the loading display hid before the viewer's canvas existed");
    const before = log.filter((e) => !e.hidden);
    if (before.length && before[before.length - 1].stage !== wanted[2]) say("the display hid before the start stage");
    // The app is drawn where the frame stood: its page bar in the chrome colour (`#E5E5E5`, dark
    // `#212121`) at the top, which the frame drew at half strength.
    await page.waitForTimeout(500);
    const shot = decodePng(await page.screenshot({ clip: { x: 600, y: 4, width: 4, height: 4 } }));
    const [r, g, b] = shot.pixels;
    const chrome = CHROME[scheme];
    if (Math.abs(r - chrome) > 2 || Math.abs(g - chrome) > 2 || Math.abs(b - chrome) > 2) {
      say(`the app's page bar is not drawn after the display: rgb(${r}, ${g}, ${b})`);
    }
  } catch (e) {
    say(e.message);
  } finally {
    await context.close();
    server.close();
  }
}

/** The page's stages paced by hand, the module left out: `prepare` and then `start` with the
 * viewer's first frame `gap` ms later (0: in the same task). Whatever the gap, the middle slab
 * lands before the top one falls and the top one lands before the glance. */
async function paced({ browser, dist }, gap, problems) {
  const say = (p) => problems.push(`paced ${gap} ms: ${p}`);
  const page = readFileSync(join(dist, "index.html"), "utf8").replace(/<script type="module">[\s\S]*?<\/script>/, "");
  const context = await browser.newContext({ viewport: { width: 1280, height: 800 } });
  await context.addInitScript(record);
  await context.route("http://paced.test/", (route) => route.fulfill({ contentType: types[".html"], body: page }));
  const tab = await context.newPage();
  try {
    await tab.goto("http://paced.test/");
    await tab.evaluate(async (gap) => {
      loading.stage("download");
      loading.received(1, 1);
      await new Promise((r) => setTimeout(r, 400));
      loading.stage("prepare");
      if (gap) await new Promise((r) => setTimeout(r, gap));
      startupDone();
    }, gap);
    await tab.waitForFunction(() => document.getElementById("loading").hidden, null, { timeout: 10_000 });
    const log = await tab.evaluate(() => window.__loading);
    const first = (name) => log.find((e) => e.classes.split(" ").includes(name));
    const [middle, seated, top, glance] = ["middle", "seated", "top", "glance"].map(first);
    if (!middle || !seated || !top || !glance) return say("a step of the mark never came");
    if (top.at < seated.at) say("the top slab fell before the middle one landed");
    if (seated.at - middle.at < 550) say(`the middle slab counted as landed after ${Math.round(seated.at - middle.at)} ms`);
    if (glance.at - top.at < 550) say(`the glance began ${Math.round(glance.at - top.at)} ms after the top slab began to fall`);
    if (log.some((e) => e.at < seated.at && e.notch !== "visible")) say("the bottom slab shows its notch before the middle slab landed");
  } catch (e) {
    say(e.message);
  } finally {
    await context.close();
  }
}

/** Every loading check on the page in `dist` (the font set in `fonts`), in `browser`, the module
 * sent over about `seconds`; what is wrong, one line each. */
export async function loadingProblems({ browser, dist, fonts, seconds = 4 }) {
  const opts = { browser, dist: resolve(dist), fonts: resolve(fonts), seconds };
  const problems = [];
  await check(opts, "known", "en-US", problems);
  await check(opts, "compressed", "ko-KR", problems);
  await check(opts, "unknown", "en-US", problems);
  await check(opts, "unknown", "ko-KR", problems, { colorScheme: "dark", reducedMotion: "reduce" });
  await paced(opts, 0, problems);
  await paced(opts, 1500, problems);
  return problems;
}
