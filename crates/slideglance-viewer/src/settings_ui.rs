//! The settings page, the about page and the open-source license list: the pages of the
//! window's information page layout (viewer.md 「정보 쪽」) that follow the editor's 파일 ›
//! 옵션. The menu on the left chooses a section, each row on the right changes a value of
//! [`Settings`](crate::settings::Settings) or the display language at once, and the about
//! section holds the app's name, version and the buttons for the license list, the source
//! repository and the version text.
//!
//! A page draws from the viewer's state and answers what the user did as [`Intent`]s, which are
//! applied after the frame's drawing ends, so no widget holds the viewer while it changes.

use std::any::Any;

use egui::{Context, OpenUrl, Ui};
use typecore_l10n::{Args, Key, Language, Localizer};
use typecore_look::keys::{
    ABOUT_COPIED_MESSAGE, ABOUT_COPY_INFO, ABOUT_COPYRIGHT, ABOUT_LABEL_COPYRIGHT,
    ABOUT_LABEL_MADE_BY, ABOUT_LICENSES_COLUMN_LICENSE, ABOUT_LICENSES_COLUMN_NAME,
    ABOUT_LICENSES_COLUMN_USED_BY, ABOUT_LICENSES_HEADING, ABOUT_LICENSES_NO_TEXT,
    ABOUT_LICENSES_OTHERS, ABOUT_LICENSES_USES, ABOUT_LOGO_NAME, ABOUT_MADE_BY, ABOUT_OPEN_SOURCE,
    ABOUT_VERSION, ABOUT_VERSION_ONLY,
};
use typecore_look::tokens::backstage::MENU_WIDTH;
use typecore_look::tokens::settings::SETTING_VALUE_WIDTH;
use typecore_look::widgets::page::info_page;
use typecore_look::widgets::{
    Button, Dropdown, Edge, Label, Logo, MessageHost, SettingRow, SideMenu, SideMenuAnswer,
    SideMenuEntry, Surface, Tone, WindowLayout, button_row, scrolled,
};
use typecore_look::{Icon, Look};

use crate::App;
use crate::about::{APP_NAME, License, REPOSITORY};
use crate::commands::Command;
use crate::commands::ViewerCommands;
use crate::components::{
    AboutCard, AppearanceGroup, Crumb, LicenseRow, LicenseTable, PageTitle, SettingGroup,
};
use crate::hooks::AppHooks;
use crate::hosts::HostsCore;
use crate::keys::{
    VIEWER_ABOUT_LABEL_LICENSE, VIEWER_ABOUT_LICENSE, VIEWER_ABOUT_REPOSITORY,
    VIEWER_SETTINGS_A11Y_ANNOUNCE, VIEWER_SETTINGS_A11Y_ANNOUNCE__DESCRIPTION,
    VIEWER_SETTINGS_A11Y_FOCUS, VIEWER_SETTINGS_A11Y_FOCUS__DESCRIPTION,
    VIEWER_SETTINGS_A11Y_MOTION, VIEWER_SETTINGS_A11Y_MOTION__DESCRIPTION,
    VIEWER_SETTINGS_A11Y_MOTION_PLAY, VIEWER_SETTINGS_A11Y_MOTION_REDUCE,
    VIEWER_SETTINGS_A11Y_MOTION_SYSTEM, VIEWER_SETTINGS_BACK, VIEWER_SETTINGS_GROUP_LANGUAGE,
    VIEWER_SETTINGS_LANGUAGE, VIEWER_SETTINGS_LANGUAGE__DESCRIPTION,
    VIEWER_SETTINGS_LANGUAGE_SYSTEM, VIEWER_SETTINGS_PDF_HIDDEN,
    VIEWER_SETTINGS_PDF_HIDDEN__DESCRIPTION, VIEWER_SETTINGS_SECTION_ABOUT,
    VIEWER_SETTINGS_SECTION_ACCESSIBILITY, VIEWER_SETTINGS_SECTION_FONTS,
    VIEWER_SETTINGS_SECTION_GENERAL, VIEWER_SETTINGS_SECTION_PDF, VIEWER_SETTINGS_SECTION_SHOW,
    VIEWER_SETTINGS_SECTION_VIEW, VIEWER_SETTINGS_SECTIONS,
};
use crate::settings::SettingsCore;
use crate::settings::{Appearance, Motion, Section};
#[cfg(not(target_arch = "wasm32"))]
use crate::settings::{PdfFolder, Startup};
use crate::settings_fonts::FontIntent;
use crate::settings_show::ShowIntent;
use crate::settings_view::ViewIntent;
use crate::shell::ShellCore;
use crate::{BarCommand, Page, Viewer};
use typecore_commands::CoreCommand;

/// What the user did on the presentation's own settings rows.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum SlidesIntent {
    /// Changed 「숨긴 슬라이드 포함」 of the PDF export.
    PdfHidden(bool),
    /// Changed a value of the 「슬라이드 쇼」 section.
    Show(ShowIntent),
    /// Changed a value of the 「보기」 section.
    View(ViewIntent),
}

