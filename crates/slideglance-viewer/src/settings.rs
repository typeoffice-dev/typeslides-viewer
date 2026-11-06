//! The viewer's settings: what a user chose in the settings page, applied at once and kept in
//! the app data ([`crate::app_data`]) in two documents.
//!
//! - [`DisplayLanguage`] (`language.json`): the UI language, `null` for the system language.
//!   The editor reads and writes the same document, so the language is one value for both apps.
//! - [`Settings`] (`settings.json`): the viewer's own values. A value only appears here when a
//!   part of the viewer reads it; the settings page shows no setting before something does.
//!
//! Both are JSON with a schema version. A copy that does not read or holds an older schema is
//! answered with the defaults and the reason on an information bar; a copy a newer app wrote
//! is answered with the defaults too but is never overwritten ([`crate::app_data`]).

use egui::ThemePreference;
use serde::{Deserialize, Serialize};
use slideglance_canvas::ZOOM_STEPS;
use slideglance_l10n::{Language, Message, choose};
use slideglance_look::form::StatusBarSize;

use crate::Viewer;
use crate::app_data::{Document, Fallback, Notified};
use crate::keys;

/// The name of the language document's file and its schema version.
pub const LANGUAGE_FILE: &str = "language.json";
pub const LANGUAGE_SCHEMA: u32 = 1;

/// The name of the viewer's settings file and its schema version.
pub const SETTINGS_FILE: &str = "settings.json";
pub const SETTINGS_SCHEMA: u32 = 1;

/// How many recent presentations the start page may show: the counts the settings offer.
pub const RECENT_COUNTS: [usize; 3] = [5, 10, 20];

/// The count the start page shows until the settings say otherwise.
pub const DEFAULT_RECENT_COUNT: usize = 10;

/// The display language the user chose: one of [`Language::CHOOSABLE`] by its tag, or none,
/// which follows the system's languages.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DisplayLanguage {
    language: Option<String>,
}

impl DisplayLanguage {
    /// The language chosen, `None` for the system language.
    #[must_use]
    pub fn chosen(&self) -> Option<Language> {
        let tag = self.language.as_deref()?;
        Language::CHOOSABLE.into_iter().find(|l| l.tag() == tag)
    }

    /// The document that chooses `language`; the system language for `None`.
    #[must_use]
    pub fn of(language: Option<Language>) -> Self {
        DisplayLanguage {
            language: language.map(|l| l.tag().to_owned()),
        }
    }
}

impl Document for DisplayLanguage {
    const NAME: &'static str = LANGUAGE_FILE;
    const SCHEMA: u32 = LANGUAGE_SCHEMA;

    /// A tag that names no language the user can choose is the system language.
    fn bound(&mut self) {
        if self.chosen().is_none() {
            self.language = None;
        }
    }
}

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

/// Which theme the app's screens are drawn in (viewer.md 「설정」 일반 › 모양). The slides and the
/// show are drawn alike in both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Appearance {
    /// The theme of the system's appearance (web: `prefers-color-scheme`), followed while it
    /// changes; the light one when the system tells none.
    #[default]
    System,
    /// The light theme.
    Light,
    /// The dark theme.
    Dark,
}

impl Appearance {
    /// The theme preference egui draws with.
    #[must_use]
    pub fn preference(self) -> ThemePreference {
        match self {
            Appearance::System => ThemePreference::System,
            Appearance::Light => ThemePreference::Light,
            Appearance::Dark => ThemePreference::Dark,
        }
    }
}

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

/// The display a slide show is shown on (설정 › 슬라이드 쇼 「쇼를 띄울 디스플레이」, desktop).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShowDisplay {
    /// A display that is not the main one, when there is one.
    #[default]
    Auto,
    /// The display of this name, while it is connected; else as [`ShowDisplay::Auto`].
    Named(String),
}

/// When the slide show's tools bar shows with a pointer (설정 › 슬라이드 쇼 「쇼 도구 표시」).
/// Touch input shows it on every press whatever this says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToolsBar {
    /// For a while after the pointer moves.
    #[default]
    OnMove,
    /// Never.
    Never,
}

/// The laser pointer's colour (설정 › 슬라이드 쇼 「레이저 포인터 색」).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LaserColour {
    #[default]
    Red,
    Green,
    Blue,
}

/// The pen's ink colour a show starts with (설정 › 슬라이드 쇼 「펜 색」): the pen menu's six.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum InkColour {
    /// `#D13438`.
    #[default]
    Red,
    /// `#0063B1`.
    Blue,
    /// `#107C10`.
    Green,
    /// `#FFB900`.
    Yellow,
    /// `#000000`.
    Black,
    /// `#FFFFFF`.
    White,
}

impl InkColour {
    /// Every colour, in the pen menu's order.
    pub const ALL: [InkColour; 6] = [
        InkColour::Red,
        InkColour::Blue,
        InkColour::Green,
        InkColour::Yellow,
        InkColour::Black,
        InkColour::White,
    ];
}

