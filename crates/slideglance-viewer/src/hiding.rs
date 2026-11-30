//! Hiding slides from the slide show (viewer.md 「슬라이드 숨기기」): 「슬라이드 숨기기」 and
//! 「숨기기 취소」 act on the slides picked in the slide list or in 「여러 슬라이드」, else on the
//! slide shown, and the session writes the change where the presentation lives
//! ([`SlidesSession::set_slides_hidden`]): the build that comes back draws the
//! slides faded or not, and the show plays them or not.
//!
//! Picking: a press picks one slide and shows it; ⌘ (Ctrl) with a press adds a slide to the
//! picked ones or takes it out, ⇧ with a press picks the slides from the one shown to it. A
//! secondary press on a slide that is not picked picks it alone before its menu opens.
//!
//! Bound: the picked slides, at most the deck's slide count, released when another
//! presentation is shown or the deck loses them.

use std::collections::BTreeSet;

use egui::{Context, Modifiers};
use slideglance_model::deck::Deck;
use slideglance_panels::{MenuRow, targets_of};
use slideglance_session::SlidesSession;
#[cfg(not(target_arch = "wasm32"))]
use slideglance_session::SlidesThread;
use typecore_l10n::{Args, Localizer, Message};
use typecore_look::widgets::{ContextItem, ContextRow, MessageKind};
use typecore_session::Saved;
use typecore_session::SessionError;

use crate::commands::{Command, Notation, SLIDE_LIST_MENU, left_out_of_menus, shortcut_text};
use crate::commands::{ViewerCommand, ViewerCommands};
use crate::dispatch::DispatchCore;
use crate::keys::{VIEWER_HIDE_FAILED, VIEWER_HIDE_MEMORY, VIEWER_SIGNATURE_DROPPED};
use crate::{Viewer, reason, shown_in_show};

/// Whether one of `targets` is hidden (`hidden`) or played by the show.
fn holds(deck: &Deck, targets: &BTreeSet<usize>, hidden: bool) -> bool {
    targets
        .iter()
        .any(|&i| i < deck.slides.len() && shown_in_show(deck, i) != hidden)
}

/// The rows of [`SLIDE_LIST_MENU`] for the slides `targets` of `deck` a list's slide menu acts
/// on, as `slideglance_panels::slide_list` draws them. `copy` says whether 「슬라이드 위치 복사」
/// runs in the view shown.
pub(crate) fn slide_menu_rows(
    l10n: &Localizer,
    notation: Notation,
    deck: &Deck,
    targets: &BTreeSet<usize>,
    copy: bool,
) -> Vec<ContextItem<Command>> {
    SLIDE_LIST_MENU
        .iter()
        .filter_map(|&command| {
            let enabled = match command {
                Command::Product(ViewerCommand::HideSlide) => holds(deck, targets, false),
                Command::Product(ViewerCommand::UnhideSlide) => holds(deck, targets, true),
                _ => copy,
            };
            (!left_out_of_menus(command, enabled)).then(|| {
                ContextItem::from(MenuRow {
                    id: command,
                    row: ContextRow {
                        text: l10n.text(command.spec().label),
                        shortcut: shortcut_text(l10n, command, notation),
                        enabled,
                        reason: None,
                    },
                })
            })
        })
        .collect()
}

impl Viewer {
    /// The slides 「슬라이드 숨기기」 and 「숨기기 취소」 act on: the slides picked in the slide
    /// list or in 「여러 슬라이드」, else the slide shown.
    #[must_use]
    pub fn slide_targets(&self) -> BTreeSet<usize> {
        targets_of(&self.slides.deck_view.picked, self.slides.deck_view.slide)
    }

    /// The slides picked in the slide list or in 「여러 슬라이드」 besides the one shown.
    #[must_use]
    pub fn picked_slides(&self) -> &BTreeSet<usize> {
        &self.slides.deck_view.picked
    }

