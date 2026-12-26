//! A show in progress ([`ShowState`]) and the views an app shows a presentation in ([`View`]).

use std::collections::BTreeMap;

use egui::{Context, Rect, Vec2, ViewportId, ViewportIdMap};
use typecore_canvas::AheadLimits;
use typecore_draw::{Jump, NodeKey};
use typecore_look::gesture::SwipeReader;
use typecore_look::wheel::WheelPager;
use typeslides_canvas::Playing;
use typeslides_model::deck::Deck;
use typeslides_playback::{MediaState, PlayerId, Position, TriggerAt};

use super::answers::ShowEndCause;
use super::bars::BarDrag;
use super::links::Links;
use super::platform::CaptionTracks;
use super::play::{Drawn, Playback};
use super::presenter::{AUDIENCE, Presenting, WindowScreen};
use super::rows::ShowSlot;
use super::strokes::ShowInk;
use super::tools::ToolsShown;
use crate::tokens::presenter as presenter_tokens;
use typecore_registry::part::PartChanges;

/// How an app shows the presentation, as PowerPoint names its views.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// The slide shown, with the slide list beside it.
    Normal,
    /// Every slide as a picture in a grid.
    Sorter,
    /// The slides one by one, fitted to the window, with a bar to step through them.
    Reading,
    /// The slides one by one on the whole screen.
    Show,
    /// The slide shown, the next one, its notes and the time the show has run.
    Presenter,
}

impl View {
    /// Whether the view steps through the slides as a show does.
    #[must_use]
    pub fn is_show(self) -> bool {
        matches!(self, View::Reading | View::Show | View::Presenter)
    }
}

/// The size in device pixels of the space `rect` a window fits a slide to: the pictures of the slide
/// are drawn for it.
pub(crate) fn device_size(ctx: &Context, rect: Rect) -> Vec2 {
    rect.size() * ctx.pixels_per_point()
}

/// What a window last drew of the show's own slide, the space in device pixels it fitted it to, and
/// the frame of the window it drew it in.
#[derive(Clone, Debug)]
pub(crate) struct LastDrawn {
    pub(crate) drawn: Drawn,
    pub(crate) size: Vec2,
    pub(crate) frame: u64,
}

impl LastDrawn {
    /// Whether the frame before `frame` drew it, or `frame` itself in an earlier pass.
    pub(crate) fn just_drawn(&self, frame: u64) -> bool {
        frame.saturating_sub(self.frame) <= 1
    }

    /// The slide it shows, or the one a transition goes to; `None` for the end screen.
    pub(crate) fn slide(&self) -> Option<usize> {
        match self.drawn {
            Drawn::Step { index, .. } | Drawn::Transition { index, .. } => Some(index),
            Drawn::End => None,
        }
    }

    /// Whether `drawn` is of the same slide at rest or in its steps, or of the change into the same
    /// one.
    pub(crate) fn goes_on_in(&self, drawn: &Drawn) -> bool {
        match (&self.drawn, drawn) {
            (Drawn::Step { index: last, .. }, Drawn::Step { index, .. })
            | (Drawn::Transition { index: last, .. }, Drawn::Transition { index, .. }) => {
                last == index
            }
            (Drawn::End, Drawn::End) => true,
            _ => false,
        }
    }

    /// Whether it is the transition from the slide `from` to `to`.
    pub(crate) fn changes(&self, from: Option<usize>, to: usize) -> bool {
        matches!(self.drawn, Drawn::Transition { index, from: f, .. } if (f, index) == (from, to))
    }

    /// Whether it is a step of the slide `slide`.
    pub(crate) fn stands_on(&self, slide: usize) -> bool {
        matches!(self.drawn, Drawn::Step { index, .. } if index == slide)
    }
}