/// How wide the pen and the highlighter draw: the pen menu's three widths, the middle one
/// PowerPoint's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PenWidth {
    Thin,
    #[default]
    Medium,
    Thick,
}

impl PenWidth {
    pub const ALL: [PenWidth; 3] = [PenWidth::Thin, PenWidth::Medium, PenWidth::Thick];

    /// How many times the middle width it is.
    #[must_use]
    pub fn factor(self) -> f32 {
        match self {
            PenWidth::Thin => 0.5,
            PenWidth::Medium => 1.0,
            PenWidth::Thick => 2.0,
        }
    }
}

/// How far the part eraser reaches: the picker's three sizes, the middle one the eraser's reach.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EraserSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl EraserSize {
    pub const ALL: [EraserSize; 3] = [EraserSize::Small, EraserSize::Medium, EraserSize::Large];
}

/// A screen edge a show toolbar stands along (viewer.md 「쇼 도구 막대와 잉크 도구 막대」): a bar
/// along the top or the bottom lies across, one along the left or the right stands upright.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

impl Edge {
    pub const ALL: [Edge; 4] = [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right];

    /// Whether a bar along it stands upright.
    #[must_use]
    pub fn upright(self) -> bool {
        matches!(self, Edge::Left | Edge::Right)
    }
}

/// Where a show toolbar stands and how it shows.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BarPlace {
    pub edge: Edge,
    /// Where along its edge the bar stands: 0 at the edge's start (left or top), 1 at its end,
    /// as a share of the room the bar leaves.
    pub along: f32,
    /// Whether it stays while the pointer stands still.
    pub pinned: bool,
    /// Whether only its grip shows.
    pub folded: bool,
    /// Whether it shows at all.
    pub open: bool,
}

/// How large the show's two toolbars draw (설정 › 슬라이드 쇼 「도구 막대 크기」).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BarSize {
    Small,
    Medium,
    Large,
}

impl BarSize {
    pub const ALL: [BarSize; 3] = [BarSize::Small, BarSize::Medium, BarSize::Large];

    /// The size a device starts with: small with touch input, out of the slide's way; medium
    /// with a pointer.
    #[must_use]
    pub fn default_for(touch: bool) -> BarSize {
        match touch {
            true => BarSize::Small,
            false => BarSize::Medium,
        }
    }

    /// Its place among the sizes, smallest first.
    #[must_use]
    pub fn index(self) -> usize {
        match self {
            BarSize::Small => 0,
            BarSize::Medium => 1,
            BarSize::Large => 2,
        }
    }
}

/// The show's two toolbars.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShowBars {
    /// The show tools bar: the steps, the pen, the laser, the zoom, the grid and the options.
    pub controls: BarPlace,
    /// The ink tools bar.
    pub ink: BarPlace,
    /// How large both draw; `None` is the device's own size ([`BarSize::default_for`]).
    pub size: Option<BarSize>,
}

impl Default for ShowBars {
    fn default() -> Self {
        let bar = |edge, along| BarPlace {
            edge,
            along,
            pinned: false,
            folded: false,
            open: true,
        };
        ShowBars {
            controls: bar(Edge::Bottom, 0.0),
            ink: bar(Edge::Left, 0.5),
            size: None,
        }
    }
}

/// The normal view's two toolbars (viewer.md 「기본 보기에서 그리기」): the ink tools bar and the
/// view tools bar, each closed until 「그리기」 or its command opens it. They share
/// [`ShowBars::size`] with the show's.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DrawBars {
    /// The ink tools bar.
    pub ink: BarPlace,
    /// The view tools bar: the slide steps, the zoom and the show.
    pub view: BarPlace,
}

impl Default for DrawBars {
    fn default() -> Self {
        let bar = |edge, along| BarPlace {
            edge,
            along,
            pinned: false,
            folded: false,
            open: false,
        };
        DrawBars {
            ink: bar(Edge::Left, 0.5),
            view: bar(Edge::Bottom, 0.0),
        }
    }
}

impl LaserColour {
    /// Every colour, in the settings' order.
    pub const ALL: [LaserColour; 3] = [LaserColour::Red, LaserColour::Green, LaserColour::Blue];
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
        Settings {
            appearance: Appearance::default(),
            startup: Startup::default(),
            recent_count: DEFAULT_RECENT_COUNT,
            pdf_folder: PdfFolder::default(),
            pdf_hidden: false,
            pdf_open: false,
            motion: Motion::default(),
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
            announce: true,
            focus_always: false,
        }
    }
}

impl Document for Settings {
    const NAME: &'static str = SETTINGS_FILE;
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

/// The sections of the settings page this build shows, in the menu's order. A section is in
/// this list only when the viewer has behaviour it changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Section {
    /// Language, start-up and the recent list.
    General,
    /// What a presentation opens with and how outside changes are shown.
    View,
    /// How a slide show plays.
    Show,
    /// Whether the fonts installed on the machine are read (desktop).
    Fonts,
    /// The values the PDF export starts from.
    PdfExport,
    /// How a show plays its motion.
    Accessibility,
    /// The app's name, version and licenses.
    About,
}

