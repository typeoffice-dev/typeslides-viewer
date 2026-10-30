//! The normal view's panes and the find's results list: the speaker notes as the canvas drew
//! them (mockup `vwNotes`, `.notes.ro`), the results list over the slide area (`.vw-fres`) and
//! the comments pane's threads (`vgComments`, `.pn-pane`).

use egui::text::LayoutJob;
use egui::{
    Align, Align2, Area, Color32, CornerRadius, FontFamily, FontId, Frame, Id, Label as EguiLabel,
    Layout, Margin, Order, Rect, Response, RichText, Role, ScrollArea, Sense, Stroke, TextFormat,
    TextureId, Theme, Ui, Vec2, Widget, WidgetInfo, pos2, vec2,
};
use slideglance_canvas::Highlight;
use slideglance_draw::Rect as SlideRect;
use slideglance_l10n::ScreenText;
use slideglance_look::fonts::bold;
use slideglance_look::form::Metrics;
use slideglance_look::palette::Palette;
use slideglance_look::palette::colors;
use slideglance_look::tokens::find::{
    CURRENT_OPACITY, CURRENT_OUTLINE, PLACE_WIDTH, RESULTS_HEIGHT, RESULTS_RADIUS, RESULTS_RIGHT,
    RESULTS_TEXT, RESULTS_TOP, RESULTS_WIDTH, ROW_PADDING,
};
use slideglance_look::tokens::window::NOTES_INSET;
use slideglance_look::tokens::{AS_DRAWN, LINE_WIDTH, SELECTION_OPACITY, text};
use slideglance_look::widgets::{Button, Surface, ToolbarButton, rule};
use slideglance_look::{Icon, Look};
use slideglance_render::boxes::search::SearchExcerpt;

/// The notes of the slide shown in the notes pane: the canvas's picture of them at the pane's
/// width with the find's marks over it, scrolled when taller than the pane, or the line
/// saying the slide has none.
#[derive(Debug)]
pub struct NotesView {
    name: ScreenText,
    picture: Option<(TextureId, Vec2, f32, Vec<Highlight>)>,
    empty: Option<ScreenText>,
}

impl NotesView {
    /// The notes drawn as `texture`, shown `size` points large at `k` points a px of the
    /// drawing, with `marks` in px of the drawing; the pane named `name`.
    #[must_use]
    pub fn picture(
        name: ScreenText,
        texture: TextureId,
        size: Vec2,
        k: f32,
        marks: Vec<Highlight>,
    ) -> Self {
        NotesView {
            name,
            picture: Some((texture, size, k, marks)),
            empty: None,
        }
    }

    /// The pane named `name` saying `line`: the slide has no notes.
    #[must_use]
    pub fn empty(name: ScreenText, line: ScreenText) -> Self {
        NotesView {
            name,
            picture: None,
            empty: Some(line),
        }
    }
}

impl Widget for NotesView {
    fn ui(self, ui: &mut Ui) -> Response {
        let name = self.name.as_str().to_owned();
        let response = match self.picture {
            Some((texture, points, k, marks)) => {
                // A pane lower than egui's least scrolled height keeps its own height.
                let height = ui.available_height();
                ScrollArea::vertical()
                    .id_salt("slideglance-viewer notes")
                    .auto_shrink(false)
                    .max_height(height)
                    .min_scrolled_height(height)
                    .show(ui, |ui| {
                        let (rect, response) = ui.allocate_exact_size(points, Sense::hover());
                        let painter = ui.painter();
                        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                        painter.image(texture, rect, uv, AS_DRAWN);
                        for m in marks {
                            m.paint(painter, |x, y| rect.min + vec2(x as f32, y as f32) * k, k);
                        }
                        response
                    })
                    .inner
            }
            None => {
                let line = self
                    .empty
                    .map(|l| l.as_str().to_owned())
                    .unwrap_or_default();
                let rich = RichText::new(line)
                    .size(text::NOTES)
                    .color(colors(ui).ink_3);
                Frame::new()
                    .inner_margin(Margin::same(NOTES_INSET as i8))
                    .show(ui, |ui| {
                        ui.set_min_size(ui.available_size());
                        ui.add(EguiLabel::new(rich).selectable(false))
                    })
                    .inner
            }
        };
        response.widget_info(move || WidgetInfo::labeled(Role::Document, true, name.clone()));
        response
    }
}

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

/// One thread of the comments pane: its comment's author, date and place, its text and its
/// replies; a resolved thread folded to its header and dimmed.
#[derive(Clone, Debug, PartialEq)]
pub struct ThreadCard {
    /// The author's name as the deck writes it.
    pub author: String,
    pub initials: Option<String>,
    pub when: Option<ScreenText>,
    pub place: ScreenText,
    pub text: String,
    pub replies: Vec<(String, Option<ScreenText>, String)>,
    pub resolved: bool,
}

