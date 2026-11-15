//! The viewer's commands: one table ([`COMMANDS`]) that every place a command shows or runs
//! from reads (the toolbar [`TOOLBAR`], the status bar [`STATUS_BAR`], the presenter view's
//! top tools [`PRESENTER_TOP`], the keyboard, the shortcuts sheet and, on macOS, the menu bar
//! [`MENU_BAR`]), so a command's name, icon, shortcut and enablement are the same in each. A
//! command runs only through [`crate::Viewer::run`], which does nothing when
//! [`crate::Viewer::enabled`] says no, so no entry point runs a disabled command.
//!
//! A command whose behaviour the viewer does not carry is listed with [`Need::Absent`]: it is
//! drawn disabled wherever it is placed, its shortcut is listed in the sheet, and it never
//! runs.
//!
//! Shortcuts are written once, as egui keys with the logical modifiers ([`Chord::command`] is
//! ⌘ on macOS and Ctrl elsewhere, [`Chord::alt`] is ⌥ or Alt), and drawn in the notation of
//! the platform the window runs on ([`Notation`]): macOS glyphs in the system's order
//! (⌃⌥⇧⌘, then the key), as its menu bar draws them, or `Ctrl+Shift+E` elsewhere.

use egui::{Key, Modifiers};
use slideglance_l10n::{Args, Key as TextKey, Localizer, ScreenText};
use slideglance_look::Icon;

use crate::View;
use crate::keys::{
    VIEWER_COMMAND_ABOUT, VIEWER_COMMAND_ALL_SLIDES, VIEWER_COMMAND_ANIMATIONS,
    VIEWER_COMMAND_ANIMATIONS__STATUS, VIEWER_COMMAND_BLACK_SCREEN, VIEWER_COMMAND_CLEAR_INK,
    VIEWER_COMMAND_CLOSE_WINDOW, VIEWER_COMMAND_CLOSE_WINDOW__MENU, VIEWER_COMMAND_COMMENTS,
    VIEWER_COMMAND_COPY, VIEWER_COMMAND_COPY_INK, VIEWER_COMMAND_COPY_LOCATION,
    VIEWER_COMMAND_COPY_SLIDE_LOCATION, VIEWER_COMMAND_COPY_TEXT, VIEWER_COMMAND_DELETE_INK,
    VIEWER_COMMAND_DRAW, VIEWER_COMMAND_END_SHOW, VIEWER_COMMAND_ERASER, VIEWER_COMMAND_EXPORT_PDF,
    VIEWER_COMMAND_EXPORT_PDF__MENU, VIEWER_COMMAND_EXPORT_PPTX, VIEWER_COMMAND_FIND,
    VIEWER_COMMAND_FIND__MENU, VIEWER_COMMAND_FIRST_SLIDE, VIEWER_COMMAND_FROM_CURRENT,
    VIEWER_COMMAND_FROM_CURRENT__MENU, VIEWER_COMMAND_FROM_START, VIEWER_COMMAND_FROM_START__MENU,
    VIEWER_COMMAND_FROM_START__VIEW, VIEWER_COMMAND_GO_TO_NUMBER, VIEWER_COMMAND_HIDE_PRESENTER,
    VIEWER_COMMAND_HIDE_SLIDE, VIEWER_COMMAND_HIGHLIGHTER, VIEWER_COMMAND_INK_BAR,
    VIEWER_COMMAND_INK_REPLAY, VIEWER_COMMAND_INK_SELECT, VIEWER_COMMAND_LASER,
    VIEWER_COMMAND_LAST_SLIDE, VIEWER_COMMAND_MEDIA_MUTE, VIEWER_COMMAND_MEDIA_NEXT_BOOKMARK,
    VIEWER_COMMAND_MEDIA_PLAY_PAUSE, VIEWER_COMMAND_MEDIA_PREVIOUS_BOOKMARK,
    VIEWER_COMMAND_MEDIA_SEEK_BACK, VIEWER_COMMAND_MEDIA_SEEK_FORWARD, VIEWER_COMMAND_MEDIA_STOP,
    VIEWER_COMMAND_MEDIA_VOLUME_DOWN, VIEWER_COMMAND_MEDIA_VOLUME_UP, VIEWER_COMMAND_MORE_OPTIONS,
    VIEWER_COMMAND_NEW_WINDOW, VIEWER_COMMAND_NEXT, VIEWER_COMMAND_NEXT_RESULT,
    VIEWER_COMMAND_NEXT_SLIDE, VIEWER_COMMAND_NEXT_WINDOW, VIEWER_COMMAND_NORMAL,
    VIEWER_COMMAND_NOTES, VIEWER_COMMAND_NOTES__MENU, VIEWER_COMMAND_NOTES_LARGER,
    VIEWER_COMMAND_NOTES_SMALLER, VIEWER_COMMAND_OPEN, VIEWER_COMMAND_OPEN__MENU,
    VIEWER_COMMAND_OPEN_IN_NEW_WINDOW, VIEWER_COMMAND_OPEN_RECENT, VIEWER_COMMAND_PART_ERASER,
    VIEWER_COMMAND_PASTE_INK, VIEWER_COMMAND_PASTE_LOCATION, VIEWER_COMMAND_PAUSE_TIMER,
    VIEWER_COMMAND_PEN, VIEWER_COMMAND_PEN_OFF, VIEWER_COMMAND_PENCIL, VIEWER_COMMAND_PLAY_TRIGGER,
    VIEWER_COMMAND_PRESENTER, VIEWER_COMMAND_PREVIOUS, VIEWER_COMMAND_PREVIOUS_RESULT,
    VIEWER_COMMAND_PREVIOUS_SLIDE, VIEWER_COMMAND_READING, VIEWER_COMMAND_REDO_INK,
    VIEWER_COMMAND_RESTART_TIMER, VIEWER_COMMAND_RESUME_TIMER, VIEWER_COMMAND_RULER,
    VIEWER_COMMAND_RULER_TURN_LEFT, VIEWER_COMMAND_RULER_TURN_RIGHT, VIEWER_COMMAND_SEGMENT_ERASER,
    VIEWER_COMMAND_SETTINGS, VIEWER_COMMAND_SETTINGS__MENU, VIEWER_COMMAND_SHAPE_RECOGNITION,
    VIEWER_COMMAND_SHORTCUTS, VIEWER_COMMAND_SHORTCUTS__TIPS, VIEWER_COMMAND_SHOW_HIDDEN,
    VIEWER_COMMAND_SHOW_PRESENTER, VIEWER_COMMAND_SLIDE_LIST, VIEWER_COMMAND_SLIDE_ZOOM,
    VIEWER_COMMAND_SORTER, VIEWER_COMMAND_STRAIGHT_LINE, VIEWER_COMMAND_SWAP_DISPLAYS,
    VIEWER_COMMAND_TOOLS_BAR, VIEWER_COMMAND_UNDO_INK, VIEWER_COMMAND_UNHIDE_SLIDE,
    VIEWER_COMMAND_USE_SLIDE_SHOW, VIEWER_COMMAND_VIEW_BAR, VIEWER_COMMAND_WHITE_SCREEN,
    VIEWER_COMMAND_ZOOM_FIT, VIEWER_COMMAND_ZOOM_IN, VIEWER_COMMAND_ZOOM_OUT,
    VIEWER_GROUP_PRESENTATION, VIEWER_GROUP_SHOW, VIEWER_GROUP_VIEW, VIEWER_KEY_ALT,
    VIEWER_KEY_BACKSPACE, VIEWER_KEY_CLICK, VIEWER_KEY_CTRL, VIEWER_KEY_END, VIEWER_KEY_ENTER,
    VIEWER_KEY_ESCAPE, VIEWER_KEY_HOME, VIEWER_KEY_NUMBER, VIEWER_KEY_PAGE_DOWN,
    VIEWER_KEY_PAGE_UP, VIEWER_KEY_RETURN, VIEWER_KEY_SHAPE_CLICK, VIEWER_KEY_SHIFT,
    VIEWER_KEY_SPACE, VIEWER_MENU_APP, VIEWER_MENU_EDIT, VIEWER_MENU_FILE, VIEWER_MENU_HELP,
    VIEWER_MENU_HIDE, VIEWER_MENU_HIDE_OTHERS, VIEWER_MENU_MINIMIZE, VIEWER_MENU_QUIT,
    VIEWER_MENU_SERVICES, VIEWER_MENU_SHOW, VIEWER_MENU_SHOW_ALL, VIEWER_MENU_VIEW,
    VIEWER_MENU_WINDOW, VIEWER_MENU_ZOOM, VIEWER_SHORTCUT,
};
use Command as C;
use Group::{Presentation as P, Show as S, View as V};

