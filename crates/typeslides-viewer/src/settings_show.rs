//! The settings page's 「슬라이드 쇼」 section (mockup 「뷰어 · 설정 · 슬라이드 쇼」): the screens a
//! show stands on and how it ends and shows its tools, the laser pointer's and the pen's
//! colours, and the presenter view's timer. The display, the presenter view and the timer are
//! desktop rows: the browser shows the slide show alone, on its own screen.

use egui::Ui;
#[cfg(not(target_arch = "wasm32"))]
use typecore_l10n::Args;
use typecore_look::tokens::settings::SETTING_VALUE_WIDTH;
use typecore_look::widgets::{Dropdown, SettingRow, Swatches};

use crate::Viewer;
use crate::components::SettingGroup;
use crate::keys::{
    VIEWER_SETTINGS_BAR_SIZE, VIEWER_SETTINGS_BAR_SIZE__DESCRIPTION,
    VIEWER_SETTINGS_BAR_SIZE_LARGE, VIEWER_SETTINGS_BAR_SIZE_MEDIUM,
    VIEWER_SETTINGS_BAR_SIZE_SMALL, VIEWER_SETTINGS_BLACK_END,
    VIEWER_SETTINGS_BLACK_END__DESCRIPTION, VIEWER_SETTINGS_GROUP_POINTER_PEN,
    VIEWER_SETTINGS_GROUP_SHOW_SCREENS, VIEWER_SETTINGS_LASER_COLOR, VIEWER_SETTINGS_PEN_COLOR,
    VIEWER_SETTINGS_PEN_COLOR__DESCRIPTION, VIEWER_SETTINGS_SHOW_HIDDEN,
    VIEWER_SETTINGS_SHOW_HIDDEN__DESCRIPTION, VIEWER_SETTINGS_SHOW_TOOLS,
    VIEWER_SETTINGS_SHOW_TOOLS_NEVER, VIEWER_SETTINGS_SHOW_TOOLS_ON_MOVE,
};
#[cfg(not(target_arch = "wasm32"))]
use crate::keys::{
    VIEWER_SETTINGS_GROUP_PRESENTER, VIEWER_SETTINGS_PRESENTER_VIEW,
    VIEWER_SETTINGS_PRESENTER_VIEW__DESCRIPTION, VIEWER_SETTINGS_SHOW_DISPLAY,
    VIEWER_SETTINGS_SHOW_DISPLAY__DESCRIPTION, VIEWER_SETTINGS_SHOW_DISPLAY_AUTO,
    VIEWER_SETTINGS_SHOW_DISPLAY_MAIN, VIEWER_SETTINGS_SHOW_DISPLAY_NAMED,
    VIEWER_SETTINGS_START_TIMER,
};
use crate::settings::BarSize;
use crate::settings::InkColour;
use crate::settings::LaserColour;
use crate::settings::Settings;
#[cfg(not(target_arch = "wasm32"))]
use crate::settings::ShowDisplay;
use crate::settings::ToolsBar;
use typeslides_panels::keys::{
    VIEWER_SHOW_COLOR_BLACK, VIEWER_SHOW_COLOR_BLUE, VIEWER_SHOW_COLOR_GREEN,
    VIEWER_SHOW_COLOR_RED, VIEWER_SHOW_COLOR_WHITE, VIEWER_SHOW_COLOR_YELLOW,
};

/// A value of the 「슬라이드 쇼」 section the user changed.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ShowIntent {
    #[cfg(not(target_arch = "wasm32"))]
    Display(ShowDisplay),
    #[cfg(not(target_arch = "wasm32"))]
    PresenterView(bool),
    EndBlack(bool),
    Tools(ToolsBar),
    BarSize(BarSize),
    Hidden(bool),
    Laser(LaserColour),
    Pen(InkColour),
    #[cfg(not(target_arch = "wasm32"))]
    TimerStarts(bool),
}

