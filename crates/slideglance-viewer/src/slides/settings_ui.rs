//! The presentation's part of `settings_ui`.

use crate::Viewer;
use crate::components::SettingGroup;
use crate::keys::{VIEWER_SETTINGS_PDF_HIDDEN, VIEWER_SETTINGS_PDF_HIDDEN__DESCRIPTION};
use crate::settings::{PDF_SECTION, SHOW_SECTION, Section, VIEW_SECTION};
use crate::settings_show::ShowIntent;
use crate::settings_ui::Intent;
#[cfg(not(target_arch = "wasm32"))]
use crate::settings_ui::SettingsUiCore;
use crate::settings_view::ViewIntent;
use egui::Ui;
use typecore_look::widgets::SettingRow;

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
            VIEW_SECTION => intents.extend(
                self.view_rows(ui)
                    .into_iter()
                    .map(|intent| slides_intent(SlidesIntent::View(intent))),
            ),
            SHOW_SECTION => intents.extend(
                self.show_rows(ui)
                    .into_iter()
                    .map(|intent| slides_intent(SlidesIntent::Show(intent))),
            ),
            PDF_SECTION => self.pdf_rows(ui, intents),
            _ => {}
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
        let (look, l10n) = (&self.app.look(), &self.app.l10n());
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

/// The presentation's `intent` as the settings page carries it.
fn slides_intent(intent: SlidesIntent) -> Intent {
    Intent::Product(Box::new(intent))
}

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

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use crate::Page;
    use crate::Viewer;
    use crate::about::APP_NAME;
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
