//! The presentation's part of `settings`.

use crate::Viewer;
use typecore_app::settings::SettingsCore;
use typecore_apphost::app_data::Document;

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

use crate::keys;
use serde::Deserialize;
use serde::Serialize;
use slideglance_panels::show::ShowPrefs;
pub use slideglance_panels::show::prefs::{
    BarPlace, BarSize, DrawBars, Edge, EraserSize, InkColour, LaserColour, PenWidth, ShowBars,
    ShowDisplay, ToolsBar,
};
use typecore_app::app_data::Notified;
use typecore_app::keys::VIEWER_SETTINGS_UNSAVED_MESSAGE;
use typecore_app::settings::AppSettings;
use typecore_app::settings::DEFAULT_RECENT_COUNT;
use typecore_app::settings::Motion;
use typecore_app::settings::PdfFolder;
use typecore_app::settings::ProductSection;
use typecore_app::settings::RECENT_COUNTS;
use typecore_app::settings::Section;
use typecore_app::settings::Startup;
use typecore_app::settings::reset_message;
use typecore_app::texts::AppTexts;
use typecore_apphost::app_data::Fallback;
use typecore_apphost::appearance::Appearance;
use typecore_apphost::identity::AppIdentity;
use typecore_canvas::ZOOM_STEPS;
use typecore_l10n::Message;
use typecore_look::form::StatusBarSize;
use typecore_look::icons::Icon;

/// The name of the viewer's settings file and its schema version.
pub const SETTINGS_FILE: &str = "settings.json";
pub const SETTINGS_SCHEMA: u32 = 1;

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
    fn fallback_message(fallback: &Fallback, _texts: &AppTexts) -> Message {
        reset_message(fallback)
    }

    fn unsaved_message(_texts: &AppTexts) -> Message {
        Message::from(VIEWER_SETTINGS_UNSAVED_MESSAGE)
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use typecore_apphost::language::DisplayLanguage;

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
