//! The window's ink edits on their way to the session and back (viewer.md 「잉크 저장」,
//! 「잉크 편집」): the edit [`crate::ink_edit::InkEditor`] queues is asked of the session on
//! its thread or at once, its answer moves the step onto the undo list and says on the bar when
//! the ink lives in memory only or could not be saved; the show's ink is kept when it ends
//! after the keep prompt; and an edit of the strokes picked, copied or passed over by an eraser
//! is done with the shared hand on them ([`InkHand`]), whose step the session is asked for.
//!
//! Live editing: one edit is one source patch and one InkML file of one slide, which the
//! session's fast path builds again alone; the canvas drops that slide's picture and its
//! thumbnail and draws them again, and the placed strokes of the slide shown are read again
//! once from the new build.

#[cfg(not(target_arch = "wasm32"))]
use std::sync::Arc;

use egui::{Context, Pos2, Rect, Response, Ui};
use typecore_canvas::PageTransform;
use typecore_l10n::{Args, Message};
use typecore_look::widgets::{DialogOutcome, MenuKind, MessageKind};
use typecore_session::Saved;
use typecore_session::SessionError;
use typeslides_doc::InkEditError;
use typeslides_session::SlidesSession;
#[cfg(not(target_arch = "wasm32"))]
use typeslides_session::SlidesThread;
use typeslides_session::{InkSaved, SlidesError};

use crate::components::InkPick;
use crate::frameless::{FrameEvent, InkTarget};
use crate::hosts::SlidesDialog;
use crate::ink_edit::InkEditor;
use crate::keys::{
    VIEWER_INK_FAILED, VIEWER_INK_FULL, VIEWER_INK_MEMORY, VIEWER_SIGNATURE_DROPPED,
};
use crate::{Viewer, reason};
use typeslides_panels::show::ink::geometry::PICK_REACH_PX;
use typeslides_panels::show::ink::hand::{InkDone, InkHand};
use typeslides_panels::show::ink::select::{Dragging, HANDLE_REACH, start};
use typeslides_panels::show::strokes::ShowInk;
use typeslides_panels::show::{ShowState, keep_ink_body, keep_ink_spec};

/// What a frameless viewer's host is told of how the session answered an ink edit.
fn ink_event(slide: Option<usize>, result: &Result<InkSaved, SessionError>) -> FrameEvent {
    match result {
        Ok(saved) => FrameEvent::InkSaved {
            slide,
            saved: match saved.saved {
                Saved::File => "file",
                Saved::FileSignatureDropped => "file-signature-dropped",
                Saved::Memory => "memory",
            },
            ticket: saved.ticket,
        },
        Err(e) => FrameEvent::InkUnsaved {
            slide,
            code: match (e.product::<SlidesError>(), &e) {
                (Some(SlidesError::Ink(InkEditError::Authored(_))), _) => "authored",
                (Some(SlidesError::Ink(InkEditError::Shared(_))), _) => "shared",
                (Some(SlidesError::Ink(InkEditError::NoSource(_))), _) => "no-source",
                (Some(SlidesError::Ink(InkEditError::Source { .. })), _) => "source",
                (Some(SlidesError::Ink(_)), _) => "ink",
                (Some(SlidesError::InkPackage(_)), _) => "package",
                (_, SessionError::Unbuilt) => "unbuilt",
                _ => "failed",
            },
            message: e.to_string(),
        },
    }
}

impl Viewer {
    /// Asks the session for the next ink edit the window queued, when none waits for its
    /// answer.
    pub(crate) fn pump_ink(&mut self) {
        self.pump_drawn();
        let Some(asked) = self.slides.ink.next() else {
            return;
        };
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(thread) = &self.app.thread() {
            thread.set_slide_ink(asked.slide, asked.edits);
            return;
        }
        let Some(session) = self.app.session_mut() else {
            self.slides.ink.answered(None);
            return;
        };
        let result = session.set_slide_ink(asked.slide, &asked.edits);
        if result.is_ok() {
            self.app.retake_shown();
            self.rebuilt(true);
        }
        self.ink_answered(result);
    }

