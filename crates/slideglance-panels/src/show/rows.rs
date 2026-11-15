//! What the app hands the show of its commands (viewer.md 「공용 패널」 패널과 답): the show
//! places its buttons and menus itself, as PowerPoint's show does, and each place is a slot
//! ([`ShowSlot`]); the app fills the slots it offers from its command table ([`ShowRows`]): the
//! command's identifier `R`, its name, icon and keys, and whether it runs now. A press answers the
//! identifier ([`super::ShowAnswer::Run`]), which the app runs through its command table; a slot
//! the app leaves empty is not drawn.
//!
//! Live editing: the rows are values of one frame and read nothing of the deck.

use std::collections::BTreeMap;

use slideglance_l10n::ScreenText;
use slideglance_look::Icon;

/// A place in the show's bars and menus where a command's button or row stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ShowSlot {
    // The steps and the end.
    Next,
    Previous,
    EndShow,
    /// The touch reading view's 「기본」, which ends the show.
    Normal,
    GoToNumber,
    // The show tools.
    Pen,
    Pencil,
    PenOff,
    Highlighter,
    Eraser,
    PartEraser,
    SegmentEraser,
    InkSelect,
    StraightLine,
    Ruler,
    ShapeRecognition,
    ClearInk,
    Laser,
    SlideZoom,
    AllSlides,
    BlackScreen,
    WhiteScreen,
    MoreOptions,
    ToolsBar,
    InkBar,
    /// The normal view's view tools bar.
    ViewBar,
    InkReplay,
    UndoInk,
    RedoInk,
    DeleteInk,
    CopyInk,
    PasteInk,
    // The presenter view.
    HidePresenter,
    ShowPresenter,
    SwapDisplays,
    UseSlideShow,
    PauseTimer,
    ResumeTimer,
    RestartTimer,
    NotesLarger,
    NotesSmaller,
    // The normal view's view tools bar, which the drawing tools share with the show.
    PreviousSlide,
    NextSlide,
    ZoomIn,
    ZoomOut,
    ZoomFit,
    FromCurrent,
}

/// One command as the app offers it in a slot.
#[derive(Clone, Debug, PartialEq)]
pub struct ShowRow<R> {
    /// The app's identifier of the command, answered when it is pressed.
    pub id: R,
    /// Its name.
    pub label: ScreenText,
    /// Its icon, for a button.
    pub icon: Option<Icon>,
    /// Its keys in the notation of the platform, for a menu row's right side and a button's
    /// tip.
    pub keys: Option<ScreenText>,
    /// Whether it runs now.
    pub enabled: bool,
    /// Whether it is on, for a row that carries a check mark.
    pub checked: bool,
}

/// The commands the app offers the show this frame.
#[derive(Clone, Debug)]
pub struct ShowRows<R> {
    slots: BTreeMap<ShowSlot, ShowRow<R>>,
    /// The presenter view's top tools, left to right.
    pub presenter_top: Vec<ShowRow<R>>,
    /// The command a press on the slide runs (「다음」 in the shows).
    pub press: Option<R>,
    /// Whether a press on a trigger shape runs the shape's trigger sequence (「트리거 재생」).
    pub shape_press: bool,
    /// The commands the touch gestures run in the view shown, where they run.
    pub gestures: Vec<(Gesture, R)>,
}

/// A touch gesture the app's command table answers (viewer.md 「터치 제스처」). Presses on
/// buttons, rows and previews are their widgets' own and are not listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Gesture {
    SwipeLeft,
    SwipeRight,
    SwipeUp,
    SwipeDown,
    /// Two quick presses on the same place.
    DoublePress,
    /// Two fingers drawn together.
    Pinch,
    /// Two fingers spread apart.
    Spread,
    /// One finger held still.
    LongPress,
}

impl<R> Default for ShowRows<R> {
    fn default() -> Self {
        ShowRows {
            slots: BTreeMap::new(),
            presenter_top: Vec::new(),
            press: None,
            shape_press: false,
            gestures: Vec::new(),
        }
    }
}

impl<R: Copy> ShowRows<R> {
    /// Offers `row` in `slot`.
    pub fn set(&mut self, slot: ShowSlot, row: ShowRow<R>) {
        self.slots.insert(slot, row);
    }

    /// The row in `slot`, if the app offers one.
    #[must_use]
    pub fn get(&self, slot: ShowSlot) -> Option<&ShowRow<R>> {
        self.slots.get(&slot)
    }

    /// Whether the command in `slot` runs now; a slot the app leaves empty does not.
    #[must_use]
    pub fn enabled(&self, slot: ShowSlot) -> bool {
        self.slots.get(&slot).is_some_and(|r| r.enabled)
    }

    /// The identifier of the command in `slot`.
    #[must_use]
    pub fn id(&self, slot: ShowSlot) -> Option<R> {
        self.slots.get(&slot).map(|r| r.id)
    }

    /// The command `gesture` runs, where it runs.
    #[must_use]
    pub fn gesture(&self, gesture: Gesture) -> Option<R> {
        self.gestures
            .iter()
            .find(|(g, _)| *g == gesture)
            .map(|(_, r)| *r)
    }
}
