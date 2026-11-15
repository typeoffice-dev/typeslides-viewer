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
//! - [`FailedSlide`]: the white card in the place of a slide that could not be drawn;
//!   [`BuildFailure`]: the slide area of a presentation that did not build, with its errors.
//! - [`CommandButton`]: a command's button where a bar places it, drawn with the look's
//!   toolbar button, status segment or button.
//! - The show's parts (viewer.md 「쇼와 발표자 보기」): [`EndScreen`], its black end screen;
//!   [`ShowTools`] and [`ShowToolButton`], the show tools bar and its buttons; [`ShowBar`],
//!   [`BarGrip`], [`InkDotButton`] and [`BarRule`], the two toolbars along a screen edge;
//!   [`InkLayer`], the ink and the laser pointer over the slide; [`BlankScreen`], the black or
//!   white screen; [`ShowGrid`], the all-slides grid; [`show_menu`] and [`tool_menu`], the pen
//!   menu, the 「기타 슬라이드 쇼 옵션」 menu and the ink menu; [`InkPick`], the picked stroke's
//!   outline; [`MediaBar`], [`CaptionLine`] and [`ClickHighlight`], a playing medium's controls,
//!   its caption and the outline of a shape held pressed; [`TriggerSpot`], the place of a trigger
//!   shape; [`PresenterTool`], [`PresenterButton`], [`PresenterText`], [`PresenterProgress`],
//!   [`PresenterLine`], [`NextEnd`] and [`StripTile`], the parts of the presenter view.
//!
//! [`CATALOGUE`] lists them with the mockup helper each matches.
#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "the panels' widget module draws its widgets with egui itself, as slideglance-look does"
)]

mod animation_parts;
mod command_button;
mod comments_list;
mod failure;
mod find_results;
mod ink;
mod media_bar;
mod notes_view;
mod presenter;
mod show_bar;
mod show_layers;
mod show_parts;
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
use slideglance_l10n::{ResourceFile, Resources};