impl ShowIntent {
    /// Writes the value into `settings`.
    pub(crate) fn apply(self, settings: &mut Settings) {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            ShowIntent::Display(d) => settings.show_display = d,
            #[cfg(not(target_arch = "wasm32"))]
            ShowIntent::PresenterView(on) => settings.presenter_view = on,
            ShowIntent::EndBlack(on) => settings.end_black = on,
            ShowIntent::Tools(t) => settings.show_tools = t,
            ShowIntent::BarSize(size) => settings.show_bars.size = Some(size),
            ShowIntent::Hidden(on) => settings.show_hidden = on,
            ShowIntent::Laser(c) => settings.laser_colour = c,
            ShowIntent::Pen(c) => settings.pen_colour = c,
            #[cfg(not(target_arch = "wasm32"))]
            ShowIntent::TimerStarts(on) => settings.timer_starts = on,
        }
    }
}

impl Viewer {
    /// 「슬라이드 쇼」: the rows of its groups; what the user changed.
    pub(crate) fn show_rows(&self, ui: &mut Ui) -> Vec<ShowIntent> {
        let (look, l10n, s) = (&self.app.look(), &self.app.l10n(), &self.slides.settings);
        let mut intents = Vec::new();
        ui.spacing_mut().item_spacing.y = 0.0;
        SettingGroup::titled(l10n.text(VIEWER_SETTINGS_GROUP_SHOW_SCREENS)).show(ui, |ui| {
            #[cfg(not(target_arch = "wasm32"))]
            self.screen_rows(ui, &mut intents);
            let mut end_black = s.end_black;
            SettingRow::new(l10n.text(VIEWER_SETTINGS_BLACK_END))
                .description(l10n.text(VIEWER_SETTINGS_BLACK_END__DESCRIPTION))
                .checkbox(ui, look, &mut end_black);
            if end_black != s.end_black {
                intents.push(ShowIntent::EndBlack(end_black));
            }
            // A touch screen shows the tools at every press; the choice is a pointer's.
            if self.app.pointer_device() {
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
                    .position(|(t, _)| *t == s.show_tools)
                    .unwrap_or(0);
                let (_, picked) = SettingRow::new(name.clone()).show(ui, |ui| {
                    Dropdown::new(look, name, options, chosen, SETTING_VALUE_WIDTH).show(ui)
                });
                intents.extend(picked.map(ShowIntent::Tools));
            }
            let name = l10n.text(VIEWER_SETTINGS_BAR_SIZE);
            let options: Vec<_> = BarSize::ALL
                .into_iter()
                .zip([
                    VIEWER_SETTINGS_BAR_SIZE_SMALL,
                    VIEWER_SETTINGS_BAR_SIZE_MEDIUM,
                    VIEWER_SETTINGS_BAR_SIZE_LARGE,
                ])
                .map(|(size, key)| (size, l10n.text(key)))
                .collect();
            let size = s
                .show_bars
                .size
                .unwrap_or(BarSize::default_for(self.app.window_form().touch_input()));
            let (_, picked) = SettingRow::new(name.clone())
                .description(l10n.text(VIEWER_SETTINGS_BAR_SIZE__DESCRIPTION))
                .show(ui, |ui| {
                    Dropdown::new(look, name, options, size.index(), SETTING_VALUE_WIDTH).show(ui)
                });
            intents.extend(picked.map(ShowIntent::BarSize));
            let mut hidden = s.show_hidden;
            SettingRow::new(l10n.text(VIEWER_SETTINGS_SHOW_HIDDEN))
                .description(l10n.text(VIEWER_SETTINGS_SHOW_HIDDEN__DESCRIPTION))
                .checkbox(ui, look, &mut hidden);
            if hidden != s.show_hidden {
                intents.push(ShowIntent::Hidden(hidden));
            }
        });
        SettingGroup::titled(l10n.text(VIEWER_SETTINGS_GROUP_POINTER_PEN)).show(ui, |ui| {
            let names = [
                VIEWER_SHOW_COLOR_RED,
                VIEWER_SHOW_COLOR_GREEN,
                VIEWER_SHOW_COLOR_BLUE,
            ];
            let laser: Vec<_> = LaserColour::ALL
                .iter()
                .zip(names)
                .map(|(c, n)| (c.color(), l10n.text(n)))
                .collect();
            let chosen = LaserColour::ALL.iter().position(|c| *c == s.laser_colour);
            let (_, picked) = SettingRow::new(l10n.text(VIEWER_SETTINGS_LASER_COLOR))
                .show(ui, |ui| Swatches::new(&laser, chosen).show(ui));
            intents.extend(picked.map(|i| ShowIntent::Laser(LaserColour::ALL[i])));
            let names = [
                VIEWER_SHOW_COLOR_RED,
                VIEWER_SHOW_COLOR_BLUE,
                VIEWER_SHOW_COLOR_GREEN,
                VIEWER_SHOW_COLOR_YELLOW,
                VIEWER_SHOW_COLOR_BLACK,
                VIEWER_SHOW_COLOR_WHITE,
            ];
            let pen: Vec<_> = InkColour::ALL
                .iter()
                .zip(names)
                .map(|(c, n)| (c.color(), l10n.text(n)))
                .collect();
            let chosen = InkColour::ALL.iter().position(|c| *c == s.pen_colour);
            let (_, picked) = SettingRow::new(l10n.text(VIEWER_SETTINGS_PEN_COLOR))
                .description(l10n.text(VIEWER_SETTINGS_PEN_COLOR__DESCRIPTION))
                .show(ui, |ui| Swatches::new(&pen, chosen).show(ui));
            intents.extend(picked.map(|i| ShowIntent::Pen(InkColour::ALL[i])));
        });
        #[cfg(not(target_arch = "wasm32"))]
        SettingGroup::titled(l10n.text(VIEWER_SETTINGS_GROUP_PRESENTER)).show(ui, |ui| {
            let mut starts = s.timer_starts;
            SettingRow::new(l10n.text(VIEWER_SETTINGS_START_TIMER)).checkbox(ui, look, &mut starts);
            if starts != s.timer_starts {
                intents.push(ShowIntent::TimerStarts(starts));
            }
        });
        intents
    }

