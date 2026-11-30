//! The macOS menu bar, built with `muda` from the product's menu table ([`MenuTable`]). The app
//! has one bar for all its windows (viewer.md 「여러 창」): its rows are enabled and checked as the
//! app of the window in front says, set only where that changed, and a choice is handed to that
//! window ([`MenuBar::take_choices`]), which runs a command through the app's one entry point,
//! doing nothing when it is disabled. Each command row carries the command's identifier, name and first chord.
//! The rows the system supplies take its names and shortcuts, and the help menu holds the
//! system's search. The bar is built again when the UI language changes. 「최근 사용한 파일
//! 열기」 is a submenu of the recent list's entries, filled again when the list changes; a choice
//! there opens that entry. The window menu ends in the list of the
//! app's windows, one row each under its title, the window in front checked.
//!
//! A chord a row carries is taken by the menu before the window sees it, so a key reaches
//! either the menu or the app's keyboard, never both.

use std::sync::mpsc::{Receiver, channel};

use eframe::egui::{self, Context, ViewportId};
use muda::accelerator::{Key as MenuKey, KeyAccelerator, Modifiers as MenuModifiers, NamedKey};
use muda::{
    CheckMenuItem, IsMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu,
};
use typecore_app::dispatch::DispatchCore;
use typecore_app::hooks::AppHooks;
use typecore_commands::{Chord, Command, CoreCommand, MenuRole, MenuRow, MenuSpec, SystemRow};
use typecore_l10n::{Key, Localizer};

/// The product's menu bar: its menus in order, and the names of the rows the system supplies.
pub struct MenuTable<C: 'static> {
    /// The menus, each with its rows.
    pub bar: &'static [MenuSpec<Command<C>>],
    /// The name of a row the system supplies.
    pub system_label: fn(SystemRow) -> Key,
}

/// Why a menu bar could not be built.
#[derive(Debug)]
pub enum MenuError {
    /// The system refused a row or its key equivalent.
    System(muda::Error),
    /// The command `id`'s row shows a shortcut no menu can carry as a key equivalent.
    NotKeyEquivalent(&'static str),
}

impl From<muda::Error> for MenuError {
    fn from(error: muda::Error) -> Self {
        MenuError::System(error)
    }
}

impl<C: Copy + Eq + 'static> MenuTable<C> {
    /// Checks that every row of the bar that shows a shortcut can carry it as the menu's key
    /// equivalent, as `app` names the rows' commands: what building the bar asks first.
    ///
    /// # Errors
    ///
    /// The first command whose shortcut no menu can carry.
    pub fn check<H: AppHooks<Command = C>>(&self, app: &H) -> Result<(), MenuError> {
        fn check_rows<H: AppHooks>(
            app: &H,
            rows: &'static [MenuRow<Command<H::Command>>],
        ) -> Result<(), MenuError> {
            for row in rows {
                match *row {
                    MenuRow::Command {
                        command,
                        shortcut: true,
                        ..
                    } => {
                        let spec = app.command_spec(command);
                        if let Some(chord) = spec.menu_chord()
                            && accelerator(chord).is_none()
                        {
                            return Err(MenuError::NotKeyEquivalent(spec.id));
                        }
                    }
                    MenuRow::Sub { rows: sub, .. } => check_rows(app, sub)?,
                    _ => {}
                }
            }
            Ok(())
        }
        for spec in self.bar {
            check_rows(app, spec.rows)?;
        }
        Ok(())
    }
}

/// One command row of the bar and what it was last set to.
struct Row<C> {
    command: Command<C>,
    /// The command's identifier, which its row carries.
    id: &'static str,
    item: Item,
    enabled: bool,
    checked: bool,
}

enum Item {
    Plain(MenuItem),
    Check(CheckMenuItem),
    Sub(Submenu),
}

/// The prefix of the identifiers of the recent submenu's rows, which end in the entry's index; no
/// command's identifier holds its `:`.
const RECENT_ID: &str = "open-recent:";

/// The prefix of the identifiers of the window list's rows, which end in the window's place in
/// the list; no command's identifier holds its `:`.
const WINDOW_ID: &str = "window:";

