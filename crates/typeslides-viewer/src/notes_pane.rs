//! The speaker notes pane of the normal view and the phone's notes sheet, both
//! `typeslides_panels`' notes pane placed by the viewer.

use egui::Ui;
use typecore_look::widgets::WindowLayout;
use typecore_panels::PanelEnv;
use typeslides_panels::{NotesAnswer, notes_body, notes_pane};

use crate::Viewer;

impl Viewer {
    /// Whether the notes pane is open.
    #[must_use]
    pub fn notes_open(&self) -> bool {
        self.slides.deck_view.notes.open
    }

    /// The notes pane at the bottom of the normal view's body, when open and a slide is shown:
    /// as high as its edge was dragged, or `fixed` high (the height a portrait window leaves
    /// under the strip).
    pub(crate) fn notes_pane(&mut self, layout: &mut WindowLayout<'_>, fixed: Option<f32>) {
        let Some(shown) = &self.app.shown() else {
            return;
        };
        let env = PanelEnv {
            look: self.app.look(),
            l10n: self.app.l10n(),
            form: self.app.window_form().form(),
            waits: self.app.font_downloads(),
        };
        let answer = notes_pane(layout, shown, &mut self.slides.deck_view, &env, fixed);
        self.notes_answered(answer);
    }

    /// The notes of the slide shown, drawn in `ui` (the phone's notes sheet).
    pub(crate) fn notes_body(&mut self, ui: &mut Ui) {
        let Some(shown) = &self.app.shown() else {
            return;
        };
        let env = PanelEnv {
            look: self.app.look(),
            l10n: self.app.l10n(),
            form: self.app.window_form().form(),
            waits: self.app.font_downloads(),
        };
        let answer = notes_body(ui, shown, &mut self.slides.deck_view, &env);
        self.notes_answered(answer);
    }

    /// The find searched the notes again at the pane's new width: the marks follow, and a slide
    /// it could not draw is told. The viewer's pane is read only, so it answers no intent.
    fn notes_answered(&mut self, answer: NotesAnswer) {
        if let Some(failures) = answer.searched {
            self.searched(failures);
        }
    }
}