/// A command of the viewer. Its place in [`COMMANDS`] is its discriminant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Command {
    Open,
    OpenRecent,
    OpenInNewWindow,
    ExportPdf,
    ExportPptx,
    Find,
    NextResult,
    PreviousResult,
    Settings,
    About,
    Shortcuts,
    CloseWindow,
    NewWindow,
    NextWindow,
    Normal,
    Sorter,
    Reading,
    Notes,
    Comments,
    Animations,
    ZoomIn,
    ZoomOut,
    ZoomFit,
    NextSlide,
    PreviousSlide,
    FirstSlide,
    LastSlide,
    FromStart,
    FromCurrent,
    Presenter,
    Next,
    Previous,
    PlayTrigger,
    MediaPlayPause,
    MediaStop,
    MediaSeekForward,
    MediaSeekBack,
    MediaNextBookmark,
    MediaPreviousBookmark,
    MediaVolumeUp,
    MediaVolumeDown,
    MediaMute,
    GoToNumber,
    AllSlides,
    BlackScreen,
    WhiteScreen,
    Pen,
    PenOff,
    Highlighter,
    Eraser,
    ClearInk,
    Laser,
    SlideZoom,
    MoreOptions,
    HidePresenter,
    ShowPresenter,
    SwapDisplays,
    UseSlideShow,
    PauseTimer,
    ResumeTimer,
    RestartTimer,
    NotesLarger,
    NotesSmaller,
    EndShow,
    Copy,
    CopyText,
    CopyLocation,
    CopySlideLocation,
    PasteLocation,
    HideSlide,
    UnhideSlide,
    ShowHidden,
    SlideList,
    InkSelect,
    PartEraser,
    StraightLine,
    DeleteInk,
    UndoInk,
    RedoInk,
    ShapeRecognition,
    InkBar,
    ToolsBar,
    CopyInk,
    PasteInk,
    Pencil,
    Ruler,
    RulerTurnLeft,
    RulerTurnRight,
    InkReplay,
    Draw,
    ViewBar,
    SegmentEraser,
}

impl Command {
    /// The command's row of [`COMMANDS`].
    #[must_use]
    pub fn spec(self) -> &'static CommandSpec {
        &COMMANDS[self as usize]
    }

    /// The command's stable identifier, which a menu item carries.
    #[must_use]
    pub fn id(self) -> &'static str {
        self.spec().id
    }

    /// The command whose identifier is `id`.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Command> {
        COMMANDS.iter().find(|s| s.id == id).map(|s| s.command)
    }
}

/// The groups the shortcuts sheet lists the commands in, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Presentation,
    View,
    Show,
}

impl Group {
    /// Every group, in the sheet's order.
    pub const ALL: [Group; 3] = [Group::Presentation, Group::View, Group::Show];

    /// The group's name.
    #[must_use]
    pub fn label(self) -> TextKey {
        match self {
            Group::Presentation => VIEWER_GROUP_PRESENTATION,
            Group::View => VIEWER_GROUP_VIEW,
            Group::Show => VIEWER_GROUP_SHOW,
        }
    }
}

/// A key with the modifiers held. `command` is ⌘ on macOS and Ctrl elsewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    pub key: Key,
    pub command: bool,
    pub alt: bool,
    pub shift: bool,
}

impl Chord {
    /// Whether `key` pressed with `modifiers` is this chord. Each modifier is matched exactly,
    /// so ⇧⌘G is not ⌘G, except ⇧ for a key that a layout may type with it (`+`, which is
    /// also its key typed without ⇧, `=`). A Control key held on macOS, where ⌘ is the command
    /// modifier, is a modifier no chord has.
    #[must_use]
    pub fn matches(&self, key: Key, modifiers: Modifiers) -> bool {
        let plus = matches!(self.key, Key::Plus);
        let shift = plus || modifiers.shift == self.shift;
        let control = modifiers.ctrl == (modifiers.command && !modifiers.mac_cmd);
        (key == self.key || (plus && key == Key::Equals))
            && modifiers.command == self.command
            && modifiers.alt == self.alt
            && shift
            && control
    }
}

/// One way to give a command from the keyboard or the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// A key with modifiers.
    Chord(Chord),
    /// A press of the primary pointer button on the slide.
    Click,
    /// A press on a shape of the slide shown that starts one of its trigger sequences, by the
    /// pointer or, from the keyboard, on the shape's button.
    ShapeClick,
    /// A slide number typed, then Return.
    NumberThenReturn,
    /// The platform's copy, ⌘C (Ctrl+C): its own event (`egui::Event::Copy`), which the
    /// browser gives inside its copy event, the one place a page may write the clipboard.
    Copy,
    /// The platform's paste, ⌘V (Ctrl+V): its own event (`egui::Event::Paste`) with the
    /// clipboard's text, which the browser gives inside its paste event, the one place a page
    /// may read the clipboard. Only while no text field has the keyboard: a field pastes into
    /// itself.
    Paste,
}

const fn bare(key: Key) -> Input {
    Input::Chord(Chord {
        key,
        command: false,
        alt: false,
        shift: false,
    })
}

const fn cmd(key: Key) -> Input {
    Input::Chord(Chord {
        key,
        command: true,
        alt: false,
        shift: false,
    })
}

const fn cmd_shift(key: Key) -> Input {
    Input::Chord(Chord {
        key,
        command: true,
        alt: false,
        shift: true,
    })
}

const fn cmd_alt(key: Key) -> Input {
    Input::Chord(Chord {
        key,
        command: true,
        alt: true,
        shift: false,
    })
}

const fn alt(key: Key) -> Input {
    Input::Chord(Chord {
        key,
        command: false,
        alt: true,
        shift: false,
    })
}

const fn alt_shift(key: Key) -> Input {
    Input::Chord(Chord {
        key,
        command: false,
        alt: true,
        shift: true,
    })
}

