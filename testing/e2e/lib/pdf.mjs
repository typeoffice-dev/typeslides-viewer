// Reads the pages of a PDF document the app wrote, for what a scenario judges of them: how large
// each is and which way it lies, the words on it, the colours it is painted in, and where its
// paths and pictures stand. It reads what `typecore-pdf` writes (every object on its own, no
// object streams, no encryption) and throws at anything else.

import { inflateSync } from "node:zlib";

/// The objects of `bytes` by number: each its dictionary's text and its stream, unpacked.
function objects(bytes) {
  const text = bytes.toString("latin1");
  if (!text.startsWith("%PDF-")) throw new Error("not a PDF document");
  const found = new Map();
  const head = /(\d+) 0 obj\b/g;
  for (let m = head.exec(text); m; m = head.exec(text)) {
    const from = head.lastIndex;
    const end = text.indexOf("endobj", from);
    const stream = text.slice(from, end).search(/\bstream\r?\n/);
    if (stream < 0) {
      found.set(Number(m[1]), { dict: text.slice(from, end) });
      head.lastIndex = end;
      continue;
    }
    const dict = text.slice(from, from + stream);
    const start = text.indexOf("\n", from + stream) + 1;
    const length = Number(dict.match(/\/Length (\d+)(?! \d+ R)/)?.[1]);
    if (!Number.isFinite(length)) throw new Error(`object ${m[1]} does not say how long its stream is`);
    const raw = bytes.subarray(start, start + length);
    // Pictures stay packed: nothing here reads their pixels.
    const packed = /\/Filter \/FlateDecode/.test(dict) && !/\/Subtype \/Image/.test(dict);
    found.set(Number(m[1]), { dict, stream: packed ? inflateSync(raw) : raw });
    head.lastIndex = start + length;
  }
  return found;
}

/// The names a dictionary's part `key` gives objects: `/F1 9 0 R` as `F1` → 9.
function named(dict, key) {
  const from = dict.indexOf(`/${key} <<`);
  if (from < 0) return new Map();
  const part = dict.slice(from, dict.indexOf(">>", from));
  return new Map([...part.matchAll(/\/([^\s/]+) (\d+) 0 R/g)].map((m) => [m[1], Number(m[2])]));
}

/// What a font's codes read as: its ToUnicode map.
function unicode(font, all) {
  const codes = new Map();
  const map = font?.dict.match(/\/ToUnicode (\d+) 0 R/);
  if (!map) return codes;
  const text = all.get(Number(map[1])).stream.toString("latin1");
  const words = (hex) => Buffer.from(hex, "hex").swap16().toString("utf16le");
  for (const [, body] of text.matchAll(/beginbfchar([\s\S]*?)endbfchar/g)) {
    for (const [, code, to] of body.matchAll(/<([0-9a-fA-F]+)>\s*<([0-9a-fA-F]*)>/g)) codes.set(parseInt(code, 16), words(to));
  }
  for (const [, body] of text.matchAll(/beginbfrange([\s\S]*?)endbfrange/g)) {
    for (const [, from, to, at] of body.matchAll(/<([0-9a-fA-F]+)>\s*<([0-9a-fA-F]+)>\s*<([0-9a-fA-F]+)>/g)) {
      const [first, last] = [parseInt(from, 16), parseInt(to, 16)];
      const start = words(at);
      const head = start.slice(0, -1);
      const tail = start.charCodeAt(start.length - 1);
      for (let code = first; code <= last; code++) codes.set(code, head + String.fromCharCode(tail + code - first));
    }
  }
  return codes;
}

/// The bytes a string of a page's content holds, written `(…)` with its escapes or `<…>`.
function stringBytes(token) {
  if (token[0] === "<") return Buffer.from(token.slice(1, -1).replace(/\s+/g, ""), "hex");
  const out = [];
  const plain = { n: 10, r: 13, t: 9, b: 8, f: 12 };
  for (let i = 1; i < token.length - 1; i++) {
    if (token[i] !== "\\") {
      out.push(token.charCodeAt(i));
      continue;
    }
    i += 1;
    const octal = token.slice(i, i + 3).match(/^[0-7]{1,3}/);
    if (octal) {
      out.push(parseInt(octal[0], 8));
      i += octal[0].length - 1;
    } else if (token[i] !== "\n") {
      out.push(plain[token[i]] ?? token.charCodeAt(i));
    }
  }
  return Buffer.from(out);
}

const TOKEN = /\((?:\\[\s\S]|[^\\()])*\)|<<|>>|<[0-9a-fA-F\s]*>|\[|\]|\/[^\s/[\]<>()]*|[^\s/[\]<>()]+/g;

/// The matrix that applies `m`, then `n`.
const times = (m, n) => [
  m[0] * n[0] + m[1] * n[2],
  m[0] * n[1] + m[1] * n[3],
  m[2] * n[0] + m[3] * n[2],
  m[2] * n[1] + m[3] * n[3],
  m[4] * n[0] + m[5] * n[2] + n[4],
  m[4] * n[1] + m[5] * n[3] + n[5],
];

