// One run of the desktop viewer for a scenario: the release binary wrapped in an app bundle in
// the scratch folder, started without activation (launch.swift), its app data under a scratch
// HOME, and driven through the accessibility driver (ax-driver.swift). Another app's lane runs
// its own binary the same way under its own identity (identity.mjs, driver.mjs).
//
// A covered eframe window runs no UI pass (eframe 0.37 runs only `App::logic` while its window
// is occluded, and AccessKit publishes nothing new either), so the viewer has to be in front to
// be driven. The lane therefore runs only when asked to take the keyboard (`--take-focus`): the
// viewer is started in the background (as `open -g` starts it, the person's app keeping the
// keyboard), then brought forward for its scenario, and the app that was frontmost before it is
// activated again when the scenario ends, however it ends. Each step checks that the viewer is
// still in front, so a scenario whose window was covered meanwhile fails by name instead of
// waiting on a window that draws nothing.

import { execFileSync, spawn } from "node:child_process";
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { readPng } from "../lib/png.mjs";
import { VIEWER } from "./identity.mjs";
import { alive, reap, record } from "./registry.mjs";
import { SCREENCAPTURE } from "./capture.mjs";

/// The code-signing identity the scratch bundle is signed with on every run: a self-signed
/// certificate of this Mac's login keychain (`signing-identity.sh` makes it). Its private key
/// stays in that keychain, never in a repository or a release.

export const SIGNING_IDENTITY = "TypeSlides E2E";

/// The identities a run signs with, the first the keychain holds: the identity's own name, then
/// "SlideGlance E2E", the name `signing-identity.sh` gave it before the products were renamed,
/// which a Mac made it under keeps until the identity is made again. The earlier name is read for
/// one release.
export const SIGNING_IDENTITIES = [SIGNING_IDENTITY, "SlideGlance E2E"];

/// How long the launcher may take to start a viewer (it gives up after 60 s itself).
const LAUNCH_TIMEOUT_MS = 75000;

/// The button that starts an app afresh where macOS asks whether to open its windows again, by its
/// whole name in the languages the lane runs in: the system asks when the app ended unexpectedly
/// while it opened them, and stands its question in place of the app's window.
const START_AFRESH = ["다시 열지 않음", "Don’t Reopen"];

/// How long a started viewer may take to open its window and publish its controls: a loaded
/// machine starts it slowly.
const LAUNCH_WAIT_MS = 60000;

/// How many times the window's pixels are asked for before the capture fails: a window that is
/// being moved, covered or minimised has no image for a moment.
const CAPTURE_TRIES = 6;

/// How long one `screencapture` may take before it counts as failed.
const CAPTURE_TIMEOUT_MS = 20000;

/// How long `codesign` may take: a keychain prompt waiting for the person is a failure, not a wait.
const SIGN_TIMEOUT_MS = 60000;

/// How long a key pressed as a person does is down: shorter than the system's repeat delay.
const PERSON_KEY_MS = 60;

/// Wraps `binary` in `<dir>/<identity.bundleName>.app` (the viewer's unless given), once per
/// lane.
export function bundle(binary, dir, identity = VIEWER) {
  const app = join(dir, `${identity.bundleName}.app`);
  const macos = join(app, "Contents", "MacOS");
  mkdirSync(macos, { recursive: true });
  copyFileSync(binary, join(macos, identity.executable));
  writeFileSync(
    join(app, "Contents", "Info.plist"),
    `<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>${identity.executable}</string>
<key>CFBundleIdentifier</key><string>${identity.bundleId}</string>
<key>CFBundleName</key><string>${identity.bundleName}</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
`,
  );
  const used = sign(app, identity.bundleId);
  console.log(`ℹ signed ${identity.bundleName}.app with the identity "${used}"`);
  return app;
}