/// What a command needs of the viewer's state, besides its view, to be enabled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    /// Nothing.
    Nothing,
    /// A built deck with at least one slide.
    Slides,
    /// Hits of a search.
    Hits,
    /// An app that answers 「열기」 ([`crate::Viewer::answer_open`]).
    Opener,
    /// A recent list with at least one entry (the desktop's).
    Recent,
    /// An app that opens windows ([`crate::Viewer::answer_windows`]) and a presentation opened
    /// from a path shown in this one.
    NewWindow,
    /// An app that opens windows and has another window open.
    OtherWindow,
    /// An app that opens windows and a recent list with at least one entry.
    RecentWindow,
    /// An app that gave the about page its version and licenses ([`crate::Viewer::set_about`]).
    About,
    /// A window whose slide list is a drawer (a phone held landscape) and a slide to list.
    Drawer,
    /// A press on a shape of the slide shown that starts one of its trigger sequences.
    Trigger,
    /// One element of the slide shown selected (`slideglance_canvas::Mode::Read`).
    Selection,
    /// A slide the command acts on (the slides picked in the list, else the one shown) that
    /// the show plays.
    ShownSlide,
    /// A slide the command acts on that the show skips.
    HiddenSlide,
    /// A presentation holding at least one comment.
    Comments,
    /// A presentation opened from memory as a PPTX package, which the command writes its changes
    /// into ([`crate::Viewer::holds_package`]).
    Package,
    /// A presenter view in the state the command changes ([`crate::Viewer::enabled`]): a
    /// running timer to pause, a paused one to resume, notes not at their largest or smallest
    /// size, the presenter view shown to hide or hidden to show, two displays to swap.
    Presenter,
    /// Ink on the slide the show stands on.
    Ink,
    /// Media of the slide shown playing or paused.
    Media,
    /// A stroke of ink picked ([`crate::ink_edit::InkEditor::picked`]).
    InkPicked,
    /// An ink edit of this window to undo, and none waiting for the session.
    InkUndo,
    /// An ink edit undone to redo, and none waiting for the session.
    InkRedo,
    /// Strokes on the window's ink clipboard ([`crate::ink_edit::InkEditor::clipboard`]).
    InkClip,
    /// Ink on the slide shown that a replay draws again.
    InkReplay,
    /// The ruler on the slide of the show ([`slideglance_panels::show::strokes::ShowInk::ruler`]).
    Ruler,
    /// A slide to draw ink on, and in the normal view a window that is no phone's.
    Drawable,
    /// A slide to draw ink on and, in the normal view, the ink tools bar open: the drawing
    /// tools' state.
    Draw,
    /// The viewer does not carry the command's behaviour: it is never enabled.
    Absent,
}

/// When a command is enabled: in which views, whether over an information page (the
/// shortcuts sheet) that covers the view, and what else it needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct When {
    pub views: &'static [View],
    pub over_pages: bool,
    pub needs: Need,
}

/// Every view.
const ALL: &[View] = &[
    View::Normal,
    View::Sorter,
    View::Reading,
    View::Show,
    View::Presenter,
];
/// The views drawn in a window, under the menu bar.
const WINDOWED: &[View] = &[View::Normal, View::Sorter, View::Reading];
/// The views with the toolbar.
const BARRED: &[View] = &[View::Normal, View::Sorter];
const NORMAL: &[View] = &[View::Normal];
/// The views that step through a show.
const SHOWS: &[View] = &[View::Reading, View::Show, View::Presenter];
/// The views of a slide show on a screen of its own.
const SHOW: &[View] = &[View::Show, View::Presenter];
const PRESENTER: &[View] = &[View::Presenter];
/// The views that pick and change ink: the normal view and a show on a screen of its own.
/// The views that replay a slide's ink.
const REPLAYS: &[View] = &[View::Normal, View::Show];
const INKED: &[View] = &[View::Normal, View::Show, View::Presenter];
/// The views that have the ink tools bar.
const INK_BARS: &[View] = &[View::Normal, View::Show];

/// The drawing tools: in a show, and in the normal view while the ink tools bar is open.
const fn drawing() -> When {
    When {
        views: INKED,
        over_pages: false,
        needs: Need::Draw,
    }
}

const fn always() -> When {
    When {
        views: ALL,
        over_pages: true,
        needs: Need::Nothing,
    }
}

const fn with_slides(views: &'static [View]) -> When {
    When {
        views,
        over_pages: false,
        needs: Need::Slides,
    }
}

const fn within(views: &'static [View]) -> When {
    When {
        views,
        over_pages: false,
        needs: Need::Nothing,
    }
}

const fn presenting(views: &'static [View]) -> When {
    When {
        views,
        over_pages: false,
        needs: Need::Presenter,
    }
}

/// One row of the command table.
#[derive(Debug)]
pub struct CommandSpec {
    pub command: Command,
    /// The identifier a menu item carries ([`Command::from_id`]).
    pub id: &'static str,
    pub group: Group,
    /// Its name.
    pub label: TextKey,
    /// The Fluent icon it is drawn with.
    pub icon: Option<Icon>,
    /// The inputs that give it, the first the one a menu shows.
    pub inputs: &'static [Input],
    pub when: When,
    /// Whether the web viewer leaves it out: a browser window has no second display, its
    /// window is the browser's to close and the web viewer keeps no recent list.
    pub desktop_only: bool,
}

impl CommandSpec {
    /// Whether the viewer built for this platform has the command.
    #[must_use]
    pub fn on_this_platform(&self) -> bool {
        self.on(cfg!(target_arch = "wasm32"))
    }

    /// Whether the web viewer (`web`) or the desktop viewer has the command.
    #[must_use]
    pub fn on(&self, web: bool) -> bool {
        !(self.desktop_only && web)
    }

    /// The chords that give it.
    pub fn chords(&self) -> impl Iterator<Item = &'static Chord> {
        self.inputs.iter().filter_map(|i| match i {
            Input::Chord(c) => Some(c),
            Input::Click
            | Input::ShapeClick
            | Input::NumberThenReturn
            | Input::Copy
            | Input::Paste => None,
        })
    }

    /// The chord a menu row of the command carries: its first chord, or ⌘C for the
    /// platform's copy.
    #[must_use]
    pub fn menu_chord(&self) -> Option<&'static Chord> {
        self.chords()
            .next()
            .or_else(|| self.inputs.contains(&Input::Copy).then_some(&CHORD_COPY))
    }
}

#[allow(clippy::too_many_arguments)]
const fn row(
    command: Command,
    id: &'static str,
    group: Group,
    label: TextKey,
    icon: Option<Icon>,
    inputs: &'static [Input],
    when: When,
    desktop_only: bool,
) -> CommandSpec {
    CommandSpec {
        command,
        id,
        group,
        label,
        icon,
        inputs,
        when,
        desktop_only,
    }
}