/// The presentation's `intent` as the settings page carries it.
fn slides_intent(intent: SlidesIntent) -> Intent {
    Intent::Product(Box::new(intent))
}

/// What the user did on a page of the settings.
#[derive(Debug)]
pub enum Intent {
    /// Did something on a row of the product's own, which the product reads back.
    Product(Box<dyn Any + Send>),
    /// Pressed 「설정」 in the narrow page's breadcrumb: the menu page again.
    Menu,
    /// Chose the display language, `None` for the system language.
    Language(Option<Language>),
    /// Chose the theme of the screens.
    Appearance(Appearance),
    #[cfg(not(target_arch = "wasm32"))]
    Startup(Startup),
    #[cfg(not(target_arch = "wasm32"))]
    RecentCount(usize),
    #[cfg(not(target_arch = "wasm32"))]
    ClearRecent,
    #[cfg(not(target_arch = "wasm32"))]
    PdfFolder(PdfFolder),
    #[cfg(not(target_arch = "wasm32"))]
    PdfOpen(bool),
    #[cfg(not(target_arch = "wasm32"))]
    AutoApply(bool),
    #[cfg(not(target_arch = "wasm32"))]
    InstalledFonts(bool),
    /// Did something to the font groups.
    Fonts(FontIntent),
    Motion(Motion),
    Announce(bool),
    FocusAlways(bool),
    /// Chose a section in the menu.
    Section(Section),
    /// Pressed the menu's back row.
    Back,
    ShowLicenses,
    CopyVersion,
    OpenRepository,
}

/// What the user did on the menu.
fn menu_intent(answer: SideMenuAnswer<Section>) -> Intent {
    match answer {
        SideMenuAnswer::Back => Intent::Back,
        SideMenuAnswer::Chosen(section) => Intent::Section(section),
    }
}

impl Section {
    fn label(self) -> Key {
        match self {
            Section::General => VIEWER_SETTINGS_SECTION_GENERAL,
            Section::View => VIEWER_SETTINGS_SECTION_VIEW,
            Section::Show => VIEWER_SETTINGS_SECTION_SHOW,
            Section::Fonts => VIEWER_SETTINGS_SECTION_FONTS,
            Section::PdfExport => VIEWER_SETTINGS_SECTION_PDF,
            Section::Accessibility => VIEWER_SETTINGS_SECTION_ACCESSIBILITY,
            Section::About => VIEWER_SETTINGS_SECTION_ABOUT,
        }
    }

    fn icon(self) -> Icon {
        match self {
            Section::General => Icon::Settings,
            Section::View => Icon::SlideText,
            Section::Show => Icon::SlidePlay,
            Section::Fonts => Icon::TextFont,
            Section::PdfExport => Icon::ArrowExport,
            Section::Accessibility => Icon::Accessibility,
            Section::About => Icon::Info,
        }
    }
}

impl Viewer {
    /// The rows of the presentation's own settings sections: 「보기」, 「슬라이드 쇼」 and
    /// 「PDF 내보내기」.
    pub(crate) fn presentation_settings_rows(
        &self,
        ui: &mut Ui,
        section: Section,
        intents: &mut Vec<Intent>,
    ) {
        match section {
            Section::View => intents.extend(
                self.view_rows(ui)
                    .into_iter()
                    .map(|intent| slides_intent(SlidesIntent::View(intent))),
            ),
            Section::Show => intents.extend(
                self.show_rows(ui)
                    .into_iter()
                    .map(|intent| slides_intent(SlidesIntent::Show(intent))),
            ),
            Section::PdfExport => self.pdf_rows(ui, intents),
            Section::General | Section::Fonts | Section::Accessibility | Section::About => {}
        }
    }

    /// Writes what a settings row changed into the presentation's settings.
    pub(crate) fn write_settings_intent(&mut self, intent: Intent) {
        match intent {
            #[cfg(not(target_arch = "wasm32"))]
            Intent::Startup(startup) => self.change_settings(|s| s.startup = startup),
            #[cfg(not(target_arch = "wasm32"))]
            Intent::RecentCount(count) => self.change_settings(|s| s.recent_count = count),
            #[cfg(not(target_arch = "wasm32"))]
            Intent::PdfFolder(folder) => self.change_settings(|s| s.pdf_folder = folder),
            Intent::Product(intent) => match intent.downcast::<SlidesIntent>().map(|i| *i) {
                Ok(SlidesIntent::PdfHidden(hidden)) => {
                    self.change_settings(|s| s.pdf_hidden = hidden);
                }
                Ok(SlidesIntent::Show(intent)) => self.apply_show_intent(intent),
                Ok(SlidesIntent::View(intent)) => self.apply_view_intent(intent),
                Err(_) => {}
            },
            #[cfg(not(target_arch = "wasm32"))]
            Intent::PdfOpen(open) => self.change_settings(|s| s.pdf_open = open),
            #[cfg(not(target_arch = "wasm32"))]
            Intent::AutoApply(on) => self.change_settings(|s| s.auto_apply = on),
            #[cfg(not(target_arch = "wasm32"))]
            Intent::InstalledFonts(on) => self.change_settings(|s| s.installed_fonts = on),
            Intent::Appearance(appearance) => self.change_settings(|s| s.appearance = appearance),
            Intent::Motion(motion) => self.change_settings(|s| s.motion = motion),
            Intent::Announce(on) => self.change_settings(|s| s.announce = on),
            Intent::FocusAlways(on) => self.change_settings(|s| s.focus_always = on),
            _ => {}
        }
    }

