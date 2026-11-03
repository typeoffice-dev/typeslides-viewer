// The viewers the desktop lane has launched, recorded by pid on disk the moment they start, so
// that a lane that dies without closing them (a kill, a crash, a time-out of its caller) leaves a
// record the next lane acts on. A pid is only ever ended after its command line has been read
// back and names the lane's scratch bundle: a pid the system handed to another program since is
// never touched.

import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";

/// What every command line of the lane's viewer holds: the scratch bundle's executable.
const EXECUTABLE = "SlideGlance Viewer E2E.app/Contents/MacOS/slideglance-viewer";

/// The shipped app bundle the `desktop/bundle` scenario makes in a folder of the lane's scratch
/// (`<scratch>/001-bundle/SlideGlance Viewer.app`); an app installed anywhere else is never the
/// lane's.
const SHIPPED = /\/scratch\/\d+-bundle\/SlideGlance Viewer\.app\/Contents\/MacOS\/slideglance-viewer(\s|$)/;

/// The folder of the records, one file per launched pid (cached beside the virtual display).
const FOLDER = join(homedir(), "Library", "Caches", "dev.slideglance.e2e", "viewers");

/// Whether the process `pid` exists.
export function alive(pid) {
  if (!Number.isInteger(pid) || pid <= 0) return false;
  try {
    process.kill(pid, 0);
    return true;
  } catch (e) {
    // EPERM: the process exists and belongs to another user.
    return e.code === "EPERM";
  }
}

/// The command line of the process `pid`, or null when it is not running.
export function commandLine(pid) {
  if (!Number.isInteger(pid) || pid <= 0) return null;
  try {
    const line = execFileSync("/bin/ps", ["-o", "command=", "-p", String(pid)], { encoding: "utf8" }).trim();
    return line || null;
  } catch {
    // ps exits non-zero for a pid that is gone.
    return null;
  }
}

/// Whether `command` is the lane's viewer.
export function isLaneViewer(command) {
  return typeof command === "string" && (command.includes(EXECUTABLE) || SHIPPED.test(command));
}

/// The record file of `pid`.
function recordFile(pid) {
  return join(FOLDER, `${pid}.json`);
}

/// Records the viewer `pid` that the lane process `owner` has just launched.
export function record(pid, owner) {
  mkdirSync(FOLDER, { recursive: true });
  const entry = { pid, owner, started: Date.now(), command: commandLine(pid) };
  writeFileSync(recordFile(pid), `${JSON.stringify(entry)}\n`);
}

/// Drops the record of `pid`.
export function forget(pid) {
  rmSync(recordFile(pid), { force: true });
}

/// Ends the viewer `pid` with SIGKILL when its command line is the lane's viewer, waits for it to
/// go and drops its record. Returns what was done: "gone" (not running), "foreign" (running, but
/// not the lane's viewer: left alone) or "killed" (with the command line it had).
export async function reap(pid) {
  const command = commandLine(pid);
  if (command === null) {
    forget(pid);
    return { pid, result: "gone" };
  }
  if (!isLaneViewer(command)) {
    forget(pid);
    return { pid, result: "foreign", command };
  }
  try {
    process.kill(pid, "SIGKILL");
  } catch (e) {
    if (e.code !== "ESRCH") throw e;
  }
  const end = Date.now() + 5000;
  while (alive(pid) && Date.now() < end) await new Promise((done) => setTimeout(done, 50));
  forget(pid);
  return { pid, result: "killed", command };
}

/// Every running process whose command line is the lane's viewer, as { pid, command }.
function running() {
  const listed = execFileSync("/bin/ps", ["-axo", "pid=,command="], { encoding: "utf8", maxBuffer: 1 << 26 });
  const found = [];
  for (const line of listed.split("\n")) {
    const m = line.match(/^\s*(\d+)\s+(.*)$/);
    if (m && isLaneViewer(m[2])) found.push({ pid: Number(m[1]), command: m[2] });
  }
  return found;
}

/// The running viewers that no other live lane process owns, as { pid, command }: the ones
/// `self` (this lane process) launched and the ones nobody recorded while no other lane lives.
/// With `earlier` the viewers `self` launched are left out: what an earlier lane left behind.
export function leftRunning(self, { earlier = false } = {}) {
  const owned = new Map();
  if (existsSync(FOLDER)) {
    for (const name of readdirSync(FOLDER)) {
      try {
        const entry = JSON.parse(readFileSync(join(FOLDER, name), "utf8"));
        owned.set(entry.pid, entry);
      } catch {
        // A record cut short by a kill: it names no pid, so the running list below finds the viewer.
        rmSync(join(FOLDER, name), { force: true });
      }
    }
  }
  const otherLane = [...owned.values()].some((e) => e.owner !== self && alive(e.owner) && alive(e.pid));
  return running().filter(({ pid }) => {
    const entry = owned.get(pid);
    if (entry?.owner === self) return !earlier;
    if (entry) return !alive(entry.owner);
    return !otherLane;
  });
}