/// A show in progress.
#[derive(Clone, Debug)]
pub struct ShowState {
    /// Where the show stands and what moves it.
    pub(crate) playback: Playback,
    /// The view to go back to when the show ends.
    pub(crate) from: View,
    /// How long the presenter view's timer has counted as of the show's last frame, in
    /// seconds.
    pub(crate) elapsed: f64,
    /// The presenter view's timer, notes size and screens.
    pub(crate) presenting: Presenting,
    /// The slide the presenter view's strip last scrolled to.
    pub(crate) strip_at: Option<usize>,
    /// Whether the show tools bar shows, and until when.
    pub(crate) tools: ToolsShown,
    /// A toolbar's grip being dragged, and where the bar would stand dropped now.
    pub(crate) bar_drag: Option<BarDrag>,
    /// The finger a swipe is read from.
    pub(crate) swipes: SwipeReader,
    /// The wheel notches that turn the show.
    pub(crate) wheel: WheelPager,
    /// egui's input time since which nothing has moved or been due, in seconds, and the slide
    /// and step the show stood at then; `None` while something moves or is due.
    pub(crate) still_since: Option<(f64, (usize, usize))>,
    /// What each window last drew of the show's own slide, which stays on it while what comes
    /// next waits to be drawn: the presenter view and the show beside it draw the slide in the
    /// same frame, each at its own size.
    pub(crate) last_drawn: ViewportIdMap<LastDrawn>,
    /// The slides each window waited for in turn as the show went on before they were drawn, the
    /// latest last ([`super::ShowCx::ready_or_last`]).
    pub(crate) waited_for: ViewportIdMap<Vec<Drawn>>,
    /// The slide and step whose next press is drawn ahead whole for each window, and the size it
    /// is drawn at there.
    pub(crate) ahead_drawn: ViewportIdMap<((usize, usize), Vec2)>,
    /// What the pointer did on the show's own slide in the frame just drawn: the element it
    /// stands on, and the element it double clicked; `None` before the slide is drawn.
    pub(crate) pointed: Option<(Option<NodeKey>, Option<NodeKey>)>,
    /// The window the pointer was in last: the presenter view and the show beside it draw the
    /// slide in the same frame, and only the one it is in tells where it stands
    /// ([`ShowState::has_pointer`]).
    pub(crate) pointer_window: Option<ViewportId>,
    /// The pen, the laser, the zoom, the blank screens, the grid and the digits typed.
    pub(crate) ink: ShowInk,
    /// Where the slide shown stood fitted to its space in each window's last frame, unzoomed: the
    /// presenter view and the slide show on both displays have slides of different sizes.
    pub(crate) fitted: ViewportIdMap<Rect>,
    /// Where each media and cameo shape of the slide shown stood on the screen in the last
    /// frame, by `p:cNvPr@id`.
    pub(crate) media_rects: BTreeMap<String, Rect>,
    /// The place last handed to the media host for each video playing.
    pub(crate) media_placed: BTreeMap<PlayerId, Option<Rect>>,
    /// The display of the audience the media host was told last, by its place in the list.
    pub(crate) media_display: Option<usize>,
    /// The camera feeds handed to the media host, by slide and cameo shape.
    pub(crate) cameras: BTreeMap<(usize, String), Rect>,
    /// Whether the show draws media controls (`p14:showMediaCtrls`).
    pub(crate) media_controls: bool,
    /// The media whose controls the pointer stood on in the last frame.
    pub(crate) media_bar: Option<PlayerId>,
    /// The caption tracks read, by deck path.
    pub(crate) cues: CaptionTracks,
    /// The links of the slide shown, the pointer over them and the link pressed this frame.
    pub(crate) links: Links,
    /// The move of the show the pointer coming onto a link asked for in the frame just drawn.
    pub(crate) hovered: Option<Jump>,
    /// The shape a press in the show landed on while 「트리거 재생」 runs for it.
    pub(crate) trigger_press: Option<NodeKey>,
    /// Why the show is ending, once its end was asked for: a question about its ink may come
    /// between.
    pub(crate) end_cause: Option<ShowEndCause>,
    /// While a linked show covers this one: the media the cover paused, played again when the
    /// show is taken up ([`super::ShowCx::cover_show`]).
    pub(crate) covered: Option<Vec<PlayerId>>,
}

