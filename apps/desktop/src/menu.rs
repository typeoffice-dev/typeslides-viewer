//! The macOS menu bar, built with `muda` from the viewer's menu table
//! ([`slideglance_viewer::commands::MENU_BAR`]). The app has one bar for all its windows (viewer.md
//! 「여러 창」): its rows are enabled and checked as the viewer of the window in front says, set
//! only where that changed, and a choice is handed to that window ([`MenuBar::take_choices`]),
//! which runs a command through the viewer's one entry point ([`Viewer::run`]), doing nothing
//! when it is disabled. Each command row carries the command's identifier, name and first chord.
//! The rows the system supplies take its names and shortcuts, and the help menu holds the
//! system's search. The bar is built again when the UI language changes. 「최근 사용한 파일
//! 열기」 is a submenu of the recent list's entries, filled again when the list changes; a choice
//! there opens that entry ([`Viewer::run_recent`]). The window menu ends in the list of the
//! app's windows, one row each under its title, the window in front checked.
//!
//! A chord a row carries is taken by the menu before the window sees it, so a key reaches
//! either the menu or the viewer's keyboard, never both.

use std::sync::mpsc::{Receiver, channel};

use eframe::egui::{self, Context, ViewportId};
use muda::accelerator::{Key as MenuKey, KeyAccelerator, Modifiers as MenuModifiers, NamedKey};
use muda::{
    CheckMenuItem, IsMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu,
};
use slideglance_viewer::Viewer;
use slideglance_viewer::commands::ViewerCommands;
use slideglance_viewer::commands::{Command, MENU_BAR, system_label};
use slideglance_viewer::dispatch::DispatchCore;
use typecore_commands::CoreCommand;
use typecore_commands::{Chord, MenuRole, MenuRow, SystemRow};
use typecore_l10n::Localizer;

/// One command row of the bar and what it was last set to.
struct Row {
    command: Command,
    item: Item,
    enabled: bool,
    checked: bool,
}

enum Item {
    Plain(MenuItem),
    Check(CheckMenuItem),
    Sub(Submenu),
}

/// The prefix of the identifiers of the recent submenu's rows, which end in the entry's index.
const RECENT_ID: &str = "open-recent:";

/// The prefix of the identifiers of the window list's rows, which end in the window's place in
/// the list.
const WINDOW_ID: &str = "window:";

/// A choice made on the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuChoice {
    /// A command row.
    Command(Command),
    /// The recent submenu's row of the entry at this index.
    Recent(usize),
    /// The window list's row at this place in the list.
    Window(usize),
}

/// What a row identifier chooses.
fn choice(id: &str) -> Option<MenuChoice> {
    if let Some(index) = recent_index(id) {
        return Some(MenuChoice::Recent(index));
    }
    if let Some(place) = id.strip_prefix(WINDOW_ID).and_then(|n| n.parse().ok()) {
        return Some(MenuChoice::Window(place));
    }
    Command::from_id(id).map(MenuChoice::Command)
}

/// One window as the window list names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedWindow {
    pub title: String,
    pub front: bool,
}

/// The identifier of the recent submenu's row for the entry `index`.
fn recent_id(index: usize) -> String {
    format!("{RECENT_ID}{index}")
}

/// The recent entry a row identifier names, if it is a row of the recent submenu.
fn recent_index(id: &str) -> Option<usize> {
    id.strip_prefix(RECENT_ID)?.parse().ok()
}

/// The menu bar the app shows and the choices made on it.
pub struct MenuBar {
    /// Kept so the system's menu stays the one built.
    _menu: Menu,
    rows: Vec<Row>,
    /// The window menu and where its window list starts in it.
    windows_menu: Option<(Submenu, usize)>,
    revision: u64,
    events: Receiver<MenuEvent>,
    /// The names the recent submenu lists, in the list's order.
    recent: Vec<String>,
    /// The windows the window list names, in its order.
    listed: Vec<ListedWindow>,
}

