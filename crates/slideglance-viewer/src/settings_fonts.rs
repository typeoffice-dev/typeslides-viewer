//! The settings page's 「글꼴」 section (mockup 「뷰어 · 설정 · 글꼴」): whether the fonts
//! installed on the machine are read (desktop), the fetched groups' size and folder with
//! 「Finder에서 보기」 and 「받은 글꼴 지우기」, 「모두 받기」, and the table of the font groups,
//! each with its size, its state and 「받기」 · 「지우기」 · 「취소」 ([`crate::font_fetch`]).
//!
//! A fetch keeps running when the page closes; the status bar shows it.

#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

use egui::Ui;
use typecore_l10n::{Args, Message};
use typecore_look::widgets::{Button, SettingRow};

use crate::Viewer;
use crate::components::{FontGroupRow, FontGroupState, FontGroupTable, SettingGroup};
use crate::fonts_ui::{group_name, place_summary};
use crate::keys;
#[cfg(not(target_arch = "wasm32"))]
use crate::recent::location;
use typecore_app::font_fetch::{FontPlace, GroupState};

/// What the user did in the 「글꼴」 section beside the installed fonts row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FontIntent {
    /// 「받기」 on a group's row.
    Fetch(String),
    /// 「지우기」 on a group's row.
    Forget(String),
    /// 「취소」 on the row of the group being fetched.
    Cancel,
    /// 「모두 받기」.
    FetchAll,
    /// 「받은 글꼴 지우기」.
    ForgetAll,
    /// 「Finder에서 보기」 (desktop).
    #[cfg(not(target_arch = "wasm32"))]
    Reveal,
}

/// `bytes` in megabytes to one decimal.
fn megabytes(bytes: u64) -> f64 {
    (bytes as f64 / 1_000_000.0 * 10.0).round() / 10.0
}

