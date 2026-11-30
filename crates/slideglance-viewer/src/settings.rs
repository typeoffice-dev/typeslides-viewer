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
use slideglance_panels::show::ShowPrefs;
pub use slideglance_panels::show::prefs::{
    BarPlace, BarSize, DrawBars, Edge, EraserSize, InkColour, LaserColour, PenWidth, ShowBars,
    ShowDisplay, ToolsBar,
};
pub use typecore_apphost::language::{DisplayLanguage, LANGUAGE_FILE, LANGUAGE_SCHEMA};
use typecore_canvas::ZOOM_STEPS;
use typecore_l10n::{Key, Language, Message, choose};
use typecore_look::form::StatusBarSize;
use typecore_look::icons::Icon;

use crate::App;
use crate::AppCore;
use crate::Viewer;
use crate::app_data::{Document, Fallback, Notified};
use crate::hooks::AppHooks;
use crate::keys;
use typecore_apphost::identity::AppIdentity;

/// The name of the viewer's settings file and its schema version.
pub const SETTINGS_FILE: &str = "settings.json";
pub const SETTINGS_SCHEMA: u32 = 1;

/// How many recent presentations the start page may show: the counts the settings offer.
pub const RECENT_COUNTS: [usize; 3] = [5, 10, 20];

/// The count the start page shows until the settings say otherwise.
pub const DEFAULT_RECENT_COUNT: usize = 10;

impl Notified for DisplayLanguage {
    fn fallback_message(fallback: &Fallback) -> Message {
        reset_message(fallback)
    }

    fn unsaved_message() -> Message {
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
    /// The presentation opened last.
    LastPresentation,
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
    /// The folder the presentation's own folder is in.
    Beside,
}

/// Which theme the app's screens are drawn in (viewer.md 「설정」 일반 › 모양), shared with the
/// editor's options.
pub use typecore_apphost::appearance::Appearance;

/// How a show plays the steps' animations and the transitions between slides.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Motion {
    /// Plays them.
    Play,
    /// Draws each step at its end and shows the next slide without a transition.
    Reduce,
    /// Reduces them when the system asks for reduced motion.
    #[default]
    System,
}

/// The viewer's settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Which theme the screens are drawn in.
    pub appearance: Appearance,
    /// What the viewer shows when it starts (desktop).
    pub startup: Startup,
    /// How many recent presentations the start page shows, one of [`RECENT_COUNTS`] (desktop).
    pub recent_count: usize,
    /// Where the export dialog starts its location (desktop).
    pub pdf_folder: PdfFolder,
    /// Whether the export dialog starts with the hidden slides included.
    pub pdf_hidden: bool,
    /// Whether the saved PDF is opened in the system's PDF app (desktop).
    pub pdf_open: bool,
    /// How a show plays animations and transitions.
    pub motion: Motion,
    /// Whether a show plays the hidden slides in their places (「숨긴 슬라이드 표시」).
    pub show_hidden: bool,
    /// The display a slide show is shown on beside the presenter view (desktop).
    pub show_display: ShowDisplay,
    /// Whether a slide show started with two displays or more shows the presenter view on this
    /// one (「발표자 보기 사용」, desktop).
    pub presenter_view: bool,
    /// Whether a show ends on the black end screen; when off it ends after its last slide
    /// (「검은 화면으로 끝내기」).
    pub end_black: bool,
    /// When the show's tools bar shows with a pointer (「쇼 도구 표시」).
    pub show_tools: ToolsBar,
    /// The laser pointer's colour (「레이저 포인터 색」).
    pub laser_colour: LaserColour,
    /// The pen's ink colour a show starts with (「펜 색」), and the last one picked in a show.
    pub pen_colour: InkColour,
    /// The highlighter's colour a show starts with, the last one picked in a show; `None` is the
    /// highlighter's own yellow.
    pub highlighter_colour: Option<InkColour>,
    /// The width the pen and the highlighter start with, the last one picked in a show.
    pub pen_width: PenWidth,
    /// The part eraser's reach, the last one picked in a show.
    pub eraser_size: EraserSize,
    /// Where the show's two toolbars stand and how they show.
    pub show_bars: ShowBars,
    /// Where the normal view's two toolbars stand and how they show.
    pub draw_bars: DrawBars,
    /// Whether a finger draws in the normal view when a drawing tool is on; a pen always does
    /// (「터치로 그리기」).
    pub touch_draw: bool,
    /// Whether the presenter view's timer runs from the show's start; when off it waits at
    /// zero for 「타이머 계속」 (「쇼를 시작하면 타이머 시작」, desktop).
    pub timer_starts: bool,
    /// Whether changes made to the open presentation folder from outside are drawn as they
    /// come; when off they wait for 「반영」 in the header (desktop).
    pub auto_apply: bool,
    /// Whether the fonts installed on the machine answer between the presentation's fonts and
    /// the app's (「컴퓨터에 설치된 글꼴 사용」, desktop): the app builds the presentation again
    /// when it changes.
    pub installed_fonts: bool,
    /// The view a presentation opens in.
    pub open_view: OpenView,
    /// The zoom a presentation opens at.
    pub open_zoom: OpenZoom,
    /// Whether the normal view shows the speaker notes pane under the slide.
    pub show_notes: bool,
    /// Whether a presentation with comments opens with the comments pane.
    pub open_comments: bool,
    /// Whether a presentation opens with the animation display: the order tags and the pane.
    pub open_animations: bool,
    /// Whether the slide list marks a slide changed from outside 「방금 바뀜」.
    pub mark_changed: bool,
    /// Whether a slide changed from outside is opened; never in a show.
    pub follow_changes: bool,
    /// How high the status bar stands (「상태 표시줄 높이」).
    #[serde(with = "StatusBarSizeDef")]
    pub status_bar: StatusBarSize,
    /// The view last used, which [`OpenView::Last`] opens in.
    pub last_view: OpenView,
    /// The zoom last used in the normal view, `None` fitted, which [`OpenZoom::Last`] opens at.
    pub last_zoom: Option<f32>,
    /// Whether a screen reader is told each slide's words and alternative text in reading
    /// order (「화면 읽기 프로그램에 슬라이드 내용 알리기」); when off it is told the names of the
    /// buttons and fields only.
    pub announce: bool,
    /// Whether the focus ring is drawn after a press too, not only after the keyboard moved the
    /// focus (「키보드 포커스 항상 표시」).
    pub focus_always: bool,
}

