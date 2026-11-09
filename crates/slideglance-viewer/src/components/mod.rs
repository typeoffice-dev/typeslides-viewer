//! The viewer's own widgets: what only the viewer draws, built from the look's tokens and
//! widgets (viewer.md 「위젯」). A screen draws these and the look's widgets and nothing else;
//! when the editor needs one of these it moves into `slideglance-look`.
//!
//! - [`SlideTile`]: a slide's preview with its number, in the slide list and the sorter. The
//!   picture is the canvas's texture; the tile places it and draws its border and marks.
//! - [`PendingSlide`]: the hatched place of a slide whose picture is still being drawn.
//! - [`NotesView`]: the speaker notes of the slide shown, as the canvas drew them.
//! - [`FindResults`]: the find's results list over the slide area.
//! - [`CommentsList`]: the comments pane's header, steps and thread cards.
//! - [`FailedSlide`]: the white card in the place of a slide that could not be drawn.
//! - [`BuildFailure`]: the slide area of a presentation that did not build, with its errors.
//! - [`EndScreen`]: the show's black end screen with its line of text.
//! - [`ShowTools`]: the show tools bar on two rows, at the screen's lower left over the slide,
//!   for a phone held upright.
//! - [`ShowBar`], [`BarGrip`], [`InkDotButton`], [`BarRule`]: the show's two toolbars along a
//!   screen edge, their grip, the ink bar's colour and width button and the rule between its
//!   groups.
//! - [`InkLayer`]: the ink of the show's slide and the laser pointer over it.
//! - [`BlankScreen`]: the show's black or white screen.
//! - [`ShowGrid`]: the all-slides grid over the show.
//! - [`show_menu`]: the pen menu and the 「기타 슬라이드 쇼 옵션」 menu of the show tools;
//!   [`tool_menu`]: the same rows as a light or dark menu, the ink menu on a picked stroke.
//! - [`InkPick`]: the picked stroke's outline over the normal view's slide, and the place
//!   that takes the presses on the slide's ink.
//! - [`MediaBar`]: the media controls under a playing video or sound on the show's slide, and
//!   [`CaptionLine`], a video's caption where the system player draws none, and
//!   [`ClickHighlight`], the outline around a shape held pressed whose hyperlink highlights clicks.
//! - [`TriggerSpot`]: the place of a shape on the show's slide whose press starts one of the
//!   slide's trigger sequences: the hand pointer over it, a button named after the shape for
//!   the keyboard and the screen reader, and its focus ring.
//! - [`PresenterTool`], [`PresenterButton`], [`PresenterText`], [`PresenterProgress`],
//!   [`PresenterLine`], [`NextEnd`], [`StripTile`]: the parts of the presenter view, at the size
//!   its screen gives them.
//! - [`CommandButton`]: a command's button where a bar places it, drawn with the look's
//!   toolbar button, status segment or button.
//! - [`ShortcutSheet`]: the keyboard shortcuts page.
//! - [`PageTitle`], [`SettingGroup`], [`Crumb`], [`AboutCard`]: the parts of the settings and
//!   about pages.
//! - [`LicenseTable`]: the open-source license list.
//!
//! [`CATALOGUE`] lists them with the mockup helper each matches.
#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "the viewer's component module draws its widgets with egui itself, as slideglance-look does"
)]

mod animations;
mod command_button;
mod failure;
mod font_table;
mod ink;
mod license_table;
mod media_bar;
mod panes;
mod presenter;
mod settings_parts;
mod shortcut_sheet;
mod show_bar;
mod show_layers;
mod slide_tile;

pub use animations::{
    AnimationList, AnimationNames, AnimationTag, AnimationsAnswer, EditNames, EditPane,
    EffectDetail, EffectItem, PaneEdit, SIDES, class_icon, tag_places,
};
pub(crate) use command_button::{CommandButton, Place};
pub(crate) use failure::{BuildFailure, ErrorRow, FailedSlide};
pub(crate) use font_table::{FontGroupRow, FontGroupState, FontGroupTable};
pub(crate) use license_table::{LicenseRow, LicenseTable};
pub use media_bar::{CaptionLine, ClickHighlight, MediaBar, MediaBarNames, MediaBarPress};
pub use panes::{
    CommentsAnswer, CommentsList, FindResults, NotesView, ResultRow, SlideScrollBars, ThreadCard,
    element_mark, hit_mark,
};
pub(crate) use presenter::{
    NextEnd, PresenterButton, PresenterLine, PresenterProgress, PresenterText, PresenterTool,
    StripTile,
};
pub(crate) use settings_parts::{AboutCard, Crumb, PageTitle, SettingGroup};
pub(crate) use shortcut_sheet::{SheetGroup, SheetRow, ShortcutSheet};
pub(crate) use show_bar::{
    BarContent, BarGrip, BarMetrics, BarRule, InkDotButton, ShowBar, allocate_item, bar_rect,
    bar_size, clear_of, dropped_place, fitting,
};
pub(crate) use show_layers::{
    BlankScreen, GridKey, GridSlide, InkLayer, InkPick, ReplayLayer, RulerView, ShowGrid,
    ShowMenuPressed, ShowMenuRow, effect_color, long_press_menu, show_menu, tool_menu,
};
pub(crate) use slide_tile::thumbnail_height;
pub use slide_tile::{NUMBER_COLUMN, NumberPlace, PendingSlide, SlideTile};