    /// The session answered the ink edit that waited: the step is kept, the bar says once
    /// that the ink lives in memory only, or why it could not be saved.
    pub(crate) fn ink_answered(&mut self, result: Result<InkSaved, SessionError>) {
        let slide = self.slides.ink.waiting.as_ref().map(|asked| asked.slide);
        if self.slides.frameless.on {
            self.slides.frameless.push(ink_event(slide, &result));
        }
        match &result {
            Ok(saved) => self.slides.ink.answered(Some(&saved.added)),
            Err(_) => self.slides.ink.answered(None),
        }
        // A session on its own thread sends its build after the answer: strokes drawn wait for
        // it, or they would be added to the slide as it was.
        #[cfg(not(target_arch = "wasm32"))]
        if result.is_ok()
            && self.app.thread().is_some()
            && let Some(slide) = slide
        {
            let shown = self.deck_arc().map(|d| Arc::as_ptr(&d) as usize);
            self.slides.ink.awaiting_build(slide, shown);
        }
        self.release_drawn();
        // The notice that a slide takes no more ink stays through the answers of the strokes
        // that were taken before it; a warning replaces it.
        let full = self
            .slides
            .ink_bar
            .clone()
            .filter(|(_, message)| *message == Message::from(VIEWER_INK_FULL));
        self.slides.ink_bar = match result {
            Ok(InkSaved {
                saved: Saved::File, ..
            }) => None,
            Ok(InkSaved {
                saved: Saved::FileSignatureDropped,
                ..
            }) => Some((
                MessageKind::Warning,
                Message::from(VIEWER_SIGNATURE_DROPPED),
            )),
            Ok(_) if self.slides.ink_memory_told => None,
            Ok(_) => {
                self.slides.ink_memory_told = true;
                Some((MessageKind::Info, Message::from(VIEWER_INK_MEMORY)))
            }
            Err(e) => Some((
                MessageKind::Warning,
                Message::new(
                    VIEWER_INK_FAILED,
                    Args::new().message("reason", reason::ink_error(&e)),
                ),
            )),
        };
        if let Some(full) = full
            && !matches!(self.slides.ink_bar, Some((MessageKind::Warning, _)))
        {
            self.slides.ink_bar = Some(full);
        }
    }

    /// A stroke was refused because its slide holds the most strokes it may
    /// ([`crate::ink_edit::SLIDE_STROKES`]): the bar says so.
    pub(crate) fn ink_full(&mut self) {
        self.slides.ink_bar = Some((MessageKind::Info, Message::from(VIEWER_INK_FULL)));
    }

