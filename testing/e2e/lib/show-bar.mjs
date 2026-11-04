// Where the show tools bar stands and where its buttons are, from the metrics viewer.md 「치수」
// 도구 막대 크기 states (slideglance-look `tokens::show::BAR_*`, which the viewer's tests hold to
// the same table): the web page publishes no accessibility tree, so the scenarios press the bar
// where the page draws it.

/// The three sizes: a button's side, the bar's padding and the gap between its items.
export const BAR_SIZES = {
  small: { button: 32, padding: 4, gap: 2 },
  normal: { button: 38, padding: 6, gap: 3 },
  large: { button: 44, padding: 8, gap: 4 },
};

/// How far the bar stands from the screen's edges.
const MARGIN = 8;
/// The grip's short side against a button's (16 of 44 at the large size), and a touch target.
const GRIP_SHARE = 16 / 44;
const TARGET = 44;
/// A pen menu's padding above its first row and the height of a row with a pointer.
const MENU_PAD = 8;
const MENU_ROW = 24;

/// The bar along the bottom of a page of `viewport`, at its lower left, at `size` with a pointer
/// (the page's default) or `touch` input: the centre of the grip and of the `i`th button after
/// it (0 「이전」, 1 「다음」, 2 「펜」, 3 「포인터」, 4 「확대」, 5 「모든 슬라이드」, 6 「기타 슬라이드
/// 쇼 옵션」), and the bar's middle height.
export function showBar(viewport, { size = "normal", touch = false } = {}) {
  const m = BAR_SIZES[size];
  const gap = touch ? Math.max(8, TARGET - m.button) : m.gap;
  const target = touch ? TARGET : m.button;
  const drawn = Math.round(m.button * GRIP_SHARE);
  const grip = touch ? Math.max(drawn, 2 * (target - gap) - m.button) : drawn;
  const thick = m.button + 2 * m.padding;
  const y = viewport.height - MARGIN - thick / 2;
  const first = MARGIN + m.padding + grip + gap + m.button / 2;
  return {
    y,
    grip: { x: MARGIN + m.padding + grip / 2, y },
    button: (i) => ({ x: first + i * (m.button + gap), y }),
  };
}

/// The centre of row `i` of a menu whose top edge is at `top`.
export function menuRow(left, top, i) {
  return { x: left + 60, y: top + MENU_PAD + MENU_ROW * i + MENU_ROW / 2 };
}