/// The signing identity a run uses, the first of [`SIGNING_IDENTITIES`] the login keychain holds:
/// its name and the SHA-1 hash of its certificate. Throws, naming how to make the identity, when
/// none is there: an ad-hoc signature is never used instead, as it gives the bundle a new
/// identity on every build and macOS asks again for each permission (the Automation prompt for
/// QuickTime Player among them).
export function signingIdentity() {
  let listed;
  try {
    listed = execFileSync("/usr/bin/security", ["find-identity", "-p", "codesigning"], {
      encoding: "utf8",
    });
  } catch (e) {
    throw new Error(`the keychain's code-signing identities cannot be listed: ${e.message}`);
  }
  const lines = listed.split("\n");
  for (const name of SIGNING_IDENTITIES) {
    const hash = lines.find((l) => l.includes(`"${name}"`))?.match(/\b([0-9A-F]{40})\b/)?.[1];
    if (hash) return { name, hash };
  }
  throw new Error(
    `no code-signing identity "${SIGNING_IDENTITY}" in the login keychain; run ` +
      `testing/e2e/desktop/signing-identity.sh once (the desktop scenarios are not run with an ad-hoc signature)`,
  );
}

/// The SHA-1 hash of the certificate of the identity a run signs with ([`signingIdentity`]).
export function identityHash() {
  return signingIdentity().hash;
}

/// The designated requirement of a scratch bundle identified `bundleId` (the viewer's unless
/// given): its identifier and the signing certificate's hash, never the code's own hash, so
/// that macOS (TCC) sees the same client across builds.
export function designatedRequirement(hash, bundleId = VIEWER.bundleId) {
  return `designated => identifier "${bundleId}" and certificate leaf = H"${hash.toLowerCase()}"`;
}

