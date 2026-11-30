//! The shared panels' own widgets: what the panels every document app places draw and the look
//! does not hold, built from the look's tokens and widgets (viewer.md 「위젯」).
//!
//! - [`CommentsList`]: the comments pane's header, steps and thread cards.
//! - [`FindResults`]: the find's results list over the page area; [`hit_mark`] and
//!   [`element_mark`]: the marks the find and a comment's element put on the page.
//!
//! [`CATALOGUE`] lists them with the mockup helper each matches.
#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "the panels' widget module draws its widgets with egui itself, as typecore-look does"
)]

mod comments_list;
mod find_results;

#[cfg(test)]
mod gallery;

pub use comments_list::{CommentWriting, CommentsAnswer, CommentsList, DraftCard, ThreadCard};
pub use find_results::{FindResults, ResultRow, element_mark, hit_mark};

/// One widget of a panels' widget module, as the look's catalogue lists its own: the widget, the
/// values that shape it, and the mockup helper drawing the same part. The module's gallery test
/// draws every one and fails when a widget the module defines is missing from its catalogue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanelWidget {
    /// The widget.
    pub widget: &'static str,
    /// The values a caller passes to shape it.
    pub parts: &'static [&'static str],
    /// The mockup helper drawing the same part (editor `docs/design/mockup/parts/70-viewer.js`).
    pub mockup: &'static str,
}

/// Every widget of this module.
pub const CATALOGUE: &[PanelWidget] = &[
    PanelWidget {
        widget: "CommentsList",
        parts: &[
            "ThreadCard",
            "CommentsAnswer",
            "CommentWriting",
            "DraftCard",
        ],
        mockup: "vgComments (.pn-pane, .pn-th)",
    },
    PanelWidget {
        widget: "FindResults",
        parts: &["ResultRow"],
        mockup: "「뷰어 · 슬라이드에서 찾기」's .vw-fres",
    },
];
