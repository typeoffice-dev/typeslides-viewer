// Times the web viewer's first deck in headless Chrome: from navigation to the deck's first
// slide drawn (`slideglance-deck-drawn`) and to every face it asked for arrived and drawn
// (`slideglance-faces-settled`), and the app font bytes fetched on the way. Node only, no
// packages: the browser is driven over the Chrome DevTools Protocol.
//
//   node measure.mjs --dist <page folder> --fonts <font folder> --deck <deck folder>
//                    [--chrome <binary>] [--mbps <throughput>] [--runs <n>]
//
// The page folder holds index.html and the wasm-bindgen output; the font folder is served
// under fonts/. The deck folder is handed to the folder picker the open button's menu opens.

import { spawn } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { cpus, loadavg, tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { serve } from "../e2e/lib/serve.mjs";

import {
  DEFAULT_CHROME,
  MENU_PROBE,
  MENU_ROWS,
  menuOpen,
  OPEN_BUTTON,
  RENDER_ARGS,
  serve,
  SETTLED,
} from "./page.mjs";

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, arg, i, all) => {
    if (arg.startsWith("--")) pairs.push([arg.slice(2), all[i + 1]]);
    return pairs;
  }, []),
);
for (const required of ["dist", "fonts", "deck"]) {
  if (!args[required]) throw new Error(`--${required} is required`);
}
const chrome = args.chrome ?? DEFAULT_CHROME;
const runs = Number(args.runs ?? 5);
const mbps = args.mbps ? Number(args.mbps) : undefined;
const timeoutMs = Number(args.timeout ?? 600) * 1000;

async function launch() {
  const profile = mkdtempSync(join(tmpdir(), "sg-first-paint-"));
  const browser = spawn(
    chrome,
    [
      "--headless=new",
      "--remote-debugging-port=0",
      `--user-data-dir=${profile}`,
      "--no-first-run",
      "--no-default-browser-check",
      ...RENDER_ARGS,
      "--window-size=1280,800",
      // One renderer and no background work: only the page measured takes the machine.
      "--renderer-process-limit=1",
      "--disable-extensions",
      "--disable-background-networking",
      "--disable-component-update",
      "about:blank",
    ],
    // A process group of its own, so every helper process goes with it.
    { stdio: "ignore", detached: true },
  );
  live = { browser, profile };
  const portFile = join(profile, "DevToolsActivePort");
  // A loaded machine can take a while to start Chrome: up to a minute.
  for (let i = 0; i < 1200; i++) {
    try {
      const [port, path] = readFileSync(portFile, "utf8").split("\n");
      return { browser, profile, url: `ws://127.0.0.1:${port}${path}` };
    } catch {
      await sleep(50);
    }
  }
  throw new Error("Chrome did not open its DevTools port");
}

class Cdp {
  constructor(url) {
    this.socket = new WebSocket(url);
    this.next = 1;
    this.waiting = new Map();
    this.listeners = [];
    this.socket.onmessage = (event) => {
      const message = JSON.parse(event.data);
      if (message.id && this.waiting.has(message.id)) {
        const { done, fail } = this.waiting.get(message.id);
        this.waiting.delete(message.id);
        message.error ? fail(new Error(JSON.stringify(message.error))) : done(message.result);
      } else if (message.method) {
        for (const listener of this.listeners) listener(message);
      }
    };
  }
  open() {
    return new Promise((done, fail) => {
      this.socket.onopen = done;
      this.socket.onerror = fail;
    });
  }
  send(method, params = {}, sessionId) {
    const id = this.next++;
    this.socket.send(JSON.stringify({ id, method, params, sessionId }));
    return new Promise((done, fail) => this.waiting.set(id, { done, fail }));
  }
  once(method, sessionId, ms = timeoutMs) {
    return new Promise((done, fail) => {
      const timer = setTimeout(() => fail(new Error(`no ${method} in ${ms} ms`)), ms);
      const listener = (message) => {
        if (message.method === method && message.sessionId === sessionId) {
          clearTimeout(timer);
          this.listeners = this.listeners.filter((l) => l !== listener);
          done(message.params);
        }
      };
      this.listeners.push(listener);
    });
  }
}