/// The viewer's commands, in [`Command`]'s order, which is the order the shortcuts sheet
/// lists them in within their groups.
#[rustfmt::skip]
pub const COMMANDS: &[CommandSpec] = &[
    row(C::Open, "open", P, VIEWER_COMMAND_OPEN, Some(Icon::FolderOpen), &[cmd(Key::O)], When { views: WINDOWED, over_pages: false, needs: Need::Opener }, false),
    row(C::OpenRecent, "open-recent", P, VIEWER_COMMAND_OPEN_RECENT, None, &[], When { views: WINDOWED, over_pages: false, needs: Need::Recent }, true),
    row(C::OpenInNewWindow, "open-in-new-window", P, VIEWER_COMMAND_OPEN_IN_NEW_WINDOW, None, &[], When { views: WINDOWED, over_pages: false, needs: Need::RecentWindow }, true),
    row(C::ExportPdf, "export-pdf", P, VIEWER_COMMAND_EXPORT_PDF, Some(Icon::ArrowExport), &[cmd_shift(Key::E)], with_slides(WINDOWED), false),
    row(C::ExportPptx, "export-pptx", P, VIEWER_COMMAND_EXPORT_PPTX, Some(Icon::ArrowExport), &[cmd_shift(Key::S)], When { views: WINDOWED, over_pages: false, needs: Need::Package }, false),
    row(C::Find, "find", P, VIEWER_COMMAND_FIND, Some(Icon::Search), &[cmd(Key::F)], with_slides(BARRED), false),
    row(C::NextResult, "next-result", P, VIEWER_COMMAND_NEXT_RESULT, Some(Icon::ChevronDown), &[cmd(Key::G)], When { views: BARRED, over_pages: false, needs: Need::Hits }, false),
    row(C::PreviousResult, "previous-result", P, VIEWER_COMMAND_PREVIOUS_RESULT, Some(Icon::ChevronUp), &[cmd_shift(Key::G)], When { views: BARRED, over_pages: false, needs: Need::Hits }, false),
    row(C::Settings, "settings", P, VIEWER_COMMAND_SETTINGS, Some(Icon::Settings), &[cmd(Key::Comma)], When { views: WINDOWED, over_pages: true, needs: Need::Nothing }, false),
    row(C::About, "about", P, VIEWER_COMMAND_ABOUT, Some(Icon::Info), &[], When { views: WINDOWED, over_pages: true, needs: Need::About }, false),
    row(C::Shortcuts, "shortcuts", P, VIEWER_COMMAND_SHORTCUTS, Some(Icon::Info), &[cmd(Key::Slash)], always(), false),
    row(C::CloseWindow, "close-window", P, VIEWER_COMMAND_CLOSE_WINDOW, None, &[cmd(Key::W)], always(), true),
    row(C::NewWindow, "new-window", P, VIEWER_COMMAND_NEW_WINDOW, None, &[], When { views: WINDOWED, over_pages: true, needs: Need::NewWindow }, true),
    row(C::NextWindow, "next-window", P, VIEWER_COMMAND_NEXT_WINDOW, None, &[cmd(Key::Backtick)], When { views: ALL, over_pages: true, needs: Need::OtherWindow }, true),
    row(C::Normal, "normal", V, VIEWER_COMMAND_NORMAL, Some(Icon::SlideText), &[cmd(Key::Num1)], with_slides(WINDOWED), false),
    row(C::Sorter, "sorter", V, VIEWER_COMMAND_SORTER, Some(Icon::SlideGrid), &[cmd(Key::Num2)], with_slides(WINDOWED), false),
    row(C::Reading, "reading", V, VIEWER_COMMAND_READING, Some(Icon::BookOpen), &[cmd(Key::Num4)], with_slides(WINDOWED), false),
    row(C::Notes, "notes", V, VIEWER_COMMAND_NOTES, Some(Icon::Notebook), &[], with_slides(NORMAL), false),
    row(C::Comments, "comments", V, VIEWER_COMMAND_COMMENTS, Some(Icon::Comment), &[], When { views: BARRED, over_pages: false, needs: Need::Comments }, false),
    row(C::Animations, "animations", V, VIEWER_COMMAND_ANIMATIONS, Some(Icon::Star), &[], with_slides(NORMAL), false),
    row(C::ZoomIn, "zoom-in", V, VIEWER_COMMAND_ZOOM_IN, None, &[cmd(Key::Plus)], with_slides(NORMAL), false),
    row(C::ZoomOut, "zoom-out", V, VIEWER_COMMAND_ZOOM_OUT, None, &[cmd(Key::Minus)], with_slides(NORMAL), false),
    row(C::ZoomFit, "zoom-fit", V, VIEWER_COMMAND_ZOOM_FIT, Some(Icon::ZoomFit), &[cmd_alt(Key::O)], with_slides(NORMAL), false),
    row(C::NextSlide, "next-slide", V, VIEWER_COMMAND_NEXT_SLIDE, None, &[bare(Key::ArrowDown), bare(Key::PageDown)], with_slides(NORMAL), false),
    row(C::PreviousSlide, "previous-slide", V, VIEWER_COMMAND_PREVIOUS_SLIDE, None, &[bare(Key::ArrowUp), bare(Key::PageUp)], with_slides(NORMAL), false),
    row(C::FirstSlide, "first-slide", V, VIEWER_COMMAND_FIRST_SLIDE, None, &[bare(Key::Home)], with_slides(ALL), false),
    row(C::LastSlide, "last-slide", V, VIEWER_COMMAND_LAST_SLIDE, None, &[bare(Key::End)], with_slides(ALL), false),
    row(C::FromStart, "from-start", S, VIEWER_COMMAND_FROM_START, Some(Icon::SlidePlay), &[cmd_shift(Key::Enter)], with_slides(WINDOWED), false),
    row(C::FromCurrent, "from-current", S, VIEWER_COMMAND_FROM_CURRENT, Some(Icon::Play), &[cmd(Key::Enter)], with_slides(WINDOWED), false),
    row(C::Presenter, "presenter", S, VIEWER_COMMAND_PRESENTER, Some(Icon::Presenter), &[alt(Key::Enter)], with_slides(WINDOWED), true),
    row(
        C::Next, "next", S, VIEWER_COMMAND_NEXT, Some(Icon::ChevronRight),
        &[bare(Key::ArrowRight), bare(Key::ArrowDown), bare(Key::Space), bare(Key::Enter), bare(Key::N), bare(Key::PageDown), Input::Click],
        within(SHOWS), false,
    ),
    row(
        C::Previous, "previous", S, VIEWER_COMMAND_PREVIOUS, Some(Icon::ChevronLeft),
        &[bare(Key::ArrowLeft), bare(Key::ArrowUp), bare(Key::Backspace), bare(Key::P), bare(Key::PageUp)],
        within(SHOWS), false,
    ),
    row(C::PlayTrigger, "play-trigger", S, VIEWER_COMMAND_PLAY_TRIGGER, None, &[Input::ShapeClick], When { views: SHOWS, over_pages: false, needs: Need::Trigger }, false),
    // The media of the slide shown: the one whose controls the pointer stands on, else the one
    // started last (viewer.md 「보기」 미디어).
    row(C::MediaPlayPause, "media-play-pause", S, VIEWER_COMMAND_MEDIA_PLAY_PAUSE, None, &[alt(Key::P)], When { views: SHOWS, over_pages: false, needs: Need::Media }, false),
    row(C::MediaStop, "media-stop", S, VIEWER_COMMAND_MEDIA_STOP, None, &[alt(Key::Q)], When { views: SHOWS, over_pages: false, needs: Need::Media }, false),
    row(C::MediaSeekForward, "media-seek-forward", S, VIEWER_COMMAND_MEDIA_SEEK_FORWARD, None, &[alt_shift(Key::PageDown)], When { views: SHOWS, over_pages: false, needs: Need::Media }, false),
    row(C::MediaSeekBack, "media-seek-back", S, VIEWER_COMMAND_MEDIA_SEEK_BACK, None, &[alt_shift(Key::PageUp)], When { views: SHOWS, over_pages: false, needs: Need::Media }, false),
    row(C::MediaNextBookmark, "media-next-bookmark", S, VIEWER_COMMAND_MEDIA_NEXT_BOOKMARK, None, &[alt(Key::End)], When { views: SHOWS, over_pages: false, needs: Need::Media }, false),
    row(C::MediaPreviousBookmark, "media-previous-bookmark", S, VIEWER_COMMAND_MEDIA_PREVIOUS_BOOKMARK, None, &[alt(Key::Home)], When { views: SHOWS, over_pages: false, needs: Need::Media }, false),
    row(C::MediaVolumeUp, "media-volume-up", S, VIEWER_COMMAND_MEDIA_VOLUME_UP, None, &[alt(Key::ArrowUp)], When { views: SHOWS, over_pages: false, needs: Need::Media }, false),
    row(C::MediaVolumeDown, "media-volume-down", S, VIEWER_COMMAND_MEDIA_VOLUME_DOWN, None, &[alt(Key::ArrowDown)], When { views: SHOWS, over_pages: false, needs: Need::Media }, false),
    row(C::MediaMute, "media-mute", S, VIEWER_COMMAND_MEDIA_MUTE, None, &[alt(Key::U)], When { views: SHOWS, over_pages: false, needs: Need::Media }, false),
    row(C::GoToNumber, "go-to-number", S, VIEWER_COMMAND_GO_TO_NUMBER, None, &[Input::NumberThenReturn], with_slides(SHOWS), false),
    row(C::AllSlides, "all-slides", S, VIEWER_COMMAND_ALL_SLIDES, Some(Icon::SlideGrid), &[bare(Key::G)], with_slides(SHOW), false),
    row(C::BlackScreen, "black-screen", S, VIEWER_COMMAND_BLACK_SCREEN, None, &[bare(Key::B)], with_slides(SHOW), false),
    row(C::WhiteScreen, "white-screen", S, VIEWER_COMMAND_WHITE_SCREEN, None, &[bare(Key::W)], with_slides(SHOW), false),
    row(C::Pen, "pen", S, VIEWER_COMMAND_PEN, Some(Icon::Pen), &[cmd(Key::P)], drawing(), false),
    row(C::PenOff, "pen-off", S, VIEWER_COMMAND_PEN_OFF, None, &[cmd(Key::A)], drawing(), false),
    row(C::Highlighter, "highlighter", S, VIEWER_COMMAND_HIGHLIGHTER, Some(Icon::Highlight), &[], drawing(), false),
    row(C::Eraser, "eraser", S, VIEWER_COMMAND_ERASER, Some(Icon::Eraser), &[], drawing(), false),
    row(C::ClearInk, "clear-ink", S, VIEWER_COMMAND_CLEAR_INK, Some(Icon::Delete), &[bare(Key::E)], When { views: INKED, over_pages: false, needs: Need::Ink }, false),
    row(C::Laser, "laser", S, VIEWER_COMMAND_LASER, Some(Icon::Cursor), &[cmd(Key::L)], with_slides(SHOW), false),
    row(C::SlideZoom, "slide-zoom", S, VIEWER_COMMAND_SLIDE_ZOOM, Some(Icon::ZoomIn), &[], with_slides(SHOW), false),
    row(C::MoreOptions, "more-options", S, VIEWER_COMMAND_MORE_OPTIONS, Some(Icon::MoreHorizontal), &[], with_slides(SHOW), false),
    row(C::HidePresenter, "hide-presenter", S, VIEWER_COMMAND_HIDE_PRESENTER, None, &[], presenting(PRESENTER), true),
    row(C::ShowPresenter, "show-presenter", S, VIEWER_COMMAND_SHOW_PRESENTER, None, &[], presenting(SHOW), true),
    row(C::SwapDisplays, "swap-displays", S, VIEWER_COMMAND_SWAP_DISPLAYS, Some(Icon::ArrowSwap), &[], presenting(PRESENTER), true),
    row(C::UseSlideShow, "use-slide-show", S, VIEWER_COMMAND_USE_SLIDE_SHOW, Some(Icon::SlidePlay), &[], presenting(PRESENTER), true),
    row(C::PauseTimer, "pause-timer", S, VIEWER_COMMAND_PAUSE_TIMER, Some(Icon::Pause), &[], presenting(PRESENTER), true),
    row(C::ResumeTimer, "resume-timer", S, VIEWER_COMMAND_RESUME_TIMER, Some(Icon::Play), &[], presenting(PRESENTER), true),
    row(C::RestartTimer, "restart-timer", S, VIEWER_COMMAND_RESTART_TIMER, Some(Icon::ArrowCounterclockwise), &[], presenting(PRESENTER), true),
    row(C::NotesLarger, "notes-larger", S, VIEWER_COMMAND_NOTES_LARGER, Some(Icon::FontIncrease), &[], presenting(PRESENTER), true),
    row(C::NotesSmaller, "notes-smaller", S, VIEWER_COMMAND_NOTES_SMALLER, Some(Icon::FontDecrease), &[], presenting(PRESENTER), true),
    row(C::EndShow, "end-show", S, VIEWER_COMMAND_END_SHOW, Some(Icon::DismissCircle), &[bare(Key::Escape)], within(SHOWS), false),
    row(C::Copy, "copy", P, VIEWER_COMMAND_COPY, None, &[Input::Copy], When { views: NORMAL, over_pages: false, needs: Need::Selection }, false),
    row(C::CopyText, "copy-text", P, VIEWER_COMMAND_COPY_TEXT, None, &[], When { views: NORMAL, over_pages: false, needs: Need::Selection }, false),
    row(C::CopyLocation, "copy-location", P, VIEWER_COMMAND_COPY_LOCATION, None, &[], When { views: NORMAL, over_pages: false, needs: Need::Selection }, false),
    row(C::CopySlideLocation, "copy-slide-location", P, VIEWER_COMMAND_COPY_SLIDE_LOCATION, None, &[], When { views: NORMAL, over_pages: false, needs: Need::Slides }, false),
    // Keyboard only: a menu row carrying ⌘V would take the key before the platform's paste
    // event brings the clipboard's text, and neither app reads the clipboard on its own.
    row(C::PasteLocation, "paste-location", P, VIEWER_COMMAND_PASTE_LOCATION, None, &[Input::Paste], When { views: NORMAL, over_pages: false, needs: Need::Slides }, false),
    row(C::HideSlide, "hide-slide", S, VIEWER_COMMAND_HIDE_SLIDE, Some(Icon::EyeOff), &[], When { views: BARRED, over_pages: false, needs: Need::ShownSlide }, false),
    row(C::UnhideSlide, "unhide-slide", S, VIEWER_COMMAND_UNHIDE_SLIDE, None, &[], When { views: BARRED, over_pages: false, needs: Need::HiddenSlide }, false),
    row(C::ShowHidden, "show-hidden", S, VIEWER_COMMAND_SHOW_HIDDEN, None, &[], with_slides(ALL), false),
    row(C::SlideList, "slide-list", V, VIEWER_COMMAND_SLIDE_LIST, None, &[], When { views: NORMAL, over_pages: false, needs: Need::Drawer }, false),
    row(C::InkSelect, "ink-select", S, VIEWER_COMMAND_INK_SELECT, Some(Icon::Lasso), &[], drawing(), false),
    row(C::PartEraser, "part-eraser", S, VIEWER_COMMAND_PART_ERASER, Some(Icon::EraserSegment), &[], with_slides(INKED), false),
    row(C::StraightLine, "straight-line", S, VIEWER_COMMAND_STRAIGHT_LINE, Some(Icon::LineHorizontal1), &[], drawing(), false),
    // In a show Backspace is 「이전」, which comes first in the table.
    row(C::DeleteInk, "delete-ink", V, VIEWER_COMMAND_DELETE_INK, None, &[bare(Key::Delete), bare(Key::Backspace)], When { views: INKED, over_pages: false, needs: Need::InkPicked }, false),
    row(C::UndoInk, "undo-ink", V, VIEWER_COMMAND_UNDO_INK, Some(Icon::ArrowUndo), &[cmd(Key::Z)], When { views: INKED, over_pages: false, needs: Need::InkUndo }, false),
    row(C::RedoInk, "redo-ink", V, VIEWER_COMMAND_REDO_INK, Some(Icon::ArrowRedo), &[cmd_shift(Key::Z)], When { views: INKED, over_pages: false, needs: Need::InkRedo }, false),
    row(C::ShapeRecognition, "shape-recognition", S, VIEWER_COMMAND_SHAPE_RECOGNITION, Some(Icon::Shapes), &[], drawing(), false),
    row(C::InkBar, "ink-bar", S, VIEWER_COMMAND_INK_BAR, None, &[cmd_shift(Key::I)], When { views: INK_BARS, over_pages: false, needs: Need::Drawable }, false),
    row(C::ToolsBar, "tools-bar", S, VIEWER_COMMAND_TOOLS_BAR, None, &[cmd_shift(Key::T)], with_slides(SHOW), false),
    // The normal view's ⌘C copies picked ink through 「복사」; the show's through this.
    row(C::CopyInk, "copy-ink", V, VIEWER_COMMAND_COPY_INK, None, &[Input::Copy], When { views: SHOW, over_pages: false, needs: Need::InkPicked }, false),
    row(C::PasteInk, "paste-ink", V, VIEWER_COMMAND_PASTE_INK, None, &[Input::Paste], When { views: SHOW, over_pages: false, needs: Need::InkClip }, false),
    row(C::Pencil, "pencil", S, VIEWER_COMMAND_PENCIL, Some(Icon::InkingTool), &[], drawing(), false),
    row(C::Ruler, "ruler", S, VIEWER_COMMAND_RULER, Some(Icon::Ruler), &[alt(Key::R)], drawing(), false),
    row(C::RulerTurnLeft, "ruler-turn-left", S, VIEWER_COMMAND_RULER_TURN_LEFT, None, &[alt(Key::ArrowLeft), alt_shift(Key::ArrowLeft)], When { views: INKED, over_pages: false, needs: Need::Ruler }, false),
    row(C::RulerTurnRight, "ruler-turn-right", S, VIEWER_COMMAND_RULER_TURN_RIGHT, None, &[alt(Key::ArrowRight), alt_shift(Key::ArrowRight)], When { views: INKED, over_pages: false, needs: Need::Ruler }, false),
    row(C::InkReplay, "ink-replay", V, VIEWER_COMMAND_INK_REPLAY, Some(Icon::Play), &[], When { views: REPLAYS, over_pages: false, needs: Need::InkReplay }, false),
    row(C::Draw, "draw", V, VIEWER_COMMAND_DRAW, Some(Icon::Pen), &[], When { views: NORMAL, over_pages: false, needs: Need::Drawable }, false),
    row(C::ViewBar, "view-bar", V, VIEWER_COMMAND_VIEW_BAR, None, &[cmd_shift(Key::T)], When { views: NORMAL, over_pages: false, needs: Need::Drawable }, false),
    row(C::SegmentEraser, "segment-eraser", S, VIEWER_COMMAND_SEGMENT_ERASER, Some(Icon::EraserTool), &[], drawing(), false),
];

