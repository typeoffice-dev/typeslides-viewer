//! Linked text in edit mode (components-ui.md 「연결된 글자 표시」): words an element receives
//! from a document variable, a data read or the document structure rather than from the page.
//! The owner of the document says where they are ([`EditState::linked`]); the caret steps over a
//! run of them as one piece, a click inside one puts the caret at its nearer edge, and a
//! deletion that reaches into one takes the whole run, which the owner then refuses with its
//! reason. The overlay marks each run ([`crate::Overlay::linked`]).

use slideglance_draw::NodeKey;
use typecore_text::editing::{TextPos, TextSpan};

/// What linked text is linked to, which picks its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LinkKind {
    /// A document variable.
    Variable,
    /// A data read.
    Data,
    /// A value the deck computes (its structure, an expression).
    Computed,
}

/// A run of linked text in an element's words, with the label drawn over it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkedText {
    pub key: NodeKey,
    /// The table cell (row, grid column) whose words they are; `None` for a shape's body.
    pub cell: Option<(usize, usize)>,
    pub range: TextSpan,
    pub kind: LinkKind,
    /// The label, in the app's language (「변수 · 발표일」).
    pub label: String,
}

/// The runs of `linked` in the words of the element `key` (its table cell `cell`).
pub(crate) fn spans_of(
    linked: &[LinkedText],
    key: &NodeKey,
    cell: Option<(usize, usize)>,
) -> Vec<TextSpan> {
    linked
        .iter()
        .filter(|l| l.key == *key && l.cell == cell)
        .map(|l| l.range)
        .collect()
}

fn key(p: TextPos) -> (usize, usize) {
    (p.paragraph, p.offset)
}

/// Whether `pos` stands strictly inside `span`.
fn inside(span: &TextSpan, pos: TextPos) -> bool {
    key(span.start) < key(pos) && key(pos) < key(span.end)
}

/// Where `pos` stands once taken out of the linked runs `spans`: a place strictly inside one
/// goes to its end moving forward, to its start moving back, and to the nearer edge for
/// neither (a click, a move between lines).
pub(crate) fn out_of(spans: &[TextSpan], pos: TextPos, forward: Option<bool>) -> TextPos {
    let Some(span) = spans.iter().find(|s| inside(s, pos)) else {
        return pos;
    };
    match forward {
        Some(true) => span.end,
        Some(false) => span.start,
        None => {
            let to_start = pos.offset - span.start.offset;
            let to_end = span.end.offset.saturating_sub(pos.offset);
            match (span.start.paragraph == pos.paragraph, to_start <= to_end) {
                (true, true) => span.start,
                _ => span.end,
            }
        }
    }
}

/// `range` widened over every linked run it reaches into, so a deletion takes a run whole.
pub(crate) fn widened(spans: &[TextSpan], range: TextSpan) -> TextSpan {
    let mut out = range;
    for span in spans {
        let overlaps = key(span.start) < key(out.end) && key(out.start) < key(span.end);
        if overlaps {
            if key(span.start) < key(out.start) {
                out.start = span.start;
            }
            if key(span.end) > key(out.end) {
                out.end = span.end;
            }
        }
    }
    out
}
