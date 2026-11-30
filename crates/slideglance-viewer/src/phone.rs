//! The phone held landscape (viewer.md 「휴대폰 등급」): with no room for the strip, the notes
//! pane or the status bar, the slide list opens as a drawer from 「슬라이드 n/N」 and the notes as
//! a sheet from 「노트」. A preview pressed in the drawer goes to its slide and closes it; the
//! sheet follows the slide shown.

use crate::Viewer;
use egui::{Context, Id};
use slideglance_panels::tokens::slides::FIT_MARGIN;
use typecore_app::normal::NotesPlace;
use typecore_app::normal::Placement;
use typecore_look::widgets::{Drawer, Sheet};

impl Viewer {
    /// Whether the notes are open where this form shows them: the sheet on a phone held
    /// landscape, the pane elsewhere.
    pub(crate) fn notes_open_here(&self) -> bool {
        match Placement::of(self.form(), FIT_MARGIN).notes {
            NotesPlace::Sheet => self.slides.notes_sheet_open,
            NotesPlace::Pane | NotesPlace::Rest | NotesPlace::Results | NotesPlace::Folded => {
                self.slides.deck_view.notes.open
            }
        }
    }

    /// 「노트」: opens or closes the notes where this form shows them.
    pub(crate) fn toggle_notes(&mut self) {
        match Placement::of(self.form(), FIT_MARGIN).notes {
            NotesPlace::Sheet => self.slides.notes_sheet_open = !self.slides.notes_sheet_open,
            NotesPlace::Pane | NotesPlace::Rest | NotesPlace::Results | NotesPlace::Folded => {
                self.slides.deck_view.notes.open = !self.slides.deck_view.notes.open;
            }
        }
    }

    /// The slide list drawer while it is open, over the window's whole height.
    pub(crate) fn list_drawer(&mut self, ctx: &Context) {
        if !self.slides.drawer_open {
            return;
        }
        let before = self.slides.deck_view.slide;
        let id = Id::unique("slideglance-viewer drawer");
        let answer = Drawer::new(id).show(ctx, |ui| self.slide_list(ui, false));
        if answer.closed || self.slides.deck_view.slide != before {
            self.slides.drawer_open = false;
        }
    }

    /// The notes sheet while it is open.
    pub(crate) fn notes_sheet(&mut self, ctx: &Context) {
        if !self.slides.notes_sheet_open {
            return;
        }
        let height = ctx.content_rect().height() * SHEET_SHARE;
        let id = Id::unique("slideglance-viewer notes sheet");
        let answer = Sheet::new(id, height).show(ctx, |ui| self.notes_body(ui));
        if answer.closed {
            self.slides.notes_sheet_open = false;
        }
    }
}

/// The notes sheet's height: half the window, as the mockup's 「뷰어 휴대폰 · 노트 시트」 draws it.
const SHEET_SHARE: f32 = 0.55;