/// The look's status bar heights as the settings file writes them (설정 › 보기 「창」
/// 「상태 표시줄 높이」).
#[derive(Serialize, Deserialize)]
#[serde(remote = "StatusBarSize", rename_all = "kebab-case")]
enum StatusBarSizeDef {
    Compact,
    Standard,
    Large,
}

/// The view a presentation opens in (설정 › 보기 「프레젠테이션을 열 때」 「보기」).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OpenView {
    /// The normal view.
    #[default]
    Normal,
    /// The slide sorter.
    Sorter,
    /// The view last used.
    Last,
}

/// The zoom a presentation opens at (설정 › 보기 「프레젠테이션을 열 때」 「확대」).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OpenZoom {
    /// Fitted to the window.
    #[default]
    Fit,
    /// The zoom last used.
    Last,
}

impl Default for Settings {
    fn default() -> Self {
        // The show's values start where the shared show's do.
        let show = ShowPrefs::default();
        Settings {
            appearance: Appearance::default(),
            startup: Startup::default(),
            recent_count: DEFAULT_RECENT_COUNT,
            pdf_folder: PdfFolder::default(),
            pdf_hidden: false,
            pdf_open: false,
            motion: Motion::default(),
            show_hidden: show.show_hidden,
            show_display: show.show_display,
            presenter_view: show.presenter_view,
            end_black: show.end_black,
            show_tools: show.show_tools,
            laser_colour: show.laser_colour,
            pen_colour: show.pen_colour,
            highlighter_colour: show.highlighter_colour,
            pen_width: show.pen_width,
            eraser_size: show.eraser_size,
            show_bars: show.show_bars,
            draw_bars: show.draw_bars,
            touch_draw: show.touch_draw,
            timer_starts: show.timer_starts,
            auto_apply: true,
            installed_fonts: true,
            open_view: OpenView::Normal,
            open_zoom: OpenZoom::Fit,
            show_notes: true,
            open_comments: false,
            open_animations: false,
            mark_changed: true,
            follow_changes: false,
            status_bar: StatusBarSize::Standard,
            last_view: OpenView::Normal,
            last_zoom: None,
            announce: show.announce,
            focus_always: false,
        }
    }
}

impl Document for Settings {
    fn name(_identity: &AppIdentity) -> &'static str {
        SETTINGS_FILE
    }
    const SCHEMA: u32 = SETTINGS_SCHEMA;

    /// A recent count the settings do not offer becomes the next larger one they do.
    fn bound(&mut self) {
        if self.last_view == OpenView::Last {
            self.last_view = OpenView::Normal;
        }
        self.last_zoom = self
            .last_zoom
            .filter(|z| z.is_finite())
            .map(|z| z.clamp(ZOOM_STEPS[0], ZOOM_STEPS[ZOOM_STEPS.len() - 1]));
        for bar in [
            &mut self.show_bars.controls,
            &mut self.show_bars.ink,
            &mut self.draw_bars.ink,
            &mut self.draw_bars.view,
        ] {
            bar.along = match bar.along.is_finite() {
                true => bar.along.clamp(0.0, 1.0),
                false => 0.0,
            };
        }
        self.recent_count = RECENT_COUNTS
            .into_iter()
            .find(|count| *count >= self.recent_count)
            .unwrap_or(RECENT_COUNTS[RECENT_COUNTS.len() - 1]);
    }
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

