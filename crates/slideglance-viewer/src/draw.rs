//! Drawing in the normal view (viewer.md 「기본 보기에서 그리기」): the tools of the ink tools
//! bar over the slide the canvas draws, with the show's tools state ([`slideglance_panels::show::strokes`]) and the
//! show's reading of the pointer (`slideglance_panels::show`), and the strokes drawn on their way to
//! the presentation: each gesture's strokes stay on the screen as pending ink while
//! [`crate::ink_edit::InkEditor`] asks the session to write them (one write at a time, the
//! strokes drawn meanwhile merged into the next), and leave it when the session answers.
//!
//! Live editing: a stroke drawn is one ink edit of one slide, which the session's fast path
//! builds again alone; nothing is asked of the session while a stroke is drawn, and the slide
//! shown is redrawn with its ink once the answer's build arrives. A writer's edit that moves
//! the slide the strokes were drawn on leaves them on it (they follow its key).

use std::collections::HashMap;

use egui::{Context, CursorIcon, Event, Key, Modifiers, Order, Rect, Sense, Ui};
use typecore_l10n::{Args, ScreenText};
use typecore_look::widgets::MenuKind;
use typecore_model::ink::{InkEffect, InkRasterOp};

use crate::commands::Command;
use crate::commands::ViewerCommand;
use crate::components::InkLayer;
use crate::frameless::InkTarget;
use crate::inking::slide_height_emu;
use crate::keys::{
    VIEWER_DRAW_AREA_ERASER, VIEWER_DRAW_AREA_HIGHLIGHTER, VIEWER_DRAW_AREA_PART_ERASER,
    VIEWER_DRAW_AREA_PEN, VIEWER_DRAW_AREA_PENCIL, VIEWER_DRAW_AREA_SEGMENT_ERASER,
    VIEWER_DRAW_AREA_SELECT,
};
use crate::{View, Viewer};
use slideglance_panels::keys::VIEWER_SLIDES_SHOWN;
use slideglance_panels::show::Bar;
use slideglance_panels::show::NormalInk;
use slideglance_panels::show::ShowState;
use slideglance_panels::show::ink::kept::{kept_parts, rgb_of};
use slideglance_panels::show::starting_ink;
use slideglance_panels::show::strokes::{ShowInk, Tool};

/// The normal view's drawing state beside the tools: the tool the next 「그리기」 turns on, how
/// many strokes of each slide were handed to the editor already, and whether the touch that
/// draws gave a pressure (a pen).
#[derive(Debug)]
pub(crate) struct Drawing {
    /// The tools, where the slide stood when they last drew, and a grip of the normal view's
    /// bars dragged: what the normal view shares with the show's tools.
    pub(crate) ink: NormalInk,
    pub(crate) last: Tool,
    pub(crate) sent: HashMap<String, usize>,
    pub(crate) pen_touch: bool,
}

impl Default for Drawing {
    fn default() -> Self {
        Drawing {
            ink: NormalInk::default(),
            last: Tool::Pen,
            sent: HashMap::new(),
            pen_touch: false,
        }
    }
}

impl Viewer {
    /// The ink tools of the window: the show's while a show runs, the normal view's otherwise.
    /// `None` in the views that draw no ink.
    pub(crate) fn tools(&self) -> Option<&ShowInk> {
        match (self.show_on_screen(), self.slides.view) {
            (Some(show), _) => Some(show.ink()),
            (None, View::Normal) => Some(&self.slides.drawing.ink.tools),
            (None, _) => None,
        }
    }

    /// Whether the tool on draws along the path the pointer takes (the pen, the highlighter, the
    /// erasers and the selection's lasso): the host then asks the system for every pointer
    /// event, not the ones it merges while the window is busy.
    #[must_use]
    pub fn follows_pointer_path(&self) -> bool {
        self.tools().is_some_and(|t| {
            matches!(
                t.tool,
                Tool::Pen
                    | Tool::Highlighter
                    | Tool::Eraser
                    | Tool::PartEraser
                    | Tool::SegmentEraser
                    | Tool::Select
            )
        })
    }