/// The rows of the menu a secondary click on an element of the slide opens (viewer.md
/// 「텍스트 선택과 복사」).
pub const ELEMENT_MENU: &[Command] = &[C::CopyText, C::CopyLocation, C::CopySlideLocation];

/// The rows of the menu a secondary click on the slide where no element is opens; of
/// 「슬라이드 숨기기」 and 「숨기기 취소」 only the one that applies is shown.
pub const SLIDE_MENU: &[Command] = &[
    C::CopySlideLocation,
    C::HideSlide,
    C::UnhideSlide,
    C::InkReplay,
];

/// The rows of the menu a secondary click on a slide of the slide list or of 「여러 슬라이드」
/// opens, for the slides picked there; of 「슬라이드 숨기기」 and 「숨기기 취소」 only the one
/// that applies is shown.
pub const SLIDE_LIST_MENU: &[Command] = &[C::HideSlide, C::UnhideSlide, C::CopySlideLocation];

/// Whether a context menu leaves `command` out now: 「슬라이드 숨기기」 or 「숨기기 취소」 when it
/// does not apply to the slides it acts on.
#[must_use]
pub fn left_out_of_menus(command: Command, enabled: bool) -> bool {
    matches!(command, C::HideSlide | C::UnhideSlide | C::InkReplay) && !enabled
}

