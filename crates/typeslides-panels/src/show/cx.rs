//! What an app hands the show for one call ([`ShowCx`]): the values it draws from and the state
//! it moves, borrowed from the app for the length of the call.

use std::sync::Arc;

use egui::{Pos2, Rect};
use serde::{Deserialize, Serialize};
use typecore_canvas::AheadLimits;
use typecore_l10n::{Localizer, ScreenText};
use typecore_look::Look;
use typecore_look::form::Form;
use typecore_look::gesture::Swipe;
use typecore_look::widgets::MenuKind;
use typeslides_canvas::CanvasState;
use typeslides_model::deck::Deck;
use typeslides_render::PlacedInk;

use super::answers::{ShowAnswer, ShowHost};
use super::bars::BarDrag;
use super::ink::path::PointerPath;
use super::ink::select::Dragging;
use super::media_frame::MediaHost;
use super::prefs::{
    DrawBars, EraserSize, InkColour, LaserColour, PenWidth, ShowBars, ShowDisplay, ToolsBar,
};
use super::presenter::WindowScreen;
use super::replay::Replay;
use super::rows::{Gesture, ShowRows, ShowSlot};
use super::state::{ShowState, View};
use super::strokes::ShowInk;
use crate::SlidesShownOf;
use typecore_panels::shown::Shown;

/// The show's settings (설정 › 슬라이드 쇼, and what the show's bars and menus keep): the app
/// hands its values and keeps what the show changed. Written in an app's settings document, a
/// field it does not hold is the value a show starts with before anyone chose.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShowPrefs {
    /// 「숨긴 슬라이드 표시」: the show plays the hidden slides.
    pub show_hidden: bool,
    /// 「쇼를 띄울 디스플레이」.
    pub show_display: ShowDisplay,
    /// 「발표자 보기 사용」.
    pub presenter_view: bool,
    /// 「검은 화면으로 끝내기」.
    pub end_black: bool,
    /// 「쇼 도구 표시」.
    pub show_tools: ToolsBar,
    /// 「레이저 포인터 색」.
    pub laser_colour: LaserColour,
    /// 「펜 색」, the last colour picked.
    pub pen_colour: InkColour,
    /// The highlighter's colour last picked; `None` for its own yellow.
    pub highlighter_colour: Option<InkColour>,
    /// The width last picked.
    pub pen_width: PenWidth,
    /// The part eraser's size.
    pub eraser_size: EraserSize,
    /// Where the show's two toolbars stand.
    pub show_bars: ShowBars,
    /// Where the normal view's two toolbars stand.
    pub draw_bars: DrawBars,
    /// 「터치로 그리기」.
    pub touch_draw: bool,
    /// 「쇼를 시작하면 타이머 시작」.
    pub timer_starts: bool,
    /// Whether a screen reader is read the slide's words as the show steps.
    pub announce: bool,
}

impl Default for ShowPrefs {
    /// The settings a show starts with before anyone chose (설정 › 슬라이드 쇼's defaults).
    fn default() -> Self {
        ShowPrefs {
            show_hidden: false,
            show_display: ShowDisplay::Auto,
            presenter_view: true,
            end_black: true,
            show_tools: ToolsBar::OnMove,
            laser_colour: LaserColour::Red,
            pen_colour: InkColour::Red,
            highlighter_colour: None,
            pen_width: PenWidth::Medium,
            eraser_size: EraserSize::Medium,
            show_bars: ShowBars::default(),
            draw_bars: DrawBars::default(),
            touch_draw: true,
            timer_starts: true,
            announce: true,
        }
    }
}

impl ShowPrefs {
    /// Holds the values read from a document to what the show can draw: a toolbar's place along
    /// its edge.
    pub fn bound(&mut self) {
        self.show_bars.bound();
        self.draw_bars.bound();
    }
}

/// What the app knows of the window and the device for one call.
#[derive(Clone, Debug)]
pub struct ShowOptions {
    /// Whether the main input is touch.
    pub touch: bool,
    /// Whether the steps are drawn at their end and the transitions left out.
    pub reduced_motion: bool,
    /// Whether the app draws the show alone for an embedding host, which hides its own bars.
    pub frameless: bool,
    /// Whether the pointer stays while it rests (an embedding host's choice).
    pub keep_pointer: bool,
    /// Whether the strokes a show drew may be kept in the presentation when it ends, so the
    /// show asks ([`super::ShowAnswer::KeepInk`]); an embedding host that takes the strokes
    /// itself keeps none.
    pub keeps_ink: bool,
    /// How much a still frame draws ahead.
    pub ahead: AheadLimits,
    /// The title bar the reading view and the presenter view draw in a window, when the app
    /// draws its title bar: the room the system's window buttons take and the titles.
    pub title_bar: Option<TitleBarSpec>,
    /// Where the app put its window.
    pub window: WindowScreen,
    /// Whether the menus over the slide are drawn dark (a show) or light (the normal view).
    pub menu: MenuKind,
}

