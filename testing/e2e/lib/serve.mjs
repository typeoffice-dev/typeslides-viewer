// The web viewer's page served the way it is hosted: the page folder (index.html and the
// wasm-bindgen output) at the root and the app font set under fonts/. Node only, no packages.
// The web scenarios and testing/web-first-paint/measure.mjs serve the page through it.

import { createReadStream, statSync } from "node:fs";
import { createServer } from "node:http";
import { extname, join, normalize, resolve } from "node:path";

const TYPES = {
  ".html": "text/html",
  ".js": "text/javascript",
  ".wasm": "application/wasm",
  ".ttf": "font/ttf",
  ".otf": "font/otf",
  ".ttc": "font/collection",
};

/// Serves `dist` at the root and `fonts` under /fonts/ on a free port of `host` (127.0.0.1
/// unless given); resolves to the listening server. `refuse(path)`, when given, answers 503 for
/// the paths it returns true for, as a host that cannot hand out a file does; `hold(path)`, when
/// given, answers the paths it returns a promise for only once that promise settles, as a slow
/// line does.
export function serve(dist, fonts, { refuse, hold, host = "127.0.0.1" } = {}) {
  const roots = [
    ["/fonts/", resolve(fonts)],
    ["/", resolve(dist)],
  ];
  const server = createServer(async (request, response) => {
    const path = decodeURIComponent(new URL(request.url, "http://x").pathname);
    const held = hold?.(path);
    if (held) await held;
    if (refuse?.(path)) {
      response.writeHead(503).end();
      return;
    }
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
      "content-type": TYPES[extname(file)] ?? "application/octet-stream",
      "content-length": size,
      "cache-control": "no-store",
    });
    createReadStream(file).pipe(response);
  });
  return new Promise((done) => server.listen(0, host, () => done(server)));
}