#[cfg(test)]
mod gallery;

#[cfg(test)]
use std::path::PathBuf;
#[cfg(test)]
use std::sync::Arc;

use egui::{
    Align2, Area, Context, CornerRadius, CursorIcon, FontFamily, FontId, Frame, Id, InnerResponse,
    Order, Pos2, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Widget, WidgetInfo, pos2,
    vec2,
};
#[cfg(test)]
use slideglance_font::{AppFonts, DirectorySource};
use slideglance_l10n::ScreenText;
use slideglance_look::form::Metrics;
use slideglance_look::palette::colors;
use slideglance_look::tokens::{DISABLED_OPACITY, LINE_WIDTH, show, touch};
use slideglance_look::{Icon, IconSize, Look};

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
        widget: "SlideTile",
        parts: &["NumberPlace"],
        mockup: "vwThumbs (.vw-thumbs .th) and the sorter's tiles",
    },
    ViewerWidget {
        widget: "PendingSlide",
        parts: &[],
        mockup: "vwThumbs's pending preview (.vw-thumbs .vw-ph)",
    },
    ViewerWidget {
        widget: "FailedSlide",
        parts: &[],
        mockup: "the failed slide's card (.vw-fail)",
    },
    ViewerWidget {
        widget: "BuildFailure",
        parts: &["ErrorRow"],
        mockup: "vwEmpty with the list of errors (.vw-empty, .vw-diag)",
    },
    ViewerWidget {
        widget: "EndScreen",
        parts: &[],
        mockup: "vwShow's end screen (.vw-endtxt)",
    },
    ViewerWidget {
        widget: "ShowTools",
        parts: &["ShowToolButton"],
        mockup: "vwCtl (.vw-ctl)",
    },
    ViewerWidget {
        widget: "InkLayer",
        parts: &[],
        mockup: "VW_INK, .vg-hl and .vg-laser over vwShow",
    },
    ViewerWidget {
        widget: "BlankScreen",
        parts: &[],
        mockup: "vwShow(0) (black) and the white screen's .vw-full",
    },
    ViewerWidget {
        widget: "ShowGrid",
        parts: &["GridSlide", "GridKey", "GridOutcome"],
        mockup: "vwJump (.vw-jump)",
    },
    ViewerWidget {
        widget: "show_menu",
        parts: &["ShowMenuRow", "ShowMenuPressed"],
        mockup: "VW_PEN_MENU and VW_MORE (.vw-menu, .vw-colors)",
    },
    ViewerWidget {
        widget: "tool_menu",
        parts: &["ShowMenuRow", "ShowMenuPressed"],
        mockup: "VW_INK_MENU (.vw-menu, .vw-colors, .vw-widths)",
    },
    ViewerWidget {
        widget: "ShowBar",
        parts: &["BarContent", "BarMetrics"],
        mockup: "vwbBar (.vwb-bar, .vwb-bar.v)",
    },
    ViewerWidget {
        widget: "BarGrip",
        parts: &[],
        mockup: "vwbGrip (.vwb-bar span.grip)",
    },
    ViewerWidget {
        widget: "InkDotButton",
        parts: &[],
        mockup: "the 「색과 굵기」 dot (.vwb-bar span.dot)",
    },
    ViewerWidget {
        widget: "BarRule",
        parts: &[],
        mockup: "the rule between groups (.vwb-bar b)",
    },
    ViewerWidget {
        widget: "InkPick",
        parts: &[],
        mockup: "VW_INK_PICK (.vw-inkpick)",
    },
    ViewerWidget {
        widget: "TriggerSpot",
        parts: &[],
        mockup: "none: a trigger shape draws as the slide draws it; PowerPoint shows the hand pointer over it",
    },
    ViewerWidget {
        widget: "PresenterTool",
        parts: &[],
        mockup: "vwPresenter's .vw-tbar",
    },
    ViewerWidget {
        widget: "PresenterButton",
        parts: &[],
        mockup: "vwPresenter's .vw-tools, .vw-timer svg, .vw-nav svg, .vw-fsz",
    },
    ViewerWidget {
        widget: "PresenterText",
        parts: &[],
        mockup: "vwPresenter: .vw-timer, .vw-clock, .vw-nl, .vw-pos, .vw-paused, .vw-notes",
    },
    ViewerWidget {
        widget: "PresenterProgress",
        parts: &[],
        mockup: "vwPresenter's .vw-prog",
    },
    ViewerWidget {
        widget: "PresenterLine",
        parts: &[],
        mockup: "vwPresenter's .vw-vline, .vw-hline",
    },
    ViewerWidget {
        widget: "NextEnd",
        parts: &[],
        mockup: "vwPresenter's .vw-next.vw-endn",
    },
    ViewerWidget {
        widget: "StripTile",
        parts: &[],
        mockup: "vwPresenter's .vw-strip .vw-st2",
    },
    ViewerWidget {
        widget: "CommandButton",
        parts: &["Place"],
        mockup: "vwPresenter's .vw-tbar, vwShow's step tools, statusbar .seg and .vb, .pbtn",
    },
    ViewerWidget {
        widget: "ShortcutSheet",
        parts: &["SheetGroup", "SheetRow"],
        mockup: "vwKeys (.vw-ktab .vw-kg)",
    },
    ViewerWidget {
        widget: "PageTitle",
        parts: &[],
        mockup: "vwSettings's `.bs-page h3`",
    },
    ViewerWidget {
        widget: "SettingGroup",
        parts: &[],
        mockup: "vwSetGroup (.vw-sg, .vw-sg h4)",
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
        widget: "NotesView",
        parts: &[],
        mockup: "vwNotes (.notes.ro)",
    },
    ViewerWidget {
        widget: "FindResults",
        parts: &["ResultRow"],
        mockup: "「뷰어 · 슬라이드에서 찾기」's .vw-fres",
    },
    ViewerWidget {
        widget: "CommentsList",
        parts: &["ThreadCard", "CommentsAnswer"],
        mockup: "vgComments (.pn-pane, .pn-th)",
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

/// The show's end screen: black, its line 28 points large and 64 points from the top,
/// centred (viewer.md 「치수」 슬라이드 쇼 · 끝 화면 문구).
#[derive(Debug)]
pub struct EndScreen {
    text: ScreenText,
}

impl EndScreen {
    /// The end screen saying `text`.
    #[must_use]
    pub fn new(text: ScreenText) -> Self {
        EndScreen { text }
    }
}

impl Widget for EndScreen {
    fn ui(self, ui: &mut Ui) -> Response {
        let rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(rect, Sense::click());
        // A touch screen's end line is smaller and higher.
        let (size, top) = match Metrics::of(ui).touch() {
            true => (show::TOUCH_END_TEXT, show::TOUCH_END_TOP),
            false => (show::END_TEXT, show::END_TOP),
        };
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::ZERO, show::BLACK);
        painter.text(
            pos2(rect.center().x, rect.top() + top),
            Align2::CENTER_TOP,
            self.text.as_str(),
            FontId::new(size, FontFamily::Proportional),
            show::TEXT,
        );
        let name = self.text.as_str().to_owned();
        response.widget_info(move || WidgetInfo::labeled(Role::Label, true, name.clone()));
        response
    }
}

