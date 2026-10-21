// Compares where a screen puts its words with where the mockup frame puts them. The pixels of
// the two cannot be held close (different text renderers), but the words can: every text the
// frame draws must be published by the app (as a control's name, a text's value or a
// description) on the same line (vertical centres within `tolerance` / 2 points) and over the
// same stretch of it (horizontal extents overlapping, or apart by at most `tolerance`): a
// button's extent holds its icon as well as its label, a heading's element spans its column,
// so extents are compared, not corners. A word the frame shows that the app lacks, or puts
// elsewhere, is named.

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

/// `expected` and `actual` are [{ text, rect }] in window points. Returns the frame's texts
/// considered, those the app lacks and those it puts more than `tolerance` away.
export function compareTexts(expected, actual, { regions, mask, tolerance = 24, ignore = [] } = {}) {
  const considered = expected.filter(
    (e) =>
      inside(e.rect, regions, mask) &&
      !PAINTED_KEY.test(e.text) &&
      !ignore.some((i) => (i instanceof RegExp ? i.test(e.text) : i === e.text)),
  );
  const missing = [];
  const moved = [];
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
      const dy = Math.abs(a.rect[1] + a.rect[3] / 2 - (e.rect[1] + e.rect[3] / 2));
      const gap = Math.max(0, a.rect[0] - (e.rect[0] + e.rect[2]), e.rect[0] - (a.rect[0] + a.rect[2]));
      return Math.max(dy * 2, gap);
    };
    const nearest = Math.min(...candidates.map(off));
    if (nearest > tolerance) moved.push(`${want} (${Math.round(nearest)} pt off)`);
  }
  return { considered: considered.length, missing, moved };
}