impl MenuBar {
    /// Builds the bar in `viewer`'s UI language and makes it the app's. A choice asks `ctx`
    /// for a frame of the app's first window, whose logic hands it to the window in front.
    ///
    /// # Errors
    ///
    /// What `muda` reports when a row cannot be added or its chord cannot be written.
    pub fn new(ctx: &Context, viewer: &Viewer) -> muda::Result<MenuBar> {
        let (sender, events) = channel();
        let ctx = ctx.clone();
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            if sender.send(event).is_ok() {
                ctx.request_repaint_of(ViewportId::ROOT);
            }
        }));
        let (menu, rows, windows_menu) = build(viewer.localizer())?;
        menu.init_for_nsapp();
        Ok(MenuBar {
            _menu: menu,
            rows,
            windows_menu,
            revision: viewer.localizer().revision(),
            events,
            recent: Vec::new(),
            listed: Vec::new(),
        })
    }

    /// The choices made on the bar since the last call, in the order they were made.
    pub fn take_choices(&mut self) -> Vec<MenuChoice> {
        self.events
            .try_iter()
            .filter_map(|event| choice(event.id().as_ref()))
            .collect()
    }

    /// Builds the bar again after a language switch, sets each row's enablement and check mark
    /// from `viewer`, the viewer of the window in front, and lists `windows`.
    ///
    /// # Errors
    ///
    /// What `muda` reports when the bar is built again or a row cannot be added.
    pub fn update(&mut self, viewer: &mut Viewer, windows: &[ListedWindow]) -> muda::Result<()> {
        let revision = viewer.localizer().revision();
        if needs_building_again(self.revision, revision) {
            let (menu, rows, windows_menu) = build(viewer.localizer())?;
            menu.init_for_nsapp();
            self._menu = menu;
            self.rows = rows;
            self.windows_menu = windows_menu;
            self.revision = revision;
            self.recent.clear();
            self.listed.clear();
        }
        if windows != self.listed.as_slice()
            && let Some((submenu, start)) = &self.windows_menu
        {
            while submenu.remove_at(*start).is_some() {}
            for (place, window) in windows.iter().enumerate() {
                let id = format!("{WINDOW_ID}{place}");
                let row = CheckMenuItem::with_id(id, &window.title, true, window.front, None);
                submenu.append(&row)?;
            }
            self.listed = windows.to_vec();
        }
        let rows = viewer.recent_rows();
        let names: Vec<String> = rows.iter().map(|r| r.name.clone()).collect();
        if names != self.recent
            && let Some(submenu) = self.rows.iter().find_map(|row| match &row.item {
                Item::Sub(submenu) => Some(submenu),
                _ => None,
            })
        {
            while submenu.remove_at(0).is_some() {}
            for (index, name) in names.iter().enumerate() {
                submenu.append(&MenuItem::with_id(recent_id(index), name, true, None))?;
            }
            self.recent = names;
        }
        for row in &mut self.rows {
            let enabled = viewer.enabled(row.command);
            let checked = viewer.checked(row.command);
            if enabled != row.enabled {
                match &row.item {
                    Item::Plain(item) => item.set_enabled(enabled),
                    Item::Check(item) => item.set_enabled(enabled),
                    Item::Sub(submenu) => submenu.set_enabled(enabled),
                }
                row.enabled = enabled;
            }
            if let Item::Check(item) = &row.item {
                // A choice toggles the mark itself; the viewer's state decides it.
                if checked != row.checked || item.is_checked() != checked {
                    item.set_checked(checked);
                }
            }
            row.checked = checked;
        }
        Ok(())
    }
}

/// The menus' titles in `l10n`'s language, in the order of [`MENU_BAR`].
fn titles(l10n: &Localizer) -> Vec<String> {
    MENU_BAR
        .iter()
        .map(|spec| l10n.text(spec.title).as_str().to_owned())
        .collect()
}

/// Whether the bar built for `built` is built again for `now`: the localizer's revision, which a
/// language switch moves, is what asks for it.
fn needs_building_again(built: u64, now: u64) -> bool {
    built != now
}

/// The bar of [`MENU_BAR`] in `l10n`'s language, every command row disabled until the first
/// [`MenuBar::update`] sets it, and the menu that ends in the window list with where the list
/// starts in it.
type Built = (Menu, Vec<Row>, Option<(Submenu, usize)>);