    /// 「PDF 내보내기」: where the export dialog starts and what it starts with.
    fn pdf_rows(&self, ui: &mut Ui, intents: &mut Vec<Intent>) {
        let (look, l10n) = (&self.app.look, &self.app.l10n);
        ui.spacing_mut().item_spacing.y = 0.0;
        SettingGroup::untitled().show(ui, |ui| {
            #[cfg(not(target_arch = "wasm32"))]
            self.pdf_folder_row(ui, intents);
            let mut hidden = self.slides.settings.pdf_hidden;
            SettingRow::new(l10n.text(VIEWER_SETTINGS_PDF_HIDDEN))
                .description(l10n.text(VIEWER_SETTINGS_PDF_HIDDEN__DESCRIPTION))
                .checkbox(ui, look, &mut hidden);
            if hidden != self.slides.settings.pdf_hidden {
                intents.push(slides_intent(SlidesIntent::PdfHidden(hidden)));
            }
            #[cfg(not(target_arch = "wasm32"))]
            self.pdf_open_row(ui, intents);
        });
    }
}

/// The app's code of this module, written over what the product hands it ([`AppHooks`]).
pub(crate) trait SettingsUiCore: AppHooks {
    /// 「일반 › 개인 설정」: 「어둡게 모드 끄기」, the group both apps draw.
    fn appearance_rows(&self, ui: &mut Ui, intents: &mut Vec<Intent>) {
        if let Some(appearance) = AppearanceGroup::new(
            &self.app().look,
            &self.app().l10n,
            self.app_settings().appearance(),
        )
        .show(ui)
        {
            intents.push(Intent::Appearance(appearance));
        }
    }

    /// 「글꼴」: whether the fonts installed on the machine are read (desktop; the browser reads
    /// none), then the font groups ([`crate::settings_fonts`]).
    fn font_rows(&self, ui: &mut Ui, intents: &mut Vec<Intent>) {
        ui.spacing_mut().item_spacing.y = 0.0;
        // The installed fonts row stands first in the section's one group (desktop).
        let mut installed: Option<bool> = None;
        let first = |ui: &mut Ui| {
            #[cfg(not(target_arch = "wasm32"))]
            {
                use crate::keys::{
                    VIEWER_SETTINGS_INSTALLED_FONTS, VIEWER_SETTINGS_INSTALLED_FONTS__DESCRIPTION,
                };

                let mut on = self.app_settings().installed_fonts();
                SettingRow::new(self.app().l10n.text(VIEWER_SETTINGS_INSTALLED_FONTS))
                    .description(
                        self.app()
                            .l10n
                            .text(VIEWER_SETTINGS_INSTALLED_FONTS__DESCRIPTION),
                    )
                    .checkbox(ui, &self.app().look, &mut on);
                if on != self.app_settings().installed_fonts() {
                    installed = Some(on);
                }
            }
            #[cfg(target_arch = "wasm32")]
            let _ = (ui, &mut installed);
        };
        let fonts = self.app().font_set_rows(ui, first);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(on) = installed {
            intents.push(Intent::InstalledFonts(on));
        }
        intents.extend(fonts.into_iter().map(Intent::Fonts));
    }

    /// 「접근성」: what a screen reader is told of the slides, how a show plays animations and
    /// transitions, and when the focus ring is drawn.
    fn accessibility_rows(&self, ui: &mut Ui, intents: &mut Vec<Intent>) {
        let (look, l10n) = (&self.app().look, &self.app().l10n);
        ui.spacing_mut().item_spacing.y = 0.0;
        SettingGroup::untitled().show(ui, |ui| {
            let mut announce = self.app_settings().announce();
            SettingRow::new(l10n.text(VIEWER_SETTINGS_A11Y_ANNOUNCE))
                .description(l10n.text(VIEWER_SETTINGS_A11Y_ANNOUNCE__DESCRIPTION))
                .checkbox(ui, look, &mut announce);
            if announce != self.app_settings().announce() {
                intents.push(Intent::Announce(announce));
            }
            let name = l10n.text(VIEWER_SETTINGS_A11Y_MOTION);
            let options = vec![
                (Motion::Play, l10n.text(VIEWER_SETTINGS_A11Y_MOTION_PLAY)),
                (
                    Motion::Reduce,
                    l10n.text(VIEWER_SETTINGS_A11Y_MOTION_REDUCE),
                ),
                (
                    Motion::System,
                    l10n.text(VIEWER_SETTINGS_A11Y_MOTION_SYSTEM),
                ),
            ];
            let chosen = options
                .iter()
                .position(|(motion, _)| *motion == self.app_settings().motion())
                .unwrap_or(0);
            let (_, picked) = SettingRow::new(name.clone())
                .description(l10n.text(VIEWER_SETTINGS_A11Y_MOTION__DESCRIPTION))
                .show(ui, |ui| {
                    Dropdown::new(look, name, options, chosen, SETTING_VALUE_WIDTH).show(ui)
                });
            if let Some(motion) = picked {
                intents.push(Intent::Motion(motion));
            }
            let mut focus = self.app_settings().focus_always();
            SettingRow::new(l10n.text(VIEWER_SETTINGS_A11Y_FOCUS))
                .description(l10n.text(VIEWER_SETTINGS_A11Y_FOCUS__DESCRIPTION))
                .checkbox(ui, look, &mut focus);
            if focus != self.app_settings().focus_always() {
                intents.push(Intent::FocusAlways(focus));
            }
        });
    }

