//! The 「슬라이드 쇼」 section of an app's settings (viewer.md 「설정」 슬라이드 쇼, mockup 「뷰어 ·
//! 설정 · 슬라이드 쇼」): the rows of the show's settings ([`ShowPrefs`]) in their groups, which the
//! viewer's settings page and the editor's 「옵션」 draw alike.
//!
//! - 「화면」: the display a show stands on, whether it opens the presenter view, how it ends,
//!   when its tools show and how large they are, and whether it plays the hidden slides.
//! - 「포인터와 펜」: the laser pointer's and the pen's colours.
//! - 「발표자 보기」: whether the timer runs from the start.
//!
//! The display, the presenter view and the timer are rows of an app that shows on the displays
//! connected ([`ShowSettings::on_displays`]): the browser shows the slide show alone, on its own
//! screen, and draws none of them.
//!
//! The values go in and the values as changed come out; the app keeps them and hands them to the
//! show it runs. Drawing the section calls no method of the session.

use egui::Ui;
use typecore_l10n::{Args, Localizer, ScreenText};
use typecore_look::Look;
use typecore_look::widgets::{Dropdown, SettingGroup, SettingRow, Swatches};

use super::ShowPrefs;
use super::prefs::{BarSize, InkColour, LaserColour, ShowDisplay, ToolsBar};
use crate::keys::{
    VIEWER_SETTINGS_BAR_SIZE, VIEWER_SETTINGS_BAR_SIZE__DESCRIPTION,
    VIEWER_SETTINGS_BAR_SIZE_LARGE, VIEWER_SETTINGS_BAR_SIZE_MEDIUM,
    VIEWER_SETTINGS_BAR_SIZE_SHOW_ALONE, VIEWER_SETTINGS_BAR_SIZE_SMALL, VIEWER_SETTINGS_BLACK_END,
    VIEWER_SETTINGS_BLACK_END__DESCRIPTION, VIEWER_SETTINGS_GROUP_POINTER_PEN,
    VIEWER_SETTINGS_GROUP_PRESENTER, VIEWER_SETTINGS_GROUP_SHOW_SCREENS,
    VIEWER_SETTINGS_LASER_COLOR, VIEWER_SETTINGS_PEN_COLOR, VIEWER_SETTINGS_PEN_COLOR__DESCRIPTION,
    VIEWER_SETTINGS_PRESENTER_VIEW, VIEWER_SETTINGS_PRESENTER_VIEW__DESCRIPTION,
    VIEWER_SETTINGS_SHOW_DISPLAY, VIEWER_SETTINGS_SHOW_DISPLAY__DESCRIPTION,
    VIEWER_SETTINGS_SHOW_DISPLAY_AUTO, VIEWER_SETTINGS_SHOW_DISPLAY_MAIN,
    VIEWER_SETTINGS_SHOW_DISPLAY_NAMED, VIEWER_SETTINGS_SHOW_HIDDEN,
    VIEWER_SETTINGS_SHOW_HIDDEN__DESCRIPTION, VIEWER_SETTINGS_SHOW_HIDDEN_ALONE,
    VIEWER_SETTINGS_SHOW_TOOLS, VIEWER_SETTINGS_SHOW_TOOLS_NEVER,
    VIEWER_SETTINGS_SHOW_TOOLS_ON_MOVE, VIEWER_SETTINGS_START_TIMER, VIEWER_SHOW_COLOR_BLACK,
    VIEWER_SHOW_COLOR_BLUE, VIEWER_SHOW_COLOR_GREEN, VIEWER_SHOW_COLOR_RED,
    VIEWER_SHOW_COLOR_WHITE, VIEWER_SHOW_COLOR_YELLOW,
};

/// The 「슬라이드 쇼」 section's rows over the show's settings.
pub struct ShowSettings<'a> {
    look: &'a Look,
    l10n: &'a Localizer,
    prefs: &'a ShowPrefs,
    displays: Option<&'a [String]>,
    pointer: bool,
    touch: bool,
    normal_tools: bool,
}

impl<'a> ShowSettings<'a> {
    /// The rows over `prefs`, on a device with a pointer and no touch input.
    #[must_use]
    pub fn new(look: &'a Look, l10n: &'a Localizer, prefs: &'a ShowPrefs) -> Self {
        ShowSettings {
            look,
            l10n,
            prefs,
            displays: None,
            pointer: true,
            touch: false,
            normal_tools: false,
        }
    }