/// The reading view's and the presenter view's title bar.
#[derive(Clone, Debug)]
pub struct TitleBarSpec {
    /// The room the system's window buttons take at its left.
    pub window_buttons: f32,
    /// The reading view's title.
    pub reading: ScreenText,
    /// The presenter view's title.
    pub presenter: ScreenText,
}

/// The normal view's drawing tools, which share the show's ink tools, its bars and its reading
/// of the pointer: the tools, where the slide stood when they last drew, and a grip dragged.
#[derive(Clone, Debug, Default)]
pub struct NormalInk {
    pub tools: ShowInk,
    /// The place of the whole slide over which the last frame drew the normal view's ink, in
    /// screen points; where the ruler's wheel is read.
    pub place: Option<Rect>,
    /// The grip of a normal view bar being dragged, and where its bar would stand.
    pub drag: Option<BarDrag>,
}

/// A stroke picked by the ink select tool: one of the show's strokes, or one of a presentation's
/// content part. The strokes picked together stand on one slide.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Picked {
    Show {
        key: String,
        index: usize,
    },
    Deck {
        slide: usize,
        asset: String,
        trace: usize,
    },
}

/// What the ink select tool holds: the strokes picked, the show's and the presentation's, and a
/// drag moving, sizing or lassoing them. The app keeps it beside its own ink editing.
#[derive(Clone, Debug, Default)]
pub struct InkPicks {
    /// The strokes picked, on one slide.
    pub picked: Vec<Picked>,
    /// A drag moving, sizing or lassoing ink, under way.
    pub dragging: Option<Dragging>,
}

/// The app's hold of the presentation's saved ink, which the show's erasers and ink select
/// reach: the strokes placed on a slide and the eraser's path. The edits themselves are
/// answered ([`ShowAnswer::SavedInk`]).
pub trait SavedInk {
    /// Whether strokes were copied to paste.
    fn has_clip(&self) -> bool;

    /// Whether the slide last placed holds saved strokes.
    fn holds_ink(&self) -> bool;

    /// The saved parts of the slide `slide` of `deck`, placed.
    fn parts(&mut self, deck: &Arc<Deck>, slide: usize) -> &[PlacedInk];

    /// The saved stroke at `at` (slide pixels) of the slide `slide`, within `reach`.
    fn stroke_at(&mut self, deck: &Arc<Deck>, slide: usize, at: Pos2, reach: f32)
    -> Option<Picked>;

    /// The box of the saved strokes among `picked`, in slide pixels.
    fn picked_box(&mut self, deck: &Arc<Deck>, picked: &[Picked]) -> Option<Rect>;

    /// Notes the saved strokes the eraser at `at` (slide pixels) reaching `reach` touches on the
    /// slide `slide`.
    fn erase_pick(&mut self, deck: &Arc<Deck>, slide: usize, at: Pos2, reach: f32);

    /// The strokes the eraser's drag touched, taken.
    fn take_erase_picks(&mut self) -> Vec<(String, usize)>;

    /// Takes the part or segment eraser's path on to `at` (slide pixels).
    fn erase_along(&mut self, at: Pos2);

    /// The part or segment eraser's path, taken.
    fn take_erase_path(&mut self) -> Vec<Pos2>;
}