    /// 「저장 위치」 (desktop): where the export dialog starts its location.
    #[cfg(not(target_arch = "wasm32"))]
    fn pdf_folder_row(&self, ui: &mut Ui, intents: &mut Vec<Intent>) {
        use crate::keys::{
            VIEWER_SETTINGS_PDF_FOLDER, VIEWER_SETTINGS_PDF_FOLDER__DESCRIPTION,
            VIEWER_SETTINGS_PDF_FOLDER_BESIDE, VIEWER_SETTINGS_PDF_FOLDER_DOCUMENTS,
            VIEWER_SETTINGS_PDF_FOLDER_LAST,
        };

        let (look, l10n) = (&self.app().look, &self.app().l10n);
        let name = l10n.text(VIEWER_SETTINGS_PDF_FOLDER);
        let options = vec![
            (PdfFolder::Last, l10n.text(VIEWER_SETTINGS_PDF_FOLDER_LAST)),
            (
                PdfFolder::Documents,
                l10n.text(VIEWER_SETTINGS_PDF_FOLDER_DOCUMENTS),
            ),
            (
                PdfFolder::Beside,
                l10n.text(VIEWER_SETTINGS_PDF_FOLDER_BESIDE),
            ),
        ];
        let chosen = options
            .iter()
            .position(|(folder, _)| *folder == self.app_settings().pdf_folder())
            .unwrap_or(0);
        let (_, picked) = SettingRow::new(name.clone())
            .description(l10n.text(VIEWER_SETTINGS_PDF_FOLDER__DESCRIPTION))
            .show(ui, |ui| {
                Dropdown::new(look, name, options, chosen, SETTING_VALUE_WIDTH).show(ui)
            });
        if let Some(folder) = picked {
            intents.push(Intent::PdfFolder(folder));
        }
    }

    /// 「내보낸 뒤 파일 열기」 (desktop).
    #[cfg(not(target_arch = "wasm32"))]
    fn pdf_open_row(&self, ui: &mut Ui, intents: &mut Vec<Intent>) {
        use crate::keys::VIEWER_SETTINGS_PDF_OPEN;

        let mut open = self.app_settings().pdf_open();
        SettingRow::new(self.app().l10n.text(VIEWER_SETTINGS_PDF_OPEN)).checkbox(
            ui,
            &self.app().look,
            &mut open,
        );
        if open != self.app_settings().pdf_open() {
            intents.push(Intent::PdfOpen(open));
        }
    }

    /// 「시작」: what the viewer shows when it starts and the recent list (desktop).
    #[cfg(not(target_arch = "wasm32"))]
    fn start_rows(&self, ui: &mut Ui, intents: &mut Vec<Intent>) {
        use crate::keys::{
            VIEWER_SETTINGS_AUTO_APPLY, VIEWER_SETTINGS_AUTO_APPLY__DESCRIPTION,
            VIEWER_SETTINGS_GROUP_START, VIEWER_SETTINGS_RECENT_CLEAR,
            VIEWER_SETTINGS_RECENT_COUNT, VIEWER_SETTINGS_RECENT_COUNT__DESCRIPTION,
            VIEWER_SETTINGS_STARTUP, VIEWER_SETTINGS_STARTUP_LAST,
            VIEWER_SETTINGS_STARTUP_START_PAGE,
        };
        use crate::settings::RECENT_COUNTS;
        use typecore_look::tokens::settings::NUMBER_DROPDOWN_WIDTH;

        let (look, l10n) = (&self.app().look, &self.app().l10n);
        SettingGroup::titled(l10n.text(VIEWER_SETTINGS_GROUP_START)).show(ui, |ui| {
            let name = l10n.text(VIEWER_SETTINGS_STARTUP);
            let options = vec![
                (
                    Startup::StartPage,
                    l10n.text(VIEWER_SETTINGS_STARTUP_START_PAGE),
                ),
                (
                    Startup::LastPresentation,
                    l10n.text(VIEWER_SETTINGS_STARTUP_LAST),
                ),
            ];
            let chosen = usize::from(self.app_settings().startup() == Startup::LastPresentation);
            let (_, picked) = SettingRow::new(name.clone()).show(ui, |ui| {
                Dropdown::new(look, name, options, chosen, SETTING_VALUE_WIDTH).show(ui)
            });
            if let Some(startup) = picked {
                intents.push(Intent::Startup(startup));
            }
            let name = l10n.text(VIEWER_SETTINGS_RECENT_COUNT);
            let options: Vec<(usize, _)> = RECENT_COUNTS
                .iter()
                .map(|count| (*count, l10n.number(*count as f64, Some(0))))
                .collect();
            let chosen = RECENT_COUNTS
                .iter()
                .position(|count| *count == self.app_settings().recent_count())
                .unwrap_or(0);
            let (_, (picked, clear)) = SettingRow::new(name.clone())
                .description(l10n.text(VIEWER_SETTINGS_RECENT_COUNT__DESCRIPTION))
                .show(ui, |ui| {
                    let picked =
                        Dropdown::new(look, name, options, chosen, NUMBER_DROPDOWN_WIDTH).show(ui);
                    let clear = ui
                        .add(Button::secondary(
                            look,
                            l10n.text(VIEWER_SETTINGS_RECENT_CLEAR),
                        ))
                        .clicked();
                    (picked, clear)
                });
            if let Some(count) = picked {
                intents.push(Intent::RecentCount(count));
            }
            if clear {
                intents.push(Intent::ClearRecent);
            }
            let mut on = self.app_settings().auto_apply();
            SettingRow::new(l10n.text(VIEWER_SETTINGS_AUTO_APPLY))
                .description(l10n.text(VIEWER_SETTINGS_AUTO_APPLY__DESCRIPTION))
                .checkbox(ui, look, &mut on);
            if on != self.app_settings().auto_apply() {
                intents.push(Intent::AutoApply(on));
            }
        });
    }

