//! The window's ink edits on their way to the session and back (viewer.md 「잉크 저장」,
//! 「잉크 편집」): the edit [`crate::ink_edit::InkEditor`] queues is asked of the session on
//! its thread or at once, its answer moves the step onto the undo list and says on the bar when
//! the ink lives in memory only or could not be saved; the show's ink is kept when it ends
//! after the keep prompt; and the picked stroke is deleted, recoloured or given another width.
//!
//! Live editing: one edit is one source patch and one InkML file of one slide, which the
//! session's fast path builds again alone; the canvas drops that slide's picture and its
//! thumbnail and draws them again, and the placed strokes of the slide shown are read again
//! once from the new build.

use std::sync::Arc;

use egui::{Context, Pos2, Rect, Response, Ui, pos2};
use slideglance_doc::InkEditError;
use slideglance_model::deck::Deck;
use slideglance_render::slide_size;
use slideglance_session::SlidesSession;
#[cfg(not(target_arch = "wasm32"))]
use slideglance_session::SlidesThread;
use slideglance_session::{InkSaved, SlidesError};
use typecore_canvas::SlideTransform;
use typecore_l10n::{Args, Message};
use typecore_look::widgets::{DialogOutcome, MenuKind, MessageKind};
use typecore_model::ink::{InkPoint, InkRasterOp, InkTrace};
use typecore_session::Saved;
use typecore_session::SessionError;

use crate::components::InkPick;
use crate::frameless::{FrameEvent, InkTarget};
use crate::hosts::SlidesDialog;
use crate::ink_edit::{
    EMU_PER_PX, InkEditor, PASTE_OFFSET_EMU, PICK_REACH_PX, erase_segments, erase_traces,
    recoloured, rewidthed,
};
use crate::keys::{
    VIEWER_INK_FAILED, VIEWER_INK_FULL, VIEWER_INK_MEMORY, VIEWER_SIGNATURE_DROPPED,
};
use crate::{Viewer, reason};
use slideglance_panels::show::Picked;
pub(crate) use slideglance_panels::show::ink::geometry::slide_height_emu;
use slideglance_panels::show::ink::kept::{kept_parts, rgb_of};
use slideglance_panels::show::ink::select::{Dragging, HANDLE_REACH, start};
use slideglance_panels::show::platform::now_ms;
use slideglance_panels::show::strokes::{InkColor, ShowInk, Stroke, Width};
use slideglance_panels::show::{keep_ink_body, keep_ink_spec};

