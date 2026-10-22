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

use crate::about::{APP_NAME, License, REPOSITORY, Use, UsedBy};
use crate::components::{AboutCard, Crumb, LicenseRow, LicenseTable, PageTitle, SettingGroup};
use crate::keys::{
    VIEWER_ABOUT_COPIED_MESSAGE, VIEWER_ABOUT_COPY_INFO, VIEWER_ABOUT_COPYRIGHT,
    VIEWER_ABOUT_LABEL_COPYRIGHT, VIEWER_ABOUT_LABEL_LICENSE, VIEWER_ABOUT_LABEL_MADE_BY,
    VIEWER_ABOUT_LICENSE, VIEWER_ABOUT_LOGO_NAME, VIEWER_ABOUT_MADE_BY, VIEWER_ABOUT_OPEN_SOURCE,
    VIEWER_ABOUT_REPOSITORY, VIEWER_ABOUT_VERSION, VIEWER_ABOUT_VERSION_ONLY,
    VIEWER_LICENSES_COLUMN_LICENSE, VIEWER_LICENSES_COLUMN_NAME, VIEWER_LICENSES_COLUMN_USED_BY,
    VIEWER_LICENSES_HEADING, VIEWER_LICENSES_NO_TEXT, VIEWER_LICENSES_USE_APP_FONTS,
    VIEWER_LICENSES_USE_ICONS, VIEWER_LICENSES_USE_LOGO, VIEWER_LICENSES_USE_UI_FONT,
    VIEWER_LICENSES_USED_CRATES, VIEWER_LICENSES_USED_MORE, VIEWER_SETTINGS_A11Y_MOTION,
    VIEWER_SETTINGS_A11Y_MOTION__DESCRIPTION, VIEWER_SETTINGS_A11Y_MOTION_PLAY,
    VIEWER_SETTINGS_A11Y_MOTION_REDUCE, VIEWER_SETTINGS_A11Y_MOTION_SYSTEM, VIEWER_SETTINGS_BACK,
    VIEWER_SETTINGS_GROUP_LANGUAGE, VIEWER_SETTINGS_LANGUAGE,
    VIEWER_SETTINGS_LANGUAGE__DESCRIPTION, VIEWER_SETTINGS_LANGUAGE_SYSTEM,
    VIEWER_SETTINGS_PDF_HIDDEN, VIEWER_SETTINGS_PDF_HIDDEN__DESCRIPTION,
    VIEWER_SETTINGS_SECTION_ABOUT, VIEWER_SETTINGS_SECTION_ACCESSIBILITY,
    VIEWER_SETTINGS_SECTION_GENERAL, VIEWER_SETTINGS_SECTION_PDF,
};
use crate::settings::{Motion, Section};
#[cfg(not(target_arch = "wasm32"))]
use crate::settings::{PdfFolder, Startup};
use crate::{BarCommand, Page, Viewer};

