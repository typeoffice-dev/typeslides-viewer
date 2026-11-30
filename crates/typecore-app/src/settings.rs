//! The viewer's settings: what a user chose in the settings page, applied at once and kept in
//! the app data ([`crate::app_data`]) in two documents.
//!
//! - [`DisplayLanguage`] (`language.json`): the UI language, `null` for the system language.
//!   The editor reads and writes the same document, so the language is one value for both apps;
//!   the document is `typecore-apphost`'s.
//! - [`Settings`] (`settings.json`): the viewer's own values. A value only appears here when a
//!   part of the viewer reads it; the settings page shows no setting before something does.
//!
//! Both are JSON with a schema version. A copy that does not read or holds an older schema is
//! answered with the defaults and the reason on an information bar; a copy a newer app wrote
//! is answered with the defaults too but is never overwritten ([`crate::app_data`]).

use serde::{Deserialize, Serialize};
pub use typecore_apphost::language::{DisplayLanguage, LANGUAGE_FILE, LANGUAGE_SCHEMA};
use typecore_l10n::{Key, Language, Message, choose};
use typecore_look::form::StatusBarSize;
use typecore_look::icons::Icon;

use crate::App;
use crate::AppCore;
use crate::app_data::Notified;
use crate::hooks::AppHooks;
use crate::keys;
use crate::texts::AppTexts;
use typecore_apphost::app_data::Fallback;

/// How many recent documents the start page may show: the counts the settings offer.
pub const RECENT_COUNTS: [usize; 3] = [5, 10, 20];

/// The count the start page shows until the settings say otherwise.
pub const DEFAULT_RECENT_COUNT: usize = 10;

impl Notified for DisplayLanguage {
    fn fallback_message(fallback: &Fallback, _texts: &AppTexts) -> Message {
        reset_message(fallback)
    }

    fn unsaved_message(_texts: &AppTexts) -> Message {
        Message::from(keys::VIEWER_SETTINGS_UNSAVED_MESSAGE)
    }
}

/// What the viewer shows when it starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Startup {
    /// The start page.
    #[default]
    StartPage,
    /// The document opened last.
    #[serde(rename = "last-presentation")]
    LastDocument,
}

/// Where the export dialog starts its location.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PdfFolder {
    /// The folder the last PDF was saved in.
    #[default]
    Last,
    /// The user's documents folder.
    Documents,
    /// The folder the document's own folder is in.
    Beside,
}

/// Which theme the app's screens are drawn in (viewer.md 「설정」 일반 › 모양), shared with the
/// editor's options.
pub use typecore_apphost::appearance::Appearance;

/// How a show plays the steps' animations and the transitions between pages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Motion {
    /// Plays them.
    Play,
    /// Draws each step at its end and shows the next page without a transition.
    Reduce,
    /// Reduces them when the system asks for reduced motion.
    #[default]
    System,
}

/// The values of an app's settings the shared app reads: its look, what it opens at start, the
/// recent list, where an export goes, motion, fonts, the status bar and the accessibility
/// choices. The settings file is the app's own document; the shared app never writes it.
pub trait AppSettings {
    /// 「어둡게 모드 끄기」.
    fn appearance(&self) -> Appearance;
    /// 「시작할 때」.
    fn startup(&self) -> Startup;
    /// How many recent documents the start page shows.
    fn recent_count(&self) -> usize;
    /// Where the export dialog's location starts.
    fn pdf_folder(&self) -> PdfFolder;
    /// Whether an exported file is opened once written.
    fn pdf_open(&self) -> bool;
    /// Whether motion plays, follows the system or is reduced.
    fn motion(&self) -> Motion;
    /// Whether the fonts installed on the machine are read.
    fn installed_fonts(&self) -> bool;
    /// Whether changes made to the open document from outside are drawn as they come; when
    /// off they wait for the user to apply them.
    fn auto_apply(&self) -> bool;
    /// The status bar's size.
    fn status_bar(&self) -> StatusBarSize;
    /// Whether a screen reader is told the document's words in reading order; when off it is
    /// told the names of the buttons and fields only.
    fn announce(&self) -> bool;
    /// Whether the focus ring is drawn after a press too, not only after the keyboard moved
    /// the focus.
    fn focus_always(&self) -> bool;
}

/// The bar sentence for a document read as its defaults: another version's copy and one that
/// does not read are told apart.
pub fn reset_message(fallback: &Fallback) -> Message {
    match fallback {
        Fallback::Older { .. } | Fallback::Newer { .. } => {
            Message::from(keys::VIEWER_SETTINGS_RESET_VERSION_MESSAGE)
        }
        Fallback::Damaged(_) | Fallback::Unreadable(_) => {
            Message::from(keys::VIEWER_SETTINGS_RESET_MESSAGE)
        }
    }
}

