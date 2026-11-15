//! The panels' own widgets: what the shared panels draw and the look does not hold, built from
//! the look's tokens and widgets (viewer.md 「위젯」). A panel draws these and the look's widgets
//! and nothing else.
//!
//! - [`SlideTile`]: a slide's preview with its number, in the slide list and the sorter. The
//!   picture is the canvas's texture; the tile places it and draws its border and marks.
//! - [`PendingSlide`]: the hatched place of a slide whose picture is still being drawn.
//! - [`NotesView`]: the speaker notes of the slide shown, as the canvas drew them.
//! - [`CommentsList`]: the comments pane's header, steps and thread cards.
//! - [`FindResults`]: the find's results list over the slide area; [`hit_mark`] and
//!   [`element_mark`]: the marks the find and a comment's element put on the slide.
//! - [`AnimationTag`], [`EffectItemRow`], [`EffectTools`], [`EffectAddList`],
//!   [`EffectSettings`], [`SecondsField`]: the animation pane's order tag, effect row and edit
//!   controls, which the viewer's pane and the editor's pane each compose.
//!
//! [`CATALOGUE`] lists them with the mockup helper each matches.
#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "the panels' widget module draws its widgets with egui itself, as slideglance-look does"
)]

mod animation_parts;
mod comments_list;
mod find_results;
mod notes_view;
mod slide_tile;

#[cfg(test)]
mod gallery;

#[cfg(test)]
use std::path::PathBuf;
#[cfg(test)]
use std::sync::Arc;

#[cfg(test)]
use slideglance_font::{AppFonts, DirectorySource};
#[cfg(test)]
use slideglance_l10n::Resources;

pub use animation_parts::{
    AnimationTag, EffectAddList, EffectChange, EffectDetail, EffectEditNames, EffectItem,
    EffectItemRow, EffectSettings, EffectTool, EffectTools, SIDES, SecondsField, class_color,
    class_icon, tag_places,
};
pub use comments_list::{CommentWriting, CommentsAnswer, CommentsList, DraftCard, ThreadCard};
pub use find_results::{FindResults, ResultRow, element_mark, hit_mark};
pub use notes_view::NotesView;
pub use slide_tile::{
    NUMBER_COLUMN, NumberPlace, PendingSlide, SlideTile, hatch, thumbnail_height,
};

/// One widget of this module, as the look's catalogue lists its own: the widget, the values that
/// shape it, and the mockup helper drawing the same part. The module's gallery test draws every
/// one and fails when a widget this module defines is missing here.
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
        widget: "SlideTile",
        parts: &["NumberPlace"],
        mockup: "vwThumbs (.vw-thumbs .th) and the sorter's tiles",
    },
    PanelWidget {
        widget: "PendingSlide",
        parts: &[],
        mockup: "vwThumbs's pending preview (.vw-thumbs .vw-ph)",
    },
    PanelWidget {
        widget: "NotesView",
        parts: &[],
        mockup: "vwNotes (.notes.ro)",
    },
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
    PanelWidget {
        widget: "AnimationTag",
        parts: &[],
        mockup: "vaTags (79-viewer-animations.js)",
    },
    PanelWidget {
        widget: "EffectItemRow",
        parts: &["EffectItem"],
        mockup: "vaRow (79-viewer-animations.js)",
    },
    PanelWidget {
        widget: "EffectTools",
        parts: &["EffectTool", "EffectEditNames"],
        mockup: "vaeBar (79-viewer-animations-edit.js)",
    },
    PanelWidget {
        widget: "EffectAddList",
        parts: &[],
        mockup: "vaeAdd (79-viewer-animations-edit.js)",
    },
    PanelWidget {
        widget: "EffectSettings",
        parts: &["EffectDetail", "EffectChange"],
        mockup: "vaeFold and vaeField (79-viewer-animations-edit.js)",
    },
    PanelWidget {
        widget: "SecondsField",
        parts: &[],
        mockup: "vaeField (79-viewer-animations-edit.js)",
    },
];

/// The app font set the crate's own kittests measure with, from `$SLIDEGLANCE_FONTS`.
#[cfg(test)]
pub(crate) fn test_app_fonts() -> Arc<AppFonts> {
    let dir = std::env::var_os("SLIDEGLANCE_FONTS")
        .map(PathBuf::from)
        .expect("SLIDEGLANCE_FONTS names the app font set");
    Arc::new(AppFonts::new(DirectorySource::new(dir)).expect("the app font set's lock reads"))
}

/// The screen text the crate's own kittests draw: the units', the look's and the panels'.
#[cfg(test)]
pub(crate) fn test_resources() -> [&'static Resources; 3] {
    [
        &slideglance_l10n::RESOURCES,
        &slideglance_look::RESOURCES,
        &crate::RESOURCES,
    ]
}
