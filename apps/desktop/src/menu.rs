//! The macOS menu bar, built with `muda` from the viewer's menu table
//! ([`slideglance_viewer::commands::MENU_BAR`]). Each command row carries the command's
//! identifier, name and first chord, and a choice runs the command through the viewer's one
//! entry point ([`Viewer::run`]), which does nothing when it is disabled. Before each frame
//! the rows are enabled and checked as the viewer says, set only where that changed. The rows
//! the system supplies take its names and shortcuts; the window menu lists the windows and
//! the help menu holds the system's search. The bar is built again when the UI language
//! changes. 「최근 사용한 파일 열기」 is a submenu of the recent list's entries, filled again
//! when the list changes; a choice there opens that entry ([`Viewer::run_recent`]).
//!
//! A chord a row carries is taken by the menu before the window sees it, so a key reaches
//! either the menu or the viewer's keyboard, never both.

use std::sync::mpsc::{Receiver, channel};

use eframe::egui::{self, Context};
use muda::accelerator::{Key as MenuKey, KeyAccelerator, Modifiers as MenuModifiers, NamedKey};
use muda::{
    CheckMenuItem, IsMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu,
};
use slideglance_l10n::Localizer;
use slideglance_viewer::Viewer;
use slideglance_viewer::commands::{Chord, Command, MENU_BAR, MenuRole, MenuRow, SystemRow};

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
    revision: u64,
    events: Receiver<MenuEvent>,
    /// The names the recent submenu lists, in the list's order.
    recent: Vec<String>,
}

impl MenuBar {
    /// Builds the bar in `viewer`'s UI language and makes it the app's. A choice asks `ctx`
    /// for a frame, which runs it.
    ///
    /// # Errors
    ///
    /// What `muda` reports when a row cannot be added or its chord cannot be written.
    pub fn new(ctx: &Context, viewer: &Viewer) -> muda::Result<MenuBar> {
        let (sender, events) = channel();
        let ctx = ctx.clone();
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            if sender.send(event).is_ok() {
                ctx.request_repaint();
            }
        }));
        let (menu, rows) = build(viewer.localizer())?;
        menu.init_for_nsapp();
        Ok(MenuBar {
            _menu: menu,
            rows,
            revision: viewer.localizer().revision(),
            events,
            recent: Vec::new(),
        })
    }

    /// Runs the commands chosen since the last frame, builds the bar again after a language
    /// switch and sets each row's enablement and check mark from `viewer`.
    ///
    /// # Errors
    ///
    /// What `muda` reports when the bar is built again.
    pub fn update(&mut self, ctx: &Context, viewer: &mut Viewer) -> muda::Result<()> {
        while let Ok(event) = self.events.try_recv() {
            let id = event.id().as_ref();
            if let Some(index) = recent_index(id) {
                viewer.run_recent(index);
            } else if let Some(command) = Command::from_id(id) {
                viewer.run(ctx, command);
            }
        }
        let revision = viewer.localizer().revision();
        if revision != self.revision {
            let (menu, rows) = build(viewer.localizer())?;
            menu.init_for_nsapp();
            self._menu = menu;
            self.rows = rows;
            self.revision = revision;
            self.recent.clear();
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

/// The bar of [`MENU_BAR`] in `l10n`'s language, every command row disabled until the first
/// [`MenuBar::update`] sets it.
fn build(l10n: &Localizer) -> muda::Result<(Menu, Vec<Row>)> {
    let menu = Menu::new();
    let mut rows = Vec::new();
    for spec in MENU_BAR {
        let submenu = Submenu::new(l10n.text(spec.title).as_str(), true);
        for row in spec.rows {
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
                        true => cmd.chords().next().and_then(accelerator),
                        false => None,
                    };
                    let item = match (command, check) {
                        (Command::OpenRecent, _) => {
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
                    rows.push(Row {
                        command,
                        item,
                        enabled: false,
                        checked: false,
                    });
                }
                MenuRow::Separator => submenu.append(&PredefinedMenuItem::separator())?,
                MenuRow::System(system) => submenu.append(&system_row(l10n, system))?,
            }
        }
        match spec.role {
            MenuRole::Window => submenu.set_as_windows_menu_for_nsapp(),
            MenuRole::Help => submenu.set_as_help_menu_for_nsapp(),
            MenuRole::App | MenuRole::Plain => {}
        }
        menu.append(&submenu as &dyn IsMenuItem)?;
    }
    Ok((menu, rows))
}

/// The row the system supplies for `row`, under its name in `l10n`'s language.
fn system_row(l10n: &Localizer, row: SystemRow) -> PredefinedMenuItem {
    let text = l10n.text(row.label());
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
    use slideglance_viewer::commands::{MENU_BAR, MenuRow};

    use super::{accelerator, recent_id, recent_index};

    /// A row of the recent submenu names its entry, and no command's row reads as one.
    #[test]
    fn a_recent_row_names_its_entry_and_no_command_row_is_one() {
        for index in [0, 1, 19] {
            assert_eq!(recent_index(&recent_id(index)), Some(index));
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
                    && let Some(chord) = command.spec().chords().next()
                {
                    assert!(accelerator(chord).is_some(), "{command:?}");
                }
            }
        }
    }
}