/// The values and the state one call of the show works with, borrowed from the app.
pub struct ShowCx<'a, R> {
    /// The build shown.
    pub shown: Option<&'a Shown>,
    /// The app's view: the show's own while one runs.
    pub view: &'a mut View,
    /// The show in progress ([`crate::DeckView::show`]).
    pub show: &'a mut Option<ShowState>,
    /// The window's canvas state ([`crate::DeckView::canvas`]).
    pub canvas: &'a mut CanvasState,
    /// The slide shown ([`crate::DeckView::slide`]).
    pub slide: &'a mut usize,
    /// The look the show draws in.
    pub look: &'a Look,
    /// The UI language's text.
    pub l10n: &'a Localizer,
    /// The window's form.
    pub form: Form,
    /// The show's settings, which the show's bars and menus change.
    pub prefs: &'a mut ShowPrefs,
    /// What the app knows of the window and the device.
    pub opts: &'a ShowOptions,
    /// The app's commands for the show's buttons and menus.
    pub rows: &'a ShowRows<R>,
    /// The normal view's drawing tools, when the app has them.
    pub normal: Option<&'a mut NormalInk>,
    /// The strokes the ink select tool picked and its drag.
    pub picks: &'a mut InkPicks,
    /// The app's hold of the presentation's saved ink, when the show's tools reach it.
    pub saved: Option<&'a mut dyn SavedInk>,
    /// The press a drawing tool owns.
    pub pointer: &'a mut PointerPath,
    /// The pressure of the pen touching the page, where the page tells it.
    pub pen_pressure: Option<f32>,
    /// The replay of a slide's ink under way.
    pub replay: &'a mut Option<Replay>,
    /// What plays the show's media.
    pub media: Option<&'a dyn MediaHost>,
    /// What the show asks of the app while it draws.
    pub host: &'a mut dyn ShowHost,
    /// What the show leaves to the app, in order.
    pub answers: Vec<ShowAnswer<R>>,
}

impl<R: Copy + PartialEq> ShowCx<'_, R> {
    /// The deck of the build shown.
    pub(crate) fn deck(&self) -> Option<&Deck> {
        self.shown?.built().map(|b| b.deck.as_ref())
    }

    /// The deck of the build shown, shared.
    pub(crate) fn deck_arc(&self) -> Option<Arc<Deck>> {
        self.shown?.built().map(|b| Arc::clone(&b.deck))
    }

    /// How many slides the deck has.
    pub(crate) fn slide_count(&self) -> usize {
        self.deck().map_or(0, |d| d.slides.len())
    }

    /// The slide the show stands on, or comes into, `None` on its end screen; `None` with no
    /// show.
    #[must_use]
    pub fn showing(&self) -> Option<usize> {
        self.show.as_ref()?.playback.slide()
    }

    /// Answers the command in `slot` pressed, when the app offers it and it runs.
    pub(crate) fn press(&mut self, slot: ShowSlot) {
        if self.rows.enabled(slot)
            && let Some(id) = self.rows.id(slot)
        {
            self.answers.push(ShowAnswer::Run(id));
        }
    }

    /// Answers the command the app's gesture table gives `gesture`, where it runs; whether one
    /// did.
    pub(crate) fn gesture(&mut self, gesture: Gesture) -> bool {
        match self.rows.gesture(gesture) {
            Some(id) => {
                self.answers.push(ShowAnswer::Run(id));
                true
            }
            None => false,
        }
    }

    /// A swipe as its gesture.
    pub(crate) fn swiped(&mut self, swipe: Swipe) -> bool {
        let gesture = match swipe {
            Swipe::Left => Gesture::SwipeLeft,
            Swipe::Right => Gesture::SwipeRight,
            Swipe::Up => Gesture::SwipeUp,
            Swipe::Down => Gesture::SwipeDown,
        };
        self.gesture(gesture)
    }

    /// Changes the show's settings with `change`.
    pub(crate) fn change_prefs(&mut self, change: impl FnOnce(&mut ShowPrefs)) {
        change(self.prefs);
    }

    /// The window's form.
    pub(crate) fn form(&self) -> Form {
        self.form
    }

    /// The look of the menus over the slide.
    pub(crate) fn menu_kind(&self) -> MenuKind {
        match *self.view == View::Normal {
            true => MenuKind::Light,
            false => MenuKind::Dark,
        }
    }

    /// The ink tools of the window: the show's while a show runs, the normal view's otherwise.
    #[must_use]
    pub fn tools(&self) -> Option<&ShowInk> {
        match (self.show.as_ref(), *self.view) {
            (Some(show), _) => Some(&show.ink),
            (None, View::Normal) => self.normal.as_deref().map(|n| &n.tools),
            (None, _) => None,
        }
    }

    /// The ink tools of the window, to change.
    pub fn tools_mut(&mut self) -> Option<&mut ShowInk> {
        match (self.show.as_mut(), *self.view) {
            (Some(show), _) => Some(&mut show.ink),
            (None, View::Normal) => self.normal.as_deref_mut().map(|n| &mut n.tools),
            (None, _) => None,
        }
    }

    /// The deck index of the slide the ink is drawn on: the show's, or the normal view's.
    pub(crate) fn ink_slide(&self) -> Option<usize> {
        self.showing()
            .or_else(|| (*self.view == View::Normal).then_some(*self.slide))
    }
}