/// The show tools bar over the screen `screen` (viewer.md 「치수」 슬라이드 쇼 · 쇼 도구 막대):
/// a row at its lower left on `#191919` at 78 %, holding what `add` draws, the buttons the
/// show passes it.
#[derive(Debug)]
pub struct ShowTools {
    screen: Rect,
    touch: bool,
    slide: Option<Rect>,
    rows: bool,
    metrics: Option<BarMetrics>,
}

impl ShowTools {
    #[must_use]
    pub fn new(screen: Rect) -> Self {
        ShowTools {
            screen,
            touch: false,
            slide: None,
            rows: false,
            metrics: None,
        }
    }

    /// Draws it at a show toolbar's size: its buttons, padding and gap, on both axes (viewer.md
    /// 「치수」 도구 막대 크기).
    #[must_use]
    pub fn metrics(mut self, m: BarMetrics) -> Self {
        self.metrics = Some(m);
        self
    }

    /// Lets the buttons stand on two rows, where `add` ends the first ([`Ui::end_row`]): the
    /// phone held upright has no room for one (viewer.md 「휴대폰 등급」 슬라이드 쇼).
    #[must_use]
    pub fn rows(mut self, rows: bool) -> Self {
        self.rows = rows;
        self
    }

    /// With touch input, over the screen whose slide stands at `slide`: its buttons stand the
    /// touch gap apart (viewer.md 「터치 치수」) and the bar in the band below the slide when it
    /// fits there, from the slide's left edge.
    #[must_use]
    pub fn touch(mut self, touch: bool, slide: Rect) -> Self {
        self.touch = touch;
        self.slide = Some(slide);
        self
    }

