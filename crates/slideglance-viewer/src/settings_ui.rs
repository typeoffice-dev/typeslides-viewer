//! The presentation's part of `settings_ui`.

use crate::Viewer;
use crate::components::SettingGroup;
use crate::keys::{VIEWER_SETTINGS_PDF_HIDDEN, VIEWER_SETTINGS_PDF_HIDDEN__DESCRIPTION};
use crate::settings::PDF_SECTION;
use crate::settings::SHOW_SECTION;
use crate::settings::VIEW_SECTION;
use crate::settings_show::ShowIntent;
use crate::settings_view::ViewIntent;
use egui::Ui;
use typecore_app::settings::Section;
use typecore_app::settings_ui::Intent;
#[cfg(not(target_arch = "wasm32"))]
use typecore_app::settings_ui::SettingsUiCore;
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
    use crate::APP_NAME;
    use crate::Viewer;
    use egui::{Context, OutputCommand};
    use typecore_l10n::Language;

    use super::*;
    use typecore_app::AppCore;
    use typecore_look::about::AboutInfo;
    use typecore_look::about::License;
    use typecore_look::about::LicenseGroup;
    use typecore_look::about::Use;
    use typecore_look::about::UsedBy;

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
    }
}