    /// The rows of an app that shows on the displays connected, whose names are `displays`.
    #[must_use]
    pub fn on_displays(mut self, displays: &'a [String]) -> Self {
        self.displays = Some(displays);
        self
    }

    /// Whether the device has a `pointer`, which alone brings the show's tools by moving, and
    /// whether its main input is `touch`, whose toolbars start small.
    #[must_use]
    pub fn on_device(mut self, pointer: bool, touch: bool) -> Self {
        self.pointer = pointer;
        self.touch = touch;
        self
    }

    /// The rows of an app whose normal view draws with the show's tools and which lists 「숨긴
    /// 슬라이드 표시」 among its commands: the descriptions name the view tools bar and the menu.
    #[must_use]
    pub fn with_normal_tools(mut self) -> Self {
        self.normal_tools = true;
        self
    }

    /// Draws the rows; the settings as they were changed this frame.
    pub fn show(self, ui: &mut Ui) -> Option<ShowPrefs> {
        let mut prefs = self.prefs.clone();
        ui.spacing_mut().item_spacing.y = 0.0;
        SettingGroup::titled(self.l10n.text(VIEWER_SETTINGS_GROUP_SHOW_SCREENS)).show(ui, |ui| {
            if let Some(displays) = self.displays {
                self.screens(ui, displays, &mut prefs);
            }
            self.playing(ui, &mut prefs);
        });
        SettingGroup::titled(self.l10n.text(VIEWER_SETTINGS_GROUP_POINTER_PEN)).show(ui, |ui| {
            self.colours(ui, &mut prefs);
        });
        if self.displays.is_some() {
            SettingGroup::titled(self.l10n.text(VIEWER_SETTINGS_GROUP_PRESENTER)).show(ui, |ui| {
                SettingRow::new(self.l10n.text(VIEWER_SETTINGS_START_TIMER)).checkbox(
                    ui,
                    self.look,
                    &mut prefs.timer_starts,
                );
            });
        }
        (prefs != *self.prefs).then_some(prefs)
    }

    /// 「쇼를 띄울 디스플레이」 with every display connected by name, and 「발표자 보기 사용」.
    fn screens(&self, ui: &mut Ui, displays: &[String], prefs: &mut ShowPrefs) {
        let l10n = self.l10n;
        let name = l10n.text(VIEWER_SETTINGS_SHOW_DISPLAY);
        let named = |name: &str| {
            l10n.text_with(
                VIEWER_SETTINGS_SHOW_DISPLAY_NAMED,
                &Args::new().text("name", name),
            )
        };
        let mut options = vec![
            (
                ShowDisplay::Auto,
                l10n.text(VIEWER_SETTINGS_SHOW_DISPLAY_AUTO),
            ),
            (
                ShowDisplay::Main,
                l10n.text(VIEWER_SETTINGS_SHOW_DISPLAY_MAIN),
            ),
        ];
        options.extend(
            displays
                .iter()
                .map(|name| (ShowDisplay::Named(name.clone()), named(name))),
        );
        // A display chosen before and not connected now stays listed by its name.
        if let ShowDisplay::Named(gone) = &prefs.show_display
            && !displays.contains(gone)
        {
            options.push((prefs.show_display.clone(), named(gone)));
        }
        let chosen = options
            .iter()
            .position(|(display, _)| *display == prefs.show_display)
            .unwrap_or(0);
        let (_, picked) = SettingRow::new(name.clone())
            .description(l10n.text(VIEWER_SETTINGS_SHOW_DISPLAY__DESCRIPTION))
            .show(ui, |ui| {
                Dropdown::new(
                    self.look,
                    name,
                    options,
                    chosen,
                    SettingRow::value_width(ui),
                )
                .show(ui)
            });
        if let Some(display) = picked {
            prefs.show_display = display;
        }
        SettingRow::new(l10n.text(VIEWER_SETTINGS_PRESENTER_VIEW))
            .description(l10n.text(VIEWER_SETTINGS_PRESENTER_VIEW__DESCRIPTION))
            .checkbox(ui, self.look, &mut prefs.presenter_view);
    }

