//! The panels' own widgets: what the shared panels draw and the look does not hold, built from
//! the look's tokens and widgets (viewer.md 「위젯」). A panel draws these and the look's widgets
//! and nothing else.
//!
//! - [`SlideTile`]: a slide's preview with its number, in the slide list and the sorter. The
//!   picture is the canvas's texture; the tile places it and draws its border and marks.
//!   [`DropMark`] is the line between two tiles of the sorter where slides dragged drop.
//! - [`PendingSlide`]: the hatched place of a slide whose picture is still being drawn.
//! - [`NotesView`]: the speaker notes of the slide shown, as the canvas drew them.
//! - [`AnimationTag`], [`EffectGroupHead`], [`EffectItemRow`], [`EffectTools`],
//!   [`EffectAddList`], [`EffectDragGhost`], [`EffectSettings`], [`SecondsField`]: the animation
//!   pane's order tag, the heading above the effects a click on a shape starts, effect row and
//!   edit controls, which the viewer's pane and the editor's pane each compose.
//! - [`CommentMarker`]: the mark a comment thread puts on the slide while 검토 › 「메모 표시」's
//!   markers are shown, which a press makes the active thread.
//! - The show's bars and layers (viewer.md 「쇼와 발표자 보기」): [`ShowBar`], [`BarGrip`],
//!   [`InkDotButton`] and [`BarRule`], the two toolbars along a screen edge, placed by the show's
//!   bar settings; [`InkLayer`], the ink and the laser pointer over the slide;
//!   [`BlankScreen`], the black or white screen; [`ShowGrid`], the all-slides grid; [`show_menu`]
//!   and [`tool_menu`], the pen menu, the 「기타 슬라이드 쇼 옵션」 menu and the ink menu;
//!   [`InkPick`], the picked stroke's outline.
//!
//! The comments list and the find's results list are the shared panels' widgets
//! (`typecore_panels::widgets`).
//!
//! The show's end screen, tools bar and buttons, a medium's controls, the presenter view's parts,
//! a command's button and a failed slide's card are the look's widgets (`typecore_look::widgets`).
//!
//! [`CATALOGUE`] lists them with the mockup helper each matches.
#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "the panels' widget module draws its widgets with egui itself, as typecore-look does"
)]

mod animation_parts;
mod comment_marker;
mod ink;
mod media_bar;
mod notes_view;
mod presenter;
mod presenter_parts;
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
use typecore_font::{AppFonts, DirectorySource};
#[cfg(test)]
use typecore_l10n::{ResourceFile, Resources};

pub use animation_parts::{
    AnimationTag, EffectAddList, EffectChange, EffectDetail, EffectDragGhost, EffectEditNames,
    EffectGroupHead, EffectItem, EffectItemRow, EffectRepeat, EffectSettings, EffectStarter,
    EffectTool, EffectTools, EffectTriggers, SIDES, SecondsField, TagMark, class_color, class_icon,
    tag_places,
};
pub use comment_marker::CommentMarker;
pub use media_bar::{
    CaptionLine, ClickHighlight, MediaBar, MediaBarNames, MediaBarPress, MediaMark,
};
pub use notes_view::NotesView;
pub use presenter::PresenterLayout;
pub use presenter_parts::{
    NextEnd, PresenterButton, PresenterLine, PresenterProgress, PresenterText, PresenterTool,
    StripTile,
};
pub use show_bar::{
    BarContent, BarGrip, BarRule, InkDotButton, ShowBar, bar_rect, bar_size, clear_of,
    dropped_place, fitting,
};
pub use show_layers::{
    BlankScreen, GridKey, GridSlide, InkLayer, InkPick, ReplayLayer, RulerView, ShowGrid,
    ShowMenuPressed, ShowMenuRow, effect_color, ink_color, long_press_menu, show_menu, tool_menu,
};
pub use show_parts::{
    BarMetrics, BarScale, EndScreen, ShowToolButton, ShowTools, TriggerSpot, allocate_item,
    named_extra,
};
pub use slide_tile::{
    DropMark, NUMBER_COLUMN, NumberPlace, PendingSlide, SlideTile, TileDot, thumbnail_height,
};