/// What was pressed in the comments pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommentsAnswer {
    /// The header's close button.
    Close,
    /// 「이전」.
    Previous,
    /// 「다음」.
    Next,
    /// A thread, by its index.
    Thread(usize),
}

/// The comments pane's content: the header 「메모」 with its close button, 「이전」 · 「다음」, and
/// the threads' cards in slide order, the current one lit.
#[derive(Debug)]
pub struct CommentsList<'a> {
    look: &'a Look,
    title: ScreenText,
    close: ScreenText,
    steps: [ScreenText; 2],
    cards: &'a [ThreadCard],
    current: Option<usize>,
}

/// The pane's padding, its header's text size, a card's padding, the space between cards and
/// the avatar's side (mockup `.pn-pane`, `.pane-h`, `.pn-th`, `.pn-av`).
const PANE_PADDING: f32 = 14.0;
const HEADER_TEXT: f32 = 14.0;
const CARD_PADDING: f32 = 10.0;
const CARD_GAP: f32 = 8.0;
const AVATAR: f32 = 22.0;
const CARD_RADIUS: u8 = 6;
const CARD_TEXT: f32 = 12.5;
const CARD_SMALL: f32 = 11.0;
const RESOLVED_OPACITY: f32 = 0.55;

impl<'a> CommentsList<'a> {
    /// The pane titled `title`, its close button named `close`, its step buttons `steps`
    /// (previous, next), holding `cards`, `current` lit.
    #[must_use]
    pub fn new(
        look: &'a Look,
        title: ScreenText,
        close: ScreenText,
        steps: [ScreenText; 2],
        cards: &'a [ThreadCard],
        current: Option<usize>,
    ) -> Self {
        CommentsList {
            look,
            title,
            close,
            steps,
            cards,
            current,
        }
    }

    /// Draws the pane's content; what was pressed.
    pub fn show(self, ui: &mut Ui) -> Option<CommentsAnswer> {
        let p = colors(ui);
        let mut answer = None;
        let [previous, next] = self.steps;
        Frame::new()
            .inner_margin(Margin::same(PANE_PADDING as i8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let title = RichText::new(self.title.as_str())
                        .size(HEADER_TEXT)
                        .family(bold())
                        .color(p.ink);
                    ui.add(EguiLabel::new(title).selectable(false));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let close = ToolbarButton::icon_only(self.look, Icon::Dismiss, self.close);
                        if ui.add(close).clicked() {
                            answer = Some(CommentsAnswer::Close);
                        }
                    });
                });
                ui.add_space(CARD_GAP);
                ui.horizontal(|ui| {
                    let previous = Button::secondary(self.look, previous).icon(Icon::ChevronUp);
                    if ui.add(previous).clicked() {
                        answer = Some(CommentsAnswer::Previous);
                    }
                    let next = Button::secondary(self.look, next).icon(Icon::ChevronDown);
                    if ui.add(next).clicked() {
                        answer = Some(CommentsAnswer::Next);
                    }
                });
                ui.add_space(CARD_GAP);
                ScrollArea::vertical()
                    .id_salt("slideglance-viewer comments")
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        for (i, card) in self.cards.iter().enumerate() {
                            if thread_card(ui, card, self.current == Some(i)).clicked() {
                                answer = Some(CommentsAnswer::Thread(i));
                            }
                            ui.add_space(CARD_GAP);
                        }
                    });
            });
        answer
    }
}

/// One thread's card, lit when `current`.
fn thread_card(ui: &mut Ui, card: &ThreadCard, current: bool) -> Response {
    let p = colors(ui);
    let ink = |c: Color32| match card.resolved {
        true => c.gamma_multiply(RESOLVED_OPACITY),
        false => c,
    };
    let border = match current {
        true => p.accent,
        false => p.line,
    };
    let frame = Frame::new()
        .fill(p.panel)
        .stroke(Stroke::new(LINE_WIDTH, border))
        .corner_radius(CornerRadius::same(CARD_RADIUS))
        .inner_margin(Margin::same(CARD_PADDING as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            who(
                ui,
                &card.author,
                card.initials.as_deref(),
                card.when.as_ref(),
                ink,
            );
            let place = RichText::new(card.place.as_str())
                .size(CARD_SMALL)
                .color(ink(p.ink_2));
            ui.add(EguiLabel::new(place).selectable(false));
            if card.resolved {
                return;
            }
            if !card.text.is_empty() {
                let body = RichText::new(card.text.as_str())
                    .size(CARD_TEXT)
                    .color(p.ink);
                ui.add(EguiLabel::new(body).selectable(false).wrap());
            }
            for (author, when, text) in &card.replies {
                ui.add_space(4.0);
                ui.indent("reply", |ui| {
                    who(ui, author, None, when.as_ref(), ink);
                    let body = RichText::new(text.as_str()).size(CARD_TEXT).color(p.ink);
                    ui.add(EguiLabel::new(body).selectable(false).wrap());
                });
            }
        });
    let response = ui.interact(
        frame.response.rect,
        ui.scope_id().with((
            "thread",
            frame.response.rect.min.x as i32,
            frame.response.rect.min.y as i32,
        )),
        Sense::click(),
    );
    let name = format!(
        "{}, {}, {}: {}",
        card.author,
        card.when
            .as_ref()
            .map(ScreenText::as_str)
            .unwrap_or_default(),
        card.place.as_str(),
        card.text
    );
    response.widget_info(move || WidgetInfo::selected(Role::Button, true, current, name.clone()));
    response
}

