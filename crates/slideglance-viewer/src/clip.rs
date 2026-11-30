//! The copy commands of the normal view (viewer.md 「텍스트 선택과 복사」): 「복사」 puts the
//! words selected on the slide on the clipboard, or the text of the element selected when no
//! words are; 「텍스트 복사」 the element's whole text (its paragraphs one a line, a table's rows
//! one a line with their cells apart by tabs); 「요소 위치 복사」 the element's locator and
//! 「슬라이드 위치 복사」 the slide's, the one-line form `sg layout --at` reads back. A locator
//! pasted on the slide (⌘V while no text field has the keyboard) goes to the slide it names
//! and selects its element (「붙여 넣은 위치로 이동」). The selection is the canvas's read mode
//! (`typecore_canvas::Mode::Read`), its keys the elements' keys from provenance, so the
//! editor reads the same selection and locator.
//!
//! Each text is read only when a command runs: the words from the slide's drawing the canvas
//! keeps, the element's text and the locator from the deck (`slideglance_doc::element_text`,
//! `slideglance_doc::locate_in`, `slideglance_doc::resolve_in`), which scan the slide's
//! elements, or hash every slide's part for a pasted locator, and so run on a press, never a
//! frame. A deck folder is named by its sources; a PPTX package viewed by its file name and
//! slide identifiers ([`slideglance_session::PackageNames`]), since the sources its import
//! wrote are not the person's.

use egui::Context;
use slideglance_doc::{
    DeckOrigin, Locator, LocatorError, element_text, key_location, locate_in, resolve_in,
};
use slideglance_draw::NodeKey;
use typecore_l10n::{Args, Message};
use typecore_look::widgets::MessageKind;

use crate::App;
use crate::Viewer;
use crate::commands::Command;
use crate::commands::ViewerCommand;
use crate::keys::{VIEWER_LOCATOR_CHANGED, VIEWER_LOCATOR_INVALID, VIEWER_LOCATOR_NOT_FOUND};
use slideglance_panels::SlidesShownOf;
use typecore_commands::CoreCommand;

impl Viewer {
    /// Whether one element of the slide shown is selected.
    pub(crate) fn has_selection(&self) -> bool {
        self.slides.deck_view.canvas.edit.selected_one().is_some()
    }

    /// The words selected on the slide shown, read off the drawing the canvas keeps.
    fn selected_words(&self) -> Option<String> {
        let deck = self.deck()?;
        let slide = deck.slides.get(self.slides.deck_view.slide)?;
        let drawn = self
            .slides
            .deck_view
            .canvas
            .cache()
            .kept(&slide.key, self.slides.deck_view.slide)?;
        self.slides.deck_view.canvas.edit.selected_text(drawn)
    }

    /// The locator of the element at `location` of the slide shown, of the slide for an empty
    /// `location`, as its one line of text.
    fn located(&self, location: &[usize]) -> Option<String> {
        let deck = self.deck()?;
        let sites = self.app.shown.as_ref()?.sites()?;
        let origin = self.origin()?;
        locate_in(deck, sites, self.slides.deck_view.slide, location, &origin)
            .map(|l| l.to_string())
    }

    /// What `command`, one of the copy commands, puts on the clipboard; `None` when it has
    /// nothing to put there.
    pub(crate) fn copied(&self, command: Command) -> Option<String> {
        if command == Command::Product(ViewerCommand::CopySlideLocation) {
            return self.located(&[]);
        }
        let key = self.slides.deck_view.canvas.edit.selected_one()?;
        let deck = self.deck()?;
        let location = key_location(deck, self.slides.deck_view.slide, key.as_str())?;
        match command {
            Command::Core(CoreCommand::Copy) => self
                .selected_words()
                .or_else(|| element_text(deck, self.slides.deck_view.slide, &location)),
            Command::Product(ViewerCommand::CopyText) => {
                element_text(deck, self.slides.deck_view.slide, &location)
            }
            Command::Product(ViewerCommand::CopyLocation) => self.located(&location),
            _ => None,
        }
    }