    /// The bar's lower left corner for a bar `height` points high.
    fn corner(&self, height: f32) -> Pos2 {
        let s = self.screen;
        match (self.touch, self.slide) {
            (true, Some(slide)) => {
                let band = s.bottom() - slide.bottom();
                let lowest = s.bottom() - show::TOOLS_TOUCH_BELOW;
                let bottom = if band >= height + 2.0 * show::TOOLS_TOUCH_BELOW {
                    (slide.bottom() + (band - height) / 2.0 + height).min(lowest)
                } else {
                    lowest
                };
                // The bar keeps to the slide's left edge where the slide stands between bars.
                pos2(slide.left().max(s.left()) + show::TOOLS_TOUCH_LEFT, bottom)
            }
            _ => pos2(s.left() + show::TOOLS_LEFT, s.bottom() - show::TOOLS_BOTTOM),
        }
    }

    /// Draws the bar and what `add` puts in it, and answers what `add` answers with the bar's
    /// response, which tells whether the pointer stands over it.
    pub fn show<R>(self, ctx: &Context, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        let lines = if self.rows { 2.0 } else { 1.0 };
        let (button, padding, gap) = match (self.metrics, self.touch) {
            (Some(m), _) => (m.button, m.padding, m.gap),
            (None, true) => (show::TOOLS_BUTTON, show::TOOLS_PADDING, touch::GAP),
            (None, false) => (show::TOOLS_BUTTON, show::TOOLS_PADDING, show::TOOLS_GAP),
        };
        let corner = self.corner(button * lines + gap * (lines - 1.0) + 2.0 * padding);
        // The bar shows and hides at once, as PowerPoint's slide show controls do.
        Area::new(Id::unique("slideglance-show-tools"))
            .fade_in(false)
            .order(Order::Foreground)
            .pivot(Align2::LEFT_BOTTOM)
            .fixed_pos(corner)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(show::TOOLS_FILL)
                    .stroke(Stroke::new(LINE_WIDTH, show::TOOLS_BORDER))
                    .corner_radius(CornerRadius::same(show::TOOLS_RADIUS))
                    .inner_margin(padding)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = vec2(gap, gap);
                        ui.set_min_height(button);
                        match self.rows {
                            true => ui.horizontal_wrapped(add).inner,
                            false => ui.horizontal_centered(add).inner,
                        }
                    })
                    .inner
            })
    }
}

/// A button of the show tools bar (viewer.md 「치수」 슬라이드 쇼 · 쇼 도구 막대): 44 by 44 points,
/// its icon 28 points in white, widened to hold its name when it shows one; white at 16 % under
/// the pointer, faint while its command does not run.
pub struct ShowToolButton<'a> {
    look: &'a Look,
    icon: Icon,
    text: ScreenText,
    named: bool,
    enabled: bool,
    /// `Some` for a toggle button (its tool or its picker is on or off), `None` for a plain one.
    on: Option<bool>,
    side: f32,
    icon_size: IconSize,
    target: Option<BarMetrics>,
}

impl<'a> ShowToolButton<'a> {
    /// The button of `icon`, named `text` for the screen reader and the tooltip.
    #[must_use]
    pub fn new(look: &'a Look, icon: Icon, text: ScreenText) -> Self {
        ShowToolButton {
            look,
            icon,
            text,
            named: false,
            enabled: true,
            on: None,
            side: show::TOOLS_BUTTON,
            icon_size: IconSize::S28,
            target: None,
        }
    }

    /// Draws it at a show toolbar's size and senses over that size's touch target.
    #[must_use]
    pub fn metrics(mut self, m: BarMetrics) -> Self {
        self.side = m.button;
        self.icon_size = m.icon;
        self.target = Some(m);
        self
    }

    /// Makes it a toggle button when `state` is `Some`, drawn pressed while it holds `true`, and a
    /// plain button when it is `None`.
    #[must_use]
    pub fn toggled(mut self, state: Option<bool>) -> Self {
        self.on = state;
        self
    }

