//! The settings page, the about page and the open-source license list: the pages of the
//! window's information page layout (viewer.md 「정보 쪽」) that follow the editor's 파일 ›
//! 옵션. The menu on the left chooses a section, each row on the right changes a value of
//! [`Settings`](crate::settings::Settings) or the display language at once, and the about
//! section holds the app's name, version and the buttons for the license list, the source
//! repository and the version text.
//!
//! A page draws from the viewer's state and answers what the user did as [`Intent`]s, which are
//! applied after the frame's drawing ends, so no widget holds the viewer while it changes.

use egui::{Context, OpenUrl, Ui};
use slideglance_l10n::{Args, Key, Language, Localizer};
use slideglance_look::tokens::backstage::MENU_WIDTH;
use slideglance_look::tokens::settings::SETTING_VALUE_WIDTH;
use slideglance_look::widgets::page::info_page;
use slideglance_look::widgets::{
    Button, Dropdown, Edge, Label, Logo, MessageHost, SettingRow, SideMenu, SideMenuAnswer,
    SideMenuEntry, Surface, Tone, WindowLayout, button_row, scrolled,
};
use slideglance_look::{Icon, Look};

use crate::about::{APP_NAME, License, REPOSITORY};
use crate::commands::Command;
use crate::components::{AboutCard, Crumb, LicenseRow, LicenseTable, PageTitle, SettingGroup};
use crate::keys::{
    VIEWER_ABOUT_COPIED_MESSAGE, VIEWER_ABOUT_COPY_INFO, VIEWER_ABOUT_COPYRIGHT,
    VIEWER_ABOUT_LABEL_COPYRIGHT, VIEWER_ABOUT_LABEL_LICENSE, VIEWER_ABOUT_LABEL_MADE_BY,
    VIEWER_ABOUT_LICENSE, VIEWER_ABOUT_LOGO_NAME, VIEWER_ABOUT_MADE_BY, VIEWER_ABOUT_OPEN_SOURCE,
    VIEWER_ABOUT_REPOSITORY, VIEWER_ABOUT_VERSION, VIEWER_ABOUT_VERSION_ONLY,
    VIEWER_LICENSES_COLUMN_LICENSE, VIEWER_LICENSES_COLUMN_NAME, VIEWER_LICENSES_COLUMN_USED_BY,
    VIEWER_LICENSES_HEADING, VIEWER_LICENSES_NO_TEXT, VIEWER_LICENSES_OTHERS, VIEWER_LICENSES_USES,
    VIEWER_SETTINGS_A11Y_ANNOUNCE, VIEWER_SETTINGS_A11Y_ANNOUNCE__DESCRIPTION,
    VIEWER_SETTINGS_A11Y_FOCUS, VIEWER_SETTINGS_A11Y_FOCUS__DESCRIPTION,
    VIEWER_SETTINGS_A11Y_MOTION, VIEWER_SETTINGS_A11Y_MOTION__DESCRIPTION,
    VIEWER_SETTINGS_A11Y_MOTION_PLAY, VIEWER_SETTINGS_A11Y_MOTION_REDUCE,
    VIEWER_SETTINGS_A11Y_MOTION_SYSTEM, VIEWER_SETTINGS_APPEARANCE,
    VIEWER_SETTINGS_APPEARANCE__DESCRIPTION, VIEWER_SETTINGS_APPEARANCE_DARK,
    VIEWER_SETTINGS_APPEARANCE_LIGHT, VIEWER_SETTINGS_APPEARANCE_SYSTEM, VIEWER_SETTINGS_BACK,
    VIEWER_SETTINGS_GROUP_APPEARANCE, VIEWER_SETTINGS_GROUP_LANGUAGE, VIEWER_SETTINGS_LANGUAGE,
    VIEWER_SETTINGS_LANGUAGE__DESCRIPTION, VIEWER_SETTINGS_LANGUAGE_SYSTEM,
    VIEWER_SETTINGS_PDF_HIDDEN, VIEWER_SETTINGS_PDF_HIDDEN__DESCRIPTION,
    VIEWER_SETTINGS_SECTION_ABOUT, VIEWER_SETTINGS_SECTION_ACCESSIBILITY,
    VIEWER_SETTINGS_SECTION_FONTS, VIEWER_SETTINGS_SECTION_GENERAL, VIEWER_SETTINGS_SECTION_PDF,
    VIEWER_SETTINGS_SECTION_SHOW, VIEWER_SETTINGS_SECTION_VIEW,
};
use crate::settings::{Appearance, Motion, Section};
#[cfg(not(target_arch = "wasm32"))]
use crate::settings::{PdfFolder, Startup};
use crate::settings_fonts::FontIntent;
use crate::settings_show::ShowIntent;
use crate::settings_view::ViewIntent;
use crate::{BarCommand, Page, Viewer};