    /// How a show ends, when and how large its tools show, and whether it plays the hidden
    /// slides.
    fn playing(&self, ui: &mut Ui, prefs: &mut ShowPrefs) {
        let (look, l10n) = (self.look, self.l10n);
        SettingRow::new(l10n.text(VIEWER_SETTINGS_BLACK_END))
            .description(l10n.text(VIEWER_SETTINGS_BLACK_END__DESCRIPTION))
            .checkbox(ui, look, &mut prefs.end_black);
        // A touch screen shows the tools at every press; the choice is a pointer's.
        if self.pointer {
            let name = l10n.text(VIEWER_SETTINGS_SHOW_TOOLS);
            let options = vec![
                (
                    ToolsBar::OnMove,
                    l10n.text(VIEWER_SETTINGS_SHOW_TOOLS_ON_MOVE),
                ),
                (ToolsBar::Never, l10n.text(VIEWER_SETTINGS_SHOW_TOOLS_NEVER)),
            ];
            let chosen = options
                .iter()
                .position(|(tools, _)| *tools == prefs.show_tools)
                .unwrap_or(0);
            let (_, picked) = SettingRow::new(name.clone()).show(ui, |ui| {
                Dropdown::new(look, name, options, chosen, SettingRow::value_width(ui)).show(ui)
            });
            if let Some(tools) = picked {
                prefs.show_tools = tools;
            }
        }
        let name = l10n.text(VIEWER_SETTINGS_BAR_SIZE);
        let options: Vec<(BarSize, ScreenText)> = BarSize::ALL
            .into_iter()
            .zip([
                VIEWER_SETTINGS_BAR_SIZE_SMALL,
                VIEWER_SETTINGS_BAR_SIZE_MEDIUM,
                VIEWER_SETTINGS_BAR_SIZE_LARGE,
            ])
            .map(|(size, key)| (size, l10n.text(key)))
            .collect();
        let size = prefs
            .show_bars
            .size
            .unwrap_or(BarSize::default_for(self.touch));
        let (_, picked) = SettingRow::new(name.clone())
            .description(l10n.text(match self.normal_tools {
                true => VIEWER_SETTINGS_BAR_SIZE__DESCRIPTION,
                false => VIEWER_SETTINGS_BAR_SIZE_SHOW_ALONE,
            }))
            .show(ui, |ui| {
                Dropdown::new(
                    look,
                    name,
                    options,
                    size.index(),
                    SettingRow::value_width(ui),
                )
                .show(ui)
            });
        if let Some(size) = picked {
            prefs.show_bars.size = Some(size);
        }
        SettingRow::new(l10n.text(VIEWER_SETTINGS_SHOW_HIDDEN))
            .description(l10n.text(match self.normal_tools {
                true => VIEWER_SETTINGS_SHOW_HIDDEN__DESCRIPTION,
                false => VIEWER_SETTINGS_SHOW_HIDDEN_ALONE,
            }))
            .checkbox(ui, look, &mut prefs.show_hidden);
    }

    /// 「레이저 포인터 색」 and 「펜 색」.
    fn colours(&self, ui: &mut Ui, prefs: &mut ShowPrefs) {
        let l10n = self.l10n;
        let laser: Vec<_> = LaserColour::ALL
            .iter()
            .zip([
                VIEWER_SHOW_COLOR_RED,
                VIEWER_SHOW_COLOR_GREEN,
                VIEWER_SHOW_COLOR_BLUE,
            ])
            .map(|(colour, name)| (colour.color(), l10n.text(name)))
            .collect();
        let chosen = LaserColour::ALL
            .iter()
            .position(|colour| *colour == prefs.laser_colour);
        let picked = SettingRow::new(l10n.text(VIEWER_SETTINGS_LASER_COLOR))
            .swatches(ui, Swatches::new(&laser, chosen));
        if let Some(place) = picked {
            prefs.laser_colour = LaserColour::ALL[place];
        }
        let pen: Vec<_> = InkColour::ALL
            .iter()
            .zip([
                VIEWER_SHOW_COLOR_RED,
                VIEWER_SHOW_COLOR_BLUE,
                VIEWER_SHOW_COLOR_GREEN,
                VIEWER_SHOW_COLOR_YELLOW,
                VIEWER_SHOW_COLOR_BLACK,
                VIEWER_SHOW_COLOR_WHITE,
            ])
            .map(|(colour, name)| (colour.color(), l10n.text(name)))
            .collect();
        let chosen = InkColour::ALL
            .iter()
            .position(|colour| *colour == prefs.pen_colour);
        let picked = SettingRow::new(l10n.text(VIEWER_SETTINGS_PEN_COLOR))
            .description(l10n.text(VIEWER_SETTINGS_PEN_COLOR__DESCRIPTION))
            .swatches(ui, Swatches::new(&pen, chosen));
        if let Some(place) = picked {
            prefs.pen_colour = InkColour::ALL[place];
        }
    }
}