pub use animation_parts::{
    AnimationTag, EffectAddList, EffectChange, EffectDetail, EffectEditNames, EffectItem,
    EffectItemRow, EffectSettings, EffectTool, EffectTools, SIDES, SecondsField, class_color,
    class_icon, tag_places,
};
pub use command_button::{CommandButton, Place};
pub use comments_list::{CommentWriting, CommentsAnswer, CommentsList, DraftCard, ThreadCard};
pub use failure::{BuildFailure, ErrorRow, FailedSlide};
pub use find_results::{FindResults, ResultRow, element_mark, hit_mark};
pub use media_bar::{CaptionLine, ClickHighlight, MediaBar, MediaBarNames, MediaBarPress};
pub use notes_view::NotesView;
pub use presenter::{
    NextEnd, PresenterButton, PresenterLine, PresenterProgress, PresenterText, PresenterTool,
    StripTile,
};
pub use show_bar::{
    BarContent, BarGrip, BarMetrics, BarRule, InkDotButton, ShowBar, allocate_item, bar_rect,
    bar_size, clear_of, dropped_place, fitting,
};
pub use show_layers::{
    BlankScreen, GridKey, GridSlide, InkLayer, InkPick, ReplayLayer, RulerView, ShowGrid,
    ShowMenuPressed, ShowMenuRow, effect_color, ink_color, long_press_menu, show_menu, tool_menu,
};
pub use show_parts::{EndScreen, ShowToolButton, ShowTools, TriggerSpot, named_extra};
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
    PanelWidget {
        widget: "FailedSlide",
        parts: &[],
        mockup: "the failed slide's card (.vw-fail)",
    },
    PanelWidget {
        widget: "BuildFailure",
        parts: &["ErrorRow"],
        mockup: "vwEmpty with the list of errors (.vw-empty, .vw-diag)",
    },
    PanelWidget {
        widget: "EndScreen",
        parts: &[],
        mockup: "vwShow's end screen (.vw-endtxt)",
    },
    PanelWidget {
        widget: "ShowTools",
        parts: &["ShowToolButton"],
        mockup: "vwCtl (.vw-ctl)",
    },
    PanelWidget {
        widget: "InkLayer",
        parts: &["RulerView", "ReplayLayer"],
        mockup: "VW_INK, .vg-hl and .vg-laser over vwShow",
    },
    PanelWidget {
        widget: "BlankScreen",
        parts: &[],
        mockup: "vwShow(0) (black) and the white screen's .vw-full",
    },
    PanelWidget {
        widget: "ShowGrid",
        parts: &["GridSlide", "GridKey", "GridOutcome"],
        mockup: "vwJump (.vw-jump)",
    },
    PanelWidget {
        widget: "show_menu",
        parts: &["ShowMenuRow", "ShowMenuPressed"],
        mockup: "VW_PEN_MENU and VW_MORE (.vw-menu, .vw-colors)",
    },
    PanelWidget {
        widget: "tool_menu",
        parts: &["ShowMenuRow", "ShowMenuPressed"],
        mockup: "VW_INK_MENU (.vw-menu, .vw-colors, .vw-widths)",
    },
    PanelWidget {
        widget: "ShowBar",
        parts: &["BarContent", "BarMetrics"],
        mockup: "vwbBar (.vwb-bar, .vwb-bar.v)",
    },
    PanelWidget {
        widget: "BarGrip",
        parts: &[],
        mockup: "vwbGrip (.vwb-bar span.grip)",
    },
    PanelWidget {
        widget: "InkDotButton",
        parts: &[],
        mockup: "the 「색과 굵기」 dot (.vwb-bar span.dot)",
    },
    PanelWidget {
        widget: "BarRule",
        parts: &[],
        mockup: "the rule between groups (.vwb-bar b)",
    },
    PanelWidget {
        widget: "InkPick",
        parts: &[],
        mockup: "VW_INK_PICK (.vw-inkpick)",
    },
    PanelWidget {
        widget: "TriggerSpot",
        parts: &[],
        mockup: "none: a trigger shape draws as the slide draws it; PowerPoint shows the hand pointer over it",
    },
    PanelWidget {
        widget: "PresenterTool",
        parts: &[],
        mockup: "vwPresenter's .vw-tbar",
    },
    PanelWidget {
        widget: "PresenterButton",
        parts: &[],
        mockup: "vwPresenter's .vw-tools, .vw-timer svg, .vw-nav svg, .vw-fsz",
    },
    PanelWidget {
        widget: "PresenterText",
        parts: &[],
        mockup: "vwPresenter: .vw-timer, .vw-clock, .vw-nl, .vw-pos, .vw-paused, .vw-notes",
    },
    PanelWidget {
        widget: "PresenterProgress",
        parts: &[],
        mockup: "vwPresenter's .vw-prog",
    },
    PanelWidget {
        widget: "PresenterLine",
        parts: &[],
        mockup: "vwPresenter's .vw-vline, .vw-hline",
    },
    PanelWidget {
        widget: "NextEnd",
        parts: &[],
        mockup: "vwPresenter's .vw-next.vw-endn",
    },
    PanelWidget {
        widget: "StripTile",
        parts: &[],
        mockup: "vwPresenter's .vw-strip .vw-st2",
    },
    PanelWidget {
        widget: "CommandButton",
        parts: &["Place"],
        mockup: "vwPresenter's .vw-tbar, vwShow's step tools, statusbar .seg and .vb, .pbtn",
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
pub(crate) fn test_resources() -> [&'static Resources; 4] {
    [
        &slideglance_l10n::RESOURCES,
        &slideglance_look::RESOURCES,
        &crate::RESOURCES,
        &GALLERY_COPY,
    ]
}

/// The viewer's wording the gallery of the show's widgets draws: the commands the viewer's
/// command table names, for the tests only.
#[cfg(test)]
static GALLERY_COPY: Resources = Resources::new(
    "slideglance-panels gallery",
    &[
        ResourceFile::new(
            "ko",
            "gallery.ftl",
            include_str!("../../tests/strings/ko/gallery.ftl"),
        ),
        ResourceFile::new(
            "en",
            "gallery.ftl",
            include_str!("../../tests/strings/en/gallery.ftl"),
        ),
    ],
);
