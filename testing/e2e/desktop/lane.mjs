// What every desktop scenario shares: the driver and the launcher compiled once, the release
// binary wrapped in a scratch app bundle, the app font set, the way the lane shares the screen
// (app.mjs) and the apps it started, which `close` ends whatever happened.

import { execFileSync } from "node:child_process";
import { mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { alive, bundle } from "./app.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));

/// Compiles the Swift helpers into `scratch` and wraps `binary`.
export function desktopLane({ binary, scratch, fonts }) {
  mkdirSync(scratch, { recursive: true });
  const driver = join(scratch, "ax-driver");
  const launcher = join(scratch, "launch");
  execFileSync("swiftc", ["-O", join(HERE, "ax-driver.swift"), "-o", driver]);
  execFileSync("swiftc", ["-O", join(HERE, "launch.swift"), "-o", launcher]);
  const lane = {
    app: bundle(binary, scratch),
    driver,
    launcher,
    fonts,
    scratch,
    started: new Set(),
    bursts: [],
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
    },
  };
  return lane;
}
