//! What stands in the place of what could not be made: the card of a slide that could not be
//! drawn ([`FailedSlide`]) and the page of a presentation that did not build ([`BuildFailure`]).

use std::sync::Arc;

use egui::{
    Color32, CornerRadius, FontFamily, FontId, Galley, Rect, Response, Role, Sense, Stroke,
    StrokeKind, Ui, Widget, WidgetInfo, pos2, vec2,
};
use slideglance_l10n::ScreenText;
use slideglance_look::fonts::bold;
use slideglance_look::palette::{LIGHT, colors};
use slideglance_look::tokens::{
    LINE_WIDTH, NOTICE_GAP, NOTICE_WIDTH, errors, slides, text as text_size,
};
use slideglance_look::widgets::Button;
use slideglance_look::{Icon, IconSize, Look};

/// Gives the screen reader node of `response` the description `text`.
fn describe(response: &Response, text: &ScreenText) {
    let description = text.as_str().to_owned();
    response
        .ctx
        .accesskit_node_builder(response.id, move |node| {
            node.set_description(description);
        });
}

/// Paints `galley` in `color` centred on `x`, its top at `y`; answers its height.
fn centred(ui: &Ui, galley: Arc<Galley>, color: Color32, x: f32, y: f32) -> f32 {
    let height = galley.size().y;
    ui.painter()
        .galley(pos2(x - galley.size().x / 2.0, y), galley, color);
    height
}

/// The card in the place of a slide that could not be drawn, over the slide's place: the
/// `image_off` icon, 「슬라이드 3을 그리지 못했습니다」 and why, centred on white (viewer.md
/// 「상태와 문구」 그리지 못한 슬라이드). The card stands in for a slide, so it keeps a slide's white
/// and the light text in every theme, in the window and on a show's black alike.
#[derive(Debug)]
pub struct FailedSlide<'a> {
    look: &'a Look,
    title: ScreenText,
    reason: ScreenText,
    rect: Rect,
    icon: Icon,
    action: Option<ScreenText>,
}

impl<'a> FailedSlide<'a> {
    /// The card titled `title` saying `reason`, over `rect`.
    #[must_use]
    pub fn new(look: &'a Look, title: ScreenText, reason: ScreenText, rect: Rect) -> Self {
        FailedSlide {
            look,
            title,
            reason,
            rect,
            icon: Icon::ImageOff,
            action: None,
        }
    }

    /// Draws `icon` in place of `image_off`, as a slide waiting for its fonts draws
    /// `text_font` (viewer.md 「글꼴」).
    #[must_use]
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = icon;
        self
    }

    /// Puts the primary button `text` under the reason, as 「받기」 is on a slide whose font
    /// group was not fetched.
    #[must_use]
    pub fn action(mut self, text: ScreenText) -> Self {
        self.action = Some(text);
        self
    }

    /// Draws the card; answers its response and whether its button was pressed.
    pub fn show(self, ui: &mut Ui) -> (Response, bool) {
        let rect = self.rect;
        let response = ui.allocate_rect(rect, Sense::hover());
        let mut pressed = false;
        if ui.is_rect_visible(rect) {
            pressed = self.paint(ui);
        }
        let name = self.title.as_str().to_owned();
        response.widget_info(move || WidgetInfo::labeled(Role::Image, true, name.clone()));
        describe(&response, &self.reason);
        (response, pressed)
    }

    /// Paints the card over its rectangle; answers whether its button was pressed.
    fn paint(&self, ui: &mut Ui) -> bool {
        let rect = self.rect;
        let painter = ui.painter();
        painter.add(slides::FAILED_SHADOW.as_shape(rect, CornerRadius::ZERO));
        painter.rect_filled(rect, CornerRadius::ZERO, LIGHT.panel);
        let width = (rect.width() - 2.0 * NOTICE_GAP).clamp(0.0, NOTICE_WIDTH);
        let title = painter.layout(
            self.title.as_str().to_owned(),
            FontId::new(slides::FAILED_TITLE, bold()),
            LIGHT.ink,
            width,
        );
        let reason = painter.layout(
            self.reason.as_str().to_owned(),
            FontId::new(slides::FAILED_REASON, FontFamily::Proportional),
            LIGHT.ink_2,
            width,
        );
        let button = self
            .action
            .as_ref()
            .map(|text| Button::primary(self.look, text.clone()));
        let button_size = button.as_ref().map(|b| b.size(ui));
        let side = f32::from(IconSize::S48.points());
        let mut height =
            side + slides::FAILED_GAP + title.size().y + slides::FAILED_GAP + reason.size().y;
        if let Some(size) = button_size {
            height += slides::FAILED_GAP + size.y;
        }
        let x = rect.center().x;
        let mut y = rect.center().y - height / 2.0;
        self.look.paint_icon(
            ui,
            self.icon,
            IconSize::S48,
            pos2(x - side / 2.0, y),
            LIGHT.ink_3,
            true,
        );
        y += side + slides::FAILED_GAP;
        y += centred(ui, title, LIGHT.ink, x, y) + slides::FAILED_GAP;
        y += centred(ui, reason, LIGHT.ink_2, x, y);
        match (button, button_size) {
            (Some(button), Some(size)) => {
                let at = Rect::from_min_size(pos2(x - size.x / 2.0, y + slides::FAILED_GAP), size);
                ui.put(at, button).clicked()
            }
            _ => false,
        }
    }
}