    /// The session could not write the ink it had kept and took it back: the steps this window
    /// holds name parts that are gone, so they are forgotten with the edits queued after them,
    /// and the bar says why, as for an edit refused when it was asked.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn ink_unsaved(&mut self, reason: &SessionError) {
        self.slides.ink.lost();
        self.release_drawn();
        self.slides.ink_bar = Some((
            MessageKind::Warning,
            Message::new(
                VIEWER_INK_FAILED,
                Args::new().message("reason", reason::ink_error(reason)),
            ),
        ));
    }

    /// A write of the ink, made after the session answered it, dropped the digital signature
    /// the file carried: the bar says so, as it does for an answer that says it.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn ink_signature_dropped(&mut self) {
        self.slides.ink_bar = Some((
            MessageKind::Warning,
            Message::from(VIEWER_SIGNATURE_DROPPED),
        ));
    }

    /// Whether the show holds ink drawn in it, which ending it asks to keep.
    pub(crate) fn show_ink_to_keep(&self) -> bool {
        self.slides.ink_target == InkTarget::Deck && self.show_ink().is_some_and(|t| t.ink.any())
    }

    /// Ends the show after asking whether to keep its ink, or at once when it drew none.
    pub(crate) fn ask_keep_ink(&mut self) -> bool {
        if !self.show_ink_to_keep() {
            return false;
        }
        if self.slides_dialog() != Some(&SlidesDialog::KeepInk) {
            self.open_slides_dialog(SlidesDialog::KeepInk);
        }
        true
    }

    /// Draws the keep prompt while it is open; 「예」 and Return, its default, keep the show's
    /// ink, 「아니요」 and Esc drop it, and either ends the show.
    pub(crate) fn show_keep_ink_dialog(&mut self, ctx: &Context) {
        if self.slides_dialog() != Some(&SlidesDialog::KeepInk) {
            return;
        }
        let (dialogs, look, l10n) = self.app.dialogs_with_look();
        let outcome = dialogs.show(
            ctx,
            look,
            |_| keep_ink_spec(l10n),
            |_, ui| keep_ink_body(ui, l10n),
        );
        let keep = match outcome {
            Some(DialogOutcome::Pressed(_, 1)) => true,
            Some(DialogOutcome::Pressed(..) | DialogOutcome::Dismissed(_)) => false,
            None if ctx.input(|i| i.key_pressed(egui::Key::Enter)) => {
                self.app.hosts_mut().dialogs.close();
                true
            }
            None => return,
        };
        self.answer_keep_ink(keep);
    }

    /// Acts on the answer to the keep prompt: keeps the show's ink in the presentation or
    /// drops it, and ends the show.
    pub(crate) fn answer_keep_ink(&mut self, keep: bool) {
        self.finish_show(keep);
    }

    /// 「잉크 실행 취소」: in a show the show's own last change of its ink first, then the window's
    /// last edit of the presentation's ink.
    pub(crate) fn undo_ink(&mut self) -> bool {
        if self.holds_strokes().is_some_and(|t| t.ink.can_undo()) {
            self.slides.ink.picks.picked.clear();
            return self.tools_mut().and_then(|t| t.ink.undo()).is_some();
        }
        self.deck_arc()
            .is_some_and(|deck| self.slides.ink.undo(&deck))
    }

    /// The tools whose strokes the viewer holds itself: the show's while a show runs, and the
    /// normal view's for strokes that go to the host.
    pub(crate) fn holds_strokes(&self) -> Option<&ShowInk> {
        match (
            self.slides.view.is_show(),
            self.slides.ink_target == InkTarget::Host,
        ) {
            (true, _) => self.show_ink(),
            (false, true) => self.tools(),
            (false, false) => None,
        }
    }

    /// 「잉크 다시 실행」: the show's own change undone last first, then the window's.
    pub(crate) fn redo_ink(&mut self) -> bool {
        if self.holds_strokes().is_some_and(|t| t.ink.can_redo()) {
            self.slides.ink.picks.picked.clear();
            return self.tools_mut().and_then(|t| t.ink.redo()).is_some();
        }
        self.deck_arc()
            .is_some_and(|deck| self.slides.ink.redo(&deck))
    }

    /// Does an edit of ink on the strokes the window holds ([`InkHand`]) and what it leaves to
    /// the window: its step is asked of the session, the line naming the strokes copied goes
    /// onto the platform's clipboard of `ctx`, which brings a paste only with text on it, and
    /// the bar says when the slide takes no more ink. Answers whether the edit did anything.
    pub(crate) fn with_hand(
        &mut self,
        ctx: Option<&Context>,
        edit: impl FnOnce(&mut InkHand<'_>) -> InkDone,
    ) -> bool {
        let Some(deck) = self.deck_arc() else {
            return false;
        };
        let slide = self.showing().unwrap_or(self.slides.deck_view.slide);
        let unwritten = self.slides.ink.unwritten(slide);
        let show = match self.slides.linked.top_mut() {
            Some(top) => top.show_mut(),
            None => self.slides.deck_view.show.as_mut(),
        };
        let done = edit(&mut InkHand {
            deck: &deck,
            slide,
            picks: &mut self.slides.ink.picks,
            saved: &mut self.slides.ink.saved,
            show: show.map(ShowState::ink_mut),
            unwritten,
        });
        if let Some(step) = done.step {
            self.slides.ink.change(step);
        }
        if let (Some(ctx), Some(line)) = (ctx, done.copied) {
            ctx.copy_text(line);
        }
        if done.full {
            self.ink_full();
        }
        done.done
    }

    /// Deletes the strokes picked.
    pub(crate) fn delete_picked_ink(&mut self) -> bool {
        self.with_hand(None, |hand| hand.delete())
    }

    /// Copies the strokes picked.
    pub(crate) fn copy_picked_ink(&mut self, ctx: &Context) -> bool {
        self.with_hand(Some(ctx), |hand| hand.copy())
    }

    /// Pastes the strokes copied onto the slide shown; a linked show plays another
    /// presentation, which takes none.
    pub(crate) fn paste_ink(&mut self) -> bool {
        self.slides.linked.is_empty() && self.with_hand(None, |hand| hand.paste())
    }
}

