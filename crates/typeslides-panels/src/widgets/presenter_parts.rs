//! The parts of the presenter view (viewer.md 「치수」 발표자 보기), each drawn at the size its
//! screen gives it ([`crate::widgets::PresenterLayout`]): the top tools, the icon
//! buttons, its text, the progress bar, the separating lines, the end of the show in the next
//! slide's place and the previews of the slide strip.

use egui::text::LayoutJob;
use egui::{
    Align, Align2, Color32, CornerRadius, FontFamily, FontId, Rect, Response, Role, Sense, Stroke,
    StrokeKind, TextureId, Ui, Vec2, Widget, WidgetInfo, pos2, vec2,
};
use typecore_l10n::{SHOWN_PASSAGE, ScreenText, shown};

use crate::tokens::{presenter as p, show};
use typecore_look::tokens::{AS_DRAWN, DISABLED_OPACITY, dark};
use typecore_look::widgets::hatch;
use typecore_look::{Icon, IconSize, Look};

/// The icon texture drawn for an icon `side` points large: the smallest of the look's sizes at
/// least that large, else the largest.
fn texture_size(side: f32) -> IconSize {
    IconSize::ALL
        .into_iter()
        .find(|s| f32::from(s.points()) >= side)
        .unwrap_or(IconSize::S48)
}

/// Paints `icon` `side` points large centred in `rect`, tinted `color`.
fn paint_icon(ui: &Ui, look: &Look, icon: Icon, rect: Rect, side: f32, color: Color32) {
    let Some(texture) = look.icon(ui.ctx(), icon, texture_size(side)) else {
        return;
    };
    let at = Rect::from_center_size(rect.center(), vec2(side, side));
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter().image(texture.id(), at, uv, color);
}

/// A top tool (「쇼 마침」, 「팁」, 「화면 전환」, 「슬라이드 쇼 사용」): its icon over its name in
/// `#B5B5B5`, `scale` times the sizes read; faint while its command does not run.
pub struct PresenterTool<'a> {
    look: &'a Look,
    icon: Icon,
    text: ScreenText,
    scale: f32,
    enabled: bool,
}

impl<'a> PresenterTool<'a> {
    #[must_use]
    pub fn new(look: &'a Look, icon: Icon, text: ScreenText, scale: f32) -> Self {
        PresenterTool {
            look,
            icon,
            text,
            scale,
            enabled: true,
        }
    }

    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

impl Widget for PresenterTool<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let font = FontId::new(p::TOP_TEXT * self.scale, FontFamily::Proportional);
        let galley = ui
            .painter()
            .layout_no_wrap(self.text.as_str().to_owned(), font, p::TOOL);
        let icon = p::TOP_ICON * self.scale;
        let gap = p::TOP_NAME_GAP * self.scale;
        let size = vec2(galley.size().x.max(icon), icon + gap + galley.size().y);
        let sense = match self.enabled {
            true => Sense::click(),
            false => Sense::hover(),
        };
        let (rect, response) = ui.allocate_exact_size(size, sense);
        let tint = match self.enabled {
            true => p::TOOL,
            false => p::TOOL.gamma_multiply(DISABLED_OPACITY),
        };
        if self.enabled && response.hovered() {
            ui.painter().rect_filled(
                rect.expand(gap / 2.0),
                CornerRadius::same(p::TOOLS_RADIUS),
                p::TOOLS_HOVER,
            );
        }
        let icon_rect = Rect::from_min_size(
            pos2(rect.center().x - icon / 2.0, rect.top()),
            vec2(icon, icon),
        );
        paint_icon(ui, self.look, self.icon, icon_rect, icon, tint);
        let at = pos2(
            rect.center().x - galley.size().x / 2.0,
            icon_rect.bottom() + gap,
        );
        ui.painter().galley(at, galley, tint);
        let name = self.text.as_str().to_owned();
        let enabled = self.enabled;
        response.widget_info(move || WidgetInfo::labeled(Role::Button, enabled, name.clone()));
        response
    }
}

