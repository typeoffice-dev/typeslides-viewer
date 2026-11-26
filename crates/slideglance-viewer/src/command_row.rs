//! The shapes a command table is written in, which the viewer's table and its menus use and
//! which do not name a command of the viewer: a row ([`CommandSpec`]) over the app's command
//! type and what the app adds to a row, the inputs that give a command ([`Input`], [`Chord`]),
//! the platforms that have it ([`Platforms`]), and the menus ([`MenuSpec`], [`MenuRow`],
//! [`MenuRole`], [`SystemRow`]).

use egui::{Key, Modifiers};
use slideglance_l10n::Key as TextKey;
use slideglance_look::Icon;

use crate::keys::{
    VIEWER_MENU_HIDE, VIEWER_MENU_HIDE_OTHERS, VIEWER_MENU_MINIMIZE, VIEWER_MENU_QUIT,
    VIEWER_MENU_SERVICES, VIEWER_MENU_SHOW_ALL, VIEWER_MENU_ZOOM,
};

/// One row of a command table: the command, the identifier a menu row, a setting, a log and
/// the embed protocol carry, its name and icon, the inputs that give it, the platforms that
/// have it, and what the product adds to the row (`X`: the viewer's group and availability).
#[derive(Debug)]
pub struct CommandSpec<C: 'static, X: 'static> {
    pub command: C,
    pub id: &'static str,
    /// Its name.
    pub label: TextKey,
    /// The Fluent icon it is drawn with.
    pub icon: Option<Icon>,
    /// The inputs that give it, the first the one a menu shows.
    pub inputs: &'static [Input],
    pub platforms: Platforms,
    pub product: X,
}

/// The builds of an app that have a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Platforms {
    pub desktop: bool,
    pub web: bool,
}

impl Platforms {
    /// Every build.
    pub const ALL: Platforms = Platforms {
        desktop: true,
        web: true,
    };
    /// The desktop app alone.
    pub const DESKTOP: Platforms = Platforms {
        desktop: true,
        web: false,
    };
}

impl<C, X> CommandSpec<C, X> {
    /// Whether the app built for this platform has the command.
    #[must_use]
    pub fn on_this_platform(&self) -> bool {
        self.on(cfg!(target_arch = "wasm32"))
    }

    /// Whether the web app (`web`) or the desktop app has the command.
    #[must_use]
    pub fn on(&self, web: bool) -> bool {
        match web {
            true => self.platforms.web,
            false => self.platforms.desktop,
        }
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

/// The keys of the platform's copy ([`Input::Copy`]), as the sheet and the menus write them.
pub(crate) const CHORD_COPY: Chord = Chord {
    key: Key::C,
    command: true,
    alt: false,
    shift: false,
};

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
pub enum MenuRow<C> {
    /// A command, under its menu name when it has one (`label`), with its shortcut when
    /// `shortcut`, and a check mark when it is on when `check`.
    Command {
        command: C,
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
pub struct MenuSpec<C: 'static> {
    pub title: TextKey,
    pub role: MenuRole,
    pub rows: &'static [MenuRow<C>],
}