async function run(cdp, origin) {
  const { targetId } = await cdp.send("Target.createTarget", { url: "about:blank" });
  const { sessionId } = await cdp.send("Target.attachToTarget", { targetId, flatten: true });
  const send = (method, params) => cdp.send(method, params, sessionId);
  const fonts = new Map();
  const urls = new Map();
  cdp.listeners.push((message) => {
    if (message.sessionId !== sessionId) return;
    if (message.method === "Network.responseReceived") {
      urls.set(message.params.requestId, message.params.response.url);
    } else if (message.method === "Network.loadingFinished") {
      const url = urls.get(message.params.requestId) ?? "";
      if (url.includes("/fonts/")) fonts.set(url, message.params.encodedDataLength);
    }
  });
  cdp.listeners.push((message) => {
    if (message.sessionId !== sessionId) return;
    if (message.method === "Runtime.exceptionThrown") {
      console.error("page exception:", message.params.exceptionDetails.exception?.description ?? message.params.exceptionDetails.text);
    } else if (message.method === "Runtime.consoleAPICalled" && message.params.type === "error") {
      console.error("page error:", message.params.args.map((a) => a.value ?? a.description).join(" "));
    }
  });
  await send("Runtime.enable");
  await send("Network.enable");
  await send("Network.setCacheDisabled", { cacheDisabled: true });
  if (mbps) {
    await send("Network.emulateNetworkConditions", {
      offline: false,
      latency: 20,
      downloadThroughput: (mbps * 1_000_000) / 8,
      uploadThroughput: (mbps * 1_000_000) / 8,
    });
  }
  await send("Page.enable");
  await send("Page.setInterceptFileChooserDialog", { enabled: true });
  const loaded = cdp.once("Page.loadEventFired", sessionId);
  await send("Page.navigate", { url: `${origin}/index.html` });
  await loaded;
  // The page draws its canvas once the module started; the open button is in its top panel,
  // and its menu's folder row opens the folder picker. The first frame the app draws holds the
  // button; clicks before it reach nothing, so the harness clicks until the picker opens: the
  // button while the menu is closed, the row once it is open.
  const click = async ({ x, y }) => {
    for (const type of ["mouseMoved", "mousePressed", "mouseReleased"]) {
      await send("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 });
    }
  };
  const settled = () => send("Runtime.evaluate", { expression: SETTLED, awaitPromise: true });
  let backendNodeId;
  for (let attempt = 0; backendNodeId === undefined; attempt++) {
    const { data } = await send("Page.captureScreenshot", { clip: { ...MENU_PROBE, scale: 1 } });
    if (!menuOpen(Buffer.from(data, "base64"))) {
      await click(OPEN_BUTTON);
      await settled();
    } else {
      // Settled at once, so a timeout passing while the click is sent is not left unhandled.
      const chooser = cdp.once("Page.fileChooserOpened", sessionId, 1_000).catch(() => undefined);
      await click(MENU_ROWS.folder);
      backendNodeId = (await chooser)?.backendNodeId;
    }
    if (backendNodeId === undefined && attempt >= 120) {
      if (args.shot) {
        const { data } = await send("Page.captureScreenshot");
        writeFileSync(args.shot, Buffer.from(data, "base64"));
      }
      throw new Error("the page never opened its folder picker");
    }
  }
  const pickedAt = await evaluate(send, "performance.now()");
  await send("DOM.setFileInputFiles", { files: [resolve(args.deck)], backendNodeId });
  const started = Date.now();
  let marks = {};
  while (Date.now() - started < timeoutMs) {
    marks = await evaluate(
      send,
      "Object.fromEntries(performance.getEntriesByType('mark').map(m => [m.name, m.startTime]))",
    );
    if (marks["slideglance-faces-settled"] !== undefined) break;
    if (args.verbose) console.error(Math.round((Date.now() - started) / 1000), "s", marks, fonts.size);
    await sleep(100);
  }
  if (args.shot) {
    const { data } = await send("Page.captureScreenshot");
    writeFileSync(args.shot, Buffer.from(data, "base64"));
  }
  await cdp.send("Target.closeTarget", { targetId });
  const fontBytes = [...fonts.values()].reduce((a, b) => a + b, 0);
  return {
    picked_ms: round(pickedAt),
    drawn_after_pick_ms: round(marks["slideglance-deck-drawn"] - pickedAt),
    deck_drawn_ms: round(marks["slideglance-deck-drawn"]),
    faces_settled_ms: round(marks["slideglance-faces-settled"]),
    font_files: fonts.size,
    font_megabytes: Math.round(fontBytes / 10_000) / 100,
  };
}

async function evaluate(send, expression) {
  const { result, exceptionDetails } = await send("Runtime.evaluate", {
    expression,
    returnByValue: true,
  });
  if (exceptionDetails) throw new Error(JSON.stringify(exceptionDetails));
  return result.value;
}

const round = (ms) => (ms === undefined ? null : Math.round(ms));

let live;

/** Kills the browser's whole process group and removes its profile; safe to call twice. */
function stop() {
  if (!live) return;
  const { browser, profile } = live;
  live = undefined;
  try {
    process.kill(-browser.pid, "SIGKILL");
  } catch {
    // The group is gone already.
  }
  rmSync(profile, { recursive: true, force: true });
}

process.on("exit", stop);
for (const signal of ["SIGINT", "SIGTERM", "SIGHUP"]) {
  process.on(signal, () => {
    stop();
    process.exit(1);
  });
}

const median = (values) => {
  const sorted = values.filter((v) => v !== null).sort((a, b) => a - b);
  return sorted.length ? sorted[Math.floor(sorted.length / 2)] : null;
};

const server = await serve(args.dist, args.fonts);
const origin = `http://127.0.0.1:${server.address().port}`;
try {
  const { url } = await launch();
  const cdp = new Cdp(url);
  await cdp.open();
  const results = [];
  for (let i = 0; i < runs; i++) {
    const load = Math.round((loadavg()[0] / cpus().length) * 100);
    results.push({ load_percent: load, ...(await run(cdp, origin)) });
  }
  const summary = {};
  for (const key of ["drawn_after_pick_ms", "deck_drawn_ms", "faces_settled_ms"]) {
    const values = results.map((r) => r[key]).filter((v) => v !== null);
    summary[key] = { median: median(values), min: Math.min(...values), max: Math.max(...values) };
  }
  console.log(JSON.stringify({ mbps: mbps ?? null, summary, runs: results }, null, 2));
} finally {
  stop();
  server.close();
}