impl Viewer {
    /// The fetched groups' row, 「모두 받기」 and the group table; what the user did.
    pub(crate) fn font_set_rows(
        &self,
        ui: &mut Ui,
        first: impl FnOnce(&mut Ui),
    ) -> Vec<FontIntent> {
        let mut intents = Vec::new();
        let Some(store) = self.app.font_downloads.store() else {
            // Without the store of the app font set there are no groups to list.
            SettingGroup::untitled().show(ui, first);
            return intents;
        };
        let (look, l10n) = (&self.app.look, &self.app.l10n);
        let fetched = store.fetched_bytes();
        let missing: u64 = store
            .groups()
            .iter()
            .filter(|g| !g.essential && !store.holds_group(&g.id))
            .map(|g| g.bytes)
            .sum();
        SettingGroup::untitled().show(ui, |ui| {
            first(ui);
            let size = Args::new().number("size", megabytes(fetched));
            #[cfg(not(target_arch = "wasm32"))]
            let description = match store.fetched_folder() {
                Some(folder) => l10n.text_with(
                    keys::VIEWER_SETTINGS_DOWNLOADED_FONTS_WHERE,
                    &size
                        .clone()
                        .text("folder", location(folder, dirs::home_dir().as_deref())),
                ),
                None => l10n.text_with(keys::VIEWER_SETTINGS_DOWNLOADED_FONTS_SIZE, &size),
            };
            #[cfg(target_arch = "wasm32")]
            let description = l10n.text_with(keys::VIEWER_SETTINGS_DOWNLOADED_FONTS_SIZE, &size);
            SettingRow::new(l10n.text(keys::VIEWER_SETTINGS_DOWNLOADED_FONTS))
                .description(description)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        #[cfg(not(target_arch = "wasm32"))]
                        if ui
                            .add(Button::secondary(
                                look,
                                l10n.text(keys::VIEWER_SETTINGS_REVEAL),
                            ))
                            .clicked()
                        {
                            intents.push(FontIntent::Reveal);
                        }
                        let forget =
                            Button::secondary(look, l10n.text(keys::VIEWER_SETTINGS_DELETE_FONTS))
                                .enabled(fetched > 0);
                        if ui.add(forget).clicked() {
                            intents.push(FontIntent::ForgetAll);
                        }
                    });
                });
            SettingRow::new(l10n.text(keys::VIEWER_SETTINGS_FETCH_ALL))
                .description(l10n.text(keys::VIEWER_SETTINGS_FETCH_ALL__DESCRIPTION))
                .show(ui, |ui| {
                    let all = Button::secondary(
                        look,
                        l10n.text_with(
                            keys::VIEWER_SETTINGS_DOWNLOAD_ALL,
                            &Args::new().number("size", megabytes(missing)),
                        ),
                    )
                    .enabled(missing > 0);
                    if ui.add(all).clicked() {
                        intents.push(FontIntent::FetchAll);
                    }
                });
            // Where the sets are downloaded from: the domain, and the mirror font-origin.json
            // names when it names one.
            if let Some(place) = self.app.font_downloads.place() {
                let key = match place {
                    FontPlace::Lock(_) => keys::VIEWER_SETTINGS_FONT_SOURCE__LOCK,
                    FontPlace::Mirror(_) => keys::VIEWER_SETTINGS_FONT_SOURCE__MIRROR,
                    FontPlace::Page(_) => keys::VIEWER_SETTINGS_FONT_SOURCE__PAGE,
                };
                let args = Args::new().message("place", place_summary(&place));
                SettingRow::new(l10n.text(keys::VIEWER_SETTINGS_FONT_SOURCE))
                    .description(l10n.text_with(key, &args))
                    .show(ui, |_| {});
                // The full base address of each folder, one to a line.
                let addresses = Args::new().text("addresses", place.bases().join("\n"));
                SettingRow::new(l10n.text(keys::VIEWER_SETTINGS_FONT_ADDRESSES))
                    .description(l10n.text_with(
                        keys::VIEWER_SETTINGS_FONT_ADDRESSES__DESCRIPTION,
                        &addresses,
                    ))
                    .show(ui, |_| {});
            }
        });
        let rows: Vec<FontGroupRow> = store
            .groups()
            .iter()
            .map(|g| {
                let family = g
                    .files
                    .first()
                    .and_then(|f| store.file(f))
                    .map_or_else(String::new, |f| f.family.clone());
                // The base group names its scripts; every other names its family after it.
                let name = match (group_name(&g.id), g.essential && g.id == "base") {
                    (Some(key), true) => l10n.text(key),
                    (Some(key), false) => l10n.text_with(
                        keys::VIEWER_FONTS_SET_ROW,
                        &Args::new()
                            .message("name", Message::from(key))
                            .text("family", family),
                    ),
                    (None, _) => l10n.text_with(
                        keys::VIEWER_FONTS_SET_ROW,
                        &Args::new().text("name", &g.id).text("family", family),
                    ),
                };
                let size = l10n.text_with(
                    keys::VIEWER_SETTINGS_DOWNLOADED_FONTS_SIZE,
                    &Args::new().number("size", megabytes(g.bytes)),
                );
                let (state, action) = match self.app.font_downloads.state_of(g) {
                    GroupState::Included => (
                        FontGroupState::Text(l10n.text(keys::VIEWER_FONTS_STATE_INCLUDED)),
                        None,
                    ),
                    GroupState::Fetched => (
                        FontGroupState::Fetched(l10n.text(keys::VIEWER_FONTS_STATE_DOWNLOADED)),
                        Some(l10n.text(keys::VIEWER_FONTS_DELETE)),
                    ),
                    GroupState::Missing => (
                        FontGroupState::Text(l10n.text(keys::VIEWER_FONTS_STATE_NOT_DOWNLOADED)),
                        Some(l10n.text(keys::VIEWER_FONTS_DOWNLOAD)),
                    ),
                    GroupState::Fetching(share) => (
                        FontGroupState::Fetching(
                            share,
                            l10n.text(keys::VIEWER_FONTS_STATE_DOWNLOADING),
                        ),
                        Some(l10n.text(keys::VIEWER_FONTS_CANCEL)),
                    ),
                    GroupState::Queued => (
                        FontGroupState::Fetching(
                            0.0,
                            l10n.text(keys::VIEWER_FONTS_STATE_DOWNLOADING),
                        ),
                        Some(l10n.text(keys::VIEWER_FONTS_CANCEL)),
                    ),
                };
                FontGroupRow {
                    name,
                    size,
                    state,
                    action,
                }
            })
            .collect();
        let table = FontGroupTable {
            look,
            headers: [
                l10n.text(keys::VIEWER_FONTS_COLUMN_NAME),
                l10n.text(keys::VIEWER_FONTS_COLUMN_SIZE),
                l10n.text(keys::VIEWER_FONTS_COLUMN_STATE),
            ],
            rows: &rows,
        };
        if let Some(index) = table.show(ui)
            && let Some(group) = store.groups().get(index)
        {
            intents.push(match self.app.font_downloads.state_of(group) {
                GroupState::Fetched => FontIntent::Forget(group.id.clone()),
                GroupState::Fetching(_) | GroupState::Queued => FontIntent::Cancel,
                GroupState::Missing | GroupState::Included => FontIntent::Fetch(group.id.clone()),
            });
        }
        intents
    }

    /// Does what the user did in the 「글꼴」 section.
    pub(crate) fn apply_font_intent(&mut self, intent: FontIntent) {
        let forgot = match intent {
            FontIntent::Fetch(group) => {
                self.app.font_downloads.fetch([group.as_str()]);
                Ok(())
            }
            FontIntent::Forget(group) => self.app.font_downloads.forget(&group),
            FontIntent::Cancel => {
                self.app.font_downloads.cancel();
                Ok(())
            }
            FontIntent::FetchAll => {
                let groups: Vec<String> = self
                    .app
                    .font_downloads
                    .store()
                    .map(|s| s.groups().iter().map(|g| g.id.clone()).collect())
                    .unwrap_or_default();
                self.app
                    .font_downloads
                    .fetch(groups.iter().map(String::as_str));
                Ok(())
            }
            FontIntent::ForgetAll => {
                let groups: Vec<String> = self
                    .app
                    .font_downloads
                    .store()
                    .map(|s| s.groups().iter().map(|g| g.id.clone()).collect())
                    .unwrap_or_default();
                groups
                    .iter()
                    .try_for_each(|g| self.app.font_downloads.forget(g))
            }
            #[cfg(not(target_arch = "wasm32"))]
            FontIntent::Reveal => {
                if let Some(folder) = self
                    .app
                    .font_downloads
                    .store()
                    .and_then(|s| s.fetched_folder())
                    .map(Path::to_path_buf)
                {
                    self.reveal_folder(&folder);
                }
                Ok(())
            }
        };
        // The fonts folder refused a removal: the files before it are gone, the rest stay.
        if forgot.is_err() {
            self.notify(Message::from(keys::VIEWER_REASON_WRITE));
        }
    }
}