    /// Runs a copy command: its text on the clipboard, and whether there was one.
    pub(crate) fn copy(&mut self, ctx: &Context, command: Command) -> bool {
        // Picked ink goes on the window's ink clipboard (viewer.md 「잉크 편집」).
        if command == Command::Core(CoreCommand::Copy) && !self.slides.ink.picks.picked.is_empty() {
            return self.copy_picked_ink(ctx);
        }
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
        self.slides.deck_view.canvas.press_counts(counts);
    }

    /// Runs 「붙여 넣은 위치로 이동」 with the text the platform's paste brought: a locator
    /// that names a slide of the presentation shown goes to it and selects the element it
    /// names; a slide whose content changed since the locator was copied is still gone to, and
    /// says so on the message bar. A text that is no locator, or names nothing here, changes
    /// nothing and says why on the message bar. Says whether it went to a slide.
    pub(crate) fn paste_location(&mut self, text: &str) -> bool {
        let found = text.trim().parse::<Locator>().and_then(|locator| {
            let deck = self.deck().ok_or(LocatorError::NoSlide)?;
            let sites = self
                .app
                .shown
                .as_ref()
                .and_then(|s| s.sites())
                .ok_or(LocatorError::NoSlide)?;
            let origin = self.origin().ok_or(LocatorError::NoSlide)?;
            let resolved = resolve_in(deck, sites, &locator, &origin)?;
            let key = deck.slides.get(resolved.slide).map(|s| s.key.clone());
            Ok((resolved, key))
        });
        let (resolved, slide_key) = match found {
            Ok((resolved, Some(key))) => (resolved, key),
            Ok((_, None)) | Err(LocatorError::NoSlide | LocatorError::NoElement { .. }) => {
                self.app.locator_bar = Some((
                    MessageKind::Warning,
                    Message::from(VIEWER_LOCATOR_NOT_FOUND),
                ));
                return false;
            }
            Err(LocatorError::Syntax(_)) => {
                self.app.locator_bar =
                    Some((MessageKind::Warning, Message::from(VIEWER_LOCATOR_INVALID)));
                return false;
            }
        };
        self.go_to(resolved.slide);
        self.slides.deck_view.canvas.edit.clear();
        if let Some((location, _)) = &resolved.element {
            let path: Vec<String> = location.iter().map(usize::to_string).collect();
            if let Ok(key) = NodeKey::new(format!("{slide_key}/{}", path.join("."))) {
                self.slides.deck_view.canvas.edit.selected = vec![key];
            }
        }
        self.app.locator_bar = (resolved.same_content == Some(false)).then(|| {
            (
                MessageKind::Info,
                Message::new(
                    VIEWER_LOCATOR_CHANGED,
                    Args::new().number("number", (resolved.slide + 1) as f64),
                ),
            )
        });
        true
    }

    /// Drops the selection when the slide shown is no longer the one it was made on.
    pub(crate) fn keep_selection_on(&mut self, slide_key: &str) {
        let on = self
            .slides
            .deck_view
            .canvas
            .edit
            .selected
            .first()
            .is_none_or(|k| {
                k.as_str()
                    .strip_prefix(slide_key)
                    .is_some_and(|rest| rest.starts_with('/'))
            });
        if !on {
            self.slides.deck_view.canvas.edit.clear();
        }
    }
}

impl App {
    /// The origin locators of the presentation shown are written against.
    fn origin(&self) -> Option<DeckOrigin<'_>> {
        let shown = self.shown.as_ref()?;
        let package = shown
            .package()
            .inspect_err(|e| log::error!("no locator origin: {e}"))
            .ok()?;
        Some(match package {
            Some(names) => DeckOrigin::Package {
                file: &names.file,
                slide_ids: &names.slide_ids,
            },
            None => DeckOrigin::Folder,
        })
    }
}