/// What the user did on a page of the settings.
#[derive(Clone, Debug, PartialEq)]
enum Intent {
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
    PdfHidden(bool),
    /// Changed a value of the 「슬라이드 쇼」 section.
    Show(ShowIntent),
    #[cfg(not(target_arch = "wasm32"))]
    PdfOpen(bool),
    #[cfg(not(target_arch = "wasm32"))]
    AutoApply(bool),
    #[cfg(not(target_arch = "wasm32"))]
    InstalledFonts(bool),
    /// Did something to the font groups.
    Fonts(FontIntent),
    Motion(Motion),
    /// Changed a value of the 「보기」 section.
    View(ViewIntent),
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
        SideMenu::new(look, l10n.text(VIEWER_SETTINGS_BACK), entries).chosen(chosen)
    }

    /// The settings page at `section`, over the whole window.
    pub(crate) fn settings_page(&mut self, ui: &mut Ui, section: Section) {
        let mut intents = Vec::new();
        let mut bars = self.take_bars();
        let mut pressed = None;
        let ctx = ui.ctx().clone();
        let mut layout = WindowLayout::new(ui, "settings");
        // The page runs under the macOS window buttons as the normal view does.
        self.title_bar(&ctx, &mut layout);
        {
            let (look, l10n) = (&self.look, &self.l10n);
            let menu = Viewer::settings_menu(look, l10n, self.about.is_some(), section);
            // The narrow layout has no room for the menu beside the page: the menu is a page of
            // its own across the window, and a section's page names its way back in a
            // breadcrumb (viewer.md 「너비 등급과 터치 배치」 설정 쪽).
            let narrow = self.form.narrow();
            if narrow && self.settings_menu_page {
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
                                l10n.text(Command::Settings.spec().label),
                                l10n.text(section.label()),
                            );
                            if crumb.show(ui) {
                                intents.push(Intent::Menu);
                            }
                        }
                        ui.add(PageTitle(l10n.text(section.label())));
                        scrolled(ui, "slideglance-viewer-settings", |ui| match section {
                            Section::General => self.general_rows(ui, &mut intents),
                            Section::View => {
                                intents.extend(self.view_rows(ui).into_iter().map(Intent::View));
                            }
                            Section::Show => {
                                intents.extend(self.show_rows(ui).into_iter().map(Intent::Show));
                            }
                            Section::Fonts => self.font_rows(ui, &mut intents),
                            Section::PdfExport => self.pdf_rows(ui, &mut intents),
                            Section::Accessibility => self.accessibility_rows(ui, &mut intents),
                            Section::About => self.about_card(ui, look, &mut intents),
                        });
                    });
                });
            }
        }
        self.hosts.bars = bars;
        if let Some(outcome) = pressed {
            self.bar_pressed(ui.ctx(), outcome);
        }
        self.apply_intents(ui.ctx(), intents);
    }

    /// Posts the bar the window calls for and takes the bar host out of the viewer, so a page can
    /// draw the bar while the rest of the viewer is borrowed; the page puts the host back.
    fn take_bars(&mut self) -> MessageHost<BarCommand> {
        self.post_bar();
        std::mem::take(&mut self.hosts.bars)
    }

    /// 「일반」: the display language and, on the desktop, start-up and the recent list.
    fn general_rows(&self, ui: &mut Ui, intents: &mut Vec<Intent>) {
        let (look, l10n) = (&self.look, &self.l10n);
        ui.spacing_mut().item_spacing.y = 0.0;
        SettingGroup::titled(l10n.text(VIEWER_SETTINGS_GROUP_LANGUAGE)).show(ui, |ui| {
            let system = l10n.text_with(
                VIEWER_SETTINGS_LANGUAGE_SYSTEM,
                &Args::new().text("name", self.system_language().native_name()),
            );
            let mut options = vec![(None, system)];
            for language in Language::CHOOSABLE {
                options.push((Some(language), l10n.language_name(language)));
            }
            let chosen = options
                .iter()
                .position(|(language, _)| *language == self.chosen_language())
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

    /// 「일반 › 모양」: the theme the screens are drawn in.
    fn appearance_rows(&self, ui: &mut Ui, intents: &mut Vec<Intent>) {
        let (look, l10n) = (&self.look, &self.l10n);
        SettingGroup::titled(l10n.text(VIEWER_SETTINGS_GROUP_APPEARANCE)).show(ui, |ui| {
            let name = l10n.text(VIEWER_SETTINGS_APPEARANCE);
            let options = vec![
                (
                    Appearance::System,
                    l10n.text(VIEWER_SETTINGS_APPEARANCE_SYSTEM),
                ),
                (
                    Appearance::Light,
                    l10n.text(VIEWER_SETTINGS_APPEARANCE_LIGHT),
                ),
                (Appearance::Dark, l10n.text(VIEWER_SETTINGS_APPEARANCE_DARK)),
            ];
            let chosen = options
                .iter()
                .position(|(appearance, _)| *appearance == self.settings.appearance)
                .unwrap_or(0);
            let (_, picked) = SettingRow::new(name.clone())
                .description(l10n.text(VIEWER_SETTINGS_APPEARANCE__DESCRIPTION))
                .show(ui, |ui| {
                    Dropdown::new(look, name, options, chosen, SETTING_VALUE_WIDTH).show(ui)
                });
            if let Some(appearance) = picked {
                intents.push(Intent::Appearance(appearance));
            }
        });
    }

    /// 「PDF 내보내기」: where the export dialog starts and what it starts with.
    fn pdf_rows(&self, ui: &mut Ui, intents: &mut Vec<Intent>) {
        let (look, l10n) = (&self.look, &self.l10n);
        ui.spacing_mut().item_spacing.y = 0.0;
        SettingGroup::untitled().show(ui, |ui| {
            #[cfg(not(target_arch = "wasm32"))]
            self.pdf_folder_row(ui, intents);
            let mut hidden = self.settings.pdf_hidden;
            SettingRow::new(l10n.text(VIEWER_SETTINGS_PDF_HIDDEN))
                .description(l10n.text(VIEWER_SETTINGS_PDF_HIDDEN__DESCRIPTION))
                .checkbox(ui, look, &mut hidden);
            if hidden != self.settings.pdf_hidden {
                intents.push(Intent::PdfHidden(hidden));
            }
            #[cfg(not(target_arch = "wasm32"))]
            self.pdf_open_row(ui, intents);
        });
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

                let mut on = self.settings.installed_fonts;
                SettingRow::new(self.l10n.text(VIEWER_SETTINGS_INSTALLED_FONTS))
                    .description(self.l10n.text(VIEWER_SETTINGS_INSTALLED_FONTS__DESCRIPTION))
                    .checkbox(ui, &self.look, &mut on);
                if on != self.settings.installed_fonts {
                    installed = Some(on);
                }
            }
            #[cfg(target_arch = "wasm32")]
            let _ = (ui, &mut installed);
        };
        let fonts = self.font_set_rows(ui, first);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(on) = installed {
            intents.push(Intent::InstalledFonts(on));
        }
        intents.extend(fonts.into_iter().map(Intent::Fonts));
    }

    /// 「접근성」: what a screen reader is told of the slides, how a show plays animations and
    /// transitions, and when the focus ring is drawn.
    fn accessibility_rows(&self, ui: &mut Ui, intents: &mut Vec<Intent>) {
        let (look, l10n) = (&self.look, &self.l10n);
        ui.spacing_mut().item_spacing.y = 0.0;
        SettingGroup::untitled().show(ui, |ui| {
            let mut announce = self.settings.announce;
            SettingRow::new(l10n.text(VIEWER_SETTINGS_A11Y_ANNOUNCE))
                .description(l10n.text(VIEWER_SETTINGS_A11Y_ANNOUNCE__DESCRIPTION))
                .checkbox(ui, look, &mut announce);
            if announce != self.settings.announce {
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
                .position(|(motion, _)| *motion == self.settings.motion)
                .unwrap_or(0);
            let (_, picked) = SettingRow::new(name.clone())
                .description(l10n.text(VIEWER_SETTINGS_A11Y_MOTION__DESCRIPTION))
                .show(ui, |ui| {
                    Dropdown::new(look, name, options, chosen, SETTING_VALUE_WIDTH).show(ui)
                });
            if let Some(motion) = picked {
                intents.push(Intent::Motion(motion));
            }
            let mut focus = self.settings.focus_always;
            SettingRow::new(l10n.text(VIEWER_SETTINGS_A11Y_FOCUS))
                .description(l10n.text(VIEWER_SETTINGS_A11Y_FOCUS__DESCRIPTION))
                .checkbox(ui, look, &mut focus);
            if focus != self.settings.focus_always {
                intents.push(Intent::FocusAlways(focus));
            }
        });
    }

    /// 「정보」: the logo, the app's name and version, and the buttons.
    fn about_card(&self, ui: &mut Ui, look: &Look, intents: &mut Vec<Intent>) {
        let l10n = &self.l10n;
        let Some(about) = &self.about else {
            return;
        };
        let version = match about.commit {
            Some(commit) => l10n.text_with(
                VIEWER_ABOUT_VERSION,
                &Args::new()
                    .text("version", about.version)
                    .text("commit", commit),
            ),
            None => l10n.text_with(
                VIEWER_ABOUT_VERSION_ONLY,
                &Args::new().text("version", about.version),
            ),
        };
        let facts = vec![
            (
                l10n.text(VIEWER_ABOUT_LABEL_MADE_BY),
                l10n.text(VIEWER_ABOUT_MADE_BY),
            ),
            (
                l10n.text(VIEWER_ABOUT_LABEL_COPYRIGHT),
                l10n.text(VIEWER_ABOUT_COPYRIGHT),
            ),
            (
                l10n.text(VIEWER_ABOUT_LABEL_LICENSE),
                l10n.text(VIEWER_ABOUT_LICENSE),
            ),
        ];
        let logo = Logo::new(
            crate::about::LOGO_SVG,
            l10n.text(VIEWER_ABOUT_LOGO_NAME),
            slideglance_look::tokens::about::LOGO,
        );
        AboutCard::new(logo, APP_NAME, version, facts).show(ui, |ui| {
            button_row(ui, |ui| {
                if ui
                    .add(Button::secondary(look, l10n.text(VIEWER_ABOUT_OPEN_SOURCE)))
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
                    .add(Button::secondary(look, l10n.text(VIEWER_ABOUT_COPY_INFO)))
                    .clicked()
                {
                    intents.push(Intent::CopyVersion);
                }
                if self.version_copied {
                    ui.add(
                        Label::new(l10n.text(VIEWER_ABOUT_COPIED_MESSAGE)).tone(Tone::Secondary),
                    );
                }
            });
        });
    }

    /// The open-source license list under 「정보」, over the whole window.
    pub(crate) fn licenses_page(&mut self, ui: &mut Ui) {
        let mut intents = Vec::new();
        self.write_license_rows();
        if self.about.is_none() {
            self.page = None;
            return;
        }
        let mut bars = self.take_bars();
        let mut pressed = None;
        let ctx = ui.ctx().clone();
        let mut layout = WindowLayout::new(ui, "settings");
        self.title_bar(&ctx, &mut layout);
        {
            let Viewer {
                look,
                l10n,
                licenses,
                ..
            } = &mut *self;
            let menu = Viewer::settings_menu(look, l10n, true, Section::About);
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
                        l10n.text(VIEWER_LICENSES_HEADING),
                    );
                    if crumb.show(ui) {
                        intents.push(Intent::Section(Section::About));
                    }
                    ui.add(PageTitle(l10n.text(VIEWER_LICENSES_HEADING)));
                    let table = LicenseTable {
                        headers: [
                            l10n.text(VIEWER_LICENSES_COLUMN_NAME),
                            l10n.text(VIEWER_LICENSES_COLUMN_LICENSE),
                            l10n.text(VIEWER_LICENSES_COLUMN_USED_BY),
                        ],
                        rows: &licenses.rows,
                        no_text: l10n.text(VIEWER_LICENSES_NO_TEXT),
                    };
                    let bodies = &licenses.bodies;
                    table.show(ui, &mut licenses.open, |index| {
                        bodies.get(index).map(String::as_str)
                    });
                });
            });
        }
        self.hosts.bars = bars;
        if let Some(outcome) = pressed {
            self.bar_pressed(ui.ctx(), outcome);
        }
        self.apply_intents(ui.ctx(), intents);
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
        let no_text = l10n.text(VIEWER_LICENSES_NO_TEXT);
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
                    VIEWER_LICENSES_USES,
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
                        VIEWER_LICENSES_OTHERS,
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

    /// Does what the user did on the page, after the page was drawn.
    fn apply_intents(&mut self, ctx: &Context, intents: Vec<Intent>) {
        for intent in intents {
            match intent {
                Intent::Language(language) => self.choose_language(language),
                #[cfg(not(target_arch = "wasm32"))]
                Intent::Startup(startup) => self.change_settings(|s| s.startup = startup),
                #[cfg(not(target_arch = "wasm32"))]
                Intent::RecentCount(count) => self.change_settings(|s| s.recent_count = count),
                #[cfg(not(target_arch = "wasm32"))]
                Intent::ClearRecent => self.clear_recent(),
                #[cfg(not(target_arch = "wasm32"))]
                Intent::PdfFolder(folder) => self.change_settings(|s| s.pdf_folder = folder),
                Intent::PdfHidden(hidden) => self.change_settings(|s| s.pdf_hidden = hidden),
                Intent::Show(intent) => self.apply_show_intent(intent),
                #[cfg(not(target_arch = "wasm32"))]
                Intent::PdfOpen(open) => self.change_settings(|s| s.pdf_open = open),
                #[cfg(not(target_arch = "wasm32"))]
                Intent::AutoApply(on) => self.change_settings(|s| s.auto_apply = on),
                #[cfg(not(target_arch = "wasm32"))]
                Intent::InstalledFonts(on) => self.change_settings(|s| s.installed_fonts = on),
                Intent::Fonts(intent) => self.apply_font_intent(intent),
                Intent::Appearance(appearance) => {
                    self.change_settings(|s| s.appearance = appearance);
                }
                Intent::Motion(motion) => self.change_settings(|s| s.motion = motion),
                Intent::View(intent) => self.apply_view_intent(intent),
                Intent::Announce(on) => self.change_settings(|s| s.announce = on),
                Intent::FocusAlways(on) => self.change_settings(|s| s.focus_always = on),
                Intent::Section(section) => {
                    self.settings_menu_page = false;
                    self.open_page(Page::Settings(section));
                }
                Intent::Menu => self.settings_menu_page = true,
                Intent::Back => self.close_page(),
                Intent::ShowLicenses => self.open_page(Page::Licenses),
                Intent::CopyVersion => {
                    if let Some(about) = &self.about {
                        ctx.copy_text(about.version_text(APP_NAME));
                        self.version_copied = true;
                    }
                }
                Intent::OpenRepository => ctx.open_url(OpenUrl::new_tab(REPOSITORY)),
            }
        }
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

#[cfg(not(target_arch = "wasm32"))]
impl Viewer {
    /// 「저장 위치」 (desktop): where the export dialog starts its location.
    fn pdf_folder_row(&self, ui: &mut Ui, intents: &mut Vec<Intent>) {
        use crate::keys::{
            VIEWER_SETTINGS_PDF_FOLDER, VIEWER_SETTINGS_PDF_FOLDER__DESCRIPTION,
            VIEWER_SETTINGS_PDF_FOLDER_BESIDE, VIEWER_SETTINGS_PDF_FOLDER_DOCUMENTS,
            VIEWER_SETTINGS_PDF_FOLDER_LAST,
        };

        let (look, l10n) = (&self.look, &self.l10n);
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
            .position(|(folder, _)| *folder == self.settings.pdf_folder)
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
    fn pdf_open_row(&self, ui: &mut Ui, intents: &mut Vec<Intent>) {
        use crate::keys::VIEWER_SETTINGS_PDF_OPEN;

        let mut open = self.settings.pdf_open;
        SettingRow::new(self.l10n.text(VIEWER_SETTINGS_PDF_OPEN))
            .checkbox(ui, &self.look, &mut open);
        if open != self.settings.pdf_open {
            intents.push(Intent::PdfOpen(open));
        }
    }

    /// 「시작」: what the viewer shows when it starts and the recent list (desktop).
    fn start_rows(&self, ui: &mut Ui, intents: &mut Vec<Intent>) {
        use crate::keys::{
            VIEWER_SETTINGS_AUTO_APPLY, VIEWER_SETTINGS_AUTO_APPLY__DESCRIPTION,
            VIEWER_SETTINGS_GROUP_START, VIEWER_SETTINGS_RECENT_CLEAR,
            VIEWER_SETTINGS_RECENT_COUNT, VIEWER_SETTINGS_RECENT_COUNT__DESCRIPTION,
            VIEWER_SETTINGS_STARTUP, VIEWER_SETTINGS_STARTUP_LAST,
            VIEWER_SETTINGS_STARTUP_START_PAGE,
        };
        use crate::settings::RECENT_COUNTS;
        use slideglance_look::tokens::settings::NUMBER_DROPDOWN_WIDTH;

        let (look, l10n) = (&self.look, &self.l10n);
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
            let chosen = usize::from(self.settings.startup == Startup::LastPresentation);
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
                .position(|count| *count == self.settings.recent_count)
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
            let mut on = self.settings.auto_apply;
            SettingRow::new(l10n.text(VIEWER_SETTINGS_AUTO_APPLY))
                .description(l10n.text(VIEWER_SETTINGS_AUTO_APPLY__DESCRIPTION))
                .checkbox(ui, look, &mut on);
            if on != self.settings.auto_apply {
                intents.push(Intent::AutoApply(on));
            }
        });
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use egui::{Context, OutputCommand};
    use slideglance_l10n::Language;

    use super::*;
    use crate::about::{AboutInfo, License, LicenseGroup, Use, UsedBy};

    const LICENSES: &[License] = &[
        License {
            name: "egui",
            version: "0.37.0",
            license: "MIT OR Apache-2.0",
            used_by: UsedBy::Crates {
                names: &["slideglance-look"],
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
            uses: &["viewer-licenses-use-screen"],
            members: &[0],
        },
        LicenseGroup {
            name: "Fluent UI System Icons",
            license: "MIT",
            uses: &["viewer-licenses-use-icons", "viewer-licenses-use-svg"],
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
        assert!(v.version_copied, "the page says it was copied");
        v.apply_intents(&ctx, vec![Intent::Section(Section::General)]);
        assert!(!v.version_copied, "and forgets it on another section");
    }

    /// The rows are the groups, each with its uses in the language of the window, then one row
    /// of the libraries no group stands for; opening a row shows its entries' texts.
    #[test]
    fn the_license_rows_are_the_groups_and_one_row_of_the_other_libraries() {
        let mut v = viewer(Language::Korean);
        v.write_license_rows();
        let names: Vec<&str> = v.licenses.rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "egui · eframe",
                "Fluent UI System Icons",
                "그 밖의 라이브러리 1개"
            ]
        );
        let used: Vec<Option<&str>> = v
            .licenses
            .rows
            .iter()
            .map(|r| r.used_by.as_ref().map(|u| u.as_str()))
            .collect();
        assert_eq!(
            used,
            [Some("화면과 창"), Some("아이콘, 아이콘과 SVG 그림"), None]
        );
        assert!(v.licenses.bodies[0].starts_with("egui 0.37.0\n\nMIT text"));
        assert!(v.licenses.bodies[2].starts_with("taffy 0.9.1\n\n"));

        v.set_language(Language::English);
        v.write_license_rows();
        let used: Vec<Option<&str>> = v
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
        assert_eq!(v.licenses.rows[2].name, "1 other library");
    }

    /// The rows are written once for a language, and let go with the page.
    #[test]
    fn the_rows_are_written_once_a_language_and_let_go_when_the_page_closes() {
        let ctx = Context::default();
        let mut v = viewer(Language::Korean);
        for _ in 0..200 {
            v.page = Some(Page::Licenses);
            v.write_license_rows();
            let revision = v.licenses.revision;
            v.write_license_rows();
            assert_eq!(v.licenses.revision, revision, "not written again");
            assert_eq!(v.licenses.rows.len(), GROUPS.len() + 1);
            v.licenses.open = Some(1);
            v.close_page();
            assert!(
                v.licenses.rows.is_empty()
                    && v.licenses.bodies.is_empty()
                    && v.licenses.open.is_none()
            );
        }
        let _ = ctx;
    }
}