    /// The settings page at `section`, over the whole window.
    fn settings_page(&mut self, ui: &mut Ui, section: Section) {
        let mut intents = Vec::new();
        let mut bars = self.take_bars();
        let mut pressed = None;
        let ctx = ui.ctx().clone();
        let mut layout = WindowLayout::new(ui, "settings");
        // The page runs under the macOS window buttons as the normal view does.
        self.title_bar(&ctx, &mut layout);
        {
            let (look, l10n) = (&self.app().look, &self.app().l10n);
            let menu = App::settings_menu(look, l10n, self.app().about.is_some(), section);
            // The narrow layout has no room for the menu beside the page: the menu is a page of
            // its own across the window, and a section's page names its way back in a
            // breadcrumb (viewer.md 「너비 등급과 터치 배치」 설정 쪽).
            let narrow = self.app().window_form.form().narrow();
            if narrow && self.app().settings_menu_page {
                if let Some(answer) = layout.body(Surface::Menu, |ui| menu.show(ui)) {
                    intents.push(menu_intent(answer));
                }
            } else {
                if !narrow
                    && let Some(answer) =
                        layout.pane(Edge::Left, MENU_WIDTH, Surface::Menu, |ui| menu.show(ui))
                {
                    intents.push(menu_intent(answer));
                }
                layout.body(Surface::Panel, |ui| {
                    // The window's bar stands at the top of the page and moves the page below it.
                    pressed = bars.show_in_flow(ui, look, l10n);
                    info_page(ui, |ui| {
                        if narrow {
                            let crumb = Crumb::new(
                                look,
                                l10n.text(Command::Core(CoreCommand::Options).spec().label),
                                l10n.text(section.label()),
                            );
                            if crumb.show(ui) {
                                intents.push(Intent::Menu);
                            }
                        }
                        ui.add(PageTitle(l10n.text(section.label())));
                        scrolled(ui, "slideglance-viewer-settings", |ui| match section {
                            Section::General => self.general_rows(ui, &mut intents),
                            Section::View | Section::Show | Section::PdfExport => {
                                self.product_settings_rows(ui, section, &mut intents);
                            }
                            Section::Fonts => self.font_rows(ui, &mut intents),
                            Section::Accessibility => self.accessibility_rows(ui, &mut intents),
                            Section::About => self.app().about_card(ui, look, &mut intents),
                        });
                    });
                });
            }
        }
        self.app_mut().hosts.bars = bars;
        if let Some(outcome) = pressed {
            self.bar_pressed(ui.ctx(), outcome);
        }
        self.apply_intents(ui.ctx(), intents);
    }

    /// Posts the bar the window calls for and takes the bar host out of the viewer, so a page can
    /// draw the bar while the rest of the viewer is borrowed; the page puts the host back.
    fn take_bars(&mut self) -> MessageHost<BarCommand> {
        self.post_bar();
        std::mem::take(&mut self.app_mut().hosts.bars)
    }