/// A choice made on the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuChoice<C> {
    /// A command row.
    Command(Command<C>),
    /// The recent submenu's row of the entry at this index.
    Recent(usize),
    /// The window list's row at this place in the list.
    Window(usize),
}

/// What a row identifier chooses among the command rows `rows`.
fn choice<C: Copy>(id: &str, rows: &[Row<C>]) -> Option<MenuChoice<C>> {
    if let Some(index) = recent_index(id) {
        return Some(MenuChoice::Recent(index));
    }
    if let Some(place) = id.strip_prefix(WINDOW_ID).and_then(|n| n.parse().ok()) {
        return Some(MenuChoice::Window(place));
    }
    rows.iter()
        .find(|row| row.id == id)
        .map(|row| MenuChoice::Command(row.command))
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
pub struct MenuBar<C: 'static> {
    /// Kept so the system's menu stays the one built.
    _menu: Menu,
    table: MenuTable<C>,
    rows: Vec<Row<C>>,
    /// The window menu and where its window list starts in it.
    windows_menu: Option<(Submenu, usize)>,
    revision: u64,
    events: Receiver<MenuEvent>,
    /// The names the recent submenu lists, in the list's order.
    recent: Vec<String>,
    /// The windows the window list names, in its order.
    listed: Vec<ListedWindow>,
}

impl<C: Copy + Eq + 'static> MenuBar<C> {
    /// Builds the bar of `table` in `app`'s UI language and makes it the app's. A choice asks
    /// `ctx` for a frame of the app's first window, whose logic hands it to the window in front.
    ///
    /// # Errors
    ///
    /// A row whose shortcut no menu can carry, or what `muda` reports when a row cannot be
    /// added or its chord cannot be written.
    pub fn new<H: AppHooks<Command = C>>(
        ctx: &Context,
        app: &H,
        table: MenuTable<C>,
    ) -> Result<MenuBar<C>, MenuError> {
        let (sender, events) = channel();
        let ctx = ctx.clone();
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            if sender.send(event).is_ok() {
                ctx.request_repaint_of(ViewportId::ROOT);
            }
        }));
        let (menu, rows, windows_menu) = build(app, &table)?;
        menu.init_for_nsapp();
        Ok(MenuBar {
            _menu: menu,
            table,
            rows,
            windows_menu,
            revision: app.app().localizer().revision(),
            events,
            recent: Vec::new(),
            listed: Vec::new(),
        })
    }

    /// The choices made on the bar since the last call, in the order they were made.
    pub fn take_choices(&mut self) -> Vec<MenuChoice<C>> {
        self.events
            .try_iter()
            .filter_map(|event| choice(event.id().as_ref(), &self.rows))
            .collect()
    }

    /// Builds the bar again after a language switch, sets each row's enablement and check mark
    /// from `app`, the app of the window in front, and lists `windows`.
    ///
    /// # Errors
    ///
    /// A row whose shortcut no menu can carry, or what `muda` reports when the bar is built
    /// again or a row cannot be added.
    pub fn update<H: AppHooks<Command = C>>(
        &mut self,
        app: &mut H,
        windows: &[ListedWindow],
    ) -> Result<(), MenuError> {
        let revision = app.app().localizer().revision();
        if needs_building_again(self.revision, revision) {
            let (menu, rows, windows_menu) = build(app, &self.table)?;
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
        let rows = app.app_mut().recent_rows();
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
            let enabled = app.enabled(row.command);
            let checked = app.checked(row.command);
            if enabled != row.enabled {
                match &row.item {
                    Item::Plain(item) => item.set_enabled(enabled),
                    Item::Check(item) => item.set_enabled(enabled),
                    Item::Sub(submenu) => submenu.set_enabled(enabled),
                }
                row.enabled = enabled;
            }
            if let Item::Check(item) = &row.item {
                // A choice toggles the mark itself; the app's state decides it.
                if checked != row.checked || item.is_checked() != checked {
                    item.set_checked(checked);
                }
            }
            row.checked = checked;
        }
        Ok(())
    }
}

/// The menus' titles of `bar` in `l10n`'s language, in its order.
fn titles<C>(l10n: &Localizer, bar: &[MenuSpec<Command<C>>]) -> Vec<String> {
    bar.iter()
        .map(|spec| l10n.text(spec.title).as_str().to_owned())
        .collect()
}

