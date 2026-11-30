//! The shapes an app's command table is written in, which its table and its menus use and
//! which name no command of an app: a row ([`CommandSpec`]) over the app's command
//! type and what the app adds to a row, the icon it is drawn with ([`IconName`]), the inputs
//! that give a command ([`Input`], [`Chord`]), the platforms that have it ([`Platforms`]), and
//! the menus ([`MenuSpec`], [`MenuRow`], [`MenuRole`], [`SystemRow`]); and the commands the shared
//! library gives every app ([`CoreCommand`]), a command of an app as one of them or one of the
//! product's ([`Command`]), and the table a window reads ([`CommandTable`]). Each app writes its
//! rows for the shared commands in its own words, icons and inputs, among its own rows in its
//! own order.

use egui::{Key, KeyboardShortcut, Modifiers};
use typecore_l10n::Key as TextKey;

/// One row of a command table: the command, the identifier a menu row, a setting, a log and
/// the embed protocol carry, its name and icon, the inputs that give it, the platforms that
/// have it, and what the product adds to the row (`X`: in the viewer, its group and availability).
#[derive(Debug)]
pub struct CommandSpec<C: 'static, X: 'static> {
    pub command: C,
    pub id: &'static str,
    /// Its name.
    pub label: TextKey,
    /// The icon it is drawn with.
    pub icon: Option<IconName>,
    /// The inputs that give it, the first the one a menu shows.
    pub inputs: &'static [Input],
    pub platforms: Platforms,
    pub product: X,
}

/// An icon by its name in the app's icon set (the look's Fluent icons: `folder_open`), which
/// the look reads back into the icon it draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct IconName(pub &'static str);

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

/// A key with the modifiers held, as egui names them: `command` is ⌘ on macOS and Ctrl
/// elsewhere; `ctrl` is the Control key where it is a key of its own (⌃ on macOS); `mac_cmd` is
/// macOS's ⌘ alone, for a chord only the Mac has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    pub key: Key,
    pub command: bool,
    pub alt: bool,
    pub shift: bool,
    pub ctrl: bool,
    pub mac_cmd: bool,
}
impl Chord {
    /// The chord of `key` with `modifiers`.
    #[must_use]
    pub const fn of(modifiers: Modifiers, key: Key) -> Chord {
        Chord {
            key,
            command: modifiers.command,
            alt: modifiers.alt,
            shift: modifiers.shift,
            ctrl: modifiers.ctrl,
            mac_cmd: modifiers.mac_cmd,
        }
    }

    /// The chord as egui's shortcut, with the same modifiers.
    #[must_use]
    pub const fn shortcut(self) -> KeyboardShortcut {
        KeyboardShortcut::new(
            Modifiers {
                alt: self.alt,
                ctrl: self.ctrl,
                shift: self.shift,
                mac_cmd: self.mac_cmd,
                command: self.command,
            },
            self.key,
        )
    }

    /// Whether `key` pressed with `modifiers` is this chord. Each modifier is matched exactly,
    /// so ⇧⌘G is not ⌘G, except ⇧ for a key that a layout may type with it (`+`, which is
    /// also its key typed without ⇧, `=`). A Control key held on macOS, where ⌘ is the command
    /// modifier, is a modifier no chord has unless the chord names it (`ctrl`); off macOS the
    /// command modifier is the Control key, so a chord of ⌃ alone takes it there.
    #[must_use]
    pub fn matches(&self, key: Key, modifiers: Modifiers) -> bool {
        let plus = matches!(self.key, Key::Plus);
        let shift = plus || modifiers.shift == self.shift;
        let control = match self.ctrl {
            true => modifiers.ctrl,
            false => modifiers.ctrl == (modifiers.command && !modifiers.mac_cmd),
        };
        let command = match (self.ctrl, self.command || self.mac_cmd) {
            (true, false) => !modifiers.command || (modifiers.ctrl && !modifiers.mac_cmd),
            (_, wanted) => modifiers.command == wanted,
        };
        let mac = !self.mac_cmd || modifiers.mac_cmd;
        (key == self.key || (plus && key == Key::Equals))
            && command
            && modifiers.alt == self.alt
            && shift
            && control
            && mac
    }
}

/// One way to give a command from the keyboard or the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// A key with modifiers.
    Chord(Chord),
    /// A press of the primary pointer button on the page.
    Click,
    /// A press on an element of the page shown that starts one of its trigger sequences, by
    /// the pointer or, from the keyboard, on the element's button.
    ShapeClick,
    /// A page number typed, then Return.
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

impl Input {
    /// The chord it is, if it is one.
    #[must_use]
    pub const fn chord(self) -> Option<Chord> {
        match self {
            Input::Chord(chord) => Some(chord),
            Input::Click
            | Input::ShapeClick
            | Input::NumberThenReturn
            | Input::Copy
            | Input::Paste => None,
        }
    }
}

/// The keys of the platform's copy ([`Input::Copy`]), as the sheet and the menus write them.
pub const CHORD_COPY: Chord = Chord {
    key: Key::C,
    command: true,
    alt: false,
    shift: false,
    ctrl: false,
    mac_cmd: false,
};

/// A row the operating system supplies to the macOS menu bar, under its own name and
/// shortcut; the app names it in the UI language.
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
/// One row of a menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuRow<C: 'static> {
    /// A command, under its menu name when it has one (`label`), with its shortcut when
    /// `shortcut`, and a check mark when it is on when `check`.
    Command {
        command: C,
        label: Option<TextKey>,
        shortcut: bool,
        check: bool,
    },
    /// A submenu under its name, with its own rows.
    Sub {
        title: TextKey,
        rows: &'static [MenuRow<C>],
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

/// A command the shared library gives every app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum CoreCommand {
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Find,
    NextResult,
    PreviousResult,
    ZoomIn,
    ZoomOut,
    ZoomFit,
    CommandSearch,
    Options,
    About,
    New,
    Open,
    OpenRecent,
    Save,
    SaveAs,
    ExportPdf,
    Close,
    NewWindow,
    NextWindow,
}

impl CoreCommand {
    /// How many shared commands there are.
    pub const COUNT: usize = CoreCommand::NextWindow as usize + 1;
}

/// A command of an app: one the shared library gives, or one of the product's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Command<P> {
    Core(CoreCommand),
    Product(P),
}

/// The table a window reads: every row of the app, its rows for the shared commands among its
/// own in the order the app lists them, each held over [`Command`].
pub struct CommandTable<P: 'static, X: 'static> {
    pub rows: &'static [CommandSpec<Command<P>, X>],
}

impl<P: Copy + Eq + 'static, X: 'static> CommandTable<P, X> {
    /// The row of `command`; `None` for a shared command the app gives no row.
    #[must_use]
    pub fn spec(&self, command: Command<P>) -> Option<&'static CommandSpec<Command<P>, X>> {
        self.rows.iter().find(|s| s.command == command)
    }

    /// The command whose identifier is `id`.
    #[must_use]
    pub fn from_id(&self, id: &str) -> Option<Command<P>> {
        self.rows.iter().find(|s| s.id == id).map(|s| s.command)
    }

    /// The first command `input` gives, in the table's order.
    #[must_use]
    pub fn for_input(&self, input: Input) -> Option<Command<P>> {
        self.rows
            .iter()
            .find(|s| s.inputs.contains(&input))
            .map(|s| s.command)
    }
}