/// Reads the operators of `content`, drawn with the names of `dict`, onto `page`.
function draw(page, all, content, dict, matrix) {
  const fonts = new Map([...named(dict, "Font")].map(([name, at]) => [name, unicode(all.get(at), all)]));
  const pictures = named(dict, "XObject");
  let state = { matrix, fill: [0, 0, 0], stroke: [0, 0, 0], font: null };
  const kept = [];
  let args = [];
  let path = [];
  const numbers = () => args.map(Number);
  const point = (x, y) => {
    const m = state.matrix;
    path.push([m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]]);
  };
  const box = (points) => {
    const [xs, ys] = [points.map((p) => p[0]), points.map((p) => p[1])];
    const [left, bottom] = [Math.min(...xs), Math.min(...ys)];
    return { left, bottom, width: Math.max(...xs) - left, height: Math.max(...ys) - bottom };
  };
  const paint = (how) => {
    if (path.length) {
      for (const kind of how) {
        page.paths.push({ ...box(path), kind, colour: state[kind] });
        page.colours.push(state[kind]);
      }
    }
    path = [];
  };
  const show = (tokens) => {
    const codes = tokens.filter((t) => t[0] === "(" || t[0] === "<").map(stringBytes);
    let words = "";
    for (const bytes of codes) {
      for (let i = 0; i + 1 < bytes.length; i += 2) words += state.font?.get(bytes.readUInt16BE(i)) ?? "";
    }
    if (words.trim()) {
      page.texts.push(words);
      page.colours.push(state.fill);
    }
  };
  const operators = {
    q: () => kept.push({ ...state }),
    Q: () => {
      state = kept.pop() ?? state;
    },
    cm: () => {
      state.matrix = times(numbers(), state.matrix);
    },
    rg: () => {
      state.fill = numbers();
    },
    RG: () => {
      state.stroke = numbers();
    },
    g: () => {
      state.fill = [Number(args[0]), Number(args[0]), Number(args[0])];
    },
    G: () => {
      state.stroke = [Number(args[0]), Number(args[0]), Number(args[0])];
    },
    m: () => point(...numbers()),
    l: () => point(...numbers()),
    c: () => {
      const [a, b, c, d, e, f] = numbers();
      point(a, b);
      point(c, d);
      point(e, f);
    },
    re: () => {
      const [x, y, w, h] = numbers();
      point(x, y);
      point(x + w, y + h);
    },
    f: () => paint(["fill"]),
    "f*": () => paint(["fill"]),
    S: () => paint(["stroke"]),
    s: () => paint(["stroke"]),
    B: () => paint(["fill", "stroke"]),
    "B*": () => paint(["fill", "stroke"]),
    b: () => paint(["fill", "stroke"]),
    n: () => paint([]),
    Tf: () => {
      state.font = fonts.get(args[0].slice(1)) ?? null;
    },
    Tj: () => show(args),
    TJ: () => show(args),
    Do: () => {
      const drawn = all.get(pictures.get(args[0].slice(1)));
      if (!drawn) return;
      if (/\/Subtype \/Image/.test(drawn.dict)) {
        path = [];
        point(0, 0);
        point(1, 1);
        page.pictures.push(box(path));
        path = [];
        return;
      }
      const own = drawn.dict.match(/\/Matrix \[([^\]]+)\]/)?.[1].trim().split(/\s+/).map(Number);
      draw(page, all, drawn.stream, drawn.dict, own ? times(own, state.matrix) : state.matrix);
    },
  };
  for (const [token] of content.toString("latin1").matchAll(TOKEN)) {
    if (/^[-+.\d]/.test(token) || /^[/([\]<>]/.test(token)) {
      args.push(token);
      continue;
    }
    operators[token]?.();
    args = [];
  }
}

/// The pages of the PDF document `bytes` in their order. Each has its `width` and `height` in
/// points; `texts`, the words of each run of text; `paths`, each filled or stroked path's box, its
/// `kind` and its `colour` (red, green and blue from 0 to 1); `pictures`, their boxes; and
/// `colours`, those of every path and run of text. Boxes are in points from the page's lower left
/// corner.
export function pdfPages(bytes) {
  const all = objects(bytes);
  const tree = [...all.values()].find((o) => /\/Type \/Pages\b/.test(o.dict));
  if (!tree) throw new Error("the document names no pages");
  const kids = tree.dict.match(/\/Kids \[([^\]]*)\]/)[1];
  return [...kids.matchAll(/(\d+) 0 R/g)].map((m) => {
    const { dict } = all.get(Number(m[1]));
    const [, , width, height] = dict.match(/\/MediaBox \[([^\]]+)\]/)[1].trim().split(/\s+/).map(Number);
    const page = { width, height, texts: [], paths: [], pictures: [], colours: [] };
    const contents = dict.match(/\/Contents (\d+) 0 R/);
    if (contents) draw(page, all, all.get(Number(contents[1])).stream, dict, [1, 0, 0, 1, 0, 0]);
    return page;
  });
}

/// Whether every path and every run of text of `page` is painted in a grey.
export function isGrey(page) {
  return page.colours.every((colour) => Math.max(...colour) - Math.min(...colour) < 0.005);
}