impl Section {
    /// The sections above the menu's separator. The browser reads no installed fonts and has
    /// no 「글꼴」.
    #[cfg(not(target_arch = "wasm32"))]
    pub const SETTINGS: [Section; 6] = [
        Section::General,
        Section::View,
        Section::Show,
        Section::Fonts,
        Section::PdfExport,
        Section::Accessibility,
    ];
    #[cfg(target_arch = "wasm32")]
    pub const SETTINGS: [Section; 5] = [
        Section::General,
        Section::View,
        Section::Show,
        Section::PdfExport,
        Section::Accessibility,
    ];
}

impl Viewer {
    /// The settings in force.
    #[must_use]
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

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

    /// Gives the system's languages, most wanted first (desktop: `sys-locale`, web:
    /// `navigator.languages`), and shows the UI in the language the user chose, or in the one
    /// they give when the user chose none.
    pub fn set_system_languages(&mut self, languages: Vec<String>) {
        self.system_languages = languages;
        self.apply_language();
    }

    /// Reads the settings and the display language from the app data and applies them.
    pub(crate) fn settings_loaded(&mut self) {
        self.settings = self.data_loaded::<Settings>();
        self.language_choice = self.data_loaded::<DisplayLanguage>();
        // An app that gave no system languages and has no language chosen keeps the language
        // it set ([`Viewer::set_language`]).
        if self.language_choice.chosen().is_some() || !self.system_languages.is_empty() {
            self.apply_language();
        }
        self.apply_recent_count();
    }

    /// Shows the UI in the language chosen, else the system's.
    fn apply_language(&mut self) {
        let language = self
            .language_choice
            .chosen()
            .unwrap_or_else(|| self.system_language());
        if self.language() != language {
            self.set_language(language);
        }
    }

    /// Chooses the display language, `None` for the system language: shown from the next
    /// frame and kept in the app data.
    pub fn choose_language(&mut self, language: Option<Language>) {
        let chosen = DisplayLanguage::of(language);
        if chosen == self.language_choice {
            return;
        }
        self.language_choice = chosen;
        self.apply_language();
        #[cfg(target_os = "macos")]
        {
            self.restart_notice = true;
        }
        let saved = self.language_choice.clone();
        self.data_saved(&saved);
    }

    /// Changes the settings with `change`, applies them at once and keeps them in the app
    /// data.
    pub fn change_settings(&mut self, change: impl FnOnce(&mut Settings)) {
        let mut settings = self.settings.clone();
        change(&mut settings);
        settings.bound();
        if settings == self.settings {
            return;
        }
        let motion = settings.motion != self.settings.motion;
        let hidden = settings.show_hidden != self.settings.show_hidden;
        self.settings = settings;
        self.apply_recent_count();
        if motion {
            self.show_motion();
        }
        if hidden {
            self.show_hidden_slides();
        }
        let saved = self.settings.clone();
        self.data_saved(&saved);
    }

    /// Whether the system asks for reduced motion, as the app reads it from the system's
    /// accessibility settings (desktop: the operating system's 「동작 줄이기」, web:
    /// `prefers-reduced-motion`); a show playing when it changes follows at once.
    pub fn set_system_motion(&mut self, reduce: bool) {
        if self.system_motion == Some(reduce) {
            return;
        }
        self.system_motion = Some(reduce);
        if self.settings.motion == Motion::System {
            self.show_motion();
        }
    }

    /// Whether the main input is touch, as the app reads it (web: `pointer: coarse`): the
    /// widgets that have touch sizes take them.
    pub fn set_touch_input(&mut self, touch: bool) {
        self.touch_input = touch;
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
        self.touch_input
    }

    /// Whether a show draws each step at its end and no transition: the settings say so, or
    /// they follow the system and the system asks for it. A system the app could not read
    /// plays them.
    #[must_use]
    pub fn reduced_motion(&self) -> bool {
        match self.settings.motion {
            Motion::Play => false,
            Motion::Reduce => true,
            Motion::System => self.system_motion.unwrap_or(false),
        }
    }

    /// Shows as many recent presentations on the start page as the settings say.
    fn apply_recent_count(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        self.set_recent_shown(self.settings.recent_count);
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
    fn a_language_tag_the_user_cannot_choose_is_the_system_language() {
        for (tag, chosen) in [
            ("ko", Some(Language::Korean)),
            ("en", Some(Language::English)),
            ("en-XA", None),
            ("fr", None),
        ] {
            let mut document = DisplayLanguage {
                language: Some(tag.to_owned()),
            };
            document.bound();
            assert_eq!(document.chosen(), chosen, "{tag}");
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
