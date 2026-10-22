//! The viewer's own widgets: what only the viewer draws, built from the look's tokens and
//! widgets (viewer.md 「위젯」). A screen draws these and the look's widgets and nothing else;
//! when the editor needs one of these it moves into `slideglance-look`.
//!
//! - [`SlideTile`]: a slide's preview with its number, in the slide list and the sorter. The
//!   picture is the canvas's texture; the tile places it and draws its border and marks.
//! - [`PendingSlide`]: the hatched place of a slide whose picture is still being drawn.
//! - [`EndScreen`]: the show's black end screen with its line of text.
//! - [`PresenterText`]: the presenter view's elapsed time, headings and notes.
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

mod command_button;
mod license_table;
mod settings_parts;
mod shortcut_sheet;

pub(crate) use command_button::{CommandButton, Place};
pub(crate) use license_table::{LicenseRow, LicenseTable};
pub(crate) use settings_parts::{AboutCard, Crumb, PageTitle, SettingGroup};
pub(crate) use shortcut_sheet::{SheetGroup, SheetRow, ShortcutSheet};

#[cfg(test)]
mod gallery;

use std::f32::consts::SQRT_2;

use egui::{
    Align2, Color32, CornerRadius, FontFamily, FontId, Label as EguiLabel, Rect, Response,
    RichText, Role, Sense, Stroke, StrokeKind, TextureId, Ui, Vec2, Widget, WidgetInfo, pos2, vec2,
};
use slideglance_l10n::ScreenText;
use slideglance_look::tokens::{ACCENT, LINE_WIDTH, show, slides};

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
        widget: "EndScreen",
        parts: &[],
        mockup: "vwShow's end screen (.vw-endtxt)",
    },
    ViewerWidget {
        widget: "PresenterText",
        parts: &[],
        mockup: "vwPresenter: .vw-timer, .vw-nl, .vw-notes",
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
        widget: "LicenseTable",
        parts: &["LicenseRow"],
        mockup: "「뷰어 · 설정 · 오픈 소스 라이선스」's .vw-lic",
    },
];

/// Where a tile puts a slide's number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumberPlace {
    /// In a column left of the preview, as the slide list does.
    Beside,
    /// Under the preview, as the sorter does.
    Below,
}

/// The width of the number column left of a slide list preview.
pub const NUMBER_COLUMN: f32 = 24.0;

/// A slide's preview: the canvas's picture `size` points large with a 1 point border, the
/// accent border outside it when chosen, drawn at 45 % when the deck hides the slide (its
/// number struck through), and its number beside or below it.
#[derive(Debug)]
pub struct SlideTile {
    picture: Option<TextureId>,
    size: Vec2,
    number: ScreenText,
    place: NumberPlace,
    chosen: bool,
    hidden: bool,
    pending: bool,
}

impl SlideTile {
    /// The tile of the slide numbered `number`, its picture `size` points large; `picture` is
    /// the canvas's texture, `None` while it cannot be drawn.
    #[must_use]
    pub fn new(picture: Option<TextureId>, size: Vec2, number: ScreenText) -> Self {
        SlideTile {
            picture,
            size,
            number,
            place: NumberPlace::Beside,
            chosen: false,
            hidden: false,
            pending: false,
        }
    }

    /// Whether the slide's picture is still being drawn: the preview is hatched until it is.
    #[must_use]
    pub fn pending(mut self, pending: bool) -> Self {
        self.pending = pending;
        self
    }

    /// Puts the number at `place`.
    #[must_use]
    pub fn number_place(mut self, place: NumberPlace) -> Self {
        self.place = place;
        self
    }

    /// Whether the slide is the one chosen.
    #[must_use]
    pub fn chosen(mut self, chosen: bool) -> Self {
        self.chosen = chosen;
        self
    }

    /// Whether the deck hides the slide from the show.
    #[must_use]
    pub fn hidden(mut self, hidden: bool) -> Self {
        self.hidden = hidden;
        self
    }

    /// The space the tile takes: the preview and its number.
    #[must_use]
    pub fn outer_size(size: Vec2, place: NumberPlace) -> Vec2 {
        match place {
            NumberPlace::Beside => vec2(NUMBER_COLUMN + size.x, size.y),
            NumberPlace::Below => vec2(
                size.x,
                size.y + slides::NUMBER_GAP + slides::NUMBER_TEXT * 1.5,
            ),
        }
    }
}