/// A note's author line: the avatar with the initials, the name, bold, and the date.
fn who(
    ui: &mut Ui,
    author: &str,
    initials: Option<&str>,
    when: Option<&ScreenText>,
    ink: impl Fn(Color32) -> Color32,
) {
    let p = colors(ui);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(AVATAR, AVATAR), Sense::hover());
        let letter: String = initials
            .map(str::to_owned)
            .unwrap_or_else(|| author.chars().take(1).collect());
        ui.painter()
            .circle_filled(rect.center(), AVATAR / 2.0, ink(p.accent));
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            letter,
            FontId::new(CARD_SMALL, FontFamily::Proportional),
            p.on_accent,
        );
        let name = RichText::new(author)
            .size(CARD_TEXT)
            .family(bold())
            .color(ink(p.ink));
        ui.add(EguiLabel::new(name).selectable(false));
        if let Some(when) = when {
            let when = RichText::new(when.as_str())
                .size(CARD_SMALL)
                .color(ink(p.ink_3));
            ui.add(EguiLabel::new(when).selectable(false));
        }
    });
}

/// The scroll bars over a zoomed slide larger than its area (mockup 「뷰어 · 확대」 `.vw-sb`): a
/// thumb along the bottom and one along the right for each direction the slide overhangs, as
/// long as the share of the slide the area shows; dragging a thumb scrolls the slide.
#[derive(Debug)]
pub struct SlideScrollBars {
    area: Rect,
    slide: Rect,
}

/// The thumbs' thickness, their space from the area's edges, the least length a thumb keeps,
/// and their corner radius (mockup `.vw-sb`: 8 wide, 3 from the edge, 4).
const BAR_WIDTH: f32 = 8.0;
const BAR_INSET: f32 = 3.0;
const BAR_LEAST: f32 = 24.0;
const BAR_RADIUS: u8 = 4;

impl SlideScrollBars {
    /// The bars of `slide` drawn into `area`, both in screen points.
    #[must_use]
    pub fn new(area: Rect, slide: Rect) -> Self {
        SlideScrollBars { area, slide }
    }

    /// Draws the bars; how far their drag scrolls the slide, in screen points of the slide.
    pub fn show(self, ui: &mut Ui) -> Vec2 {
        let (area, slide) = (self.area, self.slide);
        let mut scrolled = Vec2::ZERO;
        let along = |area_from: f32, area_len: f32, slide_from: f32, slide_len: f32| {
            let share = (area_len / slide_len).clamp(0.0, 1.0);
            let length = (area_len * share).max(BAR_LEAST).min(area_len);
            let offset = ((area_from - slide_from) / slide_len).clamp(0.0, 1.0 - share);
            (area_from + offset * area_len, length, slide_len / area_len)
        };
        if slide.width() > area.width() + 0.5 {
            let (from, length, k) = along(area.left(), area.width(), slide.left(), slide.width());
            let thumb = Rect::from_min_size(
                pos2(from, area.bottom() - BAR_INSET - BAR_WIDTH),
                vec2(length, BAR_WIDTH),
            );
            scrolled.x = bar(ui, thumb, "slideglance-viewer scroll x").x * k;
        }
        if slide.height() > area.height() + 0.5 {
            let (from, length, k) = along(area.top(), area.height(), slide.top(), slide.height());
            let thumb = Rect::from_min_size(
                pos2(area.right() - BAR_INSET - BAR_WIDTH, from),
                vec2(BAR_WIDTH, length),
            );
            scrolled.y = bar(ui, thumb, "slideglance-viewer scroll y").y * k;
        }
        scrolled
    }
}

/// One thumb at `thumb`; how far it was dragged.
fn bar(ui: &mut Ui, thumb: Rect, id: &str) -> Vec2 {
    let response = ui.interact(thumb, Id::unique(id), Sense::drag());
    ui.painter().rect_filled(
        thumb,
        CornerRadius::same(BAR_RADIUS),
        colors(ui).scroll_thumb,
    );
    response.widget_info(|| WidgetInfo::new(Role::ScrollBar));
    match response.dragged() {
        true => response.drag_delta(),
        false => Vec2::ZERO,
    }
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