    /// Applies a value of the 「슬라이드 쇼」 section: kept in the settings, a show running
    /// following what it reads at once (the hidden slides, the tools bar, how it ends).
    pub(crate) fn apply_show_intent(&mut self, intent: ShowIntent) {
        self.change_settings(|s| intent.apply(s));
    }

    /// 「쇼를 띄울 디스플레이」 with every display connected by name, and 「발표자 보기 사용」.
    #[cfg(not(target_arch = "wasm32"))]
    fn screen_rows(&self, ui: &mut Ui, intents: &mut Vec<ShowIntent>) {
        let (look, l10n, s) = (&self.app.look(), &self.app.l10n(), &self.slides.settings);
        let name = l10n.text(VIEWER_SETTINGS_SHOW_DISPLAY);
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
        let named = |name: &str| {
            l10n.text_with(
                VIEWER_SETTINGS_SHOW_DISPLAY_NAMED,
                &Args::new().text("name", name),
            )
        };
        for display in self.displays() {
            let text = named(&display.name);
            options.push((ShowDisplay::Named(display.name), text));
        }
        // A display chosen before and not connected now stays listed by its name.
        if let ShowDisplay::Named(gone) = &s.show_display
            && !options.iter().any(|(d, _)| d == &s.show_display)
        {
            options.push((s.show_display.clone(), named(gone)));
        }
        let chosen = options
            .iter()
            .position(|(d, _)| *d == s.show_display)
            .unwrap_or(0);
        let (_, picked) = SettingRow::new(name.clone())
            .description(l10n.text(VIEWER_SETTINGS_SHOW_DISPLAY__DESCRIPTION))
            .show(ui, |ui| {
                Dropdown::new(look, name, options, chosen, SETTING_VALUE_WIDTH).show(ui)
            });
        intents.extend(picked.map(ShowIntent::Display));
        let mut presenter = s.presenter_view;
        SettingRow::new(l10n.text(VIEWER_SETTINGS_PRESENTER_VIEW))
            .description(l10n.text(VIEWER_SETTINGS_PRESENTER_VIEW__DESCRIPTION))
            .checkbox(ui, look, &mut presenter);
        if presenter != s.presenter_view {
            intents.push(ShowIntent::PresenterView(presenter));
        }
    }
}
