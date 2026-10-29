// What every desktop scenario shares: the driver and the launcher compiled once, the release
// binary wrapped in a scratch app bundle, the app font set, the way the lane shares the screen
// (app.mjs) and the apps it started, which `close` ends whatever happened.

import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { alive, bundle } from "./app.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));

/// Compiles the helpers into `scratch` (the Swift driver and launcher, the Objective-C virtual
/// display) and wraps `binary`.
export function desktopLane({ binary, scratch, fonts }) {
  mkdirSync(scratch, { recursive: true });
  const driver = join(scratch, "ax-driver");
  const launcher = join(scratch, "launch");
  execFileSync("swiftc", ["-O", join(HERE, "ax-driver.swift"), "-o", driver]);
  execFileSync("swiftc", ["-O", join(HERE, "launch.swift"), "-o", launcher]);
  // The system lets a virtual display be made only by a binary it has seen make one: a rebuilt
  // binary, even byte-identical, hangs in CGVirtualDisplay's initialiser. So the helper is built
  // once into a cache that outlives the lane and kept (SLIDEGLANCE_E2E_VIRTUAL_DISPLAY names
  // another one).
  const virtualDisplay =
    process.env.SLIDEGLANCE_E2E_VIRTUAL_DISPLAY ??
    join(homedir(), "Library", "Caches", "dev.slideglance.e2e", "virtual-display");
  if (!existsSync(virtualDisplay)) {
    mkdirSync(dirname(virtualDisplay), { recursive: true });
    execFileSync("clang", ["-O2", "-fobjc-arc", "-framework", "Foundation", "-framework", "CoreGraphics", join(HERE, "virtual-display.m"), "-o", virtualDisplay]);
  }
  const lane = {
    app: bundle(binary, scratch),
    driver,
    launcher,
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
    /// Ends every app the lane started that is still running.
    close() {
      for (const pid of lane.started) {
        if (alive(pid)) {
          try {
            process.kill(pid, "SIGKILL");
          } catch {
            // Gone between the check and the kill.
          }
        }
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