impl Widget for SlideTile {
    fn ui(self, ui: &mut Ui) -> Response {
        let outer = SlideTile::outer_size(self.size, self.place);
        let (rect, response) = ui.allocate_exact_size(outer, Sense::click());
        if ui.is_rect_visible(rect) {
            let picture = match self.place {
                NumberPlace::Beside => {
                    Rect::from_min_size(rect.min + vec2(NUMBER_COLUMN, 0.0), self.size)
                }
                NumberPlace::Below => Rect::from_min_size(rect.min, self.size),
            };
            let painter = ui.painter();
            if self.pending {
                hatch(painter, picture);
            }
            if let Some(texture) = self.picture {
                let tint = if self.hidden {
                    Color32::WHITE.gamma_multiply(slides::HIDDEN_OPACITY)
                } else {
                    Color32::WHITE
                };
                let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                painter.image(texture, picture, uv, tint);
            }
            painter.rect_stroke(
                picture,
                CornerRadius::ZERO,
                Stroke::new(LINE_WIDTH, slides::BORDER),
                StrokeKind::Inside,
            );
            if self.chosen {
                painter.rect_stroke(
                    picture,
                    CornerRadius::ZERO,
                    Stroke::new(slides::CHOSEN_WIDTH, ACCENT),
                    StrokeKind::Outside,
                );
            }
            let font = FontId::new(slides::NUMBER_TEXT, FontFamily::Proportional);
            let galley =
                painter.layout_no_wrap(self.number.as_str().to_owned(), font, slides::LABEL);
            let at = match self.place {
                NumberPlace::Beside => pos2(
                    rect.left() + NUMBER_COLUMN / 2.0 - galley.size().x / 2.0,
                    rect.top(),
                ),
                NumberPlace::Below => {
                    pos2(picture.left(), picture.bottom() + slides::NUMBER_GAP / 2.0)
                }
            };
            let number_rect = Rect::from_min_size(at, galley.size());
            painter.galley(at, galley, slides::LABEL);
            if self.hidden {
                painter.hline(
                    number_rect.x_range(),
                    number_rect.center().y,
                    Stroke::new(LINE_WIDTH, slides::LABEL),
                );
            }
        }
        let (name, chosen) = (self.number.as_str().to_owned(), self.chosen);
        response
            .widget_info(move || WidgetInfo::selected(Role::ListItem, true, chosen, name.clone()));
        response
    }
}

/// The place of a slide whose picture is still being drawn, `rect` large: hatched as a
/// pending preview is (viewer.md 「상태와 문구」 빌드하는 중).
#[derive(Debug)]
pub struct PendingSlide;

impl Widget for PendingSlide {
    fn ui(self, ui: &mut Ui) -> Response {
        let rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(rect, Sense::hover());
        hatch(ui.painter(), rect);
        response
    }
}

/// Hatches `rect`: stripes of [`slides::PENDING_WIDTH`] in two greys at 135 degrees.
fn hatch(painter: &egui::Painter, rect: Rect) {
    let painter = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    painter.rect_filled(rect, CornerRadius::ZERO, slides::PENDING);
    let width = slides::PENDING_WIDTH;
    // Each dark stripe runs up and to the right, its centre line where x + y is the same; from
    // the top left corner a light stripe comes first, and the two repeat every two widths
    // measured across them (x + y grows by the square root of 2 a point across).
    let (from, to) = (rect.left() + rect.top(), rect.right() + rect.bottom());
    let stroke = Stroke::new(width, slides::PENDING_STRIPE);
    let mut c = from + 1.5 * width * SQRT_2;
    while c - width * SQRT_2 < to {
        // The line x + y = c across the rectangle's corners' span, clipped by the painter.
        let a = pos2(c - rect.bottom() - width * 2.0, rect.bottom() + width * 2.0);
        let b = pos2(c - rect.top() + width * 2.0, rect.top() - width * 2.0);
        painter.line_segment([a, b], stroke);
        c += 2.0 * width * SQRT_2;
    }
}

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
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::ZERO, show::BLACK);
        painter.text(
            pos2(rect.center().x, rect.top() + show::END_TOP),
            Align2::CENTER_TOP,
            self.text.as_str(),
            FontId::new(show::END_TEXT, FontFamily::Proportional),
            show::TEXT,
        );
        let name = self.text.as_str().to_owned();
        response.widget_info(move || WidgetInfo::labeled(Role::Label, true, name.clone()));
        response
    }
}

/// Text on the presenter view (viewer.md 「치수」 발표자 보기).
#[derive(Debug)]
pub enum PresenterText {
    /// How long the show has run, `mm:ss`: 28 points.
    Clock(String),
    /// A heading such as 「다음」: 24 points, wrapped.
    Heading(ScreenText),
    /// The slide's notes as their author wrote them: 22 points, wrapped.
    Notes(String),
}

impl Widget for PresenterText {
    fn ui(self, ui: &mut Ui) -> Response {
        let (text, size, color, wrap) = match self {
            PresenterText::Clock(t) => (t, show::CLOCK_TEXT, show::CLOCK, false),
            PresenterText::Heading(t) => {
                (t.as_str().to_owned(), show::HEADING_TEXT, show::TEXT, true)
            }
            PresenterText::Notes(t) => (t, show::NOTES_TEXT, show::NOTES, true),
        };
        let rich = RichText::new(text)
            .size(size)
            .family(FontFamily::Proportional)
            .color(color);
        let label = EguiLabel::new(rich).selectable(false);
        ui.add(if wrap { label.wrap() } else { label.extend() })
    }
}
