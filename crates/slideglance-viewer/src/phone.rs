//! The phone held landscape (viewer.md 「휴대폰 등급」): with no room for the strip, the notes
//! pane or the status bar, the slide list opens as a drawer from 「슬라이드 n/N」 and the notes as
//! a sheet from 「노트」. A preview pressed in the drawer goes to its slide and closes it; the
//! sheet follows the slide shown.

use egui::{Context, Id};
use slideglance_look::widgets::{Drawer, Sheet};

use crate::Viewer;
use crate::normal::{NotesPlace, Placement};

/// The notes sheet's height: half the window, as the mockup's 「뷰어 휴대폰 · 노트 시트」 draws it.
const SHEET_SHARE: f32 = 0.55;

impl Viewer {
    /// Whether the notes are open where this form shows them: the sheet on a phone held
    /// landscape, the pane elsewhere.
    pub(crate) fn notes_open_here(&self) -> bool {
        match Placement::of(self.form()).notes {
            NotesPlace::Sheet => self.notes_sheet_open,
            NotesPlace::Pane | NotesPlace::Rest | NotesPlace::Results | NotesPlace::Folded => {
                self.notes_pane.open
            }
        }
    }

    /// 「노트」: opens or closes the notes where this form shows them.
    pub(crate) fn toggle_notes(&mut self) {
        match Placement::of(self.form()).notes {
            NotesPlace::Sheet => self.notes_sheet_open = !self.notes_sheet_open,
            NotesPlace::Pane | NotesPlace::Rest | NotesPlace::Results | NotesPlace::Folded => {
                self.notes_pane.open = !self.notes_pane.open;
            }
        }
    }

    /// The slide list drawer while it is open, under the toolbar.
    pub(crate) fn list_drawer(&mut self, ctx: &Context) {
        if !self.drawer_open {
            return;
        }
        let top = ctx.content_rect().top() + self.form().metrics().toolbar_height;
        let before = self.slide;
        let id = Id::unique("slideglance-viewer drawer");
        let answer = Drawer::new(id).show(ctx, top, |ui| self.slide_list(ui, false));
        if answer.closed || self.slide != before {
            self.drawer_open = false;
        }
    }

    /// The notes sheet while it is open.
    pub(crate) fn notes_sheet(&mut self, ctx: &Context) {
        if !self.notes_sheet_open {
            return;
        }
        let height = ctx.content_rect().height() * SHEET_SHARE;
        let id = Id::unique("slideglance-viewer notes sheet");
        let answer = Sheet::new(id, height).show(ctx, |ui| self.notes_body(ui));
        if answer.closed {
            self.notes_sheet_open = false;
        }
    }
}