/// The commands the viewer built for this platform has, in table order.
pub fn commands() -> impl Iterator<Item = &'static CommandSpec> {
    COMMANDS.iter().filter(|s| s.on_this_platform())
}

/// One place on a bar: a command, under its own name or another, with its icon and name or
/// as its icon alone; a separator; the find field; or the zoom control, which gives
/// 「축소」, 「확대」 and 「창에 맞춤」 (its slider picks a step of 「확대」's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Command(Command, Option<TextKey>),
    IconOnly(Command, Option<TextKey>),
    /// A command the toolbar keeps in 「더 보기」 however wide the window is.
    Menu(Command),
    /// The slide's position as a button that runs [`Command::SlideList`], in the row's right
    /// group (the phone held landscape).
    Position,
    /// [`Command::Find`] as its icon in the row's right group, which opens the phone's find
    /// bar in place of the toolbar.
    FindButton,
    Separator,
    Find,
    Zoom,
}

/// Whether the toolbar keeps `command` in its row however narrow the window is (viewer.md
/// 「창 구성」 좁은 창).
#[must_use]
pub fn pinned(command: Command) -> bool {
    matches!(command, C::Open | C::Settings)
}

impl Slot {
    /// The command placed here, under the name it is given, if a command is.
    #[must_use]
    pub fn command(self) -> Option<(Command, Option<TextKey>)> {
        match self {
            Slot::Command(c, l) | Slot::IconOnly(c, l) => Some((c, l)),
            Slot::Menu(c) => Some((c, None)),
            Slot::Position => Some((C::SlideList, None)),
            Slot::FindButton => Some((C::Find, None)),
            Slot::Separator | Slot::Find | Slot::Zoom => None,
        }
    }
}

/// The toolbar, left to right (viewer.md 「창 구성」): 「설정」 at the right end, after the
/// find field, as its icon alone; 「열기」 and 「설정」 stay in the row however narrow the window
/// is ([`pinned`]).
pub const TOOLBAR: &[Slot] = &[
    Slot::Command(C::Open, None),
    Slot::Separator,
    Slot::Command(C::FromStart, None),
    Slot::Command(C::FromCurrent, None),
    Slot::Command(C::Presenter, None),
    Slot::Separator,
    Slot::Command(C::Normal, None),
    Slot::Command(C::Sorter, None),
    Slot::Command(C::Reading, None),
    Slot::Separator,
    Slot::Command(C::Draw, None),
    Slot::Separator,
    Slot::Command(C::ExportPdf, None),
    Slot::Find,
    Slot::IconOnly(C::Settings, None),
];

/// A touch gesture the command table answers (viewer.md 「터치 제스처」). Presses on buttons,
/// rows and previews are their widgets' own and are not listed.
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

/// One row of the gesture table: the views it is read in, the gesture and the command it
/// runs, which runs only where the command table enables it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GestureRow {
    pub views: &'static [View],
    pub gesture: Gesture,
    pub command: Command,
}

const fn gesture(views: &'static [View], gesture: Gesture, command: Command) -> GestureRow {
    GestureRow {
        views,
        gesture,
        command,
    }
}

const ZOOMED: &[View] = &[View::Normal, View::Sorter];

/// The gestures as inputs of the command table (viewer.md 「터치 제스처」): each gesture runs
/// its command through [`crate::Viewer::run`] like a key or a button.
pub const GESTURES: &[GestureRow] = &[
    gesture(NORMAL, Gesture::SwipeLeft, C::NextSlide),
    gesture(NORMAL, Gesture::SwipeUp, C::NextSlide),
    gesture(NORMAL, Gesture::SwipeRight, C::PreviousSlide),
    gesture(NORMAL, Gesture::SwipeDown, C::PreviousSlide),
    gesture(ZOOMED, Gesture::Spread, C::ZoomIn),
    gesture(ZOOMED, Gesture::Pinch, C::ZoomOut),
    gesture(NORMAL, Gesture::DoublePress, C::ZoomFit),
    gesture(SHOWS, Gesture::SwipeLeft, C::Next),
    gesture(SHOWS, Gesture::SwipeRight, C::Previous),
    gesture(SHOW, Gesture::Pinch, C::AllSlides),
    gesture(SHOW, Gesture::Spread, C::SlideZoom),
    gesture(SHOW, Gesture::LongPress, C::Laser),
];

