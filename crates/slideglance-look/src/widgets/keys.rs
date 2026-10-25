//! The keyboard shortcuts sheet's parts (viewer.md 「정보 쪽」 키보드 바로 가기): a card holding one
//! group of commands under its name, a row of a command's name and its keys, and the key cap the
//! keys are written in (mockup `vwKeys`, `.vw-ktab`, `.vw-kg`, `.vw-kg kbd`).

use egui::text::LayoutJob;
use egui::{
    Align, CornerRadius, FontFamily, FontId, Frame, Layout, Margin, Response, Role, Sense, Stroke,
    TextFormat, Ui, Widget, pos2, vec2,
};
use slideglance_l10n::ScreenText;

use super::name;
use crate::fonts::bold;
use crate::palette::colors;
use crate::tokens::keys::*;
use crate::tokens::{LINE_WIDTH, text};

/// One group of the sheet drawn as a card: its name, then the rows `add` draws (mockup
/// `.vw-kg`). Screen readers read the card as a group named by its name.
pub fn key_card<R>(ui: &mut Ui, title: &ScreenText, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(colors(ui).panel)
        .stroke(Stroke::new(LINE_WIDTH, colors(ui).keys_card_border))
        .corner_radius(CornerRadius::same(CARD_RADIUS))
        .inner_margin(Margin::symmetric(CARD_PADDING.0, CARD_PADDING.1))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add_space(HEADING_ABOVE);
            let heading = ui.painter().layout_no_wrap(
                title.as_str().to_owned(),
                FontId::new(HEADING_SIZE, bold()),
                colors(ui).ink,
            );
            let (rect, response) = ui.allocate_exact_size(heading.size(), Sense::hover());
            ui.painter().galley(rect.min, heading, colors(ui).ink);
            name(&response, Role::Heading, true, title);
            ui.add_space(HEADING_BELOW);
            add(ui)
        })
        .inner
}

/// A row of a card: a command's name on the left and its keys in a [`KeyCap`] on the right, a
/// line above (mockup `.vw-kg div`). A row of a command the viewer does not carry is drawn faint.
#[derive(Debug)]
pub struct KeyRow {
    name: ScreenText,
    keys: ScreenText,
    enabled: bool,
}

impl KeyRow {
    /// The row of the command `name` given by `keys`.
    #[must_use]
    pub fn new(name: ScreenText, keys: ScreenText) -> Self {
        KeyRow {
            name,
            keys,
            enabled: true,
        }
    }

    /// Draws the row faint when `enabled` is false.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

impl Widget for KeyRow {
    fn ui(self, ui: &mut Ui) -> Response {
        let width = ui.available_width();
        let top = ui.cursor().min;
        ui.painter().hline(
            top.x..=top.x + width,
            top.y + LINE_WIDTH / 2.0,
            Stroke::new(LINE_WIDTH, colors(ui).keys_row_line),
        );
        let ink = if self.enabled {
            colors(ui).ink
        } else {
            colors(ui).ink_3
        };
        let label = ui.painter().layout_no_wrap(
            self.name.as_str().to_owned(),
            FontId::new(text::BODY, FontFamily::Proportional),
            ink,
        );
        // The cap takes what the name leaves and wraps its keys there, right-aligned.
        let cap_width = (width - label.size().x - ROW_GAP).max(0.0);
        let cap = KeyCap::new(self.keys).enabled(self.enabled);
        let cap_galley = cap.galley(ui, cap_width - CAP_PADDING * 2.0);
        let cap_size = cap.size_of(&cap_galley);
        let height = ROW_PADDING * 2.0 + label.size().y.max(cap_size.y);
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        ui.painter()
            .galley(pos2(rect.left(), rect.top() + ROW_PADDING), label, ink);
        let cap_rect = egui::Rect::from_min_size(
            pos2(rect.right() - cap_size.x, rect.top() + ROW_PADDING),
            cap_size,
        );
        cap.paint(ui, cap_rect, cap_galley);
        let named = self.name.clone();
        let keys = cap.keys.as_str().to_owned();
        response.widget_info(move || {
            let mut info = egui::WidgetInfo::labeled(Role::Row, true, named.as_str());
            info.current_text_value = Some(keys.clone());
            info
        });
        response
    }
}

/// Keys written in a cap: a filled, framed box of the key text in the UI face (viewer.md 「UI
/// 글꼴」: the apps carry no code face), wrapping inside its width with its lines right-aligned
/// (mockup `.vw-kg kbd`).
#[derive(Debug)]
pub struct KeyCap {
    keys: ScreenText,
    enabled: bool,
}

impl KeyCap {
    /// The cap of `keys`.
    #[must_use]
    pub fn new(keys: ScreenText) -> Self {
        KeyCap {
            keys,
            enabled: true,
        }
    }

    /// Draws the cap faint when `enabled` is false.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    fn galley(&self, ui: &Ui, wrap: f32) -> std::sync::Arc<egui::Galley> {
        let ink = if self.enabled {
            colors(ui).ink
        } else {
            colors(ui).ink_3
        };
        let mut job = LayoutJob::single_section(
            self.keys.as_str().to_owned(),
            TextFormat::simple(FontId::new(CAP_TEXT, FontFamily::Proportional), ink),
        );
        job.wrap.max_width = wrap.max(1.0);
        job.halign = Align::RIGHT;
        ui.painter().layout_job(job)
    }

    fn size_of(&self, galley: &egui::Galley) -> egui::Vec2 {
        vec2(
            galley.size().x + CAP_PADDING * 2.0 + LINE_WIDTH * 2.0,
            galley.size().y + LINE_WIDTH * 2.0,
        )
    }

    fn paint(&self, ui: &Ui, rect: egui::Rect, galley: std::sync::Arc<egui::Galley>) {
        ui.painter().rect(
            rect,
            CornerRadius::same(CAP_RADIUS),
            colors(ui).keys_cap_fill,
            Stroke::new(LINE_WIDTH, colors(ui).keys_cap_border),
            egui::StrokeKind::Inside,
        );
        let ink = if self.enabled {
            colors(ui).ink
        } else {
            colors(ui).ink_3
        };
        // A right-aligned galley's lines end at its origin's x.
        let origin = pos2(
            rect.right() - CAP_PADDING - LINE_WIDTH,
            rect.top() + LINE_WIDTH,
        );
        ui.painter().galley(origin, galley, ink);
    }
}

impl Widget for KeyCap {
    fn ui(self, ui: &mut Ui) -> Response {
        let galley = self.galley(ui, ui.available_width() - CAP_PADDING * 2.0);
        let size = self.size_of(&galley);
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        self.paint(ui, rect, galley);
        name(&response, Role::Label, true, &self.keys);
        response
    }
}

/// The cards side by side in `columns` columns of equal width with [`CARD_GAP`] between them,
/// each `add` filling its own (mockup `.vw-ktab`).
pub fn key_columns(ui: &mut Ui, columns: usize, add: impl FnOnce(&mut [Ui])) {
    ui.spacing_mut().item_spacing.x = CARD_GAP;
    ui.with_layout(Layout::top_down(Align::Min), |ui| {
        ui.columns(columns.max(1), add)
    });
}