/// An icon button of the presenter view, `size` large around an icon `icon` points large in
/// `color`: the bottom tools, the timer's, 「이전」 and 「다음」, and the notes' size. Off it is
/// drawn in `off`; on (its menu open) or under the pointer it stands on `#303030` when it has a
/// plate.
pub struct PresenterButton<'a> {
    look: &'a Look,
    icon: Icon,
    name: ScreenText,
    size: Vec2,
    side: f32,
    color: Color32,
    off: Color32,
    enabled: bool,
    on: bool,
    plate: bool,
}

impl<'a> PresenterButton<'a> {
    #[must_use]
    pub fn new(look: &'a Look, icon: Icon, name: ScreenText, size: Vec2, side: f32) -> Self {
        PresenterButton {
            look,
            icon,
            name,
            size,
            side,
            color: dark::TEXT,
            off: dark::TEXT.gamma_multiply(DISABLED_OPACITY),
            enabled: true,
            on: false,
            plate: false,
        }
    }

    /// A bottom tool: `#A3A3A3`, on `#303030` while on or under the pointer.
    #[must_use]
    pub fn tool(mut self) -> Self {
        self.plate = true;
        self
    }

    /// A timer button: `#999999`.
    #[must_use]
    pub fn timer(mut self) -> Self {
        self.color = show::CLOCK;
        self.off = show::CLOCK.gamma_multiply(DISABLED_OPACITY);
        self
    }

    /// 「이전」 or 「다음」: `#A3A3A3`, `#4A4A4A` where it does not run.
    #[must_use]
    pub fn step(mut self) -> Self {
        self.off = p::NAV_OFF;
        self
    }

    /// 「노트 글자 크게」 or 「노트 글자 작게」: `#B5B5B5`.
    #[must_use]
    pub fn notes_size(mut self) -> Self {
        self.color = p::TOOL;
        self.off = p::TOOL.gamma_multiply(DISABLED_OPACITY);
        self
    }

    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Whether its menu is open or its mode on.
    #[must_use]
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }
}

impl Widget for PresenterButton<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let sense = match self.enabled {
            true => Sense::click(),
            false => Sense::hover(),
        };
        let (rect, response) = ui.allocate_exact_size(self.size, sense);
        if self.plate && (self.on || (self.enabled && response.hovered())) {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(p::TOOLS_RADIUS), p::TOOLS_HOVER);
        }
        let tint = match self.enabled {
            true => self.color,
            false => self.off,
        };
        paint_icon(ui, self.look, self.icon, rect, self.side, tint);
        let name = self.name.as_str().to_owned();
        let enabled = self.enabled;
        // A button for every state: a screen reader hears its name, and the open menu or the mode
        // on shows on its plate.
        response.widget_info(move || WidgetInfo::labeled(Role::Button, enabled, name.clone()));
        response
    }
}

/// Text on the presenter view, `size` points in its colour, on one line or wrapped to the
/// width it is given (the notes, their lines 1.5 apart).
#[derive(Debug)]
pub struct PresenterText {
    text: String,
    size: f32,
    color: Color32,
    wrap: bool,
}

impl PresenterText {
    fn new(text: impl Into<String>, size: f32, color: Color32, wrap: bool) -> Self {
        PresenterText {
            text: shown(&text.into(), SHOWN_PASSAGE).to_owned(),
            size,
            color,
            wrap,
        }
    }

    /// How long the show has run: 28 points (at `scale` 1) in `#999999`.
    #[must_use]
    pub fn elapsed(text: impl Into<String>, scale: f32) -> Self {
        PresenterText::new(text, show::CLOCK_TEXT * scale, show::CLOCK, false)
    }

    /// The time of day: 28 points in `#A3A3A3`.
    #[must_use]
    pub fn time_of_day(text: ScreenText, scale: f32) -> Self {
        PresenterText::new(text.as_str(), show::CLOCK_TEXT * scale, dark::TEXT, false)
    }

    /// 「일시 중지됨」: 18 points in `#DA6A53`.
    #[must_use]
    pub fn paused(text: ScreenText, scale: f32) -> Self {
        PresenterText::new(text.as_str(), p::PAUSED_TEXT * scale, p::PAUSED, false)
    }