    pub(crate) fn tools_mut(&mut self) -> Option<&mut ShowInk> {
        let view = self.slides.view;
        if self.show_on_screen().is_some() {
            return self.show_on_screen_mut().map(ShowState::ink_mut);
        }
        match view {
            View::Normal => Some(&mut self.slides.drawing.ink.tools),
            _ => None,
        }
    }

    /// The look of the menus over the slide: the show's are dark, the normal view's light.
    pub(crate) fn menu_kind(&self) -> MenuKind {
        match self.slides.view == View::Normal {
            true => MenuKind::Light,
            false => MenuKind::Dark,
        }
    }

    /// The deck index of the slide the ink is drawn on: the show's, or the normal view's.
    pub(crate) fn ink_slide(&self) -> Option<usize> {
        self.showing()
            .or_else(|| (self.slides.view == View::Normal).then_some(self.slides.deck_view.slide))
    }

    /// The name the screen reader gives the slide: 「슬라이드 n」, with a drawing tool on 「슬라이드 n,
    /// 펜」 and how many strokes the slide holds.
    pub(crate) fn page_label(&self) -> ScreenText {
        let number = (self.slides.deck_view.slide + 1) as f64;
        let key = match self.tool_command() {
            None => {
                return self
                    .app
                    .l10n()
                    .text_with(VIEWER_SLIDES_SHOWN, &Args::new().number("number", number));
            }
            Some(Command::Product(ViewerCommand::Pencil)) => VIEWER_DRAW_AREA_PENCIL,
            Some(Command::Product(ViewerCommand::Highlighter)) => VIEWER_DRAW_AREA_HIGHLIGHTER,
            Some(Command::Product(ViewerCommand::Eraser)) => VIEWER_DRAW_AREA_ERASER,
            Some(Command::Product(ViewerCommand::PartEraser)) => VIEWER_DRAW_AREA_PART_ERASER,
            Some(Command::Product(ViewerCommand::SegmentEraser)) => VIEWER_DRAW_AREA_SEGMENT_ERASER,
            Some(Command::Product(ViewerCommand::InkSelect)) => VIEWER_DRAW_AREA_SELECT,
            Some(_) => VIEWER_DRAW_AREA_PEN,
        };
        let pending = self.shown_key().map_or(0, |key| {
            self.slides.drawing.ink.tools.ink.strokes(&key).len()
        });
        let held = self.slides.ink.placed_strokes() + pending;
        self.app.l10n().text_with(
            key,
            &Args::new()
                .number("number", number)
                .number("count", held as f64),
        )
    }

    /// The command of the drawing tool on in the normal view, if one is.
    fn tool_command(&self) -> Option<Command> {
        let tools = &self.slides.drawing.ink.tools;
        match tools.tool {
            Tool::Arrow | Tool::Laser | Tool::Zoom => None,
            Tool::Pen if tools.effect == Some(InkEffect::Pencil) => {
                Some(Command::Product(ViewerCommand::Pencil))
            }
            Tool::Pen => Some(Command::Product(ViewerCommand::Pen)),
            Tool::Highlighter => Some(Command::Product(ViewerCommand::Highlighter)),
            Tool::Eraser => Some(Command::Product(ViewerCommand::Eraser)),
            Tool::PartEraser => Some(Command::Product(ViewerCommand::PartEraser)),
            Tool::SegmentEraser => Some(Command::Product(ViewerCommand::SegmentEraser)),
            Tool::Select => Some(Command::Product(ViewerCommand::InkSelect)),
        }
    }

    /// Whether the touch at work gave a pressure: a pen's.
    pub(crate) fn drawing_pen_touch(&self) -> bool {
        self.slides.drawing.pen_touch
    }

    /// Whether the normal view's drawing tool is on: the pen, the highlighter or the
    /// eraser, whose presses draw or erase, or 「잉크 선택」, whose drags pick.
    pub(crate) fn draws(&self) -> bool {
        self.slides.view == View::Normal
            && self.slides.deck_view.show.is_none()
            && matches!(
                self.slides.drawing.ink.tools.tool,
                Tool::Pen | Tool::Highlighter | Tool::Eraser | Tool::Select
            )
    }

    /// Turns the normal view's drawing tool off; the ruler goes with the bar, not with the
    /// tool.
    pub(crate) fn draw_tool_off(&mut self) {
        self.slides.drawing.ink.tools.choose(Tool::Arrow, false);
        self.slides.ink.erasing = false;
        self.slides.ink.segment = false;
        self.slides.drawing.pen_touch = false;
    }

