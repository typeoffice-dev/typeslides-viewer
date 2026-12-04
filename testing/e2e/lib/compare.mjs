// Compares a capture of the app with the mockup frame it should draw.
//
// The two pictures are drawn by different programs: the mockup is HTML that Chrome lays out
// with its own text renderer, the app is egui drawing Selawik and Noto Sans CJK, so glyph
// shapes, their antialiasing and a word's exact width differ even when the screen is right.
// They are therefore compared as blocks, not pixels: both pictures are cut into cells of
// `cell` points, each cell is reduced to its mean colour, and a cell differs when a channel of
// its mean differs by more than `channel`. A line of text moves a cell's mean by a few levels;
// a missing bar, pane, button, page or dialog moves whole rows of cells by tens of levels.
// Regions named in `mask` (the slide area, whose deck and renderer differ from the mockup's
// drawing of its example slide) are left out; when `regions` are named, only the cells inside
// them are compared (the bars a frame shares with a screen whose body a later task builds).
// The result is the share of compared cells that
// differ, which a scenario holds under its stated tolerance.

import { writePng } from "./png.mjs";

/// The mean colour of every `cell`-point cell of `image` drawn at `scale` pixels per point,
/// over `width` x `height` points, the image read from (`ox`, `oy`) points on.
function cells(image, scale, width, height, cell, ox = 0, oy = 0) {
  const cols = Math.floor(width / cell);
  const rows = Math.floor(height / cell);
  const out = new Float64Array(cols * rows * 3);
  const px = Math.round(cell * scale);
  for (let r = 0; r < rows; r++) {
    for (let c = 0; c < cols; c++) {
      let sr = 0;
      let sumG = 0;
      let sb = 0;
      let n = 0;
      const y0 = Math.round((r * cell + oy) * scale);
      const x0 = Math.round((c * cell + ox) * scale);
      for (let y = y0; y < Math.min(y0 + px, image.height); y++) {
        for (let x = x0; x < Math.min(x0 + px, image.width); x++) {
          const i = (y * image.width + x) * 4;
          const a = image.data[i + 3] / 255;
          // Transparent pixels (a window's rounded corner) read as white, as the mockup's
          // page behind its frame is.
          sr += image.data[i] * a + 255 * (1 - a);
          sumG += image.data[i + 1] * a + 255 * (1 - a);
          sb += image.data[i + 2] * a + 255 * (1 - a);
          n++;
        }
      }
      const k = (r * cols + c) * 3;
      out[k] = sr / Math.max(n, 1);
      out[k + 1] = sumG / Math.max(n, 1);
      out[k + 2] = sb / Math.max(n, 1);
    }
  }
  return { cols, rows, means: out };
}

function inside(x, y, rect) {
  const [rx, ry, rw, rh] = rect;
  return x >= rx && x < rx + rw && y >= ry && y < ry + rh;
}

/// Compares `actual` (drawn at `actualScale` px/pt) with `expected` (at `expectedScale`) over
/// `size` = [width, height] points. Returns { share, compared, differing } and, when `diff` is
/// a path, writes a map of the cells (red differs, grey masked). `shift` = [dx, dy] points
/// reads `actual` that far from the reference's origin (the web page draws the window's
/// toolbar under its own page bar instead of under a title bar).
export function compareBlocks(actual, actualScale, expected, expectedScale, options) {
  const { size, cell = 8, channel = 40, mask = [], regions, diff, shift = [0, 0] } = options;
  const [width, height] = size;
  const a = cells(actual, actualScale, width, height, cell, shift[0], shift[1]);
  const b = cells(expected, expectedScale, width, height, cell);
  let compared = 0;
  let differing = 0;
  const map = { width: a.cols, height: a.rows, data: Buffer.alloc(a.cols * a.rows * 4) };
  for (let r = 0; r < a.rows; r++) {
    for (let c = 0; c < a.cols; c++) {
      const x = c * cell + cell / 2;
      const y = r * cell + cell / 2;
      const k = (r * a.cols + c) * 3;
      const m = (r * a.cols + c) * 4;
      map.data[m + 3] = 255;
      if (mask.some((rect) => inside(x, y, rect)) || (regions && !regions.some((rect) => inside(x, y, rect)))) {
        map.data.fill(160, m, m + 3);
        continue;
      }
      const d = Math.max(
        Math.abs(a.means[k] - b.means[k]),
        Math.abs(a.means[k + 1] - b.means[k + 1]),
        Math.abs(a.means[k + 2] - b.means[k + 2]),
      );
      compared++;
      if (d > channel) {
        differing++;
        map.data[m] = 220;
        map.data[m + 1] = 40;
        map.data[m + 2] = 40;
      } else {
        const g = Math.round((a.means[k] + a.means[k + 1] + a.means[k + 2]) / 3);
        map.data.fill(g, m, m + 3);
      }
    }
  }
  if (diff) writePng(diff, map);
  return { share: compared ? differing / compared : 0, compared, differing };
}
