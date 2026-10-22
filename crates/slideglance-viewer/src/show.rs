//! A show: the slide show on the whole screen, the reading view in the window and the
//! presenter view, all stepping through the slides the deck does not hide, as PowerPoint's
//! do, to a black end screen after the last.
//!
//! A step goes slide by slide: a slide's animations are not played, and its transition is
//! not drawn. The presenter view's clock counts from the show's first frame by egui's input
//! time, so no clock is read on the drawing path. The keys and the press that step a show are
//! the command table's ([`crate::commands`]).

use std::time::Duration;

use egui::{CursorIcon, Response, Sense, Ui, vec2};
use slideglance_canvas::{Canvas, CanvasError, Zoom};
use slideglance_l10n::{Args, Message};
use slideglance_look::widgets::{
    Edge, Label, Surface, Tone, WindowLayout, rule, scrolled, toolbar_separator,
};
use slideglance_playback::{Input, Position, Route, ShowPlan};
use slideglance_render::notes_text;

use crate::commands::{Command, PRESENTER_TOP};
use crate::components::{EndScreen, Place, PresenterText};
use crate::keys::{
    VIEWER_PRESENTER_NEXT_HEADING, VIEWER_SHOW_AT_END, VIEWER_SHOW_ENDED, VIEWER_SHOW_NOTES,
    VIEWER_SLIDE_FAILED, VIEWER_SLIDE_POSITION,
};
use crate::{View, Viewer, reason, shown_in_show};

/// The share of the presenter view's width its right column takes: the next slide and the
/// notes.
const PRESENTER_COLUMN: f32 = 0.34;

/// A show in progress.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Show {
    /// The slide shown; `None` past the last, on the end screen.
    at: Option<usize>,
    /// The view to go back to when the show ends.
    from: View,
    /// egui's input time at the show's first frame, in seconds.
    started: Option<f64>,
    /// How long the show has run as of its last frame, in seconds.
    elapsed: f64,
    /// The way the show came: a custom show a link started and the slide viewed before.
    route: Route,
}

impl Show {
    /// The slide shown; `None` on the end screen.
    pub(crate) fn at(&self) -> Option<usize> {
        self.at
    }

    /// The way the show came, which a link's move goes through.
    pub(crate) fn route_mut(&mut self) -> &mut Route {
        &mut self.route
    }
}

/// `seconds` as minutes and seconds, `mm:ss`, or `h:mm:ss` from an hour on.
#[must_use]
pub fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    match s / 3600 {
        0 => format!("{:02}:{:02}", s / 60, s % 60),
        h => format!("{h}:{:02}:{:02}", (s / 60) % 60, s % 60),
    }
}

impl Viewer {
    /// Shows the deck in `view`. A show starts on the slide shown, or on the first slide after
    /// it the deck does not hide, and goes back to the view it started from when it ends.
    pub fn set_view(&mut self, view: View) {
        if view == self.view {
            return;
        }
        if self.view.is_show() {
            self.end_show();
        }
        if view.is_show() {
            let at = self.deck().and_then(|deck| {
                let n = deck.slides.len();
                (self.slide..n)
                    .chain(0..self.slide.min(n))
                    .find(|i| shown_in_show(deck, *i))
            });
            self.show = Some(Show {
                at,
                from: self.view,
                started: None,
                elapsed: 0.0,
                route: Route::new(),
            });
            if let Some(i) = at {
                self.slide = i;
            }
        }
        self.view = view;
        self.mark_hits();
    }

    /// Ends the show and goes back to the view it started from, on the slide it showed last.
    pub fn end_show(&mut self) {
        if let Some(show) = self.show.take() {
            self.view = show.from;
            self.mark_hits();
        }
    }

    /// The slide the show stands on, `None` on its end screen; `None` with no show.
    #[must_use]
    pub fn showing(&self) -> Option<usize> {
        self.show.as_ref()?.at
    }

    /// How long the show has run, in seconds, as of its last frame.
    #[must_use]
    pub fn elapsed(&self) -> Option<f64> {
        self.show.as_ref().map(|s| s.elapsed)
    }