    /// Turns the drawing tool off and takes the ruler away: the ink tools bar closed, the view
    /// left, another presentation opened.
    pub(crate) fn draw_off(&mut self) {
        self.draw_tool_off();
        self.slides.drawing.ink.tools.ruler = None;
        self.slides.drawing.ink.tools.ruler_grab = None;
    }

    /// Turns the normal view's tool `tool` on from the arrow: the colours and the width last
    /// picked come from the settings.
    fn draw_start(&mut self) {
        if self.slides.drawing.ink.tools.tool != Tool::Arrow {
            return;
        }
        let Some(deck) = self.deck() else {
            return;
        };
        let started = starting_ink(deck, self.slides.deck_view.slide, &self.show_prefs());
        let tools = &mut self.slides.drawing.ink.tools;
        tools.pen = started.pen;
        tools.highlighter = started.highlighter;
        tools.width = started.width;
    }

    /// 「그리기」: with no tool on, opens the ink tools bar and turns on the tool used last (the
    /// pen at first); with one on, turns it off and leaves the bar.
    pub(crate) fn run_draw(&mut self) -> bool {
        if self.slides.drawing.ink.tools.tool != Tool::Arrow {
            self.draw_tool_off();
            return true;
        }
        if !self.bar_open(Bar::Ink) {
            self.toggle_bar(Bar::Ink);
        }
        self.draw_start();
        let last = self.slides.drawing.last;
        self.slides.drawing.ink.tools.choose(last, false);
        self.set_erasing(last);
        self.slides.ink.picks.picked.clear();
        self.clear_selection();
        true
    }

    /// Says to the window's ink editor which eraser, if any, the normal view's tool is.
    fn set_erasing(&mut self, tool: Tool) {
        self.slides.ink.erasing = matches!(tool, Tool::PartEraser | Tool::SegmentEraser);
        self.slides.ink.segment = tool == Tool::SegmentEraser;
    }

    /// Drops the element and the words selected on the slide: a tool on takes the press.
    fn clear_selection(&mut self) {
        self.slides.deck_view.canvas.edit.selected.clear();
        self.slides.deck_view.canvas.edit.editing = None;
    }

    /// Runs the drawing command `command` over the normal view's tools; whether it ran.
    pub(crate) fn run_draw_tool(&mut self, command: Command) -> bool {
        match command {
            Command::Product(ViewerCommand::ClearInk) => return self.clear_slide_ink(),
            Command::Product(ViewerCommand::PartEraser)
            | Command::Product(ViewerCommand::SegmentEraser)
            | Command::Product(ViewerCommand::PenOff) => {}
            _ => self.draw_start(),
        }
        let ran = match command {
            Command::Product(ViewerCommand::PartEraser)
            | Command::Product(ViewerCommand::SegmentEraser) => {
                self.draw_start();
                let tool = match command {
                    Command::Product(ViewerCommand::PartEraser) => Tool::PartEraser,
                    _ => Tool::SegmentEraser,
                };
                self.slides.drawing.ink.tools.choose(tool, false);
                true
            }
            _ => self.run_show_tool(command),
        };
        let tool = self.slides.drawing.ink.tools.tool;
        self.set_erasing(tool);
        if !matches!(tool, Tool::Arrow) {
            self.slides.drawing.last = tool;
            self.slides.ink.picks.picked.clear();
            // A tool on takes the press from the element and the words under it.
            self.clear_selection();
        }
        ran
    }

    /// 「슬라이드의 모든 잉크 지우기」 in the normal view: every stroke the presentation holds on
    /// the slide shown, in one edit.
    fn clear_slide_ink(&mut self) -> bool {
        let (Some(deck), Some(index)) = (self.deck_arc(), self.ink_slide()) else {
            return false;
        };
        self.slides.ink.picks.picked.clear();
        // Strokes that go to the host are the ones the viewer holds for it.
        if self.slides.ink_target == InkTarget::Host
            && let Some(key) = self.shown_key()
        {
            self.slides.drawing.ink.tools.ink.clear(&key);
            self.slides.drawing.sent.remove(&key);
            return true;
        }
        self.slides.ink.change_parts(&deck, index, |parts| {
            for (_, traces) in parts.iter_mut() {
                traces.clear();
            }
            Vec::new()
        })
    }