use typecore_panels::widgets::PanelWidget;

/// Every widget of this module.
pub const CATALOGUE: &[PanelWidget] = &[
    PanelWidget {
        widget: "SlideTile",
        parts: &["NumberPlace", "TileDot", "DropMark"],
        mockup: "vwThumbs (.vw-thumbs .th), the sorter's tiles and its drop mark (evSorterGrid)",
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
        widget: "AnimationTag",
        parts: &["TagMark"],
        mockup: "vaTags (79-viewer-animations.js)",
    },
    PanelWidget {
        widget: "CommentMarker",
        parts: &[],
        mockup: "cmMarks (90-review-comment-marks.js)",
    },
    PanelWidget {
        widget: "EffectGroupHead",
        parts: &[],
        mockup: "vaHead (79-viewer-animations.js)",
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
        widget: "EffectDragGhost",
        parts: &[],
        mockup: "eaPane's dragged row (.ea-ghost, 93-editor-animation-pane.js)",
    },
    PanelWidget {
        widget: "EffectSettings",
        parts: &[
            "EffectDetail",
            "EffectChange",
            "EffectRepeat",
            "EffectStarter",
            "EffectTriggers",
        ],
        mockup: "vaeFold, vaeField and vaeTrigger (79-viewer-animations-edit.js)",
    },
    PanelWidget {
        widget: "SecondsField",
        parts: &[],
        mockup: "vaeField (79-viewer-animations-edit.js)",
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
        parts: &["BarContent"],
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
        widget: "EndScreen",
        parts: &[],
        mockup: "vwShow's end screen (.vw-endtxt)",
    },
    PanelWidget {
        widget: "ShowTools",
        parts: &[
            "ShowToolButton",
            "BarMetrics",
            "BarScale",
            "allocate_item",
            "named_extra",
        ],
        mockup: "vwCtl (.vw-ctl)",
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
        widget: "MediaBar",
        parts: &["MediaBarNames", "MediaBarPress"],
        mockup: "vmBar (parts/75-viewer-media.js, .vm-bar, .vm-track, .vm-time) in 「뷰어 · 슬라이드 쇼 · 미디어 컨트롤」",
    },
    PanelWidget {
        widget: "MediaMark",
        parts: &[],
        mockup: "vmMark (parts/75-viewer-media.js, .vm-mark) in 「뷰어 · 슬라이드 쇼 · 온라인 미디어」",
    },
    PanelWidget {
        widget: "CaptionLine",
        parts: &[],
        mockup: ".vm-cap (parts/75-viewer-media.js) in 「뷰어 · 슬라이드 쇼 · 자막」",
    },
    PanelWidget {
        widget: "ClickHighlight",
        parts: &[],
        mockup: "vmFlash (parts/75-viewer-media.js, .vm-flash) in 「뷰어 · 슬라이드 쇼 · 클릭 강조」",
    },
];

/// The app font set the crate's own kittests measure with, from `$TYPECORE_FONTS`.
#[cfg(test)]
pub(crate) fn test_app_fonts() -> Arc<AppFonts> {
    let dir = typecore_font::env::FONTS
        .get()
        .map(PathBuf::from)
        .expect("TYPECORE_FONTS names the app font set");
    Arc::new(AppFonts::new(DirectorySource::new(dir)).expect("the app font set's lock reads"))
}

/// The screen text the crate's own kittests draw: the units', the look's and the panels'.
#[cfg(test)]
pub(crate) fn test_resources() -> [&'static Resources; 4] {
    [
        &typecore_l10n::RESOURCES,
        &typecore_look::RESOURCES,
        &crate::RESOURCES,
        &GALLERY_COPY,
    ]
}

/// The viewer's wording the gallery of the show's widgets draws: the commands the viewer's
/// command table names, for the tests only.
#[cfg(test)]
static GALLERY_COPY: Resources = Resources::new(
    "typeslides-panels gallery",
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
