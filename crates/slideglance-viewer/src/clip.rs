//! The copy commands of the normal view (viewer.md 「텍스트 선택과 복사」): 「복사」 puts the
//! words selected on the slide on the clipboard, or the text of the element selected when no
//! words are; 「텍스트 복사」 the element's whole text (its paragraphs one a line, a table's rows
//! one a line with their cells apart by tabs); 「요소 위치 복사」 the element's locator, the
//! one-line form `sg layout --at` reads back. The selection is the canvas's read mode
//! (`slideglance_canvas::Mode::Read`), its keys the elements' keys from provenance, so the
//! editor reads the same selection and locator.
//!
//! Each text is read only when a command runs: the words from the slide's drawing the canvas
//! keeps, the element's text and the locator from the deck (`slideglance_doc::element_text`,
//! `slideglance_doc::locate`), which scans the deck's sources and so runs on a press, never a
//! frame.

use std::sync::Arc;

use egui::Context;
use slideglance_doc::{Built, element_text, key_location, locate};

use crate::Viewer;
use crate::commands::Command;
use crate::shown::Shown;

impl Viewer {
    /// Whether one element of the slide shown is selected.
    pub(crate) fn has_selection(&self) -> bool {
        self.canvas.edit.selected_one().is_some()
    }

    /// The words selected on the slide shown, read off the drawing the canvas keeps.
    fn selected_words(&self) -> Option<String> {
        let deck = self.deck()?;
        let slide = deck.slides.get(self.slide)?;
        let drawn = self.canvas.cache().kept(&slide.key, self.slide)?;
        self.canvas.edit.selected_text(drawn)
    }

    /// What `command`, one of the copy commands, puts on the clipboard; `None` when it has
    /// nothing to put there.
    pub(crate) fn copied(&self, command: Command) -> Option<String> {
        let key = self.canvas.edit.selected_one()?;
        let deck = self.deck()?;
        let location = key_location(deck, self.slide, key.as_str())?;
        match command {
            Command::Copy => self
                .selected_words()
                .or_else(|| element_text(deck, self.slide, &location)),
            Command::CopyText => element_text(deck, self.slide, &location),
            Command::CopyLocation => {
                let built = locating(self.shown.as_ref()?)?;
                // A PPTX viewed is imported: the sources its import wrote are not the person's.
                locate(&built, self.slide, &location, !self.package).map(|l| l.to_string())
            }
            _ => None,
        }
    }

    /// Runs a copy command: its text on the clipboard, and whether there was one.
    pub(crate) fn copy(&mut self, ctx: &Context, command: Command) -> bool {
        match self.copied(command) {
            Some(text) => {
                ctx.copy_text(text);
                true
            }
            None => false,
        }
    }

    /// The click count the system gave each primary press since the last frame (the DOM's
    /// `detail` on the web), which tells the canvas a double or triple click by the events'
    /// own times ([`slideglance_canvas::CanvasState::press_counts`]).
    pub fn press_counts(&mut self, counts: impl IntoIterator<Item = u32>) {
        self.canvas.press_counts(counts);
    }

    /// Drops the selection when the slide shown is no longer the one it was made on.
    pub(crate) fn keep_selection_on(&mut self, slide_key: &str) {
        let on = self.canvas.edit.selected.first().is_none_or(|k| {
            k.as_str()
                .strip_prefix(slide_key)
                .is_some_and(|rest| rest.starts_with('/'))
        });
        if !on {
            self.canvas.edit.clear();
        }
    }
}

/// The deck `shown` holds and the sites of its elements, both shared, as the build `locate`
/// reads them; the rest of the build, which `locate` does not read, is left empty.
fn locating(shown: &Shown) -> Option<Built> {
    Some(Built {
        deck: Arc::clone(&shown.built()?.deck),
        layout: Default::default(),
        diagnostics: Vec::new(),
        sites: Arc::clone(shown.sites()?),
        plan: Default::default(),
        data_files: Vec::new(),
        data_uses: Vec::new(),
        slide_hashes: Vec::new(),
    })
}
