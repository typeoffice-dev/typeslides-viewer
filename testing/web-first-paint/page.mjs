// What the timing harness here and the open check in ../web-open share about the web viewer's
// page: serving it on a free local port (the page folder with index.html and the wasm-bindgen
// output at the root, the app font set under fonts/, uncached), the Chrome it is drawn in, and
// where its open button and the rows of the menu it opens stand.

import { createReadStream, statSync } from "node:fs";
import { createServer } from "node:http";
import { extname, join, normalize, resolve } from "node:path";
import { inflateSync } from "node:zlib";

const types = {
  ".html": "text/html",
  ".js": "text/javascript",
  ".wasm": "application/wasm",
  ".ttf": "font/ttf",
  ".otf": "font/otf",
  ".ttc": "font/collection",
};

/** Serves `dist` at the root and `fonts` under fonts/; resolves to the listening server.
 * `extra` lists more folders as `[url prefix, folder]` pairs, `delay(path)` the
 * milliseconds a response waits (none by default), and `port` the port it listens on (a free
 * one by default). */
export function serve(dist, fonts, { extra = [], delay = () => 0, port = 0 } = {}) {
  const roots = [
    ["/fonts/", resolve(fonts)],
    ...extra.map(([prefix, folder]) => [prefix, resolve(folder)]),
    ["/", resolve(dist)],
  ];
  const server = createServer(async (request, response) => {
    const path = decodeURIComponent(new URL(request.url, "http://x").pathname);
    const [prefix, root] = roots.find(([p]) => path.startsWith(p));
    const wait = delay(path);
    if (wait > 0) await new Promise((done) => setTimeout(done, wait));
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
  return new Promise((done) => server.listen(port, "127.0.0.1", () => done(server)));
}

/** The Chrome flags both harnesses draw with: WebGL on the CPU, no GPU needed. */
export const RENDER_ARGS = ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"];

/** The Chrome both harnesses start unless `--chrome` names another. */
export const DEFAULT_CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";

/** Where the page bar's open button stands in a 1280 x 800 page, and the rows of the menu it
 * opens: 「폴더 열기…」 and 「파일 열기…」. */
export const OPEN_BUTTON = { x: 50, y: 14 };
export const MENU_ROWS = { folder: { x: 70, y: 53 }, file: { x: 70, y: 83 } };

/** A page expression that settles once the page has drawn a few more frames and a tenth of a
 * second has passed, so a click sent before it has been handled by the app. */
export const SETTLED =
  "new Promise((done) => { let left = 4; const step = () => (--left ? requestAnimationFrame(step) : setTimeout(() => done(true), 100)); requestAnimationFrame(step); })";

/** A point the open menu covers that the viewer's toolbar shows grey when the menu is closed:
 * the right end of the menu's first row. The menu's rows lie over the toolbar, whose 「열기」
 * opens the menu again, so a harness clicks the open button only while the menu is closed and a
 * row only while it is open. */
export const MENU_PROBE = { x: 170, y: 45, width: 1, height: 1 };

/** Whether a screenshot of [`MENU_PROBE`] shows the open menu: its white, not the toolbar. */
export function menuOpen(png) {
  const [r, g, b] = decodePng(png).pixels;
  // The page's body below the toolbar reads 244 or 245 as its colour settles, so the menu's white
  // is told from it by a margin.
  return Math.min(r, g, b) >= 250;
}

/** The width, height and RGBA bytes of an 8-bit, non-interlaced PNG (Chrome's screenshots). */
export function decodePng(png) {
  let at = 8;
  let width, height, channels;
  const data = [];
  while (at < png.length) {
    const length = png.readUInt32BE(at);
    const type = png.toString("latin1", at + 4, at + 8);
    const body = png.subarray(at + 8, at + 8 + length);
    if (type === "IHDR") {
      width = body.readUInt32BE(0);
      height = body.readUInt32BE(4);
      const [depth, colour, , , interlace] = body.subarray(8, 13);
      if (depth !== 8 || interlace !== 0) throw new Error("an unexpected PNG form");
      channels = { 2: 3, 6: 4 }[colour];
      if (!channels) throw new Error(`PNG colour type ${colour}`);
    } else if (type === "IDAT") {
      data.push(body);
    }
    at += 12 + length;
  }
  const raw = inflateSync(Buffer.concat(data));
  const stride = width * channels;
  const out = Buffer.alloc(width * height * 4);
  let previous = Buffer.alloc(stride);
  for (let y = 0; y < height; y++) {
    const filter = raw[y * (stride + 1)];
    const line = Buffer.from(raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1)));
    for (let i = 0; i < stride; i++) {
      const left = i >= channels ? line[i - channels] : 0;
      const up = previous[i];
      const corner = i >= channels ? previous[i - channels] : 0;
      const paeth = () => {
        const p = left + up - corner;
        const [a, b, c] = [Math.abs(p - left), Math.abs(p - up), Math.abs(p - corner)];
        return a <= b && a <= c ? left : b <= c ? up : corner;
      };
      const add = [0, left, up, (left + up) >> 1, paeth()][filter];
      line[i] = (line[i] + add) & 0xff;
    }
    for (let x = 0; x < width; x++) {
      for (let c = 0; c < 4; c++) {
        out[(y * width + x) * 4 + c] = c < channels ? line[x * channels + c] : 255;
      }
    }
    previous = line;
  }
  return { width, height, pixels: out };
}