    /// Draws the normal view's tools over the slide at `slide` within `space` (screen points)
    /// and reads the pointer: the show's ink layer ([`Viewer::ink_over`]), then the strokes it
    /// finished go to the editor.
    pub(crate) fn draw_over(&mut self, ui: &mut Ui, space: Rect, slide: Rect) {
        let Some(key) = self.shown_key() else {
            return;
        };
        self.slides.drawing.ink.tools.follow(self.ink_slide());
        // The ink the slide holds, read once per build, which the screen reader's name counts.
        if let (Some(deck), Some(index)) = (self.deck_arc(), self.ink_slide()) {
            self.slides.ink.parts(&deck, index);
        }
        // The place over the slide is the tool's only while the touch that presses it may
        // draw: a finger when 「터치로 그리기」 is on, a pen always (a touch that gives its
        // pressure is a pen's).
        let (touching, force) = ui.input(|i| {
            let force = i.events.iter().rev().find_map(|e| match e {
                Event::Touch { force, .. } => *force,
                _ => None,
            });
            (i.any_touches(), force)
        });
        if !touching {
            self.slides.drawing.pen_touch = false;
        } else if force.is_some_and(|f| f > 0.0) {
            self.slides.drawing.pen_touch = true;
        }
        // A pen the page reported draws whatever the finger's setting says.
        if self.slides.pen_pressure.is_some() {
            self.slides.drawing.pen_touch = true;
        }
        let allowed = !touching || self.slides.settings.touch_draw || self.slides.drawing.pen_touch;
        // Two fingers on the slide are the zoom's and the move's: the stroke they interrupt
        // is dropped, never saved.
        if ui.input(|i| i.multi_touch().is_some()) {
            self.slides.drawing.ink.tools.ink.cancel();
        }
        let panning = ui.input(|i| i.key_down(Key::Space));
        if panning {
            self.slides.drawing.ink.tools.ink.cancel();
            let response = ui.interact(
                space,
                egui::Id::unique("slideglance-draw-pan"),
                Sense::drag(),
            );
            if response.dragged() {
                self.slides.deck_view.canvas.pan -= response.drag_delta();
            }
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
            return;
        }
        if allowed {
            let ctx = ui.ctx().clone();
            self.with_show(Some(&ctx), |cx| cx.ink_over(ui, space, space, slide));
        } else {
            self.slides.drawing.ink.tools.ink.cancel();
        }
        self.crosshair(ui.ctx(), space);
        self.hand_over_strokes(&key, slide.height());
    }

    /// The strokes drawn on the slide at `slide` and not yet written, over the slide while no
    /// drawing tool draws them.
    pub(crate) fn draw_pending(&mut self, ui: &mut Ui, space: Rect, slide: Rect) {
        let Some(key) = self.shown_key() else {
            return;
        };
        let strokes = self.slides.drawing.ink.tools.ink.strokes(&key);
        if !strokes.is_empty() {
            ui.add(InkLayer::new(slide, strokes).clip(space));
        }
    }

    /// The pointer over the slide area is a crosshair while the pen or the highlighter is on.
    fn crosshair(&self, ctx: &Context, space: Rect) {
        let drawing = matches!(
            self.slides.drawing.ink.tools.tool,
            Tool::Pen | Tool::Highlighter | Tool::Select
        );
        let over_slide = ctx
            .input(|i| i.pointer.hover_pos())
            .filter(|p| space.contains(*p))
            .is_some_and(|p| {
                ctx.layer_id_at(p)
                    .is_none_or(|layer| layer.order == Order::Background)
            });
        if drawing && over_slide {
            ctx.set_cursor_icon(CursorIcon::Crosshair);
        }
    }