impl AppSettings for Settings {
    fn appearance(&self) -> Appearance {
        self.appearance
    }

    fn startup(&self) -> Startup {
        self.startup
    }

    fn recent_count(&self) -> usize {
        self.recent_count
    }

    fn pdf_folder(&self) -> PdfFolder {
        self.pdf_folder
    }

    fn pdf_open(&self) -> bool {
        self.pdf_open
    }

    fn motion(&self) -> Motion {
        self.motion
    }

    fn installed_fonts(&self) -> bool {
        self.installed_fonts
    }

    fn auto_apply(&self) -> bool {
        self.auto_apply
    }

    fn status_bar(&self) -> StatusBarSize {
        self.status_bar
    }

    fn announce(&self) -> bool {
        self.announce
    }

    fn focus_always(&self) -> bool {
        self.focus_always
    }
}

impl Notified for Settings {
    fn fallback_message(fallback: &Fallback) -> Message {
        reset_message(fallback)
    }

    fn unsaved_message() -> Message {
        Message::from(keys::VIEWER_SETTINGS_UNSAVED_MESSAGE)
    }
}

/// The bar sentence for a document read as its defaults: another version's copy and one that
/// does not read are told apart.
fn reset_message(fallback: &Fallback) -> Message {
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

/// 「보기」: what a presentation opens with and how outside changes are shown.
pub const VIEW_SECTION: Section = Section::Product(ProductSection {
    id: 0,
    label: keys::VIEWER_SETTINGS_SECTION_VIEW,
    icon: Icon::SlideText,
});

/// 「슬라이드 쇼」: how a slide show plays.
pub const SHOW_SECTION: Section = Section::Product(ProductSection {
    id: 1,
    label: keys::VIEWER_SETTINGS_SECTION_SHOW,
    icon: Icon::SlidePlay,
});

/// 「PDF 내보내기」: the values the PDF export starts from.
pub const PDF_SECTION: Section = Section::Product(ProductSection {
    id: 2,
    label: keys::VIEWER_SETTINGS_SECTION_PDF,
    icon: Icon::ArrowExport,
});

/// The presentation's settings sections above the menu's separator, in the menu's order. The
/// browser reads no installed fonts and has no 「글꼴」.
#[cfg(not(target_arch = "wasm32"))]
pub const SLIDES_SECTIONS: [Section; 6] = [
    Section::General,
    VIEW_SECTION,
    SHOW_SECTION,
    Section::Fonts,
    PDF_SECTION,
    Section::Accessibility,
];
#[cfg(target_arch = "wasm32")]
pub const SLIDES_SECTIONS: [Section; 5] = [
    Section::General,
    VIEW_SECTION,
    SHOW_SECTION,
    PDF_SECTION,
    Section::Accessibility,
];

impl Viewer {
    /// The settings in force.
    #[must_use]
    pub fn settings(&self) -> &Settings {
        &self.slides.settings
    }

    /// Changes the settings with `change`, applies them at once and keeps them in the app
    /// data.
    pub fn change_settings(&mut self, change: impl FnOnce(&mut Settings)) {
        let mut settings = self.slides.settings.clone();
        change(&mut settings);
        settings.bound();
        if settings == self.slides.settings {
            return;
        }
        let motion = settings.motion != self.slides.settings.motion;
        let hidden = settings.show_hidden != self.slides.settings.show_hidden;
        self.slides.settings = settings;
        self.apply_recent_count();
        if motion {
            self.show_motion();
        }
        if hidden {
            self.show_hidden_slides();
        }
        let saved = self.slides.settings.clone();
        self.data_saved(&saved);
    }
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

    /// Shows as many recent presentations on the start page as the settings say.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recent_count_the_settings_do_not_offer_becomes_the_next_larger_one() {
        for (stored, bound) in [
            (0, 5),
            (5, 5),
            (6, 10),
            (10, 10),
            (11, 20),
            (20, 20),
            (500, 20),
        ] {
            let mut settings = Settings {
                recent_count: stored,
                ..Settings::default()
            };
            settings.bound();
            assert_eq!(settings.recent_count, bound, "{stored}");
        }
    }

    #[test]
    fn the_defaults_are_the_first_values_viewer_md_gives() {
        let settings = Settings::default();
        assert_eq!(settings.startup, Startup::StartPage);
        assert_eq!(settings.recent_count, 10);
        assert_eq!(settings.pdf_folder, PdfFolder::Last);
        assert!(!settings.pdf_hidden && !settings.pdf_open);
        assert_eq!(settings.motion, Motion::System);
        assert_eq!(settings.appearance, Appearance::System);
        assert_eq!(DisplayLanguage::default().chosen(), None);
    }
}