/// Signs `app` with the signing identity, the fixed identifier `bundleId` and the
/// certificate-based designated requirement, and checks the result; answers the identity's name,
/// and throws when any step fails.
function sign(app, bundleId) {
  const { name, hash } = signingIdentity();
  try {
    execFileSync(
      "/usr/bin/codesign",
      [
        "--force",
        "--sign",
        hash,
        "--identifier",
        bundleId,
        `-r=${designatedRequirement(hash, bundleId)}`,
        app,
      ],
      { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"], timeout: SIGN_TIMEOUT_MS },
    );
    execFileSync("/usr/bin/codesign", ["--verify", "--strict", app], { stdio: "pipe" });
    const shown = execFileSync("/usr/bin/codesign", ["-d", "-r-", app], {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
    });
    if (!shown.includes(`H"${hash.toLowerCase()}"`)) {
      throw new Error(`the designated requirement does not name the certificate: ${shown.trim()}`);
    }
  } catch (e) {
    const why = e.killed
      ? `codesign did not finish in ${SIGN_TIMEOUT_MS} ms (a keychain prompt for the "${name}" key is waiting; allow it once)`
      : `${e.stderr ?? ""}${e.message}`.trim();
    throw new Error(`signing ${app} with "${name}" failed: ${why}`);
  }
  return name;
}

/// The accessibility driver over the app `pid`: one request per line, one answer per line.
class Driver {
  constructor(binary, pid) {
    this.child = spawn(binary, [String(pid)], { stdio: ["pipe", "pipe", "inherit"] });
    this.buffer = "";
    this.waiting = [];
    this.child.stdout.setEncoding("utf8");
    this.child.stdout.on("data", (chunk) => {
      this.buffer += chunk;
      let at;
      while ((at = this.buffer.indexOf("\n")) >= 0) {
        const line = this.buffer.slice(0, at);
        this.buffer = this.buffer.slice(at + 1);
        this.waiting.shift()?.(JSON.parse(line));
      }
    });
  }
  ask(request) {
    if (this.closed) return Promise.resolve({ ok: false, error: "the driver is closed" });
    // The apps the scenario lets hold the front go with every request: the driver checks the
    // front before each event it posts to the session.
    const sent = this.allow?.length ? { ...request, allow: this.allow } : request;
    return new Promise((done) => {
      this.waiting.push(done);
      this.child.stdin.write(`${JSON.stringify(sent)}\n`);
    });
  }
  close() {
    this.closed = true;
    this.child.stdin.end();
    this.child.kill();
  }
}

/// A scenario step failed: `what` it did and why.
export class StepError extends Error {}

/// The window number of the app's window in `w.windows` (the driver's list): the largest one on
/// screen, since a window on the whole screen brings an empty title strip above it that is on
/// screen too.
export function mainNumber(windows) {
  const area = (x) => x.bounds[2] * x.bounds[3];
  const on = (windows ?? []).filter((x) => x.onscreen).sort((a, b) => area(b) - area(a));
  return on[0]?.number ?? windows?.[0]?.number;
}

/// The viewer started for one scenario.
export class App {
  /// Starts the bundle with `args`, its HOME at `home` (made when absent), the app font set at
  /// `fonts`; resolves once its window is published to accessibility.
  static async start({ lane, home, args = [], env = {} }) {
    mkdirSync(home, { recursive: true });
    // The mockup frames are light and the system stays dark: the app draws light by its own
    // setting (「어둡게 모드 끄기」 on) unless the scenario wrote its own settings first.
    const data = join(home, "Library", "Application Support", lane.identity.appData);
    const settings = lane.identity.lightSettings;
    if (!existsSync(join(data, settings.file))) {
      mkdirSync(data, { recursive: true });
      writeFileSync(join(data, settings.file), settings.text);
    }
    // The app's log writes what it did with an input (TYPECORE_LOG=info): a step waits on
    // those lines (`untilLogged`), and the runner copies the log into the evidence.
    const environment = { HOME: home, TYPECORE_FONTS: lane.fonts, TYPECORE_LOG: "info", ...env };
    const before = lane.front();
    const launchArgs = [lane.app];
    for (const [k, v] of Object.entries(environment)) launchArgs.push("--env", `${k}=${v}`);
    launchArgs.push("--", ...args);
    if (lane.aborted) throw new StepError("the scenario ran out of time: no viewer is started for it any more");
    let pid;
    try {
      pid = Number(execFileSync(lane.launcher, launchArgs, { encoding: "utf8", timeout: LAUNCH_TIMEOUT_MS }).trim());
    } catch (e) {
      // A launch that timed out may still have started the viewer, whose pid was never printed:
      // it is ended by its command line before the caller tries again.
      await lane.reapUnknown();
      throw e;
    }
    // A launcher that printed no pid started nothing the lane could name; pid 0 would be this
    // process's own group.
    if (!Number.isInteger(pid) || pid <= 0) throw new StepError(`the launcher printed no pid for ${lane.app}`);
    record(pid, process.pid, lane.identity);
    lane.started.add(pid);
    const app = new App(lane, pid, home, before);
    try {
      await app.until("the window opens", async () => !(await app.startAfresh()) && (await app.window()).ok, LAUNCH_WAIT_MS);
      await app.driver.ask({ op: "activate", pid });
      lane.bursts.push({ pid, started: Date.now() });
      // AccessKit builds the tree on the first query; the frame after it publishes the nodes.
      await app.until("the window publishes its controls", async () => {
        if (await app.startAfresh()) return false;
        const found = await app.driver.ask({ op: "find", match: { role: "AXButton" } });
        return found.ok;
      }, LAUNCH_WAIT_MS);
    } catch (e) {
      // A viewer that never came up is not the caller's to stop: it would stay as a window.
      await app.stop();
      throw e;
    }
    return app;
  }

  constructor(lane, pid, home, front) {
    this.lane = lane;
    this.pid = pid;
    this.home = home;
    this.front = front;
    this.driver = new Driver(lane.driver, pid);
  }

  /// Answers macOS's question whether to open the app's windows again, when it stands, and says so
  /// in the run's log; whether it stood.
  async startAfresh() {
    for (const name of START_AFRESH) {
      const match = { role: "AXButton", name };
      if (!(await this.find(match))) continue;
      const r = await this.driver.ask({ op: "press", match });
      console.log(`ℹ macOS asked whether to open the windows of pid ${this.pid} again: 「${name}」${r.ok ? "" : ` not pressed (${r.error ?? r.code})`}`);
      return true;
    }
    return false;
  }

  /// Lets the app named `name` take the front from the viewer from now on: the system's media
  /// player, which comes to the front for a video.
  allowFront(name) {
    this.fronts = [...(this.fronts ?? []), name];
    if (this.driver) this.driver.allow = this.fronts;
  }

  /// Before a step posts input or takes a picture: when another app holds the front, the step
  /// fails by that app's name and nothing is posted. The viewer is never brought forward again:
  /// the app in front is a person's, and input posted then reaches that person's window.
  async ensureFront(step) {
    const now = await this.driver.ask({ op: "front" });
    if (now.pid === this.pid || (this.fronts ?? []).includes(now.name)) return;
    throw new StepError(`${step}: ${now.name} is in front, not the viewer: nothing was posted`);
  }

  /// Fails when the viewer is no longer the frontmost app: its window may be covered, and a
  /// covered window draws and publishes nothing.
  async checkFocus(step) {
    const now = await this.driver.ask({ op: "front" });
    if (now.pid !== this.pid && !(this.fronts ?? []).includes(now.name)) {
      throw new StepError(`${step}: ${now.name} took the front from the viewer`);
    }
  }

  /// Polls `check` until it is truthy, `ms` at most; fails naming `what`.
  async until(what, check, ms = 20000) {
    const end = Date.now() + ms;
    let last;
    while (Date.now() < end) {
      try {
        last = await check();
        if (last) return last;
      } catch (e) {
        if (e instanceof StepError) throw e;
        last = e;
      }
      await sleep(100);
    }
    throw new StepError(`waited ${ms} ms for ${what}${last instanceof Error ? `: ${last.message}` : ""}`);
  }

  window() {
    return this.driver.ask({ op: "window" });
  }

  tree() {
    return this.driver.ask({ op: "tree" });
  }

  /// The first node `match` selects, or null.
  async find(match, nth = 0) {
    const r = await this.driver.ask({ op: "find", match, nth });
    return r.ok ? r.node : null;
  }

  /// Every node `match` selects (walked from one tree read).
  async all(match) {
    const out = [];
    const t = await this.tree();
    const walk = (n, chain) => {
      if (fits(n, match, chain)) out.push(n);
      for (const c of n.children ?? []) walk(c, [...chain, n]);
    };
    for (const r of t.roots ?? []) walk(r, []);
    return out;
  }

  /// Waits until `match` selects a node, and returns it.
  waitFor(match, what, ms) {
    return this.until(what ?? `a node ${JSON.stringify(match)}`, () => this.find(match), ms);
  }

  /// Waits until `match` selects nothing.
  async waitGone(match, what, ms) {
    await this.until(what ?? `no node ${JSON.stringify(match)}`, async () => !(await this.find(match)), ms);
  }

  async press(match, nth = 0, step) {
    const r = await this.driver.ask({ op: "press", match, nth });
    if (!r.ok) throw new StepError(`${step ?? "press"} ${JSON.stringify(match)}: ${r.error ?? r.code}`);
    await this.checkFocus(step ?? `press ${JSON.stringify(match)}`);
  }

  async set(match, value, step) {
    const r = await this.driver.ask(
      typeof value === "number" ? { op: "set", match, number: value } : { op: "set", match, value },
    );
    if (!r.ok) throw new StepError(`${step ?? "set"} ${JSON.stringify(match)}: ${r.error ?? r.code}`);
    await this.checkFocus(step ?? `set ${JSON.stringify(match)}`);
  }

  async focus(match, step) {
    const r = await this.driver.ask({ op: "focus", match });
    if (!r.ok) throw new StepError(`${step ?? "focus"} ${JSON.stringify(match)}: ${r.error ?? r.code}`);
    await this.checkFocus(step ?? `focus ${JSON.stringify(match)}`);
  }

  /// Posts the key `code` (a macOS virtual key code) with `mods` to the app's process.
  async key(code, mods = [], step) {
    await this.ensureFront(step ?? `key ${code}`);
    await this.driver.ask({ op: "key", code, mods });
    await this.checkFocus(step ?? `key ${mods.join("+")}${mods.length ? "+" : ""}${code}`);
  }

  /// Holds the key `code` down for `ms`, posted to the session as a keyboard's keys are (the
  /// system offers the accents of a held letter only then): the app receives the key and the
  /// repeats of a held key. The driver checks that the app is in front before every event.
  async hold(code, ms, mods = [], step) {
    await this.ensureFront(step ?? `hold ${code}`);
    const r = await this.driver.ask({ op: "hold", code, ms, mods });
    if (!r.ok) throw new StepError(`${step ?? `hold ${code}`}: ${r.error ?? "not posted"}`);
    await this.checkFocus(step ?? `hold ${code} for ${ms} ms`);
  }

  /// Presses the key `code` as a person does: it goes to whichever app has the keyboard, so a step
  /// that rests on who has it uses this one (`key` reaches the app's process also when it has not).
  /// The driver presses nothing unless the app, or one let in front (`allowFront`), is in front.
  async personKey(code, mods = [], step) {
    const r = await this.driver.ask({ op: "hold", code, ms: PERSON_KEY_MS, mods });
    if (!r.ok) throw new StepError(`${step ?? `a person's key ${code}`}: ${r.error ?? "not posted"}`);
  }

  /// Posts the key `code` with `mods` to the process `pid`: a window the app shows that another
  /// process draws, as the system's file panel on macOS 26.
  async keyTo(pid, code, mods = [], step) {
    const r = await this.driver.ask({ op: "key", code, mods, pid });
    if (!r.ok) throw new StepError(`${step ?? `key ${code}`} to pid ${pid}: not posted`);
  }

  /// Moves the pointer to the screen point (x, y), or with `click` presses and releases the left
  /// button where it stands and answers how long it was down in milliseconds.
  async pointer(x, y, click = false, step, secondary = false, mods = []) {
    await this.ensureFront(step ?? `pointer at ${x},${y}`);
    const r = await this.driver.ask({ op: "pointer", x, y, click, secondary, mods });
    if (!r.ok) throw new StepError(`${step ?? "pointer"} at ${x},${y}: ${r.error ?? "not posted"}`);
    await this.checkFocus(step ?? `pointer at ${x},${y}`);
    return r.pressMs;
  }

  /// Presses the left button `count` times in a row (2: a double click) at the screen point
  /// (x, y), where the pointer was moved first.
  async clicks(x, y, count, step) {
    await this.ensureFront(step ?? `${count} clicks at ${x},${y}`);
    const r = await this.driver.ask({ op: "clicks", x, y, count });
    if (!r.ok) throw new StepError(`${step ?? "clicks"} at ${x},${y}: ${r.error ?? "not posted"}`);
    await this.checkFocus(step ?? `${count} clicks at ${x},${y}`);
  }

  /// Drags with the left button from the screen point `from` to `to`, `mods` (`cmd`, `shift`,
  /// `alt`, `ctrl`) held from the press to the release.
  async drag(from, to, step, mods = []) {
    await this.ensureFront(step ?? `drag ${from} to ${to}`);
    const r = await this.driver.ask({ op: "drag", x: from[0], y: from[1], x2: to[0], y2: to[1], mods });
    if (!r.ok) throw new StepError(`${step ?? "drag"} ${from} to ${to}: ${r.error ?? "not posted"}`);
    await this.checkFocus(step ?? `drag ${from} to ${to}`);
  }

  /// Drags with the left button through the screen points `points` ([[x, y], ...]); with
  /// `release` false the button stays down at the last point (`release` lets it go there).
  async path(points, step, release = true, gapMs = 30) {
    await this.ensureFront(step ?? `a path of ${points.length} points`);
    const r = await this.driver.ask({ op: "path", points, release, gapMs });
    if (!r.ok) throw new StepError(`${step ?? "path"} of ${points.length} points: ${r.error ?? "not posted"}`);
    await this.checkFocus(step ?? `a path of ${points.length} points`);
  }

  /// Lets the left button go at the screen point (x, y), after a `path` that held it.
  async release(x, y, step) {
    await this.ensureFront(step ?? `release at ${x},${y}`);
    const r = await this.driver.ask({ op: "button", x, y, down: false });
    if (!r.ok) throw new StepError(`${step ?? "release"} at ${x},${y}: not posted`);
    await this.checkFocus(step ?? `release at ${x},${y}`);
  }

  async resize(w, h) {
    const r = await this.driver.ask({ op: "resize", w, h });
    if (!r.ok) throw new StepError(`resize to ${w}x${h}: ${r.code}`);
    await this.checkFocus(`resize to ${w}x${h}`);
    return r.frame;
  }

  async move(x, y) {
    const r = await this.driver.ask({ op: "move", x, y });
    if (!r.ok) throw new StepError(`move to ${x},${y}: ${r.code}`);
    return r.frame;
  }

  /// Every text the window publishes, with its rectangle in window points: each node's
  /// title, value, description and help.
  async texts() {
    const w = (await this.window()).frame;
    const out = [];
    const t = await this.tree();
    const walk = (n) => {
      if (n.role === "AXMenuBar") return;
      for (const text of [n.title, n.value, n.description, n.help]) {
        if (text && n.frame && n.frame[2] > 0) {
          out.push({ text, rect: [n.frame[0] - w[0], n.frame[1] - w[1], n.frame[2], n.frame[3]] });
        }
      }
      for (const c of n.children ?? []) walk(c);
    };
    for (const r of t.roots ?? []) walk(r);
    return out;
  }

  /// The window's own pixels (by its window number, never the screen), as { image, scale,
  /// frame, texts } with `frame` in points and the texts the window publishes; written to
  /// `file`.
  async capture(file) {
    await this.ensureFront("capture");
    let w = await this.window();
    let number = mainNumber(w.windows);
    if (!number) throw new StepError("capture: the window has no window number");
    for (let tries = 1; ; tries++) {
      try {
        execFileSync(SCREENCAPTURE, ["-x", "-o", `-l${number}`, file], { timeout: CAPTURE_TIMEOUT_MS });
        break;
      } catch (e) {
        if (tries >= CAPTURE_TRIES) {
          const front = await this.driver.ask({ op: "front" });
          throw new StepError(`capture: the window ${number} gave no image in ${CAPTURE_TRIES} tries (front: ${front.name}, the viewer's windows: ${JSON.stringify(w.windows)}): ${e.message}`);
        }
        // The window's number is read anew (the system makes no image of a window that has
        // changed its number); a window behind another app's fails the capture by name.
        await this.ensureFront(`capture retry ${tries}`);
        await sleep(300 * tries);
        w = await this.window();
        number = mainNumber(w.windows) ?? number;
      }
    }
    const image = readPng(file);
    const [, , width] = w.frame;
    return { image, scale: image.width / width, frame: w.frame, file, texts: await this.texts() };
  }

  /// The app's windows on the screen: their window numbers, bounds (points) and titles.
  async windows() {
    const w = await this.driver.ask({ op: "window" });
    return (w.windows ?? []).filter((x) => x.onscreen);
  }

  /// The panels of the app that stand over its windows, as the system's print window does.
  async panels() {
    const w = await this.driver.ask({ op: "window" });
    return (w.panels ?? []).filter((x) => x.onscreen && x.bounds[3] > 40);
  }

  /// The pixels of the app's on-screen window `win` (one of [`App.windows`]), written to `file`,
  /// with every text the app publishes inside it in that window's points: a window other than
  /// the main one (the slide show beside the presenter view) read as `capture` reads the main.
  async captureWindow(win, file) {
    // A window moving onto a display of its own has no image until the move ends; a window on
    // the whole of an added display may give none by its number at all, and is read from the
    // screen where it stands (its pixels alone: it covers that display).
    for (let tries = 0; ; tries++) {
      try {
        this.captureNumber(win.number, file);
        break;
      } catch (e) {
        if (tries >= 4) {
          this.captureScreen(win.bounds, file);
          break;
        }
        await sleep(250);
      }
    }
    const image = readPng(file);
    const [x, y, w, h] = win.bounds;
    const texts = [];
    const walk = (n) => {
      if (n.role === "AXMenuBar") return;
      const f = n.frame;
      if (f && f[2] > 0 && f[0] >= x - 1 && f[1] >= y - 1 && f[0] + f[2] <= x + w + 1 && f[1] + f[3] <= y + h + 1) {
        for (const text of [n.title, n.value, n.description, n.help]) {
          if (text) texts.push({ text, rect: [f[0] - x, f[1] - y, f[2], f[3]] });
        }
      }
      for (const c of n.children ?? []) walk(c);
    };
    for (const r of (await this.tree()).roots ?? []) walk(r);
    return { image, scale: image.width / w, frame: win.bounds, file, texts };
  }

  /// The pixels the displays show within `bounds` (x, y, width, height in points), whatever
  /// stands there, written to `file`.
  captureScreen([x, y, w, h], file) {
    execFileSync(SCREENCAPTURE, ["-x", `-R${x},${y},${w},${h}`, file], { timeout: CAPTURE_TIMEOUT_MS });
    return file;
  }

  /// The pixels of the window numbered `number`, written to `file`.
  captureNumber(number, file) {
    execFileSync(SCREENCAPTURE, ["-x", "-o", `-l${number}`, file], { timeout: CAPTURE_TIMEOUT_MS });
    return file;
  }

  /// Asks the app to quit through its menu bar's 「종료」 row (the system's), and waits for the
  /// process to end; kills it when it does not.
  async quit(quitName) {
    const row = await this.find({ role: "AXMenuItem", name: quitName });
    if (row) await this.driver.ask({ op: "press", match: { role: "AXMenuItem", name: quitName } });
    const end = Date.now() + 10000;
    while (Date.now() < end && alive(this.pid)) await sleep(100);
    await this.stop();
  }

  /// Ends the app and the driver, whatever state they are in.
  async stop() {
    if (!this.driver.closed) {
      await this.driver.ask({ op: "activate", pid: this.front.pid });
      this.driver.close();
    }
    // Ended by its pid after its command line has been read back as the lane's app.
    await reap(this.pid, this.lane.identity);
    this.lane.started.delete(this.pid);
  }

  /// The app's log as its files in the app data's `logs` folder hold it now, the file being
  /// written last; "" when there is none.
  logText() {
    const folder = join(this.home, "Library", "Application Support", this.lane.identity.appData, "logs");
    if (!existsSync(folder)) return "";
    const stem = `${this.lane.identity.logStem}_r`;
    return readdirSync(folder)
      .filter((f) => f.startsWith(stem) && f.endsWith(".log"))
      .sort((a, b) => (a.includes("CURRENT") ? 1 : b.includes("CURRENT") ? -1 : a.localeCompare(b)))
      .map((f) => readFileSync(join(folder, f), "utf8"))
      .join("");
  }

  /// Where the log ends now: a later `untilLogged` reads only the lines written after it.
  logMark() {
    return this.logText().length;
  }

  /// Waits, `ms` at most, until the app has written a line matching `pattern` after `mark`
  /// (`logMark`); resolves to that line. Fails naming `what`.
  async untilLogged(what, pattern, mark = 0, ms = 10000) {
    return this.until(what, async () => {
      const lines = this.logText().slice(mark).split("\n");
      return lines.find((l) => pattern.test(l)) ?? null;
    }, ms);
  }

  /// A file of the app data folder, or null when it is not there.
  appData(name) {
    const file = join(this.home, "Library", "Application Support", this.lane.identity.appData, name);
    return existsSync(file) ? readFileSync(file, "utf8") : null;
  }
}

/// Whether `node` (with its ancestors `chain`) meets `match`, as the driver's `find` reads it.
export function fits(node, match, chain = []) {
  // A file's name reaches the window as the file system gives it, which on macOS is decomposed
  // (NFD) Hangul: names and words are compared composed.
  const nfc = (s) => (typeof s === "string" ? s.normalize("NFC") : s);
  const title = nfc(node.title ?? "");
  const description = nfc(node.description ?? "");
  const value = nfc(node.value ?? "");
  match = Object.fromEntries(Object.entries(match).map(([k, v]) => [k, nfc(v)]));
  if (match.role && node.role !== match.role) return false;
  if (match.name !== undefined && title !== match.name && description !== match.name) return false;
  if (match.lead !== undefined && ![title, description].some((s) => s === match.lead || s.startsWith(`${match.lead}, `))) {
    return false;
  }
  if (match.value !== undefined && value !== match.value) return false;
  if (
    match.contains !== undefined &&
    ![title, description, value].some((s) => s.includes(match.contains))
  ) {
    return false;
  }
  if (match.enabled !== undefined && (node.enabled ?? true) !== match.enabled) return false;
  if (match.under && !chain.some((a) => fits(a, match.under, []))) return false;
  return true;
}

export { alive };

export function removeTree(dir) {
  rmSync(dir, { recursive: true, force: true });
}