fn build(l10n: &Localizer) -> muda::Result<Built> {
    let menu = Menu::new();
    let mut rows = Vec::new();
    let mut windows_menu = None;
    for (spec, title) in MENU_BAR.iter().zip(titles(l10n)) {
        let submenu = Submenu::new(&title, true);
        append_rows(l10n, &submenu, spec.rows, &mut rows, &mut windows_menu)?;
        // The window menu lists the windows itself, so it is not given to the system, which
        // would list them a second time.
        match spec.role {
            MenuRole::Help => submenu.set_as_help_menu_for_nsapp(),
            MenuRole::App | MenuRole::Plain | MenuRole::Window => {}
        }
        menu.append(&submenu as &dyn IsMenuItem)?;
    }
    Ok((menu, rows, windows_menu))
}

/// The rows `rows` appended to `submenu` in `l10n`'s language, a submenu row with its own rows;
/// each command row is added to `out`, and the menu that ends in the window list is written to
/// `windows_menu` with where the list starts in it.
fn append_rows(
    l10n: &Localizer,
    submenu: &Submenu,
    rows: &'static [MenuRow<Command>],
    out: &mut Vec<Row>,
    windows_menu: &mut Option<(Submenu, usize)>,
) -> muda::Result<()> {
    for row in rows {
        match *row {
            MenuRow::Command {
                command,
                label,
                shortcut,
                check,
            } => {
                let cmd = command.spec();
                if !cmd.on_this_platform() {
                    continue;
                }
                let text = l10n.text(label.unwrap_or(cmd.label));
                let id = MenuId::new(command.id());
                let accelerator = match shortcut {
                    true => cmd.menu_chord().and_then(accelerator),
                    false => None,
                };
                let item = match (command, check) {
                    (Command::Core(CoreCommand::OpenRecent), _) => {
                        let recent = Submenu::with_id(id, text.as_str(), false);
                        submenu.append(&recent)?;
                        Item::Sub(recent)
                    }
                    (_, true) => {
                        let item = CheckMenuItem::with_id(id, text.as_str(), false, false, None);
                        item.set_key_accelerator(accelerator)?;
                        submenu.append(&item)?;
                        Item::Check(item)
                    }
                    (_, false) => {
                        let item = MenuItem::with_id(id, text.as_str(), false, None);
                        item.set_key_accelerator(accelerator)?;
                        submenu.append(&item)?;
                        Item::Plain(item)
                    }
                };
                out.push(Row {
                    command,
                    item,
                    enabled: false,
                    checked: false,
                });
            }
            MenuRow::Separator => submenu.append(&PredefinedMenuItem::separator())?,
            MenuRow::System(system) => submenu.append(&system_row(l10n, system))?,
            MenuRow::Windows => *windows_menu = Some((submenu.clone(), submenu.items().len())),
            MenuRow::Sub { title, rows } => {
                let sub = Submenu::new(l10n.text(title).as_str(), true);
                append_rows(l10n, &sub, rows, out, windows_menu)?;
                submenu.append(&sub)?;
            }
        }
    }
    Ok(())
}

/// The row the system supplies for `row`, under its name in `l10n`'s language.
fn system_row(l10n: &Localizer, row: SystemRow) -> PredefinedMenuItem {
    let text = l10n.text(system_label(row));
    let text = Some(text.as_str());
    match row {
        SystemRow::Services => PredefinedMenuItem::services(text),
        SystemRow::Hide => PredefinedMenuItem::hide(text),
        SystemRow::HideOthers => PredefinedMenuItem::hide_others(text),
        SystemRow::ShowAll => PredefinedMenuItem::show_all(text),
        SystemRow::Quit => PredefinedMenuItem::quit(text),
        SystemRow::Minimize => PredefinedMenuItem::minimize(text),
        SystemRow::Zoom => PredefinedMenuItem::zoom(text),
    }
}

