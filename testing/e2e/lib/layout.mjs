// Compares where a screen puts its words with where the mockup frame puts them. The pixels of
// the two cannot be held close (different text renderers), but the words can: every text the
// frame draws must be published by the app (as a control's name, a text's value or a
// description) on the same line (vertical centres within `tolerance` / 2 points) and over the
// same stretch of it (horizontal extents overlapping, or apart by at most `tolerance`): a
// button's extent holds its icon as well as its label, a heading's element spans its column,
// so extents are compared, not corners. A word the frame shows that the app lacks, or puts
// elsewhere, is named. Lines that stack in one column (a list, a settings group, a paragraph)
// must also stand as far apart in the app as in the frame, within `pitch` points: a line box of
// another height moves each line by less than the tolerance but adds up down the column. Only
// lines whose app node is as tall as the frame's line are measured, since a taller node's middle
// is not its text's.

function inside(rect, regions, mask) {
  const cx = rect[0] + rect[2] / 2;
  const cy = rect[1] + rect[3] / 2;
  const within = (r) => cx >= r[0] && cx < r[0] + r[2] && cy >= r[1] && cy < r[1] + r[3];
  return (!regions || regions.some(within)) && !(mask ?? []).some(within);
}

const norm = (s) => s.replace(/\s+/g, " ").trim();

/// A shortcut the find field paints inside itself (「⌘F」): the field is named by its command,
/// the key is in the command's menu row and tooltip, so the field does not publish it.
const PAINTED_KEY = /^[⌃⌥⇧⌘]+\S{1,6}$/;

/// A separator the frame sets as a text of its own between key names (「 · 」): the app paints
/// it inside the keys' text.
const SEPARATOR = /^[\s·]+$/;

/// `expected` and `actual` are [{ text, rect }] in window points. Returns the frame's texts
/// considered, those the app lacks, those it puts more than `tolerance` away, and the pairs of
/// stacked lines whose distance differs by more than `pitch`.
export function compareTexts(expected, actual, { regions, mask, tolerance = 24, pitch = 1.5, ignore = [] } = {}) {
  const considered = expected.filter(
    (e) =>
      inside(e.rect, regions, mask) &&
      !PAINTED_KEY.test(e.text) &&
      !SEPARATOR.test(e.text) &&
      !ignore.some((i) => (i instanceof RegExp ? i.test(e.text) : i === e.text)),
  );
  const missing = [];
  const moved = [];
  const placed = [];
  for (const e of considered) {
    const want = norm(e.text);
    const candidates = actual.filter((a) => {
      const got = norm(a.text);
      // A key cap of one glyph (「↓」) is matched as one of the keys a text lists (「↓ · Page Down」).
      const keys = got.split(/\s*·\s*|\s+/);
      return (
        got === want ||
        keys.includes(want) ||
        (want.length > 1 && got.includes(want)) ||
        (got.length > 1 && want.includes(got))
      );
    });
    if (candidates.length === 0) {
      missing.push(want);
      continue;
    }
    const off = (a) => {
      // A node that holds the text among others (a settings row publishing its description)
      // is as tall as its row: the text is in place when its middle lies inside the node.
      const middleY = e.rect[1] + e.rect[3] / 2;
      const inside = a.rect[3] > e.rect[3] * 2 && middleY >= a.rect[1] && middleY <= a.rect[1] + a.rect[3];
      const dy = inside ? 0 : Math.abs(a.rect[1] + a.rect[3] / 2 - middleY);
      const gap = Math.max(0, a.rect[0] - (e.rect[0] + e.rect[2]), e.rect[0] - (a.rect[0] + a.rect[2]));
      return Math.max(dy * 2, gap);
    };
    const nearest = Math.min(...candidates.map(off));
    if (nearest > tolerance) {
      moved.push(`${want} (${Math.round(nearest)} pt off)`);
      continue;
    }
    const exact = candidates.filter((a) => norm(a.text) === want);
    if (exact.length === 1) placed.push({ text: want, frame: e.rect, app: exact[0].rect });
  }
  return { considered: considered.length, missing, moved, spacing: spacing(placed, pitch) };
}

const middle = (r) => r[1] + r[3] / 2;

/// Each line placed in both, against the next line below it that starts at the same left edge
/// (within 2 points) in the frame: the two distances, frame and app, differing by more than
/// `pitch` points.
function spacing(placed, pitch) {
  const out = [];
  const lines = [...placed].sort((a, b) => middle(a.frame) - middle(b.frame));
  for (const [i, line] of lines.entries()) {
    const next = lines
      .slice(i + 1)
      .find((n) => Math.abs(n.frame[0] - line.frame[0]) <= 2 && middle(n.frame) - middle(line.frame) > 4);
    if (!next) continue;
    // Two texts the app publishes on one node (a row's name and its description) have one
    // rectangle there: their distance is not a line pitch.
    if (next.app.every((v, k) => v === line.app[k])) continue;
    // A node the app publishes taller than the frame's line (a heading's node holding its rule,
    // a row holding its padding) has its middle elsewhere than its text's: only lines whose
    // nodes are as tall as the frame's lines, within 4 points, are measured.
    const fits = (p) => Math.abs(p.app[3] - p.frame[3]) <= 4;
    if (!fits(line) || !fits(next)) continue;
    const want = middle(next.frame) - middle(line.frame);
    const got = middle(next.app) - middle(line.app);
    if (Math.abs(got - want) > pitch) {
      out.push(`${line.text} → ${next.text} (${want.toFixed(1)} in the frame, ${got.toFixed(1)} in the app)`);
    }
  }
  return out;
}
