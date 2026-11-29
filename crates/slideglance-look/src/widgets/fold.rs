//! A section of a pane that folds: a header row with a chevron and the section's name, and a
//! body shown while the section is open (the animation pane's 「효과 옵션」, 「타이밍」 and
//! 「트리거」 sections as PowerPoint draws them). The open state is egui's memory of the
//! section's id.

use egui::{Align2, CornerRadius, FontFamily, FontId, Id, Role, Sense, Ui, WidgetInfo, pos2, vec2};
use slideglance_l10n::ScreenText;

use crate::Look;
use crate::icons::{Icon, IconSize};
use crate::palette::colors;
use crate::tokens::fold::*;

/// A folding section named `title`.
#[derive(Debug)]
pub struct FoldSection<'a> {
    look: &'a Look,
    id: Id,
    title: ScreenText,
    open_at_first: bool,
    /// The space above and below the body.
    body_space: (f32, f32),
}

impl<'a> FoldSection<'a> {
    /// The section named `title` (for screen readers too), its state kept under `id`.
    #[must_use]
    pub fn new(look: &'a Look, id: Id, title: ScreenText) -> Self {
        FoldSection {
            look,
            id,
            title,
            open_at_first: false,
            body_space: (BODY_TOP, BODY_BOTTOM),
        }
    }

    /// Whether the section is open the first time it is drawn.
    #[must_use]
    pub fn open_at_first(mut self, open: bool) -> Self {
        self.open_at_first = open;
        self
    }

    /// Puts no space above and below the body, for a body that draws its own padding (the
    /// format pane's `.sec-b`, flush under its `.sec-h`).
    #[must_use]
    pub fn flush(mut self) -> Self {
        self.body_space = (0.0, 0.0);
        self
    }

    /// Draws the header and, while the section is open, `body`; the body's answer.
    pub fn show<R>(self, ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        let open = ui
            .ctx()
            .data_mut(|d| *d.get_temp_mut_or::<bool>(self.id, self.open_at_first));
        let p = colors(ui);
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), HEADER_HEIGHT), Sense::click());
        let fill = match response.hovered() {
            true => p.hover,
            false => p.accent_soft.gamma_multiply(0.0),
        };
        ui.painter().rect_filled(rect, CornerRadius::ZERO, fill);
        let mid = rect.center().y;
        let icon = match open {
            true => Icon::ChevronDown,
            false => Icon::ChevronRight,
        };
        self.look.paint_icon(
            ui,
            icon,
            IconSize::S16,
            pos2(rect.left() + PAD, mid - 8.0),
            p.ink_2,
            true,
        );
        ui.painter().text(
            pos2(rect.left() + PAD + 16.0 + GAP, mid),
            Align2::LEFT_CENTER,
            self.title.as_str(),
            FontId::new(TITLE_TEXT, FontFamily::Proportional),
            p.ink,
        );
        // A disclosure header: a button whose expanded state is the body's, as screen readers
        // announce one, not a toggle.
        let title = self.title.as_str().to_owned();
        response.widget_info(move || WidgetInfo::labeled(Role::Button, true, title.clone()));
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_expanded(open));
        let now = match response.clicked() {
            true => !open,
            false => open,
        };
        if now != open {
            ui.ctx().data_mut(|d| d.insert_temp(self.id, now));
        }
        now.then(|| {
            ui.scope(|ui| {
                let (top, bottom) = self.body_space;
                ui.add_space(top);
                let r = body(ui);
                ui.add_space(bottom);
                r
            })
            .inner
        })
    }
}