    /// The notes of the slide shown, as the presenter view sets them.
    #[must_use]
    pub fn notes(&self) -> Option<String> {
        let deck = self.deck()?;
        let notes = deck.slides.get(self.slide)?.notes.as_ref()?;
        notes_text(&notes.notes)
    }

    /// The next step of the show, or the step back. Forward from the last slide the show
    /// shows its end; forward from its end it ends. Back from its end it shows the last slide
    /// again; back from its first slide it stays there.
    pub fn advance(&mut self, forward: bool) {
        let Some(deck) = self.deck() else {
            return;
        };
        let n = deck.slides.len();
        let Some(show) = &self.show else {
            return;
        };
        if show.route.custom_show().is_some() {
            let plan = ShowPlan::new(deck);
            let at = match show.at {
                Some(slide) => Position::Step {
                    slide,
                    step: 0,
                    t: 0,
                    shown: 0,
                },
                None => Position::End,
            };
            let input = if forward { Input::Click } else { Input::Back };
            if let Some(show) = self.show.as_mut() {
                let to = plan.next_routed(&at, &mut show.route, input);
                let slide = match to {
                    Position::Step { slide, .. } | Position::Transition { slide, .. } => {
                        Some(slide)
                    }
                    Position::End => None,
                };
                self.step_routed(slide);
            }
            return;
        }
        let at = match (show.at, forward) {
            (Some(i), true) => (i + 1..n).find(|j| shown_in_show(deck, *j)),
            (Some(i), false) => (0..i).rev().find(|j| shown_in_show(deck, *j)).or(Some(i)),
            (None, true) => {
                self.end_show();
                return;
            }
            (None, false) => (0..n).rev().find(|j| shown_in_show(deck, *j)),
        };
        self.step_to(at);
    }

    /// Shows the first slide of the show, or the last.
    pub(crate) fn step_to_end(&mut self, last: bool) {
        let Some(deck) = self.deck() else {
            return;
        };
        let n = deck.slides.len();
        let at = match last {
            false => (0..n).find(|j| shown_in_show(deck, *j)),
            true => (0..n).rev().find(|j| shown_in_show(deck, *j)),
        };
        self.step_to(at);
    }

    fn step_to(&mut self, at: Option<usize>) {
        if let Some(show) = &mut self.show {
            if let Some(left) = show.at
                && at != Some(left)
            {
                show.route.left(left);
            }
            show.at = at;
        }
        if let Some(i) = at {
            self.slide = i;
        }
    }

    /// Shows the slide a move through the show's route reached, or its end screen; the route
    /// has recorded the move itself.
    pub(crate) fn step_routed(&mut self, at: Option<usize>) {
        if let Some(show) = &mut self.show {
            show.at = at;
        }
        if let Some(i) = at {
            self.slide = i;
        }
    }

    /// After a build: a show on a slide the deck no longer has goes to its end screen.
    pub(crate) fn keep_show_within(&mut self) {
        let n = self.slide_count();
        if let Some(show) = &mut self.show
            && show.at.is_some_and(|i| i >= n)
        {
            show.at = None;
        }
    }

    /// The view of a show in progress.
    pub(crate) fn show_view(&mut self, ui: &mut Ui) {
        let now = ui.input(|i| i.time);
        if let Some(show) = &mut self.show {
            let started = *show.started.get_or_insert(now);
            show.elapsed = now - started;
        }
        match self.view {
            View::Presenter => self.presenter(ui),
            View::Reading => self.reading(ui),
            View::Show => self.slide_show(ui),
            // Escape ended it this frame; the view it went back to draws from the next.
            View::Normal | View::Sorter => ui.ctx().request_repaint(),
        }
    }

    /// The slide show: the slide fitted to the whole screen on black; a press on it steps on.
    fn slide_show(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let mut pressed = false;
        WindowLayout::new(ui, "show").body(Surface::Show, |ui| {
            pressed = self.show_slide(ui, self.showing());
        });
        if pressed {
            self.slide_pressed(&ctx);
        }
    }

