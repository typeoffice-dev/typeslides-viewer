// One scenario's run and its record, the form `results.json` holds: the same for a scenario the
// lane runs itself and one a worker process runs.

import { cpus, loadavg } from "node:os";

/// Runs `fn(record)` as the scenario `id`; resolves to its record.
export async function recordOf(id, fn) {
  const started = Date.now();
  const record = { id, load_percent: Math.round((loadavg()[0] / cpus().length) * 100), notes: [] };
  try {
    await fn(record);
    record.result = "pass";
  } catch (e) {
    record.result = "fail";
    record.error = e?.stack ?? String(e);
  }
  record.ms = Date.now() - started;
  return record;
}

/// The line the lane prints for a finished record.
export function recordLine(record) {
  return `${record.result === "pass" ? "✔" : "✖"} ${record.id} ${record.ms} ms${record.error ? `\n    ${record.error.split("\n")[0]}` : ""}`;
}

/// The record of a scenario whose worker ended under it, for the reason `crashed`.
export function crashedRecord(id, crashed) {
  return { id, load_percent: Math.round((loadavg()[0] / cpus().length) * 100), notes: [], result: "fail", error: crashed, ms: 0 };
}