/// Whether the bar built for `built` is built again for `now`: the localizer's revision, which a
/// language switch moves, is what asks for it.
fn needs_building_again(built: u64, now: u64) -> bool {
    built != now
}

/// The bar of `table` in `app`'s language, every command row disabled until the first
/// [`MenuBar::update`] sets it, and the menu that ends in the window list with where the list
/// starts in it.
type Built<C> = (Menu, Vec<Row<C>>, Option<(Submenu, usize)>);

fn build<H: AppHooks>(
    app: &H,
    table: &MenuTable<H::Command>,
) -> Result<Built<H::Command>, MenuError> {
    table.check(app)?;
    let l10n = app.app().localizer();
    let menu = Menu::new();
    let mut rows = Vec::new();
    let mut windows_menu = None;
    for (spec, title) in table.bar.iter().zip(titles(l10n, table.bar)) {
        let submenu = Submenu::new(&title, true);
        let mut append = Append {
            app,
            l10n,
            system_label: table.system_label,
            out: &mut rows,
            windows_menu: &mut windows_menu,
        };
        append.rows(&submenu, spec.rows)?;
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

/// What the rows of a menu are appended with: the app whose commands they run, the language,
/// the command rows added so far and the menu that ends in the window list.
struct Append<'a, H: AppHooks> {
    app: &'a H,
    l10n: &'a Localizer,
    system_label: fn(SystemRow) -> Key,
    out: &'a mut Vec<Row<H::Command>>,
    windows_menu: &'a mut Option<(Submenu, usize)>,
}

impl<H: AppHooks> Append<'_, H> {
    /// The rows `rows` appended to `submenu` in the language, a submenu row with its own rows;
    /// each command row is added to `out`, and the menu that ends in the window list is written
    /// to `windows_menu` with where the list starts in it.
    fn rows(
        &mut self,
        submenu: &Submenu,
        rows: &'static [MenuRow<Command<H::Command>>],
    ) -> muda::Result<()> {
        let l10n = self.l10n;
        for row in rows {
            match *row {
                MenuRow::Command {
                    command,
                    label,
                    shortcut,
                    check,
                } => {
                    let cmd = self.app.command_spec(command);
                    if !cmd.on_this_platform() {
                        continue;
                    }
                    let text = l10n.text(label.unwrap_or(cmd.label));
                    let id = MenuId::new(cmd.id);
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
                            let item =
                                CheckMenuItem::with_id(id, text.as_str(), false, false, None);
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
                    self.out.push(Row {
                        command,
                        id: cmd.id,
                        item,
                        enabled: false,
                        checked: false,
                    });
                }
                MenuRow::Separator => submenu.append(&PredefinedMenuItem::separator())?,
                MenuRow::System(system) => {
                    submenu.append(&system_row(l10n, (self.system_label)(system), system))?;
                }
                MenuRow::Windows => {
                    *self.windows_menu = Some((submenu.clone(), submenu.items().len()));
                }
                MenuRow::Sub { title, rows } => {
                    let sub = Submenu::new(l10n.text(title).as_str(), true);
                    self.rows(&sub, rows)?;
                    submenu.append(&sub)?;
                }
            }
        }
        Ok(())
    }
}

/// The row the system supplies for `row`, under its name `label` in `l10n`'s language.
fn system_row(l10n: &Localizer, label: Key, row: SystemRow) -> PredefinedMenuItem {
    let text = l10n.text(label);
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
    use super::{WINDOW_ID, needs_building_again, recent_id, recent_index};

    /// A row of the recent submenu names its entry, and a row of the window list its place.
    #[test]
    fn a_recent_row_names_its_entry_and_a_window_row_its_place() {
        for index in [0, 1, 19] {
            assert_eq!(recent_index(&recent_id(index)), Some(index));
            assert_eq!(recent_index(&format!("{WINDOW_ID}{index}")), None);
        }
        assert_eq!(recent_index("next-page"), None);
    }

    /// A language switch moves the localizer's revision, which is what makes the bar again.
    #[test]
    fn a_new_revision_builds_the_bar_again() {
        assert!(!needs_building_again(3, 3));
        assert!(needs_building_again(3, 4));
    }
}
