//! The find's results list over the slide area (mockup `.vw-fres`) and the marks the find and a
//! comment's element put on the slide.

use egui::text::LayoutJob;
use egui::{
    Area, Color32, CornerRadius, FontFamily, FontId, Frame, Id, Label as EguiLabel, Margin, Order,
    Rect, Response, RichText, Role, ScrollArea, Sense, Stroke, TextFormat, Theme, Ui, Vec2,
    WidgetInfo, pos2, vec2,
};
use slideglance_canvas::Highlight;
use slideglance_draw::Rect as SlideRect;
use slideglance_l10n::ScreenText;
use slideglance_look::Look;
use slideglance_look::fonts::bold;
use slideglance_look::form::Metrics;
use slideglance_look::palette::Palette;
use slideglance_look::palette::colors;
use slideglance_look::tokens::find::{
    CURRENT_OPACITY, CURRENT_OUTLINE, PLACE_WIDTH, RESULTS_HEIGHT, RESULTS_RADIUS, RESULTS_RIGHT,
    RESULTS_TEXT, RESULTS_TOP, RESULTS_WIDTH, ROW_PADDING,
};
use slideglance_look::tokens::{LINE_WIDTH, SELECTION_OPACITY};
use slideglance_look::widgets::{Surface, rule};
use slideglance_render::boxes::search::SearchExcerpt;

/// One row of the results list: where the hit stands and the words around it.
#[derive(Clone, Debug, PartialEq)]
pub struct ResultRow {
    /// 「슬라이드 n」 or 「슬라이드 n · 노트」.
    pub place: ScreenText,
    /// The hit with the words around it.
    pub excerpt: SearchExcerpt,
}

/// The find's results list at the top right of the slide area (330 wide): its title
/// 「「매출」 7개」, a row for each hit with its place and the hit marked in its words, the
/// current hit's row lit; a row pressed is answered with its index.
#[derive(Debug)]
pub struct FindResults<'a> {
    look: &'a Look,
    name: ScreenText,
    title: ScreenText,
    rows: &'a [ResultRow],
    current: Option<usize>,
    place: Option<Rect>,
}

impl<'a> FindResults<'a> {
    /// The list named `name` titled `title` holding `rows`, `current` lit.
    #[must_use]
    pub fn new(
        look: &'a Look,
        name: ScreenText,
        title: ScreenText,
        rows: &'a [ResultRow],
        current: Option<usize>,
    ) -> Self {
        FindResults {
            look,
            name,
            title,
            rows,
            current,
            place: None,
        }
    }

    /// Draws the list in `rect`, as wide as it and at most as high, in place of the slide
    /// area's top right: under the touch tablet's find popup, or under the phone's slide
    /// (viewer.md 「너비 등급과 터치 배치」 도구 막대, 「휴대폰 등급」 찾기).
    #[must_use]
    pub fn placed(mut self, rect: Rect) -> Self {
        self.place = Some(rect);
        self
    }

    /// Draws the list over the top right of `ui`'s area; the row pressed.
    pub fn show(self, ui: &mut Ui) -> Option<usize> {
        let _ = self.look;
        let area = ui.max_rect();
        let (at, width, height, area) = match self.place {
            Some(rect) => (rect.min, rect.width(), rect.height(), rect),
            None => (
                pos2(
                    area.right() - RESULTS_RIGHT - RESULTS_WIDTH,
                    area.top() + RESULTS_TOP,
                ),
                RESULTS_WIDTH,
                RESULTS_HEIGHT,
                area,
            ),
        };
        let p = colors(ui);
        let mut pressed = None;
        let name = self.name.as_str().to_owned();
        Area::new(Id::unique("slideglance-viewer find results"))
            .order(Order::Foreground)
            .fixed_pos(at)
            .constrain_to(area)
            .show(ui.ctx(), |ui| {
                Frame::new()
                    .fill(p.panel)
                    .stroke(Stroke::new(LINE_WIDTH, p.popover_border))
                    .corner_radius(CornerRadius::same(RESULTS_RADIUS))
                    .shadow(ui.style().visuals.popup_shadow)
                    .show(ui, |ui| {
                        ui.set_width(width);
                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                        let title = RichText::new(self.title.as_str())
                            .size(RESULTS_TEXT)
                            .family(bold())
                            .color(p.ink);
                        Frame::new()
                            .inner_margin(Margin::symmetric(ROW_PADDING[0] as i8, 8))
                            .show(ui, |ui| {
                                ui.add(EguiLabel::new(title).selectable(false));
                            });
                        rule(ui, Surface::Panel);
                        let list = ScrollArea::vertical()
                            .id_salt("slideglance-viewer find rows")
                            .max_height(height)
                            .show(ui, |ui| {
                                for (i, row) in self.rows.iter().enumerate() {
                                    if result_row(ui, row, width, self.current == Some(i)).clicked()
                                    {
                                        pressed = Some(i);
                                    }
                                }
                            });
                        list.inner_rect
                    })
                    .response
                    .widget_info(move || WidgetInfo::labeled(Role::List, true, name.clone()));
            });
        pressed
    }
}