/// What the user did on a page of the settings.
#[derive(Clone, Debug, PartialEq)]
enum Intent {
    /// Chose the display language, `None` for the system language.
    Language(Option<Language>),
    #[cfg(not(target_arch = "wasm32"))]
    Startup(Startup),
    #[cfg(not(target_arch = "wasm32"))]
    RecentCount(usize),
    #[cfg(not(target_arch = "wasm32"))]
    ClearRecent,
    #[cfg(not(target_arch = "wasm32"))]
    PdfFolder(PdfFolder),
    PdfHidden(bool),
    #[cfg(not(target_arch = "wasm32"))]
    PdfOpen(bool),
    Motion(Motion),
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
            Section::PdfExport => VIEWER_SETTINGS_SECTION_PDF,
            Section::Accessibility => VIEWER_SETTINGS_SECTION_ACCESSIBILITY,
            Section::About => VIEWER_SETTINGS_SECTION_ABOUT,
        }
    }

    fn icon(self) -> Icon {
        match self {
            Section::General => Icon::Settings,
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
        {
            let (look, l10n) = (&self.look, &self.l10n);
            let menu = Viewer::settings_menu(look, l10n, self.about.is_some(), section);
            let mut layout = WindowLayout::new(ui, "settings");
            if let Some(answer) =
                layout.pane(Edge::Left, MENU_WIDTH, Surface::Menu, |ui| menu.show(ui))
            {
                intents.push(menu_intent(answer));
            }
            layout.body(Surface::Panel, |ui| {
                // The window's bar stands at the top of the page and moves the page below it.
                pressed = bars.show_in_flow(ui, look, l10n);
                info_page(ui, |ui| {
                    ui.add(PageTitle(l10n.text(section.label())));
                    scrolled(ui, "slideglance-viewer-settings", |ui| match section {
                        Section::General => self.general_rows(ui, &mut intents),
                        Section::PdfExport => self.pdf_rows(ui, &mut intents),
                        Section::Accessibility => self.accessibility_rows(ui, &mut intents),
                        Section::About => self.about_card(ui, look, &mut intents),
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
        #[cfg(not(target_arch = "wasm32"))]
        self.start_rows(ui, intents);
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

    /// 「접근성」: how a show plays animations and transitions.
    fn accessibility_rows(&self, ui: &mut Ui, intents: &mut Vec<Intent>) {
        let (look, l10n) = (&self.look, &self.l10n);
        ui.spacing_mut().item_spacing.y = 0.0;
        SettingGroup::untitled().show(ui, |ui| {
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
        let Some(about) = self.about else {
            self.page = None;
            return;
        };
        let mut bars = self.take_bars();
        let mut pressed = None;
        {
            let Viewer {
                look,
                l10n,
                licenses,
                ..
            } = &mut *self;
            let menu = Viewer::settings_menu(look, l10n, true, Section::About);
            let mut layout = WindowLayout::new(ui, "settings");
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
                    table.show(ui, &mut licenses.open, |index| {
                        about
                            .licenses
                            .get(index)
                            .and_then(|entry| about.text_of(entry))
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
        self.licenses.rows = about
            .licenses
            .iter()
            .map(|entry| self.license_row(entry))
            .collect();
        self.licenses.revision = Some(revision);
    }

    fn license_row(&self, entry: &License) -> LicenseRow {
        let l10n = &self.l10n;
        let name = match entry.version.is_empty() {
            true => entry.name.to_owned(),
            false => format!("{} {}", entry.name, entry.version),
        };
        let used_by = match entry.used_by {
            UsedBy::Purpose(purpose) => l10n.text(match purpose {
                Use::Icons => VIEWER_LICENSES_USE_ICONS,
                Use::UiFont => VIEWER_LICENSES_USE_UI_FONT,
                Use::AppFonts => VIEWER_LICENSES_USE_APP_FONTS,
                Use::Logo => VIEWER_LICENSES_USE_LOGO,
            }),
            UsedBy::Crates { names, more: 0 } => l10n.text_with(
                VIEWER_LICENSES_USED_CRATES,
                &Args::new().text("names", names.join(", ")),
            ),
            UsedBy::Crates { names, more } => l10n.text_with(
                VIEWER_LICENSES_USED_MORE,
                &Args::new()
                    .text("names", names.join(", "))
                    .number("count", f64::from(more)),
            ),
        };
        LicenseRow {
            name,
            license: entry.license.to_owned(),
            used_by,
        }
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
                #[cfg(not(target_arch = "wasm32"))]
                Intent::PdfOpen(open) => self.change_settings(|s| s.pdf_open = open),
                Intent::Motion(motion) => self.change_settings(|s| s.motion = motion),
                Intent::Section(section) => self.open_page(Page::Settings(section)),
                Intent::Back => self.close_page(),
                Intent::ShowLicenses => self.open_page(Page::Licenses),
                Intent::CopyVersion => {
                    if let Some(about) = &self.about {
                        ctx.copy_text(about.version_text());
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
        });
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use egui::{Context, OutputCommand};
    use slideglance_l10n::Language;

    use super::*;
    use crate::about::{AboutInfo, License, Use, UsedBy};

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

    const ABOUT: AboutInfo = AboutInfo {
        version: "1.2.3",
        commit: Some("abc1234"),
        licenses: LICENSES,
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
                OutputCommand::CopyText(text) if *text == ABOUT.version_text()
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

    #[test]
    fn a_license_row_says_where_the_entry_is_used_in_the_language_of_the_window() {
        let mut v = viewer(Language::Korean);
        v.write_license_rows();
        let used: Vec<&str> = v.licenses.rows.iter().map(|r| r.used_by.as_str()).collect();
        assert_eq!(
            used,
            [
                "slideglance-look",
                "slideglance-layout, slideglance-doc, slideglance-render 외 4곳",
                "아이콘"
            ]
        );
        let names: Vec<&str> = v.licenses.rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(
            names,
            ["egui 0.37.0", "taffy 0.9.1", "Fluent UI System Icons"]
        );

        v.set_language(Language::English);
        v.write_license_rows();
        let used: Vec<&str> = v.licenses.rows.iter().map(|r| r.used_by.as_str()).collect();
        assert_eq!(
            used,
            [
                "slideglance-look",
                "slideglance-layout, slideglance-doc, slideglance-render and 4 more",
                "Icons"
            ]
        );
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
            assert_eq!(v.licenses.rows.len(), LICENSES.len());
            v.licenses.open = Some(1);
            v.close_page();
            assert!(v.licenses.rows.is_empty() && v.licenses.open.is_none());
        }
        let _ = ctx;
    }
}