    /// 「다음 슬라이드」: 24 points in `#A3A3A3`.
    #[must_use]
    pub fn heading(text: ScreenText, scale: f32) -> Self {
        PresenterText::new(text.as_str(), show::HEADING_TEXT * scale, dark::TEXT, false)
    }

    /// 「슬라이드 n/N」 or 「쇼 끝」: 18 points in `#999999`.
    #[must_use]
    pub fn position(text: ScreenText, scale: f32) -> Self {
        PresenterText::new(text.as_str(), p::POSITION_TEXT * scale, show::CLOCK, false)
    }

    /// The notes as their author wrote them, `size` points in `#A8A8A8`, wrapped.
    #[must_use]
    pub fn notes(text: impl Into<String>, size: f32) -> Self {
        PresenterText::new(text, size, show::NOTES, true)
    }

    /// 「이 슬라이드에는 발표자 노트가 없습니다.」, `size` points in `#6B6B6B`, wrapped.
    #[must_use]
    pub fn no_notes(text: ScreenText, size: f32) -> Self {
        PresenterText::new(text.as_str(), size, p::NO_NOTES, true)
    }
}

impl Widget for PresenterText {
    fn ui(self, ui: &mut Ui) -> Response {
        let font = FontId::new(self.size, FontFamily::Proportional);
        let width = match self.wrap {
            true => ui.available_width(),
            false => f32::INFINITY,
        };
        let mut job = LayoutJob::simple(self.text.clone(), font, self.color, width);
        if self.wrap {
            for section in &mut job.sections {
                section.format.line_height = Some(self.size * p::NOTES_LINE_HEIGHT);
            }
        }
        let galley = ui.painter().layout_job(job);
        let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
        ui.painter().galley(rect.min, galley, self.color);
        let name = self.text;
        response.widget_info(move || WidgetInfo::labeled(Role::Label, true, name.clone()));
        response
    }
}

/// The share `share` of the show's slides reached, as a bar with round ends on `#2B2B2B`
/// filled `#DA6A53` (viewer.md 「치수」 발표자 보기 · 진행 막대).
#[derive(Debug)]
pub struct PresenterProgress {
    share: f32,
}

impl PresenterProgress {
    #[must_use]
    pub fn new(share: f32) -> Self {
        PresenterProgress {
            share: share.clamp(0.0, 1.0),
        }
    }
}

impl Widget for PresenterProgress {
    fn ui(self, ui: &mut Ui) -> Response {
        let rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(rect, Sense::hover());
        let radius = CornerRadius::same((rect.height() / 2.0).round() as u8);
        ui.painter().rect_filled(rect, radius, p::PROGRESS_TRACK);
        if self.share > 0.0 {
            let fill = Rect::from_min_size(
                rect.min,
                vec2(
                    (rect.width() * self.share).max(rect.height()),
                    rect.height(),
                ),
            );
            ui.painter().rect_filled(fill, radius, p::PROGRESS_FILL);
        }
        response
    }
}

/// A line of the presenter view filling the place it is given in `#303030`.
#[derive(Debug)]
pub struct PresenterLine;

impl Widget for PresenterLine {
    fn ui(self, ui: &mut Ui) -> Response {
        let rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(rect, Sense::hover());
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, dark::LINE);
        response
    }
}

/// The next slide's place after the last: black, `text` (「슬라이드 쇼 끝」) centred in `size`
/// points of `#A3A3A3`, its lines broken at the place's width when it is longer.
#[derive(Debug)]
pub struct NextEnd {
    text: Option<ScreenText>,
    size: f32,
}

impl NextEnd {
    #[must_use]
    pub fn new(text: ScreenText, size: f32) -> Self {
        NextEnd {
            text: Some(text),
            size,
        }
    }

    /// The place black with nothing in it: the show stands on its end screen.
    #[must_use]
    pub fn blank() -> Self {
        NextEnd {
            text: None,
            size: 0.0,
        }
    }
}