/// The command `gesture` runs in `view`, if the table has one.
#[must_use]
pub fn gesture_command(view: View, gesture: Gesture) -> Option<Command> {
    GESTURES
        .iter()
        .find(|row| row.gesture == gesture && row.views.contains(&view))
        .map(|row| row.command)
}

/// The phone's toolbar held upright (viewer.md 「휴대폰 등급」 도구 막대): 「열기」, the show
/// buttons, then 「슬라이드에서 찾기」, 「더 보기」 and 「설정」 at the right end; 「더 보기」 holds
/// the view buttons │ 「메모」 │ 「PDF로 내보내기」.
pub const TOOLBAR_PHONE: &[Slot] = &[
    Slot::Command(C::Open, None),
    Slot::Command(C::FromStart, None),
    Slot::Command(C::FromCurrent, None),
    Slot::Menu(C::Normal),
    Slot::Menu(C::Sorter),
    Slot::Menu(C::Reading),
    Slot::Separator,
    Slot::Menu(C::Comments),
    Slot::Menu(C::Animations),
    Slot::Separator,
    Slot::Menu(C::ExportPdf),
    Slot::Menu(C::ExportPptx),
    Slot::FindButton,
    Slot::IconOnly(C::Settings, None),
];

/// The phone's toolbar held landscape: the regular class's icons with no separators, and
/// 「슬라이드 n/N」 and 「노트」, which open the slide list drawer and the notes sheet.
pub const TOOLBAR_PHONE_WIDE: &[Slot] = &[
    Slot::Command(C::Open, None),
    Slot::IconOnly(C::FromStart, None),
    Slot::IconOnly(C::FromCurrent, None),
    Slot::IconOnly(C::Normal, None),
    Slot::IconOnly(C::Sorter, None),
    Slot::IconOnly(C::Reading, None),
    Slot::IconOnly(C::ExportPdf, None),
    Slot::Position,
    Slot::IconOnly(C::Notes, None),
    Slot::FindButton,
    Slot::IconOnly(C::Settings, None),
];

/// The status bar's right group, left to right after the slide position and the indicators:
/// 「노트」 and 「메모」, the view buttons as their icons, then the zoom control.
pub const STATUS_BAR: &[Slot] = &[
    Slot::Command(C::Notes, None),
    Slot::Command(C::Comments, None),
    Slot::Command(C::Animations, Some(VIEWER_COMMAND_ANIMATIONS__STATUS)),
    Slot::IconOnly(C::Normal, None),
    Slot::IconOnly(C::Sorter, None),
    Slot::IconOnly(C::Reading, None),
    Slot::IconOnly(C::FromStart, Some(VIEWER_COMMAND_FROM_START__VIEW)),
    Slot::Zoom,
];

/// The presenter view's bottom tools, left to right (viewer.md 「발표자 보기」).
pub const PRESENTER_BOTTOM: &[Command] =
    &[C::Pen, C::Laser, C::SlideZoom, C::AllSlides, C::MoreOptions];

/// The presenter view's top tools, left to right.
pub const PRESENTER_TOP: &[Slot] = &[
    Slot::Command(C::EndShow, None),
    Slot::Command(C::Shortcuts, Some(VIEWER_COMMAND_SHORTCUTS__TIPS)),
    Slot::Command(C::SwapDisplays, None),
    Slot::Command(C::UseSlideShow, None),
];

/// A row the operating system supplies to the macOS menu bar, under its own name and
/// shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemRow {
    Services,
    Hide,
    HideOthers,
    ShowAll,
    Quit,
    Minimize,
    Zoom,
}

impl SystemRow {
    /// The row's name, as the system writes it in the UI language.
    #[must_use]
    pub fn label(self) -> TextKey {
        match self {
            SystemRow::Services => VIEWER_MENU_SERVICES,
            SystemRow::Hide => VIEWER_MENU_HIDE,
            SystemRow::HideOthers => VIEWER_MENU_HIDE_OTHERS,
            SystemRow::ShowAll => VIEWER_MENU_SHOW_ALL,
            SystemRow::Quit => VIEWER_MENU_QUIT,
            SystemRow::Minimize => VIEWER_MENU_MINIMIZE,
            SystemRow::Zoom => VIEWER_MENU_ZOOM,
        }
    }
}

/// One row of a menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuRow {
    /// A command, under its menu name when it has one (`label`), with its shortcut when
    /// `shortcut`, and a check mark when it is on when `check`.
    Command {
        command: Command,
        label: Option<TextKey>,
        shortcut: bool,
        check: bool,
    },
    Separator,
    /// A row the system supplies.
    System(SystemRow),
    /// The app's open windows, one row each under its title, the window in front checked;
    /// choosing a row brings that window forward (viewer.md 「여러 창」 창 목록).
    Windows,
}

const fn item(command: Command, label: Option<TextKey>) -> MenuRow {
    MenuRow::Command {
        command,
        label,
        shortcut: true,
        check: false,
    }
}

const fn checked(command: Command, label: Option<TextKey>) -> MenuRow {
    MenuRow::Command {
        command,
        label,
        shortcut: true,
        check: true,
    }
}

/// What the system adds to a menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuRole {
    /// The application menu, named after the app.
    App,
    /// Nothing.
    Plain,
    /// The menu the system takes for the window commands (minimize, zoom).
    Window,
    /// The search over the menus.
    Help,
}

/// One menu of the macOS menu bar.
#[derive(Debug)]
pub struct MenuSpec {
    pub title: TextKey,
    pub role: MenuRole,
    pub rows: &'static [MenuRow],
}

