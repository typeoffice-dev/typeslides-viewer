// What every desktop scenario shares: the driver and the launcher compiled once, the release
// binary wrapped in a scratch app bundle, the app font set, the way the lane shares the screen
// (app.mjs) and the apps it started, which `close` ends whatever happened. The lane wraps the
// viewer unless an `identity` (identity.mjs) names another app.

import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { bundle } from "./app.mjs";
import { VIEWER } from "./identity.mjs";
import { commandLine, forget, isLaneViewer, leftRunning, reap } from "./registry.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));

/// Compiles the helpers into `scratch` (the Swift driver and launcher, the Objective-C virtual
/// display) and wraps `binary` as the app `identity` names.
export function desktopLane({ binary, scratch, fonts, identity = VIEWER }) {
  mkdirSync(scratch, { recursive: true });
  const driver = join(scratch, "ax-driver");
  const launcher = join(scratch, "launch");
  execFileSync("swiftc", ["-O", join(HERE, "ax-driver.swift"), "-o", driver]);
  execFileSync("swiftc", ["-O", join(HERE, "launch.swift"), "-o", launcher]);
  const handlers = join(scratch, "handlers");
  execFileSync("swiftc", ["-O", join(HERE, "handlers.swift"), "-o", handlers]);
  // The system lets a virtual display be made only by a binary it has seen make one: a rebuilt
  // binary, even byte-identical, hangs in CGVirtualDisplay's initialiser. So the helper is built
  // once into a cache that outlives the lane and kept (TYPESLIDES_E2E_VIRTUAL_DISPLAY names
  // another one).
  const virtualDisplay =
    process.env.TYPESLIDES_E2E_VIRTUAL_DISPLAY ??
    join(homedir(), "Library", "Caches", "dev.typeoffice.typeslides.e2e", "virtual-display");
  if (!existsSync(virtualDisplay)) {
    mkdirSync(dirname(virtualDisplay), { recursive: true });
    execFileSync("clang", ["-O2", "-fobjc-arc", "-framework", "Foundation", "-framework", "CoreGraphics", join(HERE, "virtual-display.m"), "-o", virtualDisplay]);
  }
  const lane = {
    app: bundle(binary, scratch, identity),
    identity,
    binary,
    driver,
    launcher,
    handlers,
    fonts,
    scratch,
    started: new Set(),
    bursts: [],
    displays: new Set(),
    /// Adds a display `width` by `height` points for as long as the scenario needs it; resolves
    /// once the system lists it, with `stop` that removes it (the lane's `close` removes any
    /// left).
    async addDisplay(width, height) {
      const child = spawn(virtualDisplay, [String(width), String(height)], { stdio: ["pipe", "pipe", "pipe"] });
      lane.displays.add(child);
      const id = await new Promise((resolve, reject) => {
        let out = "";
        let err = "";
        const timer = setTimeout(() => reject(new Error("the virtual display never came up")), 15000);
        child.stdout.on("data", (d) => {
          out += d;
          if (out.includes("\n")) {
            clearTimeout(timer);
            resolve(Number(out.trim()));
          }
        });
        child.stderr.on("data", (d) => (err += d));
        child.on("exit", (code) => {
          clearTimeout(timer);
          reject(new Error(`the virtual display ended (${code}): ${err.trim()}`));
        });
      });
      // The system places the new display among the others and tells the apps; a window asked for
      // before then is placed on the displays it knew.
      await new Promise((r) => setTimeout(r, 3000));
      return {
        id,
        async stop() {
          if (child.exitCode !== null) return;
          const ended = new Promise((resolve) => child.on("exit", resolve));
          child.stdin.end();
          const timer = setTimeout(() => child.kill("SIGKILL"), 5000);
          await ended;
          clearTimeout(timer);
          lane.displays.delete(child);
          // The system rearranges the screens when one goes: the next scenario starts after it.
          await new Promise((r) => setTimeout(r, 3000));
        },
      };
    },
    /// The frontmost app now, as the driver reads it.
    front() {
      const out = execFileSync(driver, [String(process.pid)], {
        input: '{"op":"front"}\n',
        encoding: "utf8",
      });
      return JSON.parse(out);
    },
    /// Every other app's on-screen window and every display, as the driver reads them.
    screen() {
      const out = execFileSync(driver, [String(process.pid)], {
        input: '{"op":"onscreen"}\n{"op":"screens"}\n',
        encoding: "utf8",
      });
      const [windows, screens] = out.trim().split("\n").map((l) => JSON.parse(l));
      return { windows: windows.windows, screens: screens.screens };
    },
    /// Ends every viewer this lane process launched that is still running (by its pid, after its
    /// command line has been read back), and every viewer a launch left unrecorded; returns what
    /// was ended, as { pid, command }.
    async sweep() {
      const ended = [];
      for (const pid of [...lane.started]) {
        const r = await reap(pid, identity);
        if (r.result === "killed") ended.push({ pid, command: r.command });
      }
      lane.started.clear();
      for (const { pid } of leftRunning(process.pid, { identity })) {
        const r = await reap(pid, identity);
        if (r.result === "killed") ended.push({ pid, command: r.command });
      }
      // A display a scenario added and did not remove would stay for the next scenarios.
      for (const child of lane.displays) {
        if (child.exitCode === null) child.kill("SIGKILL");
      }
      lane.displays.clear();
      return ended;
    },
    /// The lane as one scenario sees it: the same lane, with a flag the lane raises when the
    /// scenario runs out of time, after which no viewer is started for it.
    scope() {
      const scoped = Object.create(lane);
      scoped.aborted = false;
      return scoped;
    },
    /// Ends the running viewers this lane did not record as started (a launch that gave no pid).
    async reapUnknown() {
      for (const { pid } of leftRunning(process.pid, { identity })) {
        if (!lane.started.has(pid)) await reap(pid, identity);
      }
    },
    /// The viewers an earlier lane left running, as { pid, command }.
    strays() {
      return leftRunning(process.pid, { earlier: true, identity });
    },
    /// Ends every app the lane started that is still running (synchronously: it runs on the
    /// signals that end the lane), then the displays it added.
    close() {
      for (const pid of lane.started) {
        const command = commandLine(pid);
        if (isLaneViewer(command, identity)) {
          try {
            process.kill(pid, "SIGKILL");
          } catch {
            // Gone between the check and the kill.
          }
        }
        forget(pid, identity);
      }
      lane.started.clear();
      for (const child of lane.displays) {
        if (child.exitCode === null) child.kill("SIGKILL");
      }
      lane.displays.clear();
    },
  };
  return lane;
}
