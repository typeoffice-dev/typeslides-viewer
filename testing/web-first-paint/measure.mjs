// Times the web viewer's first deck in headless Chrome: from navigation to the deck's first
// slide drawn (`slideglance-deck-drawn`) and to every face it asked for arrived and drawn
// (`slideglance-faces-settled`), and the app font bytes fetched on the way. Node only, no
// packages: the browser is driven over the Chrome DevTools Protocol.
//
//   node measure.mjs --dist <page folder> --fonts <font folder> --deck <deck folder>
//                    [--chrome <binary>] [--mbps <throughput>] [--runs <n>]
//
// The page folder holds index.html and the wasm-bindgen output; the font folder is served
// under fonts/. The deck folder is handed to the page's folder picker.

import { spawn } from "node:child_process";
import {
  createReadStream,
  mkdtempSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { createServer } from "node:http";
import { cpus, loadavg, tmpdir } from "node:os";
import { extname, join, normalize, resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, arg, i, all) => {
    if (arg.startsWith("--")) pairs.push([arg.slice(2), all[i + 1]]);
    return pairs;
  }, []),
);
for (const required of ["dist", "fonts", "deck"]) {
  if (!args[required]) throw new Error(`--${required} is required`);
}
const chrome =
  args.chrome ?? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const runs = Number(args.runs ?? 5);
const mbps = args.mbps ? Number(args.mbps) : undefined;
const timeoutMs = Number(args.timeout ?? 600) * 1000;

const types = {
  ".html": "text/html",
  ".js": "text/javascript",
  ".wasm": "application/wasm",
  ".ttf": "font/ttf",
  ".otf": "font/otf",
  ".ttc": "font/collection",
};

function serve() {
  const roots = [
    ["/fonts/", resolve(args.fonts)],
    ["/", resolve(args.dist)],
  ];
  const server = createServer((request, response) => {
    const path = decodeURIComponent(new URL(request.url, "http://x").pathname);
    const [prefix, root] = roots.find(([p]) => path.startsWith(p));
    const file = normalize(join(root, path.slice(prefix.length) || "index.html"));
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
      "--use-angle=swiftshader",
      "--enable-unsafe-swiftshader",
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
  for (let i = 0; i < 200; i++) {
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
  // The page draws its canvas once the module started; the button is in its top panel.
  // The first frame the app draws holds the button; clicks before it reach nothing, so the
  // harness clicks until the picker opens.
  let backendNodeId;
  for (let attempt = 0; backendNodeId === undefined; attempt++) {
    // Settled at once, so a timeout passing while the click is sent is not left unhandled.
    const chooser = cdp.once("Page.fileChooserOpened", sessionId, 1_000).catch(() => undefined);
    for (const type of ["mouseMoved", "mousePressed", "mouseReleased"]) {
      await send("Input.dispatchMouseEvent", { type, x: 50, y: 14, button: "left", clickCount: 1 });
    }
    backendNodeId = (await chooser)?.backendNodeId;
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

const server = await serve();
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