impl ShowState {
    /// Whether the window `window` tells where the pointer stands, `inside` saying whether it is
    /// on the slide there: the window it is in, or the one it was in last, which it has left.
    pub(crate) fn has_pointer(&mut self, window: ViewportId, inside: bool) -> bool {
        if inside {
            self.pointer_window = Some(window);
        }
        self.pointer_window == Some(window)
    }

    /// The slide the show stands on, or comes into; `None` on its end screen.
    #[must_use]
    pub fn slide(&self) -> Option<usize> {
        self.playback.slide()
    }

    /// The view the show runs in.
    #[must_use]
    pub fn from(&self) -> View {
        self.from
    }

    /// The show's ink tools.
    #[must_use]
    pub fn ink(&self) -> &ShowInk {
        &self.ink
    }

    /// The show's ink tools, to change.
    pub fn ink_mut(&mut self) -> &mut ShowInk {
        &mut self.ink
    }

    /// The presenter view's timer, notes size and screens.
    #[must_use]
    pub fn presenting(&self) -> &Presenting {
        &self.presenting
    }

    /// Where the show stands in the deck's show plan.
    #[must_use]
    pub fn position(&self) -> &Position {
        self.playback.position()
    }

    /// The trigger sequences played on the slide the show stands on, in the order they were
    /// started.
    #[must_use]
    pub fn played_triggers(&self) -> Vec<TriggerAt> {
        self.playback.played_triggers()
    }

    /// How many frames the show asked for because something moved or was due.
    #[must_use]
    pub fn frames_asked(&self) -> u64 {
        self.playback.asked()
    }

    /// Whether the transition the show stands in waits for its slides to be drawn.
    #[must_use]
    pub fn waits(&self) -> bool {
        self.playback.waits()
    }

    /// How many slides' timelines the show holds.
    #[must_use]
    pub fn timelines(&self) -> usize {
        self.playback.held()
    }

    /// The seed the show's `rand` draws for ([`super::ShowStart::seed`]).
    #[must_use]
    pub fn seed(&self) -> u64 {
        self.playback.seed()
    }

    /// How long the show has run, in seconds, as of its last frame.
    #[must_use]
    pub fn elapsed(&self) -> f64 {
        self.elapsed
    }

    /// The media of the show playing or paused, with where each stands.
    #[must_use]
    pub fn media_states(&self) -> Vec<MediaState> {
        self.playback.media_states()
    }

    /// The order the show plays the deck's slides in.
    #[must_use]
    pub fn order(&self) -> &[usize] {
        self.playback.plan().order()
    }

    /// Draws ahead again what the show drew ahead: the slides were dropped or are drawn
    /// differently now.
    pub fn forget_ahead(&mut self) {
        self.ahead_drawn.clear();
    }

    /// Whether what the next press shows is drawn ahead for `window`, `size` large, where the
    /// show stands at the slide and step `here`. With the slide show on both displays
    /// ([`Presenting::on_both`]) neither window is done before the other is: they share the
    /// canvas's budget, and a picture no longer asked for gives way to one that is.
    pub(crate) fn drew_ahead(&self, window: ViewportId, here: (usize, usize), size: Vec2) -> bool {
        let done = |window| {
            self.ahead_drawn
                .get(&window)
                .is_some_and(|(at, _)| *at == here)
        };
        self.ahead_drawn.get(&window) == Some(&(here, size))
            && (!self.presenting.on_both()
                || (done(ViewportId::ROOT) && done(ViewportId::from_hash_of(AUDIENCE))))
    }

    /// How long the show has played, on the show clock, in ms.
    #[must_use]
    pub fn show_ms(&self) -> u64 {
        self.playback.show_ms()
    }