    /// 「일반」: the display language and, on the desktop, start-up and the recent list.
    fn general_rows(&self, ui: &mut Ui, intents: &mut Vec<Intent>) {
        let (look, l10n) = (&self.app().look, &self.app().l10n);
        ui.spacing_mut().item_spacing.y = 0.0;
        SettingGroup::titled(l10n.text(VIEWER_SETTINGS_GROUP_LANGUAGE)).show(ui, |ui| {
            let system = l10n.text_with(
                VIEWER_SETTINGS_LANGUAGE_SYSTEM,
                &Args::new().text("name", self.app().system_language().native_name()),
            );
            let mut options = vec![(None, system)];
            for language in Language::CHOOSABLE {
                options.push((Some(language), l10n.language_name(language)));
            }
            let chosen = options
                .iter()
                .position(|(language, _)| *language == self.app().chosen_language())
                .unwrap_or(0);
            let name = l10n.text(VIEWER_SETTINGS_LANGUAGE);
            let (_, picked) = SettingRow::new(name.clone())
                .description(l10n.text(VIEWER_SETTINGS_LANGUAGE__DESCRIPTION))
                .show(ui, |ui| {
                    Dropdown::new(look, name, options, chosen, SETTING_VALUE_WIDTH).show(ui)
                });
            if let Some(language) = picked {
                intents.push(Intent::Language(language));
            }
        });
        self.appearance_rows(ui, intents);
        #[cfg(not(target_arch = "wasm32"))]
        self.start_rows(ui, intents);
    }

    /// The open-source license list under 「정보」, over the whole window.
    fn licenses_page(&mut self, ui: &mut Ui) {
        let mut intents = Vec::new();
        self.app_mut().write_license_rows();
        if self.app_mut().about.is_none() {
            self.app_mut().page = None;
            return;
        }
        let mut bars = self.take_bars();
        let mut pressed = None;
        let ctx = ui.ctx().clone();
        let mut layout = WindowLayout::new(ui, "settings");
        self.title_bar(&ctx, &mut layout);
        {
            let App {
                look,
                l10n,
                licenses,
                ..
            } = self.app_mut();
            let menu = App::settings_menu(look, l10n, true, Section::About);
            if let Some(answer) =
                layout.pane(Edge::Left, MENU_WIDTH, Surface::Menu, |ui| menu.show(ui))
            {
                intents.push(menu_intent(answer));
            }
            layout.body(Surface::Panel, |ui| {
                pressed = bars.show_in_flow(ui, look, l10n);
                info_page(ui, |ui| {
                    let crumb = Crumb::new(
                        look,
                        l10n.text(VIEWER_SETTINGS_SECTION_ABOUT),
                        l10n.text(ABOUT_LICENSES_HEADING),
                    );
                    if crumb.show(ui) {
                        intents.push(Intent::Section(Section::About));
                    }
                    ui.add(PageTitle(l10n.text(ABOUT_LICENSES_HEADING)));
                    let table = LicenseTable {
                        headers: [
                            l10n.text(ABOUT_LICENSES_COLUMN_NAME),
                            l10n.text(ABOUT_LICENSES_COLUMN_LICENSE),
                            l10n.text(ABOUT_LICENSES_COLUMN_USED_BY),
                        ],
                        rows: &licenses.rows,
                        no_text: l10n.text(ABOUT_LICENSES_NO_TEXT),
                    };
                    let bodies = &licenses.bodies;
                    table.show(ui, &mut licenses.open, |index| {
                        bodies.get(index).map(String::as_str)
                    });
                });
            });
        }
        self.app_mut().hosts.bars = bars;
        if let Some(outcome) = pressed {
            self.bar_pressed(ui.ctx(), outcome);
        }
        self.apply_intents(ui.ctx(), intents);
    }

    /// Does what the user did on the page, after the page was drawn.
    fn apply_intents(&mut self, ctx: &Context, intents: Vec<Intent>) {
        for intent in intents {
            match intent {
                Intent::Language(language) => self.choose_language(language),
                #[cfg(not(target_arch = "wasm32"))]
                Intent::ClearRecent => self.app_mut().clear_recent(),
                Intent::Fonts(intent) => self.app_mut().apply_font_intent(intent),
                Intent::Section(section) => {
                    self.app_mut().settings_menu_page = false;
                    self.app_mut().open_page(Page::Settings(section));
                }
                Intent::Menu => self.app_mut().settings_menu_page = true,
                Intent::Back => self.app_mut().close_page(),
                Intent::ShowLicenses => self.app_mut().open_page(Page::Licenses),
                Intent::CopyVersion => {
                    if let Some(about) = &self.app_mut().about {
                        ctx.copy_text(about.version_text(APP_NAME));
                        self.app_mut().version_copied = true;
                    }
                }
                Intent::OpenRepository => ctx.open_url(OpenUrl::new_tab(REPOSITORY)),
                // The settings document is the product's: it writes every value.
                intent => self.apply_settings_intent(intent),
            }
        }
    }
}

impl<H: AppHooks + ?Sized> SettingsUiCore for H {}

