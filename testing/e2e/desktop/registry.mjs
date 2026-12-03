// The apps the desktop lane has launched, recorded by pid on disk the moment they start, so
// that a lane that dies without closing them (a kill, a crash, a time-out of its caller) leaves a
// record the next lane acts on. A pid is only ever ended after its command line has been read
// back and names the lane's scratch bundle: a pid the system handed to another program since is
// never touched. Every function takes the lane's identity (identity.mjs), the viewer's unless
// given, so the records and the command lines of one app's lane never name another's.

import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { VIEWER, laneExecutable } from "./identity.mjs";

/// The folder of the records of `identity`'s lane, one file per launched pid (cached beside the
/// virtual display).
function folder(identity) {
  return join(homedir(), "Library", "Caches", "dev.typeoffice.typeslides.e2e", identity.records);
}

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

/// Whether `command` is the app of `identity`'s lane.
export function isLaneViewer(command, identity = VIEWER) {
  return (
    typeof command === "string" &&
    (command.includes(laneExecutable(identity)) || (identity.shipped?.test(command) ?? false))
  );
}

/// The record file of `pid`.
function recordFile(pid, identity) {
  return join(folder(identity), `${pid}.json`);
}

/// Records the app `pid` that the lane process `owner` has just launched.
export function record(pid, owner, identity = VIEWER) {
  mkdirSync(folder(identity), { recursive: true });
  const entry = { pid, owner, started: Date.now(), command: commandLine(pid) };
  writeFileSync(recordFile(pid, identity), `${JSON.stringify(entry)}\n`);
}

/// Drops the record of `pid`.
export function forget(pid, identity = VIEWER) {
  rmSync(recordFile(pid, identity), { force: true });
}

/// Ends the app `pid` with SIGKILL when its command line is the lane's app, waits for it to go
/// and drops its record. Returns what was done: "gone" (not running), "foreign" (running, but
/// not the lane's app: left alone) or "killed" (with the command line it had).
export async function reap(pid, identity = VIEWER) {
  const command = commandLine(pid);
  if (command === null) {
    forget(pid, identity);
    return { pid, result: "gone" };
  }
  if (!isLaneViewer(command, identity)) {
    forget(pid, identity);
    return { pid, result: "foreign", command };
  }
  try {
    process.kill(pid, "SIGKILL");
  } catch (e) {
    if (e.code !== "ESRCH") throw e;
  }
  const end = Date.now() + 5000;
  while (alive(pid) && Date.now() < end) await new Promise((done) => setTimeout(done, 50));
  forget(pid, identity);
  return { pid, result: "killed", command };
}

/// Every running process whose command line is the app of `identity`'s lane, as { pid, command }.
function running(identity) {
  const listed = execFileSync("/bin/ps", ["-axo", "pid=,command="], { encoding: "utf8", maxBuffer: 1 << 26 });
  const found = [];
  for (const line of listed.split("\n")) {
    const m = line.match(/^\s*(\d+)\s+(.*)$/);
    if (m && isLaneViewer(m[2], identity)) found.push({ pid: Number(m[1]), command: m[2] });
  }
  return found;
}

/// The running apps of `identity`'s lane that no other live lane process owns, as { pid,
/// command }: the ones `self` (this lane process) launched and the ones nobody recorded while no
/// other lane lives. With `earlier` the apps `self` launched are left out: what an earlier lane
/// left behind.
export function leftRunning(self, { earlier = false, identity = VIEWER } = {}) {
  const owned = new Map();
  const records = folder(identity);
  if (existsSync(records)) {
    for (const name of readdirSync(records)) {
      try {
        const entry = JSON.parse(readFileSync(join(records, name), "utf8"));
        owned.set(entry.pid, entry);
      } catch {
        // A record cut short by a kill: it names no pid, so the running list below finds the app.
        rmSync(join(records, name), { force: true });
      }
    }
  }
  const otherLane = [...owned.values()].some((e) => e.owner !== self && alive(e.owner) && alive(e.pid));
  return running(identity).filter(({ pid }) => {
    const entry = owned.get(pid);
    if (entry?.owner === self) return !earlier;
    if (entry) return !alive(entry.owner);
    return !otherLane;
  });
}
