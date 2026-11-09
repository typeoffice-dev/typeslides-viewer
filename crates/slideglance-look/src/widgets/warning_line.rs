//! A warning line in a dialog: the warning icon and a sentence in the warning's colours, as the
//! PDF export dialog tells of slides laid out with an installed font (viewer.md 「상태와 문구」
//! PDF로 내보내기; mockup `.vw-warnline`).

use egui::{FontFamily, FontId, Response, Sense, Ui, Widget, WidgetInfo, pos2, vec2};
use slideglance_l10n::ScreenText;

use crate::Look;
use crate::icons::{Icon, IconSize};
use crate::palette::colors;
use crate::tokens::text;
use crate::tokens::warning_line::{GAP, ICON_DROP};

/// A warning sentence with its icon, as wide as the place it is drawn in; the sentence wraps.
/// Screen readers read it as text.
#[derive(Debug)]
pub struct WarningLine<'a> {
    look: &'a Look,
    text: ScreenText,
}

impl<'a> WarningLine<'a> {
    /// The line saying `text`.
    #[must_use]
    pub fn new(look: &'a Look, text: ScreenText) -> Self {
        WarningLine { look, text }
    }
}

impl Widget for WarningLine<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let tone = colors(ui).message_warning;
        let icon = f32::from(IconSize::S14.points());
        let galley = ui.painter().layout(
            self.text.as_str().to_owned(),
            FontId::new(text::STATUS, FontFamily::Proportional),
            tone.text,
            (ui.available_width() - icon - GAP).max(0.0),
        );
        let size = vec2(ui.available_width(), galley.size().y.max(icon + ICON_DROP));
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        self.look.paint_icon(
            ui,
            Icon::Warning,
            IconSize::S14,
            pos2(rect.left(), rect.top() + ICON_DROP),
            tone.icon,
            true,
        );
        ui.painter().galley(
            pos2(rect.left() + icon + GAP, rect.top()),
            galley,
            tone.text,
        );
        let name = self.text.as_str().to_owned();
        response.widget_info(move || WidgetInfo::labeled(egui::Role::Label, true, name.clone()));
        response
    }
}