impl App {
    /// The menu of the settings page with `chosen` chosen: the settings of this build, then,
    /// below a separator, the about section when the app gave one.
    fn settings_menu<'a>(
        look: &'a Look,
        l10n: &Localizer,
        about: bool,
        chosen: Section,
    ) -> SideMenu<'a, Section> {
        let row = |section: Section| {
            SideMenuEntry::Row(section, section.icon(), l10n.text(section.label()))
        };
        let mut entries: Vec<_> = Section::SETTINGS.into_iter().map(row).collect();
        if about {
            entries.push(SideMenuEntry::Separator);
            entries.push(row(Section::About));
        }
        SideMenu::new(look, l10n.text(VIEWER_SETTINGS_BACK), entries)
            .name(l10n.text(VIEWER_SETTINGS_SECTIONS))
            .chosen(chosen)
    }

    /// 「정보」: the logo, the app's name and version, and the buttons.
    fn about_card(&self, ui: &mut Ui, look: &Look, intents: &mut Vec<Intent>) {
        let l10n = &self.l10n;
        let Some(about) = &self.about else {
            return;
        };
        let version = match about.commit {
            Some(commit) => l10n.text_with(
                ABOUT_VERSION,
                &Args::new()
                    .text("version", about.version)
                    .text("commit", commit),
            ),
            None => l10n.text_with(
                ABOUT_VERSION_ONLY,
                &Args::new().text("version", about.version),
            ),
        };
        let facts = vec![
            (l10n.text(ABOUT_LABEL_MADE_BY), l10n.text(ABOUT_MADE_BY)),
            (l10n.text(ABOUT_LABEL_COPYRIGHT), l10n.text(ABOUT_COPYRIGHT)),
            (
                l10n.text(VIEWER_ABOUT_LABEL_LICENSE),
                l10n.text(VIEWER_ABOUT_LICENSE),
            ),
        ];
        let logo = Logo::new(
            crate::about::LOGO_SVG,
            l10n.text(ABOUT_LOGO_NAME),
            typecore_look::tokens::about::LOGO,
        );
        AboutCard::new(logo, APP_NAME, version, facts).show(ui, |ui| {
            button_row(ui, |ui| {
                if ui
                    .add(Button::secondary(look, l10n.text(ABOUT_OPEN_SOURCE)))
                    .clicked()
                {
                    intents.push(Intent::ShowLicenses);
                }
                if ui
                    .add(Button::secondary(look, l10n.text(VIEWER_ABOUT_REPOSITORY)))
                    .clicked()
                {
                    intents.push(Intent::OpenRepository);
                }
                if ui
                    .add(Button::secondary(look, l10n.text(ABOUT_COPY_INFO)))
                    .clicked()
                {
                    intents.push(Intent::CopyVersion);
                }
                if self.version_copied {
                    ui.add(Label::new(l10n.text(ABOUT_COPIED_MESSAGE)).tone(Tone::Secondary));
                }
            });
        });
    }

    /// Writes the license list's rows in the UI language unless they were written in it.
    fn write_license_rows(&mut self) {
        let revision = self.l10n.revision();
        if self.licenses.revision == Some(revision) {
            return;
        }
        let Some(about) = self.about else {
            return;
        };
        let l10n = &self.l10n;
        let no_text = l10n.text(ABOUT_LICENSES_NO_TEXT);
        let mut rows = Vec::new();
        let mut bodies = Vec::new();
        for group in about.groups {
            // The uses' names in the window's language, one list.
            let names: Vec<String> = group
                .uses
                .iter()
                .map(|id| l10n.text(Key::message(id)).as_str().to_owned())
                .collect();
            let used_by = (!names.is_empty()).then(|| {
                l10n.text_with(
                    ABOUT_LICENSES_USES,
                    &Args::new().text("names", names.join(", ")),
                )
            });
            rows.push(LicenseRow {
                name: group.name.to_owned(),
                license: group.license.to_owned(),
                used_by,
            });
            let members: Vec<&License> = group
                .members
                .iter()
                .filter_map(|i| about.licenses.get(*i as usize))
                .collect();
            bodies.push(about.texts_of(&members, no_text.as_str()));
        }
        let others = about.others();
        if !others.is_empty() {
            rows.push(LicenseRow {
                name: l10n
                    .text_with(
                        ABOUT_LICENSES_OTHERS,
                        &Args::new().number("count", others.len() as f64),
                    )
                    .as_str()
                    .to_owned(),
                license: String::new(),
                used_by: None,
            });
            bodies.push(about.texts_of(&others, no_text.as_str()));
        }
        self.licenses.rows = rows;
        self.licenses.bodies = bodies;
        self.licenses.revision = Some(revision);
    }

    /// Closes the page over the view and lets go of what it kept.
    pub(crate) fn close_page(&mut self) {
        self.page = None;
        self.version_copied = false;
        self.licenses.release();
    }
}

/// What the license list keeps while its page is open: its rows in the UI language and the
/// row that shows its license text.
///
/// Bound: one row for each entry the app gave, released when the page closes.
#[derive(Debug, Default)]
pub(crate) struct Licenses {
    pub rows: Vec<LicenseRow>,
    /// What opening each row shows: its entries' license texts.
    pub bodies: Vec<String>,
    pub revision: Option<u64>,
    pub open: Option<usize>,
}