    /// Hands the strokes of the slide `key` finished since the last frame to the editor, one
    /// edit for the gesture; they stay in the tools as pending ink until the session answers.
    fn hand_over_strokes(&mut self, key: &str, _height: f32) {
        let (Some(deck), Some(index)) = (self.deck_arc(), self.ink_slide()) else {
            return;
        };
        // A list at its bound pushes its oldest stroke out for a new one: that stroke was handed
        // over already (or is handed over below), so the count of those handed goes down with it.
        let dropped = self.slides.drawing.ink.tools.ink.take_dropped(key);
        if dropped > 0
            && let Some(sent) = self.slides.drawing.sent.get_mut(key)
        {
            *sent = sent.saturating_sub(dropped);
        }
        let have = self.slides.drawing.ink.tools.ink.strokes(key).len();
        let sent = self
            .slides
            .drawing
            .sent
            .get(key)
            .copied()
            .unwrap_or(0)
            .min(have);
        if have == sent {
            return;
        }
        self.slides.drawing.sent.insert(key.to_owned(), have);
        // Strokes that go to the host stay where they were drawn, with their history: the
        // presentation is not asked to write them.
        if self.slides.ink_target == InkTarget::Host {
            return;
        }
        let strokes: Vec<_> = self.slides.drawing.ink.tools.ink.strokes(key)[sent..].to_vec();
        self.slides.drawing.ink.tools.ink.forget_history();
        let parts = kept_parts(&strokes, slide_height_emu(&deck), rgb_of);
        let count = strokes.len();
        // A slide that holds the most strokes it may takes none of these: they leave the screen
        // and the bar says why.
        let traces_made: usize = parts.iter().map(Vec::len).sum();
        if !self.slides.ink.has_room(&deck, index, traces_made) {
            self.slides.ink.draw(index, key, true, Vec::new(), count);
            self.ink_full();
            return;
        }
        for (i, traces) in parts.into_iter().enumerate() {
            let pen = traces
                .first()
                .is_some_and(|t| t.brush.raster_op != InkRasterOp::MaskPen);
            self.slides
                .ink
                .draw(index, key, pen, traces, if i == 0 { count } else { 0 });
        }
    }

    /// Lets go of the pending strokes whose edits the session answered or the editor dropped,
    /// and turns the tool off when the session refused strokes (the bar tells why).
    pub(crate) fn release_drawn(&mut self) {
        let (released, refused) = self.slides.ink.take_released();
        for (key, n) in released {
            self.slides.drawing.ink.tools.ink.release(&key, n);
            if let Some(sent) = self.slides.drawing.sent.get_mut(&key) {
                *sent = sent.saturating_sub(n);
            }
        }
        if refused {
            self.draw_tool_off();
        }
    }

    /// Asks the session for the strokes drawn once it can take them, and what the editor
    /// released goes off the screen.
    pub(crate) fn pump_drawn(&mut self) {
        if let Some(deck) = self.deck_arc() {
            self.slides.ink.resolve_drawn(&deck);
        }
        self.release_drawn();
    }

    /// Reads Escape in the normal view: with a drawing tool on it turns the tool off and the
    /// key is taken; answers the indices of the events taken.
    pub(crate) fn draw_keys(&mut self, events: &[Event]) -> Vec<usize> {
        let mut taken = Vec::new();
        if self.slides.view != View::Normal || self.slides.drawing.ink.tools.tool == Tool::Arrow {
            return taken;
        }
        for (i, event) in events.iter().enumerate() {
            if let Event::Key {
                key: Key::Escape,
                pressed: true,
                modifiers,
                ..
            } = event
                && *modifiers == Modifiers::NONE
            {
                self.draw_tool_off();
                taken.push(i);
                break;
            }
        }
        taken
    }
}

#[cfg(test)]
mod tests {
    use egui::pos2;

    use super::*;
    use crate::ink_edit::SLIDE_STROKES;
    use crate::keys::VIEWER_INK_FULL;
    use slideglance_panels::show::strokes::{InkColor, Nib, Width};
    use typecore_app::refusal::RefusalCore;
    use typecore_l10n::Message;
    use typecore_look::widgets::MessageKind;

    /// A stroke of the pen drawn at `at`, the way a drag over the slide makes one.
    fn draw_stroke(v: &mut Viewer, key: &str, at: f32) {
        let tools = &mut v.slides.drawing.ink.tools.ink;
        tools.start_pressed(
            key,
            (Nib::Pen, InkColor::Menu(0), Width::Medium),
            pos2(at, 10.0),
            None,
            0.0,
        );
        tools.extend_pressed(pos2(at + 40.0, 30.0), None, 10.0, false);
        tools.end(20.0);
    }