impl Viewer {
    /// The normal view's ink over the slide the canvas drew at `t` behind `canvas`: a press on
    /// a stroke picks it, a secondary press opens the ink menu, and with 「부분 지우개」 on a
    /// drag takes away the part of the strokes it passes over (viewer.md 「잉크 편집」). The
    /// place over the slide takes presses only where they reach ink, so a press elsewhere
    /// selects elements and words as before.
    pub(crate) fn normal_ink(&mut self, ui: &mut Ui, canvas: &Response, t: PageTransform) {
        let Some(deck) = self.deck_arc() else {
            return;
        };
        let index = self.slides.deck_view.slide;
        let InkEditor { picks, saved, .. } = &mut self.slides.ink;
        saved.keep_picks(&mut picks.picked, &deck, index);
        let holds_ink = !saved.parts(&deck, index).is_empty();
        // An eraser's ring is drawn over a slide with no ink as well.
        if !holds_ink && self.slides.ink.picks.picked.is_empty() && !self.slides.ink.erasing {
            return;
        }
        let scale = t.scale.max(f32::EPSILON);
        let to_px = move |p: Pos2| ((p - t.origin) / scale).to_pos2();
        let to_screen = move |px: Pos2| t.origin + px.to_vec2() * scale;
        let hover = ui
            .input(|i| i.pointer.hover_pos())
            .filter(|p| canvas.rect.contains(*p));
        // ⇧ is the modifier the click's own button events carry as well as the one the window holds: a
        // platform reports a modifier with the button event before, or without, its own change.
        let shift = ui.input(|i| {
            i.modifiers.shift
                || i.events.iter().any(|e| {
                    matches!(
                        e,
                        egui::Event::PointerButton { modifiers, .. } if modifiers.shift
                    )
                })
        });
        let hit = hover.and_then(|p| {
            self.slides
                .ink
                .saved
                .stroke_at(&deck, index, to_px(p), PICK_REACH_PX)
        });
        let screen_box = |editor: &mut InkEditor| {
            editor
                .saved
                .picked_box(&deck, &editor.picks.picked)
                .map(|r| Rect::from_min_max(to_screen(r.min), to_screen(r.max)))
        };
        let picked = screen_box(&mut self.slides.ink);
        let preview = match (&self.slides.ink.picks.dragging, picked) {
            (Some(d), Some(r)) => Some(d.preview(r)),
            _ => picked,
        };
        let erasing = self.slides.ink.erasing;
        let over_pick = picked
            .zip(hover)
            .is_some_and(|(r, p)| r.expand(HANDLE_REACH).contains(p));
        let response = ui.add(
            InkPick::new(canvas.rect)
                .picked(preview)
                .eraser(
                    hover
                        .filter(|_| erasing)
                        .map(|p| (p, self.part_eraser_reach())),
                )
                .sense(
                    erasing
                        || hit.is_some()
                        || over_pick
                        || self.slides.ink.picks.dragging.is_some(),
                ),
        );
        if erasing {
            // The eraser's press is read from the frame's events, as the drawing tools' are: its
            // places count whether the button is still down when the frame ends or not.
            let layer = response.layer_id;
            let area = canvas.rect;
            let ctx = ui.ctx().clone();
            let events = ui.input(|i| i.events.clone());
            let stretch = self.slides.pointer.read(&events, |p| {
                area.contains(p) && ctx.layer_id_at(p) == Some(layer)
            });
            for p in &stretch.points {
                self.slides.ink.saved.erase_along(to_px(*p));
            }
            let ended = stretch.ended;
            if ended {
                let path = self.slides.ink.saved.take_erase_path();
                let reach = self.part_eraser_reach() / scale;
                let segment = self.slides.ink.segment;
                self.with_hand(None, |hand| match segment {
                    true => hand.erase_segments(index, &path, reach),
                    false => hand.erase_part(index, &path, reach),
                });
            }
        } else {
            self.slides.pointer.drop_press();
            if response.drag_started()
                && let Some(p) = response.interact_pointer_pos()
            {
                // The grab is where the button went down: a slow frame batches the first move,
                // and the pointer of the frame that sees the drag start is already past it.
                let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(p);
                let grabbed =
                    self.slides
                        .ink
                        .saved
                        .stroke_at(&deck, index, to_px(origin), PICK_REACH_PX);
                let over_origin = picked.is_some_and(|r| r.expand(HANDLE_REACH).contains(origin));
                let mut boxed = picked;
                if !over_origin && let Some(h) = grabbed {
                    self.slides.ink.picks.picked = vec![h];
                    boxed = screen_box(&mut self.slides.ink);
                }
                self.slides.ink.picks.dragging =
                    start(origin, boxed, false).map(|drag| Dragging { drag, to: p });
            }
            if let (Some(d), Some(p)) = (
                self.slides.ink.picks.dragging.as_mut(),
                response.interact_pointer_pos(),
            ) {
                d.to(p);
            }
            if response.drag_stopped()
                && let Some(d) = self.slides.ink.picks.dragging.take()
            {
                if d.moves() {
                    self.with_hand(None, |hand| {
                        hand.transform(|px| to_px(d.map(to_screen(px))))
                    });
                }
            } else if response.clicked() || response.secondary_clicked() {
                match (hit, shift && response.clicked()) {
                    (Some(h), true) => {
                        match self.slides.ink.picks.picked.iter().position(|q| *q == h) {
                            Some(i) => {
                                self.slides.ink.picks.picked.remove(i);
                            }
                            None => self.slides.ink.picks.picked.push(h),
                        }
                    }
                    (hit, _) if hit.is_some() || !over_pick => {
                        self.slides.ink.picks.picked = hit.into_iter().collect();
                    }
                    _ => {}
                }
                self.slides.deck_view.canvas.edit.clear();
            }
        }
        if !self.slides.ink.picks.picked.is_empty() {
            let ctx = ui.ctx().clone();
            self.with_show(Some(&ctx), |cx| cx.ink_menu(&response, MenuKind::Light));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use typecore_app::refusal::RefusalCore;

    #[test]
    fn a_dropped_signature_is_told_on_a_warning_bar_for_ink_too() {
        let mut v = Viewer::default();
        let saved = |saved| {
            Ok(InkSaved {
                saved,
                added: Vec::new(),
                ticket: 0,
            })
        };
        v.ink_answered(saved(Saved::FileSignatureDropped));
        assert_eq!(
            v.slides.ink_bar,
            Some((
                MessageKind::Warning,
                Message::from(VIEWER_SIGNATURE_DROPPED)
            ))
        );
        v.ink_answered(saved(Saved::File));
        assert_eq!(v.slides.ink_bar, None);
    }

    /// The notice that ink kept in memory is lost with the window goes when the package with that
    /// ink is exported, so that the download's own notice shows; a warning stays.
    #[test]
    fn the_memory_notice_goes_when_the_package_holding_the_ink_is_exported() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../typeslides-canvas/tests/deck");
        let files = typeslides_doc::read_folder(&folder).unwrap();
        let bytes = typeslides_doc::export_pptx(&files, typeslides_doc::ENTRY, None).unwrap();
        let mut v = Viewer::default();
        assert!(v.open_bytes("deck.pptx", bytes, None));
        let saved = |saved| {
            Ok(InkSaved {
                saved,
                added: Vec::new(),
                ticket: 0,
            })
        };
        v.ink_answered(saved(Saved::Memory));
        assert_eq!(
            v.slides.ink_bar,
            Some((MessageKind::Info, Message::from(VIEWER_INK_MEMORY)))
        );
        v.begin_pptx_export();
        assert_eq!(v.slides.ink_bar, None);
        assert!(matches!(v.take_pptx(), Some(Ok(_))));
        v.ink_answered(saved(Saved::FileSignatureDropped));
        v.begin_pptx_export();
        assert!(matches!(v.slides.ink_bar, Some((MessageKind::Warning, _))));
    }
}