    /// How long the slide shown has been shown, on the show clock, in ms.
    #[must_use]
    pub fn slide_ms(&self) -> u64 {
        self.playback.slide_ms()
    }

    /// How many steps the slide the show stands on has.
    pub fn steps(&mut self, deck: &Deck) -> Option<usize> {
        self.playback.steps(deck)
    }

    /// Whether one of the presenter view's commands runs now in `view`, beyond its view: the
    /// timer's by whether it runs, the notes' size within its bounds, hiding and showing the
    /// presenter view by whether it is hidden, the displays' swap with two of them.
    #[must_use]
    pub fn presenter_need(&self, command: ShowSlot, view: View) -> bool {
        let s = &self.presenting;
        let running = s.timer.is_some_and(|t| t.running());
        match command {
            ShowSlot::PauseTimer => running,
            ShowSlot::ResumeTimer => !running,
            ShowSlot::RestartTimer => true,
            ShowSlot::NotesLarger => s.notes_size < presenter_tokens::NOTES_MOST,
            ShowSlot::NotesSmaller => s.notes_size > presenter_tokens::NOTES_LEAST,
            ShowSlot::HidePresenter => view == View::Presenter && !s.hidden,
            ShowSlot::ShowPresenter => view == View::Show || s.hidden,
            ShowSlot::SwapDisplays => s.screens.is_some(),
            ShowSlot::UseSlideShow => view == View::Presenter,
            _ => false,
        }
    }

    /// Where the window stands for `view`: the slide show on its display (the whole of the
    /// window's own when it has none; the presenter view's while the slide show stands on both),
    /// the presenter view on its display with two, in the window with one unless hidden behind
    /// the slide show.
    #[must_use]
    pub fn window_screen(&self, view: View) -> WindowScreen {
        let s = &self.presenting;
        match (view, s.screens) {
            (View::Show, Some(screens)) if s.on_both() => WindowScreen::On(screens.presenter),
            (View::Show, Some(screens)) => WindowScreen::On(screens.audience),
            (View::Show, None) => WindowScreen::Full,
            (View::Presenter, Some(screens)) => WindowScreen::On(screens.presenter),
            (View::Presenter, None) if s.hidden => WindowScreen::Full,
            _ => WindowScreen::Window,
        }
    }

    /// The shape the press now under way landed on, while 「트리거 재생」 runs for it.
    #[must_use]
    pub fn trigger_press(&self) -> Option<&NodeKey> {
        self.trigger_press.as_ref()
    }

    /// After a build of `deck` that redrew the slides `changes` names, or every slide: the show reads
    /// their timing again and stays on the step it stands on, on its end screen when the slide
    /// is gone; what was drawn ahead is drawn again. The slide the show then stands on.
    pub fn edited(&mut self, deck: &Deck, changes: &PartChanges) -> Option<usize> {
        self.playback.edited(deck, changes);
        self.ahead_drawn.clear();
        self.waited_for.clear();
        self.playback.slide()
    }
}

/// How much a still frame of the show draws ahead unless the app says otherwise
/// ([`super::ShowOptions::ahead`]): one layer of a played slide, laying slides out first.
pub const AHEAD: AheadLimits = AheadLimits {
    layers: 1,
    lay_out: true,
    pixels: None,
};

/// The slide `drawn` shows and how the canvas plays it; `None` for the end screen.
pub(crate) fn playing_of(drawn: &Drawn) -> Option<(usize, Playing<'_>)> {
    match drawn {
        Drawn::Step {
            index,
            timeline,
            at,
        } => Some((*index, Playing::Step { timeline, at })),
        Drawn::Transition {
            index,
            timeline,
            from,
            from_timeline,
            t,
        } => Some((
            *index,
            Playing::Transition {
                from: *from,
                from_timeline,
                timeline,
                t: *t,
            },
        )),
        Drawn::End => None,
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