    /// Makes it a toggle button, drawn pressed while `on`: the tool it turns on is on (mockup
    /// `.vw-ctl span.hov`). A screen reader hears its pressed state both ways.
    #[must_use]
    pub fn on(mut self, on: bool) -> Self {
        self.on = Some(on);
        self
    }

    /// Shows its name beside its icon (「쇼 마침」).
    #[must_use]
    pub fn named(mut self, named: bool) -> Self {
        self.named = named;
        self
    }

    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

/// How much wider than a bare button a button named `text` is, at the show tools bar's text
/// size: the room its name takes beside its icon.
#[must_use]
pub fn named_extra(ctx: &Context, text: &str, m: BarMetrics) -> f32 {
    let font = FontId::new(show::TOOLS_TEXT, FontFamily::Proportional);
    let label = ctx.fonts_mut(|f| {
        f.layout_no_wrap(text.to_owned(), font, show::TOOLS_INK)
            .size()
            .x
    });
    let icon = f32::from(m.icon.points());
    (show::TOOLS_LABEL_LEFT + icon + show::TOOLS_LABEL_GAP + label + show::TOOLS_LABEL_RIGHT
        - m.button)
        .max(0.0)
}

impl Widget for ShowToolButton<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let font = FontId::new(show::TOOLS_TEXT, FontFamily::Proportional);
        let galley = self.named.then(|| {
            ui.painter()
                .layout_no_wrap(self.text.as_str().to_owned(), font, show::TOOLS_INK)
        });
        let icon = f32::from(self.icon_size.points());
        let width = match &galley {
            Some(g) => (show::TOOLS_LABEL_LEFT
                + icon
                + show::TOOLS_LABEL_GAP
                + g.size().x
                + show::TOOLS_LABEL_RIGHT)
                .max(self.side),
            None => self.side,
        };
        let sense = match self.enabled {
            true => Sense::click(),
            false => Sense::hover(),
        };
        let size = vec2(width, self.side);
        let (rect, response) = match self.target {
            Some(m) => allocate_item(ui, size, m, sense),
            None => ui.allocate_exact_size(size, sense),
        };
        let tint = match self.enabled {
            true => show::TOOLS_INK,
            false => show::TOOLS_INK.gamma_multiply(DISABLED_OPACITY),
        };
        if self.on == Some(true) || (self.enabled && response.hovered()) {
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(show::TOOLS_HOVER_RADIUS),
                show::TOOL_HOVER,
            );
        }
        let left = match &galley {
            Some(_) => rect.left() + show::TOOLS_LABEL_LEFT,
            None => rect.center().x - icon / 2.0,
        };
        let at = Rect::from_min_size(pos2(left, rect.center().y - icon / 2.0), vec2(icon, icon));
        if let Some(texture) = self.look.icon(ui.ctx(), self.icon, self.icon_size) {
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            ui.painter().image(texture.id(), at, uv, tint);
        }
        if let Some(g) = galley {
            let pos = pos2(
                at.right() + show::TOOLS_LABEL_GAP,
                rect.center().y - g.size().y / 2.0,
            );
            ui.painter().galley(pos, g, tint);
        }
        let name = self.text.as_str().to_owned();
        let (enabled, on) = (self.enabled, self.on);
        response.widget_info(move || {
            let mut info = WidgetInfo::labeled(Role::Button, enabled, name.clone());
            info.selected = on;
            info
        });
        response
    }
}

/// The place `rect` (screen points) of a trigger shape on the show's slide, named `name` for
/// the keyboard and the screen reader. It draws nothing of the shape, which the slide draws;
/// it shows the hand pointer over it and a ring while it has the keyboard, and a press or
/// Space and Return while it has the keyboard click it.
#[derive(Debug)]
pub struct TriggerSpot {
    rect: Rect,
    name: String,
}

impl TriggerSpot {
    #[must_use]
    pub fn new(rect: Rect, name: String) -> Self {
        TriggerSpot { rect, name }
    }
}

impl Widget for TriggerSpot {
    fn ui(self, ui: &mut Ui) -> Response {
        let id = ui
            .scope_id()
            .with(("trigger", self.name.as_str(), self.rect.min.x as i32));
        let response = ui
            .interact(self.rect, id, Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if response.has_focus() {
            ui.painter().rect_stroke(
                self.rect,
                CornerRadius::ZERO,
                Stroke::new(LINE_WIDTH * 2.0, colors(ui).accent),
                StrokeKind::Outside,
            );
        }
        let name = self.name;
        response.widget_info(move || WidgetInfo::labeled(Role::Button, true, name.clone()));
        response
    }
}