/// The macOS menu bar, left to right, in the order of the system's presentation app.
pub const MENU_BAR: &[MenuSpec] = &[
    MenuSpec {
        title: VIEWER_MENU_APP,
        role: MenuRole::App,
        rows: &[
            item(C::About, None),
            MenuRow::Separator,
            item(C::Settings, Some(VIEWER_COMMAND_SETTINGS__MENU)),
            MenuRow::Separator,
            MenuRow::System(SystemRow::Services),
            MenuRow::Separator,
            MenuRow::System(SystemRow::Hide),
            MenuRow::System(SystemRow::HideOthers),
            MenuRow::System(SystemRow::ShowAll),
            MenuRow::Separator,
            MenuRow::System(SystemRow::Quit),
        ],
    },
    MenuSpec {
        title: VIEWER_MENU_FILE,
        role: MenuRole::Plain,
        rows: &[
            item(C::Open, Some(VIEWER_COMMAND_OPEN__MENU)),
            item(C::OpenRecent, None),
            MenuRow::Separator,
            item(C::CloseWindow, Some(VIEWER_COMMAND_CLOSE_WINDOW__MENU)),
            MenuRow::Separator,
            item(C::ExportPdf, Some(VIEWER_COMMAND_EXPORT_PDF__MENU)),
        ],
    },
    MenuSpec {
        title: VIEWER_MENU_EDIT,
        role: MenuRole::Plain,
        rows: &[
            item(C::Copy, None),
            MenuRow::Separator,
            item(C::UndoInk, None),
            item(C::RedoInk, None),
            MenuRow::Separator,
            item(C::Find, Some(VIEWER_COMMAND_FIND__MENU)),
            item(C::NextResult, None),
            item(C::PreviousResult, None),
        ],
    },
    MenuSpec {
        title: VIEWER_MENU_VIEW,
        role: MenuRole::Plain,
        rows: &[
            checked(C::Normal, None),
            checked(C::Sorter, None),
            checked(C::Reading, None),
            item(C::Presenter, None),
            MenuRow::Command {
                command: C::FromStart,
                label: Some(VIEWER_COMMAND_FROM_START__VIEW),
                shortcut: false,
                check: false,
            },
            MenuRow::Separator,
            checked(C::Notes, Some(VIEWER_COMMAND_NOTES__MENU)),
            checked(C::Comments, None),
            checked(C::Animations, None),
            MenuRow::Separator,
            checked(C::Draw, None),
            checked(C::InkBar, None),
            checked(C::ViewBar, None),
            MenuRow::Separator,
            item(C::ZoomIn, None),
            item(C::ZoomOut, None),
            item(C::ZoomFit, None),
        ],
    },
    MenuSpec {
        title: VIEWER_MENU_SHOW,
        role: MenuRole::Plain,
        rows: &[
            item(C::FromStart, Some(VIEWER_COMMAND_FROM_START__MENU)),
            item(C::FromCurrent, Some(VIEWER_COMMAND_FROM_CURRENT__MENU)),
            item(C::Presenter, None),
            MenuRow::Separator,
            item(C::HideSlide, None),
            item(C::UnhideSlide, None),
            checked(C::ShowHidden, None),
        ],
    },
    MenuSpec {
        title: VIEWER_MENU_WINDOW,
        role: MenuRole::Window,
        rows: &[
            MenuRow::System(SystemRow::Minimize),
            MenuRow::System(SystemRow::Zoom),
            MenuRow::Separator,
            MenuRow::Command {
                command: C::NewWindow,
                label: None,
                shortcut: false,
                check: false,
            },
            MenuRow::Command {
                command: C::NextWindow,
                label: None,
                shortcut: false,
                check: false,
            },
            MenuRow::Separator,
            MenuRow::Windows,
        ],
    },
    MenuSpec {
        title: VIEWER_MENU_HELP,
        role: MenuRole::Help,
        rows: &[item(C::Shortcuts, None)],
    },
];

/// How shortcuts are written: in macOS glyphs or with the names of the keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notation {
    Mac,
    Other,
}

impl Notation {
    /// The notation of the platform `ctx` runs on.
    #[must_use]
    pub fn of(ctx: &egui::Context) -> Notation {
        match ctx.os() {
            egui::os::OperatingSystem::Mac | egui::os::OperatingSystem::IOS => Notation::Mac,
            _ => Notation::Other,
        }
    }
}

/// What a key cap shows: a glyph or letter, the same in every language, or a name.
enum Cap {
    Glyph(&'static str),
    Name(TextKey),
}

fn cap(key: Key, notation: Notation) -> Cap {
    match key {
        Key::Enter => Cap::Name(match notation {
            Notation::Mac => VIEWER_KEY_RETURN,
            Notation::Other => VIEWER_KEY_ENTER,
        }),
        Key::Escape => Cap::Name(VIEWER_KEY_ESCAPE),
        Key::Space => Cap::Name(VIEWER_KEY_SPACE),
        Key::Backspace => Cap::Name(VIEWER_KEY_BACKSPACE),
        Key::Home => Cap::Name(VIEWER_KEY_HOME),
        Key::End => Cap::Name(VIEWER_KEY_END),
        Key::PageUp => Cap::Name(VIEWER_KEY_PAGE_UP),
        Key::PageDown => Cap::Name(VIEWER_KEY_PAGE_DOWN),
        Key::ArrowUp => Cap::Glyph("↑"),
        Key::ArrowDown => Cap::Glyph("↓"),
        Key::ArrowLeft => Cap::Glyph("←"),
        Key::ArrowRight => Cap::Glyph("→"),
        Key::Plus => Cap::Glyph("+"),
        Key::Minus => Cap::Glyph(match notation {
            Notation::Mac => "\u{2212}",
            Notation::Other => "-",
        }),
        other => Cap::Glyph(other.symbol_or_name()),
    }
}

/// `chord` written in `notation`.
#[must_use]
pub fn chord_text(l10n: &Localizer, chord: &Chord, notation: Notation) -> String {
    let key = match cap(chord.key, notation) {
        Cap::Glyph(g) => g.to_string(),
        Cap::Name(k) => l10n.text(k).as_str().to_string(),
    };
    match notation {
        Notation::Mac => {
            let mut out = String::new();
            if chord.alt {
                out.push('⌥');
            }
            if chord.shift {
                out.push('⇧');
            }
            if chord.command {
                out.push('⌘');
            }
            out + &key
        }
        Notation::Other => {
            let mut parts = Vec::new();
            if chord.command {
                parts.push(l10n.text(VIEWER_KEY_CTRL).as_str().to_string());
            }
            if chord.alt {
                parts.push(l10n.text(VIEWER_KEY_ALT).as_str().to_string());
            }
            if chord.shift {
                parts.push(l10n.text(VIEWER_KEY_SHIFT).as_str().to_string());
            }
            parts.push(key);
            parts.join("+")
        }
    }
}

/// Every input of `command` written in `notation`, `None` when it has none.
#[must_use]
pub fn shortcut_text(l10n: &Localizer, command: Command, notation: Notation) -> Option<ScreenText> {
    let inputs = command.spec().inputs;
    if inputs.is_empty() {
        return None;
    }
    let written: Vec<String> = inputs
        .iter()
        .map(|input| match input {
            Input::Chord(c) => chord_text(l10n, c, notation),
            Input::Click => l10n.text(VIEWER_KEY_CLICK).as_str().to_string(),
            Input::ShapeClick => l10n.text(VIEWER_KEY_SHAPE_CLICK).as_str().to_string(),
            Input::NumberThenReturn => format!(
                "{} · {}",
                l10n.text(VIEWER_KEY_NUMBER),
                chord_text(l10n, &CHORD_RETURN, notation)
            ),
            Input::Copy => chord_text(l10n, &CHORD_COPY, notation),
            Input::Paste => chord_text(l10n, &CHORD_PASTE, notation),
        })
        .collect();
    Some(l10n.text_with(
        VIEWER_SHORTCUT,
        &Args::new().text("keys", written.join(" · ")),
    ))
}

const CHORD_RETURN: Chord = Chord {
    key: Key::Enter,
    command: false,
    alt: false,
    shift: false,
};

/// The keys of the platform's copy ([`Input::Copy`]), as the sheet and the menus write them.
const CHORD_COPY: Chord = Chord {
    key: Key::C,
    command: true,
    alt: false,
    shift: false,
};

/// The keys of the platform's paste ([`Input::Paste`]), as the sheet writes them.
const CHORD_PASTE: Chord = Chord {
    key: Key::V,
    command: true,
    alt: false,
    shift: false,
};

/// The shortcuts sheet of this platform's viewer ([`sheet_for`]).
#[must_use]
pub fn sheet() -> Vec<(Group, Vec<Command>)> {
    sheet_for(cfg!(target_arch = "wasm32"))
}

/// The shortcuts sheet of the web viewer (`web`) or the desktop viewer: every command it has
/// with an input, in its group, in table order; groups with no such command are left out.
#[must_use]
pub fn sheet_for(web: bool) -> Vec<(Group, Vec<Command>)> {
    Group::ALL
        .iter()
        .map(|g| {
            let rows = COMMANDS
                .iter()
                .filter(|s| s.on(web) && s.group == *g && !s.inputs.is_empty())
                .map(|s| s.command)
                .collect::<Vec<_>>();
            (*g, rows)
        })
        .filter(|(_, rows)| !rows.is_empty())
        .collect()
}