impl Widget for FailedSlide<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        self.show(ui).0
    }
}

/// One error of a presentation that did not build: its sentence and where it stands
/// (「슬라이드 3 · 분기 핵심 지표」), `None` for an error on no slide.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErrorRow {
    pub sentence: ScreenText,
    pub place: Option<ScreenText>,
}

/// The slide area of a presentation that did not build (viewer.md 「상태와 문구」 빌드하지 못함):
/// 「프레젠테이션을 만들지 못했습니다」 and its hint as a notice draws them, and under them the
/// list of errors, each row the error icon, the sentence and its place, at most
/// [`errors::WIDTH`] wide. Title, hint and list stand centred together in the area.
#[derive(Debug)]
pub struct BuildFailure<'a> {
    look: &'a Look,
    title: ScreenText,
    hint: ScreenText,
    rows: &'a [ErrorRow],
    action: Option<ScreenText>,
}

impl<'a> BuildFailure<'a> {
    /// The page titled `title` with `hint` and `rows`.
    #[must_use]
    pub fn new(look: &'a Look, title: ScreenText, hint: ScreenText, rows: &'a [ErrorRow]) -> Self {
        BuildFailure {
            look,
            title,
            hint,
            rows,
            action: None,
        }
    }

    /// Puts the button `text` under the hint, as 「편집기에서 열기」 is when the editor is
    /// installed.
    #[must_use]
    pub fn action(mut self, text: ScreenText) -> Self {
        self.action = Some(text);
        self
    }
}

/// A list row laid out: its sentence and its place.
struct LaidRow {
    sentence: Arc<Galley>,
    place: Option<Arc<Galley>>,
}

impl LaidRow {
    fn height(&self) -> f32 {
        let (_, pad_y) = errors::ROW_PADDING;
        let text = self.sentence.size().y + self.place.as_ref().map_or(0.0, |p| p.size().y);
        text.max(f32::from(IconSize::S15.points())) + 2.0 * pad_y
    }
}

impl Widget for BuildFailure<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        self.show(ui).0
    }
}

