//! The viewer's own widgets: what only the viewer draws, built from the look's tokens and
//! widgets (viewer.md 「위젯」). A screen draws these and the look's widgets and nothing else;
//! when the editor needs one of these it moves into `slideglance-look`, or into
//! `slideglance-panels` when it reads a deck type. The show's widgets are the look's and the
//! panels', which this module re-exports.
//!
//! - [`AnimationList`]: the viewer's animation pane.
//! - [`FontGroupTable`]: the font groups of the fonts page.
//! - [`ShortcutSheet`]: the keyboard shortcuts page.
//! - [`Crumb`], [`AboutCard`]: the parts of the settings and about pages.
//! - [`LicenseTable`]: the open-source license list.
//!
//! [`CATALOGUE`] lists them with the mockup helper each matches.
#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "the viewer's component module draws its widgets with egui itself, as slideglance-look does"
)]

mod animations;
mod font_table;
mod license_table;
mod scroll_bars;
mod settings_parts;
mod shortcut_sheet;

pub use animations::{AnimationList, AnimationNames, AnimationsAnswer, EditPane, PaneEdit};
pub(crate) use font_table::{FontGroupRow, FontGroupState, FontGroupTable};
pub(crate) use license_table::{LicenseRow, LicenseTable};
pub use scroll_bars::SlideScrollBars;
pub(crate) use settings_parts::{AboutCard, Crumb, PageTitle, SettingGroup};
pub(crate) use shortcut_sheet::{SheetGroup, SheetRow, ShortcutSheet};
pub use slideglance_look::widgets::{
    BarMetrics, BuildFailure, CaptionLine, ClickHighlight, CommandButton, EndScreen, ErrorRow,
    FailedSlide, MediaBar, MediaBarNames, MediaBarPress, NextEnd, Place, PresenterButton,
    PresenterLine, PresenterProgress, PresenterText, PresenterTool, ShowToolButton, ShowTools,
    StripTile, TriggerSpot, allocate_item, named_extra,
};
pub use slideglance_panels::widgets::{
    BarContent, BarGrip, BarRule, BlankScreen, GridKey, GridSlide, InkDotButton, InkLayer, InkPick,
    NUMBER_COLUMN, NumberPlace, PendingSlide, ReplayLayer, RulerView, ShowBar, ShowGrid,
    ShowMenuPressed, ShowMenuRow, SlideTile, bar_rect, bar_size, clear_of, dropped_place,
    effect_color, fitting, long_press_menu, show_menu, thumbnail_height, tool_menu,
};

#[cfg(test)]
mod gallery;

#[cfg(test)]
use std::path::PathBuf;
#[cfg(test)]
use std::sync::Arc;

#[cfg(test)]
use slideglance_font::{AppFonts, DirectorySource};

/// The app font set the crate's own kittests measure with, from `$SLIDEGLANCE_FONTS`.
#[cfg(test)]
pub(crate) fn test_app_fonts() -> Arc<AppFonts> {
    let dir = std::env::var_os("SLIDEGLANCE_FONTS")
        .map(PathBuf::from)
        .expect("SLIDEGLANCE_FONTS names the app font set");
    Arc::new(AppFonts::new(DirectorySource::new(dir)).expect("the app font set's lock reads"))
}

/// One widget of this module, as the look's catalogue lists its own: the widget, the values that
/// shape it, and the mockup helper drawing the same part. The module's gallery test draws every
/// one and fails when a widget this module defines is missing here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewerWidget {
    /// The widget.
    pub widget: &'static str,
    /// The values a caller passes to shape it.
    pub parts: &'static [&'static str],
    /// The mockup helper drawing the same part (editor `docs/design/mockup/parts/70-viewer.js`).
    pub mockup: &'static str,
}

/// Every widget of this module.
pub const CATALOGUE: &[ViewerWidget] = &[
    ViewerWidget {
        widget: "ShortcutSheet",
        parts: &["SheetGroup", "SheetRow"],
        mockup: "vwKeys (.vw-ktab .vw-kg)",
    },
    ViewerWidget {
        widget: "Crumb",
        parts: &[],
        mockup: "「뷰어 · 설정 · 오픈 소스 라이선스」's .vw-crumb",
    },
    ViewerWidget {
        widget: "AboutCard",
        parts: &[],
        mockup: "vwAbout (.vw-about, .vw-logo, .vw-ver, dl, .vw-acts2)",
    },
    ViewerWidget {
        widget: "SlideScrollBars",
        parts: &[],
        mockup: "「뷰어 · 확대」's .vw-sb",
    },
    ViewerWidget {
        widget: "LicenseTable",
        parts: &["LicenseRow"],
        mockup: "「뷰어 · 설정 · 오픈 소스 라이선스」's .vw-lic",
    },
];