/// A section of the settings page: the app's own, or one of the product's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Section {
    /// Language, start-up and the recent list.
    General,
    /// Whether the fonts installed on the machine are read (desktop).
    Fonts,
    /// How motion plays and what a screen reader is told.
    Accessibility,
    /// The app's name, version and licenses.
    About,
    /// A section of the product's own settings.
    Product(ProductSection),
}

/// A section of the product's own settings: its number, its name in the menu and its icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ProductSection {
    /// The number the product reads the section by.
    pub id: u8,
    /// The section's name.
    pub label: Key,
    /// The section's icon in the menu.
    pub icon: Icon,
}

/// The app's code of this module, written over what the product hands it ([`AppHooks`]).
pub trait SettingsCore: AppHooks {
    /// Whether a show draws each step at its end and no transition: the settings say so, or
    /// they follow the system and the system asks for it. A system the app could not read
    /// plays them.
    #[must_use]
    fn reduced_motion(&self) -> bool {
        match self.app_settings().motion() {
            Motion::Play => false,
            Motion::Reduce => true,
            Motion::System => self.app().system_motion.unwrap_or(false),
        }
    }

    /// Shows as many recent documents on the start page as the settings say.
    fn apply_recent_count(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let count = self.app_settings().recent_count();
            self.app_mut().set_recent_shown(count);
        }
    }

    /// Gives the system's languages, most wanted first (desktop: `sys-locale`, web:
    /// `navigator.languages`), and shows the UI in the language the user chose, or in the one
    /// they give when the user chose none.
    fn set_system_languages(&mut self, languages: Vec<String>) {
        self.app_mut().system_languages = languages;
        self.apply_language();
    }

    /// Reads the settings and the display language from the app data and applies them.
    fn settings_loaded(&mut self) {
        self.load_settings();
        self.app_mut().language_choice = self.app_mut().data_loaded::<DisplayLanguage>();
        // An app that gave no system languages and has no language chosen keeps the language
        // it set ([`Viewer::set_language`]).
        if self.app_mut().language_choice.chosen().is_some()
            || !self.app_mut().system_languages.is_empty()
        {
            self.apply_language();
        }
        self.apply_recent_count();
    }

    /// Shows the UI in the language chosen, else the system's.
    fn apply_language(&mut self) {
        let language = self
            .app_mut()
            .language_choice
            .chosen()
            .unwrap_or_else(|| self.app_mut().system_language());
        if self.app_mut().language() != language {
            self.set_language(language);
        }
    }

    /// Chooses the display language, `None` for the system language: shown from the next
    /// frame and kept in the app data.
    fn choose_language(&mut self, language: Option<Language>) {
        let chosen = DisplayLanguage::of(language);
        if chosen == self.app_mut().language_choice {
            return;
        }
        self.app_mut().language_choice = chosen;
        self.apply_language();
        #[cfg(target_os = "macos")]
        {
            self.app_mut().restart_notice = true;
        }
        let saved = self.app_mut().language_choice.clone();
        self.app_mut().data_saved(&saved);
    }

    /// Whether the system asks for reduced motion, as the app reads it from the system's
    /// accessibility settings (desktop: the operating system's 「동작 줄이기」, web:
    /// `prefers-reduced-motion`); a show playing when it changes follows at once.
    fn set_system_motion(&mut self, reduce: bool) {
        if self.app_mut().system_motion == Some(reduce) {
            return;
        }
        self.app_mut().system_motion = Some(reduce);
        if self.app_settings().motion() == Motion::System {
            self.motion_changed();
        }
    }
}

impl<H: AppHooks + ?Sized> SettingsCore for H {}

impl App {
    /// The language the user chose, `None` for the system language.
    #[must_use]
    pub fn chosen_language(&self) -> Option<Language> {
        self.language_choice.chosen()
    }

    /// The language the system's languages give ([`Viewer::set_system_languages`]).
    #[must_use]
    pub fn system_language(&self) -> Language {
        choose(self.system_languages.iter().map(String::as_str))
    }

    /// Whether the main input is touch, as the app reads it (web: `pointer: coarse`): the
    /// widgets that have touch sizes take them.
    pub fn set_touch_input(&mut self, touch: bool) {
        self.window_form.set_touch_input(touch);
    }

    /// Whether the device has a pointer next to touch, as the app reads it (web:
    /// `any-pointer: fine`; a desktop window has one). The setting only a pointer uses, 「쇼 도구
    /// 표시」, shows only then. A viewer starts as if it had one.
    pub fn set_pointer_device(&mut self, pointer: bool) {
        self.pointer_device = pointer;
    }

    /// Whether the device has a pointer.
    #[must_use]
    pub fn pointer_device(&self) -> bool {
        self.pointer_device
    }

    /// Whether the main input is touch.
    #[must_use]
    pub fn touch_input(&self) -> bool {
        self.window_form.touch_input()
    }
}