impl BuildFailure<'_> {
    /// Draws the page; answers its response and whether its button was pressed.
    pub fn show(self, ui: &mut Ui) -> (Response, bool) {
        let mut pressed = false;
        let area = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(area, Sense::hover());
        let p = colors(ui);
        let notice_width = area.width().min(NOTICE_WIDTH);
        let list_width = area.width().min(errors::WIDTH);
        let (pad_x, pad_y) = errors::ROW_PADDING;
        let icon = f32::from(IconSize::S15.points());
        let text_width = (list_width - 2.0 * pad_x - icon - errors::ICON_GAP).max(0.0);
        let painter = ui.painter();
        let title = painter.layout(
            self.title.as_str().to_owned(),
            FontId::new(text_size::NOTICE_TITLE, bold()),
            p.ink,
            notice_width,
        );
        let hint = painter.layout(
            self.hint.as_str().to_owned(),
            FontId::new(text_size::NOTICE_HINT, FontFamily::Proportional),
            p.ink_2,
            notice_width,
        );
        let rows: Vec<LaidRow> = self
            .rows
            .iter()
            .map(|row| LaidRow {
                sentence: painter.layout(
                    row.sentence.as_str().to_owned(),
                    FontId::new(errors::TEXT, FontFamily::Proportional),
                    p.ink,
                    text_width,
                ),
                place: row.place.as_ref().map(|place| {
                    painter.layout(
                        place.as_str().to_owned(),
                        FontId::new(errors::PLACE, FontFamily::Proportional),
                        p.ink_3,
                        text_width,
                    )
                }),
            })
            .collect();
        let list_height: f32 = rows.iter().map(LaidRow::height).sum();
        let list_block = match rows.is_empty() {
            true => 0.0,
            false => errors::GAP + list_height,
        };
        let button = self
            .action
            .as_ref()
            .map(|text| Button::secondary(self.look, text.clone()));
        let button_size = button.as_ref().map(|b| b.size(ui));
        let button_block = button_size.map_or(0.0, |size| NOTICE_GAP + size.y);
        let height = title.size().y + NOTICE_GAP + hint.size().y + button_block + list_block;
        let x = area.center().x;
        let mut y = area.center().y - height / 2.0;
        let mut row_rects = Vec::with_capacity(rows.len());
        y += centred(ui, title, p.ink, x, y) + NOTICE_GAP;
        y += centred(ui, hint, p.ink_2, x, y);
        if let (Some(button), Some(size)) = (button, button_size) {
            y += NOTICE_GAP;
            let at = Rect::from_min_size(pos2(x - size.x / 2.0, y), size);
            pressed = ui.put(at, button).clicked();
            y += size.y;
        }
        if !rows.is_empty() {
            y += errors::GAP;
            let list =
                Rect::from_min_size(pos2(x - list_width / 2.0, y), vec2(list_width, list_height));
            let radius = CornerRadius::same(errors::RADIUS);
            ui.painter().rect_filled(list, radius, p.panel);
            ui.painter().rect_stroke(
                list,
                radius,
                Stroke::new(LINE_WIDTH, p.line),
                StrokeKind::Inside,
            );
            let mut top = list.top();
            for (i, row) in rows.into_iter().enumerate() {
                let row_height = row.height();
                row_rects.push(Rect::from_min_size(
                    pos2(list.left(), top),
                    vec2(list_width, row_height),
                ));
                if i > 0 {
                    ui.painter().hline(
                        list.x_range(),
                        top + 0.5,
                        Stroke::new(LINE_WIDTH, p.line_soft),
                    );
                }
                let left = list.left() + pad_x;
                self.look.paint_icon(
                    ui,
                    Icon::ErrorCircle,
                    IconSize::S15,
                    pos2(left, top + pad_y + 1.0),
                    p.error,
                    true,
                );
                let text_left = left + icon + errors::ICON_GAP;
                let sentence_height = row.sentence.size().y;
                ui.painter()
                    .galley(pos2(text_left, top + pad_y), row.sentence, p.ink);
                if let Some(place) = row.place {
                    ui.painter().galley(
                        pos2(text_left, top + pad_y + sentence_height),
                        place,
                        p.ink_3,
                    );
                }
                top += row_height;
            }
        }
        let name = self.title.as_str().to_owned();
        response.widget_info(move || WidgetInfo::labeled(Role::Label, true, name.clone()));
        describe(&response, &self.hint);
        for (i, (row, rect)) in self.rows.iter().zip(row_rects).enumerate() {
            let node = ui.interact(rect, response.id.with(("error", i)), Sense::hover());
            let label = row.sentence.as_str().to_owned();
            node.widget_info(move || WidgetInfo::labeled(Role::ListItem, true, label.clone()));
            if let Some(place) = &row.place {
                describe(&node, place);
            }
        }
        (response, pressed)
    }
}