    /// The reading view: the slide fitted to the window, a bar to step through the show; a
    /// press on the slide steps on.
    fn reading(&mut self, ui: &mut Ui) {
        let layout_ctx = ui.ctx().clone();
        let mut layout = WindowLayout::new(ui, "reading");
        let (back, exit) = layout.status_bar(
            |ui| self.step_controls(ui),
            |ui| {
                self.draw_command(ui, Place::Button, Command::EndShow, None, false)
                    .then_some(Command::EndShow)
            },
        );
        let ctx = layout_ctx;
        for command in [back, exit].into_iter().flatten() {
            self.run(&ctx, command);
        }
        let mut pressed = false;
        layout.body(Surface::Show, |ui| {
            pressed = self.show_slide(ui, self.showing());
        });
        if pressed {
            self.slide_pressed(&ctx);
        }
    }

    /// The presenter view: the slide shown, the next one, the notes and the time; a press on
    /// the slide shown steps on.
    fn presenter(&mut self, ui: &mut Ui) {
        ui.ctx().request_repaint_after(Duration::from_secs(1));
        let elapsed = self.elapsed().unwrap_or(0.0);
        let width = ui.available_width() * PRESENTER_COLUMN;
        let next = self.showing().and_then(|i| {
            let deck = self.deck()?;
            (i + 1..deck.slides.len()).find(|j| shown_in_show(deck, *j))
        });
        let notes = match self.showing() {
            Some(_) => self.notes(),
            None => None,
        };
        let ratio = self.slide_ratio();
        let ctx = ui.ctx().clone();
        let mut layout = WindowLayout::new(ui, "presenter");
        // The top tools have a row of their own above the time and the steps (viewer.md 「발표자
        // 보기」), on the dark surface.
        layout.bar(Edge::Top, Surface::Presenter, |ui| {
            for slot in PRESENTER_TOP {
                if let Some((command, label)) = slot.command()
                    && self.draw_command(ui, Place::Toolbar, command, label, true)
                {
                    self.run(ui.ctx(), command);
                }
            }
        });
        layout.bar(Edge::Top, Surface::Presenter, |ui| {
            ui.add(PresenterText::Clock(clock(elapsed)));
            toolbar_separator(ui);
            self.step_buttons(ui);
        });
        layout.pane(Edge::Right, width, Surface::Presenter, |ui| {
            ui.add(PresenterText::Heading(
                self.l10n.text(VIEWER_PRESENTER_NEXT_HEADING),
            ));
            let size = vec2(ui.available_width(), ui.available_width() * ratio);
            ui.allocate_ui(size, |ui| match (self.showing(), next) {
                (Some(_), Some(j)) => self.show_slide(ui, Some(j)),
                _ => self.end_screen(ui),
            });
            rule(ui, Surface::Presenter);
            ui.add(PresenterText::Heading(self.l10n.text(VIEWER_SHOW_NOTES)));
            scrolled(ui, "presenter notes", |ui| {
                ui.add(PresenterText::Notes(notes.unwrap_or_default()));
            });
        });
        let mut pressed = false;
        layout.body(Surface::Presenter, |ui| {
            pressed = self.show_slide(ui, self.showing());
        });
        if pressed {
            self.slide_pressed(&ctx);
        }
    }

    /// The step buttons and where the show stands.
    fn step_buttons(&mut self, ui: &mut Ui) {
        if let Some(command) = self.step_controls(ui) {
            self.run(ui.ctx(), command);
        }
    }

