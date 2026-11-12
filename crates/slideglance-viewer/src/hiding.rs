//! Hiding slides from the slide show (viewer.md 「슬라이드 숨기기」): 「슬라이드 숨기기」 and
//! 「숨기기 취소」 act on the slides picked in the slide list or in 「여러 슬라이드」, else on the
//! slide shown, and the session writes the change where the presentation lives
//! ([`slideglance_session::Session::set_slides_hidden`]): the build that comes back draws the
//! slides faded or not, and the show plays them or not.
//!
//! Picking: a press picks one slide and shows it; ⌘ (Ctrl) with a press adds a slide to the
//! picked ones or takes it out, ⇧ with a press picks the slides from the one shown to it. A
//! secondary press on a slide that is not picked picks it alone before its menu opens.
//!
//! Bound: the picked slides, at most the deck's slide count, released when another
//! presentation is shown or the deck loses them.

use std::collections::BTreeSet;

use egui::{Context, Modifiers, Response};
use slideglance_l10n::{Args, Localizer, Message};
use slideglance_look::Look;
use slideglance_look::widgets::{ContextRow, MessageKind, context_menu};
use slideglance_model::deck::Deck;
use slideglance_session::{Saved, SessionError};

use crate::commands::{Command, Notation, SLIDE_LIST_MENU, left_out_of_menus, shortcut_text};
use crate::keys::{VIEWER_HIDE_FAILED, VIEWER_HIDE_MEMORY, VIEWER_SIGNATURE_DROPPED};
use crate::{Viewer, reason, shown_in_show};

/// The slides a command acts on: `picked` when it holds any, else the slide `shown`.
fn targets_of(picked: &BTreeSet<usize>, shown: usize) -> BTreeSet<usize> {
    match picked.is_empty() {
        true => BTreeSet::from([shown]),
        false => picked.clone(),
    }
}

/// Whether one of `targets` is hidden (`hidden`) or played by the show.
fn holds(deck: &Deck, targets: &BTreeSet<usize>, hidden: bool) -> bool {
    targets
        .iter()
        .any(|&i| i < deck.slides.len() && shown_in_show(deck, i) != hidden)
}

/// What a secondary press on a slide of a list asked for.
pub(crate) struct TileMenu {
    /// The slide pressed.
    pub slide: usize,
    /// The row chosen, once one is.
    pub command: Option<Command>,
}

/// The rows of [`SLIDE_LIST_MENU`] for the slide `slide` of a list, the menu itself opened on
/// `response`: they act on the picked slides when `slide` is one of them, else on `slide`
/// alone. `copy` says whether 「슬라이드 위치 복사」 runs in the view shown.
#[allow(clippy::too_many_arguments)]
pub(crate) fn tile_menu(
    look: &Look,
    l10n: &Localizer,
    notation: Notation,
    response: &Response,
    deck: &Deck,
    picked: &BTreeSet<usize>,
    shown: usize,
    slide: usize,
    copy: bool,
) -> Option<TileMenu> {
    let targets = targets_of(picked, shown);
    let targets = match targets.contains(&slide) {
        true => targets,
        false => BTreeSet::from([slide]),
    };
    let rows: Vec<(Command, ContextRow)> = SLIDE_LIST_MENU
        .iter()
        .filter_map(|&command| {
            let enabled = match command {
                Command::HideSlide => holds(deck, &targets, false),
                Command::UnhideSlide => holds(deck, &targets, true),
                _ => copy,
            };
            (!left_out_of_menus(command, enabled)).then(|| {
                let row = ContextRow {
                    text: l10n.text(command.spec().label),
                    shortcut: shortcut_text(l10n, command, notation),
                    enabled,
                };
                (command, row)
            })
        })
        .collect();
    let shown_rows: Vec<ContextRow> = rows.iter().map(|(_, r)| r.clone()).collect();
    let chosen = context_menu(look, response, &shown_rows).map(|i| rows[i].0);
    (response.secondary_clicked() || chosen.is_some()).then_some(TileMenu {
        slide,
        command: chosen,
    })
}

impl Viewer {
    /// The slides 「슬라이드 숨기기」 and 「숨기기 취소」 act on: the slides picked in the slide
    /// list or in 「여러 슬라이드」, else the slide shown.
    #[must_use]
    pub fn slide_targets(&self) -> BTreeSet<usize> {
        targets_of(&self.picked, self.deck_view.slide)
    }

    /// The slides picked in the slide list or in 「여러 슬라이드」 besides the one shown.
    #[must_use]
    pub fn picked_slides(&self) -> &BTreeSet<usize> {
        &self.picked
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
        if modifiers.command {
            if self.picked.is_empty() {
                self.picked.insert(self.deck_view.slide);
            }
            if !self.picked.remove(&index) {
                self.picked.insert(index);
            }
            if self.picked.len() == 1 && self.picked.contains(&self.deck_view.slide) {
                self.picked.clear();
            }
        } else if modifiers.shift {
            let (from, to) = (
                self.deck_view.slide.min(index),
                self.deck_view.slide.max(index),
            );
            self.picked = (from..=to).collect();
        } else {
            self.picked.clear();
            self.go_to(index);
        }
    }

    /// What a list's slide menu asked: the slide pressed is picked alone unless it is one of
    /// the picked slides, then the row chosen runs.
    pub(crate) fn tile_menu_pressed(&mut self, ctx: &Context, menu: TileMenu) {
        if !self.slide_targets().contains(&menu.slide) {
            self.picked.clear();
            self.go_to(menu.slide);
        }
        if let Some(command) = menu.command {
            self.run(ctx, command);
        }
    }

    /// Hides the slides the commands act on from the slide show (`hidden`), or shows them there
    /// again, through the session; a session on its thread answers later
    /// ([`slideglance_session::Event::Hidden`]).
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
        if let Some(thread) = &self.thread {
            thread.set_slides_hidden(slides, hidden);
            return;
        }
        let Some(session) = &mut self.session else {
            return;
        };
        let result = session.set_slides_hidden(&slides, hidden);
        if result.is_ok() {
            crate::take_shown(&mut self.shown, session, self.l10n.language());
            self.rebuilt(true);
        }
        self.hidden_answered(result);
    }

    /// Says what came of hiding or showing slides: nothing when it was written to the
    /// presentation's file, that a digital signature was removed by writing it, once that it
    /// lives only in memory, and why it was refused.
    pub(crate) fn hidden_answered(&mut self, result: Result<Saved, SessionError>) {
        self.hide_bar = match result {
            Ok(Saved::File) => None,
            Ok(Saved::FileSignatureDropped) => Some((
                MessageKind::Warning,
                Message::from(VIEWER_SIGNATURE_DROPPED),
            )),
            Ok(Saved::Memory) if self.memory_told => None,
            Ok(Saved::Memory) => {
                self.memory_told = true;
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
            v.hide_bar,
            Some((
                MessageKind::Warning,
                Message::from(VIEWER_SIGNATURE_DROPPED)
            ))
        );
        v.hidden_answered(Ok(Saved::File));
        assert_eq!(v.hide_bar, None);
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
