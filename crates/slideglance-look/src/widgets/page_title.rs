//! The title of an information page (viewer.md 「정보 쪽」; mockup `.bs-page h3`): the settings
//! and about pages of the viewer and the 파일 tab's pages of the editor.

use egui::{Label as EguiLabel, Response, RichText, Ui, Widget};
use slideglance_l10n::ScreenText;

use crate::fonts::bold;
use crate::palette::colors;
use crate::tokens::{page, text};

/// The title of an information page: 24 points, bold, with the space the page keeps under it.
#[derive(Debug)]
pub struct PageTitle(pub ScreenText);

impl Widget for PageTitle {
    fn ui(self, ui: &mut Ui) -> Response {
        let rich = RichText::new(self.0.as_str())
            .size(text::PAGE_TITLE)
            .family(bold())
            .color(colors(ui).ink);
        let response = ui.add(EguiLabel::new(rich).selectable(false).extend());
        ui.add_space(page::TITLE_GAP);
        response
    }
}