    /// The step buttons and where the show stands, on the dark tools in the presenter view;
    /// the command pressed, 「이전」 or 「다음」.
    fn step_controls(&self, ui: &mut Ui) -> Option<Command> {
        let dark = self.view == View::Presenter;
        let mut pressed = None;
        if self.draw_command(ui, Place::ToolbarIcon, Command::Previous, None, dark) {
            pressed = Some(Command::Previous);
        }
        let n = self.slide_count();
        let position = match self.showing() {
            Some(i) => self.l10n.text_with(
                VIEWER_SLIDE_POSITION,
                &Args::new()
                    .number("number", i as f64 + 1.0)
                    .number("count", n as f64),
            ),
            None => self.l10n.text(VIEWER_SHOW_AT_END),
        };
        let tone = if dark { Tone::Dark } else { Tone::Status };
        ui.add(Label::new(position).tone(tone));
        if self.draw_command(ui, Place::ToolbarIcon, Command::Next, None, dark) {
            pressed = Some(Command::Next);
        }
        pressed
    }

    /// The slide's height over its width, 0.75 when unknown.
    fn slide_ratio(&mut self) -> f32 {
        let (Some(session), Some(Ok(fonts))) = (&self.session, &self.fonts) else {
            return 0.75;
        };
        let Some(built) = session.built() else {
            return 0.75;
        };
        match self
            .canvas
            .cache_mut()
            .size(&built.deck, 0, &fonts.options())
        {
            Ok((w, h)) if w > 0.0 => (h / w) as f32,
            _ => 0.75,
        }
    }

    /// The slide `at` fitted to the space `ui` has, or the end screen, and whether it was
    /// pressed.
    fn show_slide(&mut self, ui: &mut Ui, at: Option<usize>) -> bool {
        let Some(index) = at else {
            return self.end_screen(ui);
        };
        let (Some(session), Some(Ok(fonts))) = (&self.session, &self.fonts) else {
            return false;
        };
        let Some(built) = session.built() else {
            return false;
        };
        let options = fonts.options();
        let out = Canvas::new(&built.deck, index, &options)
            .zoom(Zoom::Fit)
            .show(ui, &mut self.canvas);
        if let Some(e) = &out.error {
            self.message = Some(slide_failed(index, e));
        }
        // A link under the pointer on the slide shown (not the presenter view's next slide): a
        // pointing hand, and a press follows it rather than stepping the show on.
        let pointer = ui
            .ctx()
            .pointer_hover_pos()
            .filter(|p| out.response.rect.contains(*p));
        let link = match (pointer, &out.transform) {
            (Some(p), Some(t)) if at == self.showing() => {
                let (x, y) = t.to_slide(p);
                self.canvas
                    .cache_mut()
                    .drawn(&built.deck, index, &options)
                    .ok()
                    .and_then(|drawn| self.links.at(&drawn, x, y))
            }
            _ => None,
        };
        let response = match link {
            Some(_) => out
                .response
                .clone()
                .on_hover_cursor(CursorIcon::PointingHand),
            None => out.response.clone(),
        };
        let pressed = pressed(ui, &response);
        if pressed && let Some(link) = link {
            self.links.press(link);
        }
        pressed
    }

    /// The end screen, and whether it was pressed.
    fn end_screen(&self, ui: &mut Ui) -> bool {
        let response = ui.add(EndScreen::new(self.l10n.text(VIEWER_SHOW_ENDED)));
        pressed(ui, &response)
    }
}

/// Whether the primary button pressed what `response` covers. The canvas in view mode only
/// hovers, so the press is sensed over its place.
fn pressed(ui: &Ui, response: &Response) -> bool {
    ui.interact(response.rect, response.id.with("press"), Sense::click())
        .clicked()
}

/// What the status line says when the slide `index` could not be drawn.
pub(crate) fn slide_failed(index: usize, error: &CanvasError) -> Message {
    Message::new(
        VIEWER_SLIDE_FAILED,
        Args::new()
            .number("number", index as f64 + 1.0)
            .message("reason", reason::canvas_error(error)),
    )
}

#[cfg(test)]
mod tests {
    use super::clock;

    #[test]
    fn the_clock_reads_minutes_and_seconds_and_hours_from_an_hour_on() {
        assert_eq!(clock(0.0), "00:00");
        assert_eq!(clock(65.9), "01:05");
        assert_eq!(clock(3599.0), "59:59");
        assert_eq!(clock(3600.0 + 62.0), "1:01:02");
        assert_eq!(clock(-3.0), "00:00");
    }
}