impl Widget for NextEnd {
    fn ui(self, ui: &mut Ui) -> Response {
        let rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(rect, Sense::hover());
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, dark::BLACK);
        let Some(text) = self.text else {
            return response;
        };
        let font = FontId::new(self.size, FontFamily::Proportional);
        let width = ui
            .painter()
            .layout_no_wrap(text.as_str().to_owned(), font.clone(), dark::TEXT)
            .size()
            .x;
        if width <= rect.width() {
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                text.as_str(),
                font,
                dark::TEXT,
            );
        } else {
            let mut job =
                LayoutJob::simple(text.as_str().to_owned(), font, dark::TEXT, rect.width());
            job.halign = Align::Center;
            let galley = ui.painter().layout_job(job);
            let top = rect.center().y - galley.size().y / 2.0;
            ui.painter()
                .galley(pos2(rect.center().x, top), galley, dark::TEXT);
        }
        let name = text.as_str().to_owned();
        response.widget_info(move || WidgetInfo::labeled(Role::Label, true, name.clone()));
        response
    }
}

/// A preview of the presenter view's slide strip: the canvas's picture `size` large with its 1
/// point border in `#D0D0D0`, the slide shown in a `#DA6A53` border outside, a hidden slide at
/// 40 % with its number struck, the number below; a press goes to the slide. The picture is
/// hatched while it is drawn.
#[derive(Debug)]
pub struct StripTile {
    picture: Option<TextureId>,
    size: Vec2,
    number: ScreenText,
    name: String,
    scale: f32,
    current: bool,
    hidden: bool,
}

impl StripTile {
    /// The preview of the slide numbered `number`, named `name` to a screen reader, its sizes
    /// `scale` times the ones read.
    #[must_use]
    pub fn new(
        picture: Option<TextureId>,
        size: Vec2,
        number: ScreenText,
        name: String,
        scale: f32,
    ) -> Self {
        StripTile {
            picture,
            size,
            number,
            name,
            scale,
            current: false,
            hidden: false,
        }
    }

    #[must_use]
    pub fn current(mut self, current: bool) -> Self {
        self.current = current;
        self
    }

    #[must_use]
    pub fn hidden(mut self, hidden: bool) -> Self {
        self.hidden = hidden;
        self
    }
}

impl Widget for StripTile {
    fn ui(self, ui: &mut Ui) -> Response {
        let font = FontId::new(p::STRIP_NUMBER_TEXT * self.scale, FontFamily::Proportional);
        let galley = ui
            .painter()
            .layout_no_wrap(self.number.as_str().to_owned(), font, dark::TEXT);
        let gap = p::STRIP_NUMBER_GAP * self.scale;
        let outer = vec2(self.size.x, self.size.y + gap + galley.size().y);
        let (rect, response) = ui.allocate_exact_size(outer, Sense::click());
        let picture = Rect::from_min_size(rect.min, self.size);
        let painter = ui.painter();
        let tint = match self.hidden {
            true => AS_DRAWN.gamma_multiply(p::STRIP_HIDDEN_OPACITY),
            false => AS_DRAWN,
        };
        match self.picture {
            Some(texture) => {
                let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                painter.image(texture, picture, uv, tint);
            }
            None => hatch(painter, picture),
        }
        painter.rect_stroke(
            picture,
            CornerRadius::ZERO,
            Stroke::new(self.scale.max(0.5), p::STRIP_BORDER),
            StrokeKind::Inside,
        );
        if self.current {
            painter.rect_stroke(
                picture,
                CornerRadius::ZERO,
                Stroke::new(p::STRIP_CURRENT_WIDTH * self.scale, p::STRIP_CURRENT),
                StrokeKind::Outside,
            );
        }
        let at = pos2(picture.left(), picture.bottom() + gap);
        let number = Rect::from_min_size(at, galley.size());
        painter.galley(at, galley, dark::TEXT);
        if self.hidden {
            painter.hline(
                number.x_range(),
                number.center().y,
                Stroke::new(self.scale.max(0.5), dark::TEXT),
            );
        }
        let name = self.name;
        let current = self.current;
        response
            .widget_info(move || WidgetInfo::selected(Role::ListItem, true, current, name.clone()));
        response
    }
}