impl Licenses {
    fn release(&mut self) {
        *self = Licenses::default();
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use egui::{Context, OutputCommand};
    use typecore_l10n::Language;

    use super::*;
    use crate::AppCore;
    use crate::about::{AboutInfo, License, LicenseGroup, Use, UsedBy};

    const LICENSES: &[License] = &[
        License {
            name: "egui",
            version: "0.37.0",
            license: "MIT OR Apache-2.0",
            used_by: UsedBy::Crates {
                names: &["typecore-look"],
                more: 0,
            },
            text: Some(0),
        },
        License {
            name: "taffy",
            version: "0.9.1",
            license: "MIT",
            used_by: UsedBy::Crates {
                names: &[
                    "slideglance-layout",
                    "slideglance-doc",
                    "slideglance-render",
                ],
                more: 4,
            },
            text: None,
        },
        License {
            name: "Fluent UI System Icons",
            version: "",
            license: "MIT",
            used_by: UsedBy::Purpose(Use::Icons),
            text: None,
        },
    ];

    const GROUPS: &[LicenseGroup] = &[
        LicenseGroup {
            name: "egui · eframe",
            license: "MIT OR Apache-2.0",
            uses: &["about-licenses-use-screen"],
            members: &[0],
        },
        LicenseGroup {
            name: "Fluent UI System Icons",
            license: "MIT",
            uses: &["about-licenses-use-icons", "about-licenses-use-svg"],
            members: &[2],
        },
    ];

    const ABOUT: AboutInfo = AboutInfo {
        version: "1.2.3",
        commit: Some("abc1234"),
        licenses: LICENSES,
        groups: GROUPS,
        texts: &["MIT text"],
    };

    fn viewer(language: Language) -> Viewer {
        let mut v = Viewer::default();
        v.set_about(ABOUT);
        v.set_language(language);
        v
    }

    /// 「버전 정보 복사」 puts the app's name, version, commit and system on the clipboard, and
    /// 「GitHub 저장소」 opens the repository in a new tab.
    #[test]
    fn the_about_buttons_copy_the_version_text_and_open_the_repository() {
        let ctx = Context::default();
        let mut v = viewer(Language::Korean);
        v.apply_intents(&ctx, vec![Intent::CopyVersion, Intent::OpenRepository]);
        let commands = ctx.output(|o| o.commands.clone());
        assert!(
            commands.iter().any(|c| matches!(
                c,
                OutputCommand::CopyText(text) if *text == ABOUT.version_text(APP_NAME)
            )),
            "{commands:?}"
        );
        assert!(commands.iter().any(|c| matches!(
            c,
            OutputCommand::OpenUrl(open)
                if open.url == "https://github.com/SlideGlance/slideglance-viewer" && open.new_tab
        )));
        assert!(v.app.version_copied, "the page says it was copied");
        v.apply_intents(&ctx, vec![Intent::Section(Section::General)]);
        assert!(!v.app.version_copied, "and forgets it on another section");
    }

    /// The rows are the groups, each with its uses in the language of the window, then one row
    /// of the libraries no group stands for; opening a row shows its entries' texts.
    #[test]
    fn the_license_rows_are_the_groups_and_one_row_of_the_other_libraries() {
        let mut v = viewer(Language::Korean);
        v.write_license_rows();
        let names: Vec<&str> = v
            .app
            .licenses
            .rows
            .iter()
            .map(|r| r.name.as_str())
            .collect();
        assert_eq!(
            names,
            [
                "egui · eframe",
                "Fluent UI System Icons",
                "그 밖의 라이브러리 1개"
            ]
        );
        let used: Vec<Option<&str>> = v
            .app
            .licenses
            .rows
            .iter()
            .map(|r| r.used_by.as_ref().map(|u| u.as_str()))
            .collect();
        assert_eq!(
            used,
            [Some("화면과 창"), Some("아이콘, 아이콘과 SVG 그림"), None]
        );
        assert!(v.app.licenses.bodies[0].starts_with("egui 0.37.0\n\nMIT text"));
        assert!(v.app.licenses.bodies[2].starts_with("taffy 0.9.1\n\n"));

        v.set_language(Language::English);
        v.write_license_rows();
        let used: Vec<Option<&str>> = v
            .app
            .licenses
            .rows
            .iter()
            .map(|r| r.used_by.as_ref().map(|u| u.as_str()))
            .collect();
        assert_eq!(
            used,
            [
                Some("Screens and windows"),
                Some("Icons, Icons and SVG pictures"),
                None
            ]
        );
        assert_eq!(v.app.licenses.rows[2].name, "1 other library");
    }

    /// The rows are written once for a language, and let go with the page.
    #[test]
    fn the_rows_are_written_once_a_language_and_let_go_when_the_page_closes() {
        let ctx = Context::default();
        let mut v = viewer(Language::Korean);
        for _ in 0..200 {
            v.app.page = Some(Page::Licenses);
            v.write_license_rows();
            let revision = v.app.licenses.revision;
            v.write_license_rows();
            assert_eq!(v.app.licenses.revision, revision, "not written again");
            assert_eq!(v.app.licenses.rows.len(), GROUPS.len() + 1);
            v.app.licenses.open = Some(1);
            v.close_page();
            assert!(
                v.app.licenses.rows.is_empty()
                    && v.app.licenses.bodies.is_empty()
                    && v.app.licenses.open.is_none()
            );
        }
        let _ = ctx;
    }
}