/// One row of the results list, lit when `current`.
fn result_row(ui: &mut Ui, row: &ResultRow, width: f32, current: bool) -> Response {
    let p = colors(ui);
    let font = FontId::new(RESULTS_TEXT, FontFamily::Proportional);
    let e = &row.excerpt;
    let mut words = LayoutJob::default();
    let plain = TextFormat::simple(font.clone(), p.ink);
    let marked = TextFormat {
        background: p.select.gamma_multiply(SELECTION_OPACITY),
        ..plain.clone()
    };
    let before = format!("{}{}", if e.cut_before { "…" } else { "" }, e.before);
    let after = format!("{}{}", e.after, if e.cut_after { "…" } else { "" });
    words.append(&before, 0.0, plain.clone());
    words.append(&e.matched, 0.0, marked);
    words.append(&after, 0.0, plain);
    words.wrap.max_width = width - 2.0 * ROW_PADDING[0] - PLACE_WIDTH;
    words.wrap.max_rows = 1;
    let galley = ui.fonts_mut(|f| f.layout_job(words));
    let place = ui
        .painter()
        .layout_no_wrap(row.place.as_str().to_owned(), font, p.ink_2);
    // At the touch sizes a row is at least the touch target high.
    let height = (galley.size().y.max(place.size().y) + 2.0 * ROW_PADDING[1])
        .max(Metrics::of(ui).min_target);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let painter = ui.painter();
    let fill = match (current, response.hovered()) {
        (true, _) => p.menu_hover,
        (false, true) => p.row_hover,
        (false, false) => Color32::TRANSPARENT,
    };
    painter.rect_filled(rect, CornerRadius::ZERO, fill);
    painter.hline(
        rect.x_range(),
        rect.top(),
        Stroke::new(LINE_WIDTH, p.line_soft),
    );
    let left = rect.left() + ROW_PADDING[0];
    let top = rect.center().y - galley.size().y.max(place.size().y) / 2.0;
    painter.galley(pos2(left, top), place, p.ink_2);
    painter.galley(pos2(left + PLACE_WIDTH, top), galley, p.ink);
    let name = format!(
        "{} {}{}{}",
        row.place.as_str(),
        e.before,
        e.matched,
        e.after
    );
    response.widget_info(move || WidgetInfo::selected(Role::ListItem, true, current, name.clone()));
    response
}

/// The find's mark on a hit in the selection colour of `theme`: a hit's 22 % fill, the current
/// hit's 38 % fill and its 3 point outline (viewer.md 「치수」 찾기).
#[must_use]
pub fn hit_mark(theme: Theme, rect: SlideRect, current: bool) -> Highlight {
    let select = Palette::of(theme).select;
    match current {
        true => Highlight::boxed(rect, select.gamma_multiply(CURRENT_OPACITY))
            .stroke(Stroke::new(CURRENT_OUTLINE, select)),
        false => Highlight::boxed(rect, select.gamma_multiply(SELECTION_OPACITY)),
    }
}

/// The outline a comment's element takes for a moment when its thread is pressed: the
/// selection colour of `theme`, 3 points, unfilled (mockup 「뷰어 · 메모 창」).
#[must_use]
pub fn element_mark(theme: Theme, rect: SlideRect) -> Highlight {
    let select = Palette::of(theme).select;
    Highlight::boxed(rect, Color32::TRANSPARENT).stroke(Stroke::new(CURRENT_OUTLINE, select))
}