/// What the text a copy of ink puts on the platform's clipboard starts with.
pub(crate) const INK_CLIPBOARD_TEXT: &str = "SlideGlance ink";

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
        if let Some(thread) = &self.app.thread {
            thread.set_slide_ink(asked.slide, asked.edits);
            return;
        }
        let Some(session) = &mut self.app.session else {
            self.slides.ink.answered(None);
            return;
        };
        let result = session.set_slide_ink(asked.slide, &asked.edits);
        if result.is_ok() {
            crate::take_shown(
                &mut self.app.shown,
                session,
                self.app.l10n.language(),
                self.app.new_shown,
            );
            self.rebuilt(true);
        }
        self.ink_answered(result);
    }

    /// The session answered the ink edit that waited: the step is kept, the bar says once
    /// that the ink lives in memory only, or why it could not be saved.
    pub(crate) fn ink_answered(&mut self, result: Result<InkSaved, SessionError>) {
        if self.slides.frameless.on {
            let slide = self.slides.ink.waiting.as_ref().map(|asked| asked.slide);
            self.slides.frameless.push(ink_event(slide, &result));
        }
        match &result {
            Ok(saved) => self.slides.ink.answered(Some(&saved.added)),
            Err(_) => self.slides.ink.answered(None),
        }
        // A session on its own thread sends its build after the answer: strokes drawn wait for
        // it, or they would be added to the slide as it was.
        #[cfg(not(target_arch = "wasm32"))]
        if result.is_ok() && self.app.thread.is_some() {
            self.slides
                .ink
                .awaiting_build(self.deck_arc().map(|d| Arc::as_ptr(&d) as usize));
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
        let (look, l10n) = (&self.app.look, &self.app.l10n);
        let outcome = self.app.hosts.dialogs.show(
            ctx,
            look,
            |_| keep_ink_spec(l10n),
            |_, ui| keep_ink_body(ui, l10n),
        );
        let keep = match outcome {
            Some(DialogOutcome::Pressed(_, 1)) => true,
            Some(DialogOutcome::Pressed(..) | DialogOutcome::Dismissed(_)) => false,
            None if ctx.input(|i| i.key_pressed(egui::Key::Enter)) => {
                self.app.hosts.dialogs.close();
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
        self.slides.ink.undo()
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
        self.slides.ink.redo()
    }

    /// Deletes the strokes picked: the show's, and the presentation's in one edit (a part goes
    /// with its last trace).
    pub(crate) fn delete_picked_ink(&mut self) -> bool {
        let picked = std::mem::take(&mut self.slides.ink.picks.picked);
        self.change_strokes(
            &picked,
            |strokes, indices| {
                for i in indices.iter().rev() {
                    if *i < strokes.len() {
                        strokes.remove(*i);
                    }
                }
            },
            |traces, indices| {
                for i in indices.iter().rev() {
                    if *i < traces.len() {
                        traces.remove(*i);
                    }
                }
            },
        )
    }

    /// Gives the strokes picked the colour at `index` of the pen's colours, a highlighter's too.
    pub(crate) fn recolour_picked(&mut self, index: usize) -> bool {
        let rgb = rgb_of(InkColor::Menu(index));
        let picked = self.slides.ink.picks.picked.clone();
        self.change_strokes(
            &picked,
            |strokes, indices| {
                for i in indices {
                    if let Some(s) = strokes.get_mut(*i) {
                        s.color = InkColor::Menu(index);
                    }
                }
            },
            |traces, indices| {
                for i in indices {
                    if let Some(t) = traces.get_mut(*i) {
                        t.brush = recoloured(&t.brush, rgb);
                    }
                }
            },
        )
    }

    /// Gives the strokes picked the width `width`.
    pub(crate) fn rewidth_picked(&mut self, width: Width) -> bool {
        let picked = self.slides.ink.picks.picked.clone();
        self.change_strokes(
            &picked,
            |strokes, indices| {
                for i in indices {
                    if let Some(s) = strokes.get_mut(*i) {
                        s.width = width;
                    }
                }
            },
            |traces, indices| {
                for i in indices {
                    if let Some(t) = traces.get_mut(*i) {
                        t.brush = rewidthed(&t.brush, width);
                    }
                }
            },
        )
    }

    /// Moves and scales the strokes picked by `map`, a map of slide pixels (the show's strokes
    /// are in slide heights, which it takes through the slide's height in pixels); the pen's
    /// width stays.
    pub(crate) fn transform_picked(&mut self, map: impl Fn(Pos2) -> Pos2 + Copy) -> bool {
        let Some(deck) = self.deck_arc() else {
            return false;
        };
        let height = slide_size(&deck).1 as f32;
        let picked = self.slides.ink.picks.picked.clone();
        self.change_strokes(
            &picked,
            |strokes, indices| {
                for i in indices {
                    if let Some(s) = strokes.get_mut(*i) {
                        for p in &mut s.points {
                            *p = (map((*p * height).to_vec2().to_pos2()).to_vec2() / height)
                                .to_pos2();
                        }
                    }
                }
            },
            |traces, indices| {
                for i in indices {
                    if let Some(t) = traces.get_mut(*i) {
                        for p in &mut t.points {
                            let at =
                                map(pos2((p.x / EMU_PER_PX) as f32, (p.y / EMU_PER_PX) as f32));
                            p.x = f64::from(at.x) * EMU_PER_PX;
                            p.y = f64::from(at.y) * EMU_PER_PX;
                        }
                    }
                }
            },
        )
    }

    /// Changes the strokes `picked`: the show's of one slide with `show` (its strokes and the
    /// places picked, in order), the presentation's with `deck` once per part (its traces and the
    /// places picked), all of the presentation's in one edit.
    fn change_strokes(
        &mut self,
        picked: &[Picked],
        show: impl FnOnce(&mut Vec<Stroke>, &[usize]),
        deck: impl Fn(&mut Vec<InkTrace>, &[usize]),
    ) -> bool {
        let mut changed = false;
        let mut shown: Vec<(String, usize)> = picked
            .iter()
            .filter_map(|p| match p {
                Picked::Show { key, index } => Some((key.clone(), *index)),
                Picked::Deck { .. } => None,
            })
            .collect();
        shown.sort();
        if let Some((key, _)) = shown.first().cloned() {
            let indices: Vec<usize> = shown
                .iter()
                .filter(|(k, _)| *k == key)
                .map(|(_, i)| *i)
                .collect();
            if let Some(tools) = self.show_ink_mut() {
                tools
                    .ink
                    .change_all(&key, |strokes| show(strokes, &indices));
                changed = true;
            }
        }
        let mut on_deck = InkEditor::picked_deck_of(picked);
        on_deck.sort();
        if let (Some((slide, _, _)), Some(d)) = (on_deck.first().cloned(), self.deck_arc()) {
            changed |= self.slides.ink.change_parts(&d, slide, |parts| {
                for (asset, traces) in parts.iter_mut() {
                    let indices: Vec<usize> = on_deck
                        .iter()
                        .filter(|(s, a, _)| *s == slide && a == asset)
                        .map(|(_, _, i)| *i)
                        .collect();
                    if !indices.is_empty() {
                        deck(traces, &indices);
                    }
                }
                Vec::new()
            });
        }
        changed
    }

    /// Copies the strokes picked onto the window's ink clipboard, in EMU on their slide, and a line
    /// naming them onto the platform's.
    pub(crate) fn copy_picked_ink(&mut self, ctx: &Context) -> bool {
        let Some(deck) = self.deck_arc() else {
            return false;
        };
        let mut copied: Vec<InkTrace> = Vec::new();
        let on_deck = self.slides.ink.picked_deck();
        if let Some((slide, _, _)) = on_deck.first().cloned() {
            let parts = self.slides.ink.parts(&deck, slide).to_vec();
            for (_, asset, i) in &on_deck {
                if let Some(t) = parts
                    .iter()
                    .find(|p| &p.asset == asset)
                    .and_then(|p| p.traces.get(*i))
                {
                    copied.push(t.clone());
                }
            }
        }
        let height = slide_height_emu(&deck);
        if let Some(tools) = self.show_ink() {
            for p in &self.slides.ink.picks.picked {
                if let Picked::Show { key, index } = p
                    && let Some(stroke) = tools.ink.strokes(key).get(*index)
                {
                    let parts = kept_parts(std::slice::from_ref(stroke), height, rgb_of);
                    copied.extend(parts.into_iter().flatten());
                }
            }
        }
        if copied.is_empty() {
            return false;
        }
        // The platform brings its paste event only with text on its clipboard, so the copy puts
        // a line on it that names what was copied.
        ctx.copy_text(format!("{INK_CLIPBOARD_TEXT}: {} strokes", copied.len()));
        self.slides.ink.clipboard = copied;
        self.slides.ink.clip_slide = self.showing().or(Some(self.slides.deck_view.slide));
        true
    }

    /// Pastes the ink clipboard onto the slide shown as new parts, the highlighter's strokes in
    /// one and the pen's in another, moved half a centimetre down and right on the slide they
    /// were copied from.
    pub(crate) fn paste_ink(&mut self) -> bool {
        let slide = self.showing().unwrap_or(self.slides.deck_view.slide);
        let offset = match self.slides.ink.clip_slide == Some(slide) {
            true => PASTE_OFFSET_EMU,
            false => 0.0,
        };
        // The strokes were drawn now, one after another as they were before.
        let now = now_ms();
        let first = self
            .slides
            .ink
            .clipboard
            .iter()
            .filter_map(|t| t.at)
            .min_by(f64::total_cmp);
        let moved = |t: &InkTrace| InkTrace {
            brush: t.brush.clone(),
            at: Some(now + t.at.zip(first).map_or(0.0, |(at, first)| at - first)),
            points: t
                .points
                .iter()
                .map(|p| InkPoint {
                    x: p.x + offset,
                    y: p.y + offset,
                    pressure: p.pressure,
                })
                .collect(),
        };
        let Some(deck) = self.deck_arc() else {
            return false;
        };
        if !self
            .slides
            .ink
            .has_room(&deck, slide, self.slides.ink.clipboard.len())
        {
            self.ink_full();
            return false;
        }
        let (marks, pens): (Vec<InkTrace>, Vec<InkTrace>) = self
            .slides
            .ink
            .clipboard
            .iter()
            .map(moved)
            .partition(|t| t.brush.raster_op == InkRasterOp::MaskPen);
        self.slides.ink.add_parts(slide, vec![marks, pens])
    }

    /// Takes away the part of the presentation's strokes of the slide `slide` that an eraser
    /// passed over along `path` (slide pixels) reaching `reach`, as one edit whatever parts it
    /// touched.
    pub(crate) fn erase_deck_ink(
        &mut self,
        deck: &Arc<Deck>,
        slide: usize,
        path: &[Pos2],
        reach: f32,
    ) {
        self.slides.ink.change_parts(deck, slide, |parts| {
            for (_, traces) in parts.iter_mut() {
                if let Some(left) = erase_traces(traces, path, reach) {
                    *traces = left;
                }
            }
            Vec::new()
        });
    }

    /// Takes away the segments of the presentation's strokes of the slide `slide` that a segment
    /// eraser passed over along `path` (slide pixels) reaching `reach`, as one edit: the stretch
    /// of a stroke between the places it crosses other strokes of the slide (viewer.md 「잉크
    /// 편집」 세그먼트 지우개).
    pub(crate) fn erase_deck_segments(
        &mut self,
        deck: &Arc<Deck>,
        slide: usize,
        path: &[Pos2],
        reach: f32,
    ) {
        self.slides.ink.change_parts(deck, slide, |parts| {
            erase_segments(parts, path, reach);
            Vec::new()
        });
    }

    /// Takes away the presentation's strokes of the slide `slide` an eraser's drag touched
    /// (`picks`: the part's file and the stroke's place), whole, as one edit.
    pub(crate) fn erase_deck_strokes(
        &mut self,
        deck: &Arc<Deck>,
        slide: usize,
        picks: &[(String, usize)],
    ) {
        self.slides.ink.change_parts(deck, slide, |parts| {
            for (asset, traces) in parts.iter_mut() {
                let mut gone: Vec<usize> = picks
                    .iter()
                    .filter(|(a, _)| a == asset)
                    .map(|(_, t)| *t)
                    .collect();
                gone.sort_unstable_by(|a, b| b.cmp(a));
                for trace in gone {
                    if trace < traces.len() {
                        traces.remove(trace);
                    }
                }
            }
            Vec::new()
        });
    }
}

impl Viewer {
    /// The normal view's ink over the slide the canvas drew at `t` behind `canvas`: a press on
    /// a stroke picks it, a secondary press opens the ink menu, and with 「부분 지우개」 on a
    /// drag takes away the part of the strokes it passes over (viewer.md 「잉크 편집」). The
    /// place over the slide takes presses only where they reach ink, so a press elsewhere
    /// selects elements and words as before.
    pub(crate) fn normal_ink(&mut self, ui: &mut Ui, canvas: &Response, t: SlideTransform) {
        let Some(deck) = self.deck_arc() else {
            return;
        };
        let index = self.slides.deck_view.slide;
        self.slides.ink.keep_pick(&deck, index);
        let holds_ink = !self.slides.ink.parts(&deck, index).is_empty();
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
                .deck_stroke_at(&deck, index, to_px(p), PICK_REACH_PX)
        });
        let screen_box = |editor: &mut InkEditor| {
            editor
                .picked_box(&deck)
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
                self.slides.ink.erase_along(to_px(*p));
            }
            let ended = stretch.ended;
            if ended {
                let path = self.slides.ink.take_erase_path();
                match self.slides.ink.segment {
                    true => self.erase_deck_segments(
                        &deck,
                        index,
                        &path,
                        self.part_eraser_reach() / scale,
                    ),
                    false => {
                        self.erase_deck_ink(&deck, index, &path, self.part_eraser_reach() / scale)
                    }
                }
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
                        .deck_stroke_at(&deck, index, to_px(origin), PICK_REACH_PX);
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
                    let d = &d;
                    self.transform_picked(move |px| to_px(d.map(to_screen(px))));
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
    use crate::refusal::RefusalCore;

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
            .join("../slideglance-canvas/tests/deck");
        let files = slideglance_doc::read_folder(&folder).unwrap();
        let bytes = slideglance_doc::export_pptx(&files, slideglance_doc::ENTRY, None).unwrap();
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
