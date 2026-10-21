// The web viewer's page served on a free local port: the page folder (index.html and the
// wasm-bindgen output) at the root and the app font set under fonts/, uncached. Shared by the
// timing harness here and the open check in ../web-open.

import { createReadStream, statSync } from "node:fs";
import { createServer } from "node:http";
import { extname, join, normalize, resolve } from "node:path";

const types = {
  ".html": "text/html",
  ".js": "text/javascript",
  ".wasm": "application/wasm",
  ".ttf": "font/ttf",
  ".otf": "font/otf",
  ".ttc": "font/collection",
};

/** Serves `dist` at the root and `fonts` under fonts/; resolves to the listening server. */
export function serve(dist, fonts) {
  const roots = [
    ["/fonts/", resolve(fonts)],
    ["/", resolve(dist)],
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

/** The Chrome flags both harnesses draw with: WebGL on the CPU, no GPU needed. */
export const RENDER_ARGS = ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"];

/** The Chrome both harnesses start unless `--chrome` names another. */
export const DEFAULT_CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";

/** Where the page bar's open button stands in a 1280 x 800 page, and the rows of the menu it
 * opens: 「폴더 열기…」 and 「파일 열기…」. */
export const OPEN_BUTTON = { x: 50, y: 14 };
export const MENU_ROWS = { folder: { x: 70, y: 53 }, file: { x: 70, y: 83 } };