/// `chord` as the menu's key equivalent; `None` for a key a menu cannot carry.
fn accelerator(chord: &Chord) -> Option<KeyAccelerator> {
    let key = match chord.key {
        egui::Key::Enter => MenuKey::Named(NamedKey::Enter),
        egui::Key::Escape => MenuKey::Named(NamedKey::Escape),
        egui::Key::Backspace => MenuKey::Named(NamedKey::Backspace),
        egui::Key::ArrowUp => MenuKey::Named(NamedKey::ArrowUp),
        egui::Key::ArrowDown => MenuKey::Named(NamedKey::ArrowDown),
        egui::Key::ArrowLeft => MenuKey::Named(NamedKey::ArrowLeft),
        egui::Key::ArrowRight => MenuKey::Named(NamedKey::ArrowRight),
        egui::Key::Home => MenuKey::Named(NamedKey::Home),
        egui::Key::End => MenuKey::Named(NamedKey::End),
        egui::Key::PageUp => MenuKey::Named(NamedKey::PageUp),
        egui::Key::PageDown => MenuKey::Named(NamedKey::PageDown),
        egui::Key::Space => MenuKey::Character(" ".to_string()),
        egui::Key::Plus => MenuKey::Character("+".to_string()),
        egui::Key::Minus => MenuKey::Character("-".to_string()),
        other => {
            let name = other.symbol_or_name();
            if name.chars().count() != 1 {
                return None;
            }
            MenuKey::Character(name.to_lowercase())
        }
    };
    let mut modifiers = MenuModifiers::empty();
    if chord.command {
        modifiers |= MenuModifiers::META;
    }
    if chord.alt {
        modifiers |= MenuModifiers::ALT;
    }
    if chord.shift {
        modifiers |= MenuModifiers::SHIFT;
    }
    Some(KeyAccelerator::new(modifiers, key))
}

#[cfg(test)]
mod tests {
    use slideglance_viewer::commands::{MENU_BAR, ViewerCommands};
    use slideglance_viewer::resources;
    use typecore_commands::MenuRow;
    use typecore_l10n::{Language, Localizer};

    use super::{
        MenuChoice, WINDOW_ID, accelerator, choice, needs_building_again, recent_id, recent_index,
        titles,
    };

    /// A row of the recent submenu names its entry, and no command's row reads as one.
    #[test]
    fn a_recent_row_names_its_entry_and_no_command_row_is_one() {
        for index in [0, 1, 19] {
            assert_eq!(recent_index(&recent_id(index)), Some(index));
            assert_eq!(choice(&recent_id(index)), Some(MenuChoice::Recent(index)));
            assert_eq!(
                choice(&format!("{WINDOW_ID}{index}")),
                Some(MenuChoice::Window(index))
            );
        }
        for spec in MENU_BAR {
            for row in spec.rows {
                if let MenuRow::Command { command, .. } = row {
                    assert_eq!(recent_index(command.id()), None, "{command:?}");
                }
            }
        }
    }

    /// Every command row that shows a shortcut carries the command's first chord.
    #[test]
    fn every_menu_shortcut_is_a_key_equivalent() {
        for spec in MENU_BAR {
            for row in spec.rows {
                if let MenuRow::Command {
                    command,
                    shortcut: true,
                    ..
                } = row
                    && let Some(chord) = command.spec().menu_chord()
                {
                    assert!(accelerator(chord).is_some(), "{command:?}");
                }
            }
        }
    }

    /// The menus are titled in the language of the viewer's localizer, and a language switch moves
    /// the localizer's revision, which is what makes the bar again.
    #[test]
    fn the_bar_is_named_in_the_ui_language_and_a_switch_builds_it_again() {
        let english = Localizer::new(Language::English, &resources());
        let korean = Localizer::new(Language::Korean, &resources());
        let (in_english, in_korean) = (titles(&english), titles(&korean));
        assert_eq!(in_english.len(), MENU_BAR.len());
        for (spec, title) in MENU_BAR.iter().zip(&in_english) {
            assert_eq!(title, english.text(spec.title).as_str());
        }
        assert_ne!(in_english, in_korean, "a language switch renames the menus");

        let mut l10n = Localizer::new(Language::English, &resources());
        let before = l10n.revision();
        assert!(!needs_building_again(before, l10n.revision()));
        l10n.set_language(Language::Korean);
        assert!(needs_building_again(before, l10n.revision()));
        assert_eq!(titles(&l10n), in_korean);
    }
}