    /// Whether one of the slides the commands act on is hidden (`hidden`) or played.
    pub(crate) fn targets_hold(&self, hidden: bool) -> bool {
        self.deck()
            .is_some_and(|deck| holds(deck, &self.slide_targets(), hidden))
    }

    /// A press on the slide `index` of a list, with `modifiers` held: picks it alone and shows
    /// it, adds it to the picked slides or takes it out (⌘), or picks the slides from the one
    /// shown to it (⇧).
    pub fn pick_slide(&mut self, index: usize, modifiers: Modifiers) {
        if let Some(slide) = self.slides.deck_view.pick(index, modifiers) {
            self.go_to(slide);
        }
    }

    /// What a list's slide menu asked: the slide pressed is picked alone unless it is one of
    /// the picked slides, then the row chosen runs.
    pub(crate) fn tile_menu_pressed(&mut self, ctx: &Context, slide: usize, row: Option<Command>) {
        if let Some(slide) = self.slides.deck_view.menu_opened(slide) {
            self.go_to(slide);
        }
        if let Some(command) = row {
            self.run(ctx, command);
        }
    }

    /// Hides the slides the commands act on from the slide show (`hidden`), or shows them there
    /// again, through the session; a session on its thread answers later
    /// ([`slideglance_session::SlidesEvent::Hidden`]).
    pub(crate) fn set_slides_hidden(&mut self, hidden: bool) {
        let Some(deck) = self.deck() else {
            return;
        };
        let slides: BTreeSet<usize> = self
            .slide_targets()
            .into_iter()
            .filter(|&i| i < deck.slides.len() && shown_in_show(deck, i) == hidden)
            .collect();
        if slides.is_empty() {
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(thread) = &self.app.thread {
            thread.set_slides_hidden(slides, hidden);
            return;
        }
        let Some(session) = &mut self.app.session else {
            return;
        };
        let result = session.set_slides_hidden(&slides, hidden);
        if result.is_ok() {
            crate::take_shown(
                &mut self.app.shown,
                session,
                self.app.l10n.language(),
                self.app.new_shown,
            );
            self.rebuilt(true);
        }
        self.hidden_answered(result);
    }

    /// Says what came of hiding or showing slides: nothing when it was written to the
    /// presentation's file, that a digital signature was removed by writing it, once that it
    /// lives only in memory, and why it was refused.
    pub(crate) fn hidden_answered(&mut self, result: Result<Saved, SessionError>) {
        self.slides.hide_bar = match result {
            Ok(Saved::File) => None,
            Ok(Saved::FileSignatureDropped) => Some((
                MessageKind::Warning,
                Message::from(VIEWER_SIGNATURE_DROPPED),
            )),
            Ok(Saved::Memory) if self.slides.memory_told => None,
            Ok(Saved::Memory) => {
                self.slides.memory_told = true;
                Some((MessageKind::Info, Message::from(VIEWER_HIDE_MEMORY)))
            }
            Err(e) => Some((
                MessageKind::Warning,
                Message::new(
                    VIEWER_HIDE_FAILED,
                    Args::new().message("reason", reason::session_error(&e)),
                ),
            )),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dropped_signature_is_told_on_a_warning_bar() {
        let mut v = Viewer::default();
        v.hidden_answered(Ok(Saved::FileSignatureDropped));
        assert_eq!(
            v.slides.hide_bar,
            Some((
                MessageKind::Warning,
                Message::from(VIEWER_SIGNATURE_DROPPED)
            ))
        );
        v.hidden_answered(Ok(Saved::File));
        assert_eq!(v.slides.hide_bar, None);
    }

    #[test]
    fn the_targets_are_the_picked_slides_or_the_one_shown() {
        assert_eq!(targets_of(&BTreeSet::new(), 3), BTreeSet::from([3]));
        assert_eq!(
            targets_of(&BTreeSet::from([1, 4]), 3),
            BTreeSet::from([1, 4])
        );
    }
}
