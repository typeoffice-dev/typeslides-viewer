// One worker process of lib/pool.mjs: it loads the runner module named on its command line,
// opens it with the data sent, and runs the items sent one at a time, keeping what each prints
// for the parent to print in the items' order.

import { format } from "node:util";

const runner = await import(process.argv[2]);
let session = null;
let log = null;

for (const name of ["log", "warn", "error"]) {
  const print = console[name].bind(console);
  console[name] = (...args) => {
    if (log === null) print(...args);
    else log.push(format(...args));
  };
}

async function close() {
  await session?.close();
  session = null;
  process.exit(0);
}

process.on("message", async (message) => {
  if (message.type === "open") {
    try {
      session = await runner.open(message.data, message.slot);
      process.send({ type: "ready" });
    } catch (e) {
      process.send({ type: "failed", error: e?.stack ?? String(e) });
    }
  } else if (message.type === "run") {
    log = [];
    const result = await session.run(message.item, message.index);
    const text = log.join("\n");
    log = null;
    process.send({ type: "done", result, log: text });
  } else if (message.type === "close") {
    await close();
  }
});

// The parent gone (killed outright) leaves no worker behind.
process.on("disconnect", close);
for (const signal of ["SIGINT", "SIGTERM", "SIGHUP"]) process.on(signal, close);