    #[test]
    fn strokes_past_the_most_a_slide_holds_are_refused_and_the_bar_says_so_k_times() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../slideglance-canvas/tests/deck");
        let files = slideglance_doc::read_folder(&folder).unwrap();
        let bytes = slideglance_doc::export_pptx(&files, slideglance_doc::ENTRY, None).unwrap();
        let mut v = Viewer::default();
        assert!(v.open_bytes("deck.pptx", bytes, None));
        let key = v.shown_key().expect("a slide shown");
        let index = v.ink_slide().expect("a slide to draw on");
        let deck = v.deck_arc().expect("a deck");
        // The slide holds all it may: the strokes drawn and waiting for the session count.
        for i in 0..SLIDE_STROKES {
            draw_stroke(&mut v, &key, i as f32);
            v.hand_over_strokes(&key, 0.0);
            assert_eq!(v.slides.ink_bar, None, "stroke {i} fits");
        }
        assert_eq!(v.slides.ink.strokes_on(&deck, index), SLIDE_STROKES);
        // The screen's pending strokes stand at their own bound too, the session having answered
        // none: a stroke past it pushes the oldest out and is still handed over, and refused.
        // A paste past it is refused the same way: nothing is added and the bar says so.
        draw_stroke(&mut v, &key, 9000.0);
        let copied = kept_parts(
            &v.slides.drawing.ink.tools.ink.strokes(&key)[..1],
            slide_height_emu(&deck),
            rgb_of,
        );
        v.slides.ink.clipboard = copied.into_iter().flatten().collect();
        assert!(!v.slides.ink.clipboard.is_empty());
        v.slides.ink_bar = None;
        assert!(!v.paste_ink());
        assert_eq!(
            v.slides.ink_bar,
            Some((MessageKind::Info, Message::from(VIEWER_INK_FULL)))
        );
        assert_eq!(v.slides.ink.strokes_on(&deck, index), SLIDE_STROKES);
        // Every stroke after it is refused: the bar tells so, the slide holds the same strokes
        // and the pending strokes of the refused ones leave the screen.
        const K: usize = 25;
        for k in 0..K {
            v.slides.ink_bar = None;
            draw_stroke(&mut v, &key, 5000.0 + k as f32);
            v.hand_over_strokes(&key, 0.0);
            assert_eq!(
                v.slides.ink_bar,
                Some((MessageKind::Info, Message::from(VIEWER_INK_FULL))),
                "refusal {k}"
            );
            assert_eq!(
                v.slides.ink.strokes_on(&deck, index),
                SLIDE_STROKES,
                "refusal {k}"
            );
            // The answer of a stroke taken before leaves the notice where it is.
            v.ink_answered(Ok(slideglance_session::InkSaved {
                saved: typecore_session::Saved::File,
                added: Vec::new(),
                ticket: 0,
            }));
            assert_eq!(
                v.slides.ink_bar,
                Some((MessageKind::Info, Message::from(VIEWER_INK_FULL))),
                "refusal {k}: kept through an answer"
            );
            v.release_drawn();
            assert!(
                v.slides.drawing.ink.tools.ink.strokes(&key).len() <= SLIDE_STROKES,
                "refusal {k}: the refused strokes are let go"
            );
        }
    }

    #[test]
    fn only_the_tools_that_draw_along_the_path_ask_for_every_pointer_event() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../slideglance-canvas/tests/deck");
        let files = slideglance_doc::read_folder(&folder).unwrap();
        let bytes = slideglance_doc::export_pptx(&files, slideglance_doc::ENTRY, None).unwrap();
        let mut v = Viewer::default();
        assert!(v.open_bytes("deck.pptx", bytes, None));
        for (tool, path) in [
            (Tool::Arrow, false),
            (Tool::Pen, true),
            (Tool::Highlighter, true),
            (Tool::Eraser, true),
            (Tool::PartEraser, true),
            (Tool::SegmentEraser, true),
            (Tool::Select, true),
            (Tool::Laser, false),
            (Tool::Zoom, false),
        ] {
            v.slides.drawing.ink.tools.tool = tool;
            assert_eq!(v.follows_pointer_path(), path, "{tool:?}");
        }
    }
}
