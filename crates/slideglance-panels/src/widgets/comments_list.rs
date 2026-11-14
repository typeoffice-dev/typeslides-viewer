//! The comments pane's threads (mockup `vgComments`, `.pn-pane`).

use egui::{
    Align, Align2, Color32, CornerRadius, FontFamily, FontId, Frame, Label as EguiLabel, Layout,
    Margin, Response, RichText, Role, ScrollArea, Sense, Stroke, Ui, WidgetInfo, vec2,
};
use slideglance_l10n::ScreenText;
use slideglance_look::fonts::bold;
use slideglance_look::palette::colors;
use slideglance_look::tokens::LINE_WIDTH;
use slideglance_look::widgets::{Button, ToolbarButton};
use slideglance_look::{Icon, Look};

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
/// the threads' cards in slide order, the current one lit. A host that draws the header itself
/// takes the content without it ([`CommentsList::headless`]).
#[derive(Debug)]
pub struct CommentsList<'a> {
    look: &'a Look,
    title: ScreenText,
    close: ScreenText,
    steps: [ScreenText; 2],
    cards: &'a [ThreadCard],
    current: Option<usize>,
    header: bool,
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
            header: true,
        }
    }

    /// The content without the header: a host's header names the pane and closes it (the
    /// editor's right pane, whose tabs hold every pane open).
    #[must_use]
    pub fn headless(mut self) -> Self {
        self.header = false;
        self
    }

    /// Draws the pane's content; what was pressed.
    pub fn show(self, ui: &mut Ui) -> Option<CommentsAnswer> {
        let p = colors(ui);
        let mut answer = None;
        let [previous, next] = self.steps;
        Frame::new()
            .inner_margin(Margin::same(PANE_PADDING as i8))
            .show(ui, |ui| {
                if self.header {
                    ui.horizontal(|ui| {
                        let title = RichText::new(self.title.as_str())
                            .size(HEADER_TEXT)
                            .family(bold())
                            .color(p.ink);
                        ui.add(EguiLabel::new(title).selectable(false));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let close =
                                ToolbarButton::icon_only(self.look, Icon::Dismiss, self.close);
                            if ui.add(close).clicked() {
                                answer = Some(CommentsAnswer::Close);
                            }
                        });
                    });
                    ui.add_space(CARD_GAP);
                }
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
