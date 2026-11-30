//! The settings page's 「보기」 section (mockup 「뷰어 · 설정 · 보기」): what a presentation opens
//! with (its view, its zoom, the notes pane, the comments pane), how the slides changed
//! from outside are shown (「방금 바뀜」, opening them), whether a finger draws (touch input) and how
//! high the status bar stands.

use typecore_look::form::StatusBarSize;

use crate::settings::{OpenView, OpenZoom, Settings};

/// A value of the 「보기」 section the user changed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ViewIntent {
    OpenView(OpenView),
    OpenZoom(OpenZoom),
    ShowNotes(bool),
    OpenComments(bool),
    OpenAnimations(bool),
    MarkChanged(bool),
    FollowChanges(bool),
    StatusBar(StatusBarSize),
    TouchDraw(bool),
}

impl ViewIntent {
    /// Writes the value into `settings`.
    pub(crate) fn apply(self, settings: &mut Settings) {
        match self {
            ViewIntent::OpenView(v) => settings.open_view = v,
            ViewIntent::OpenZoom(z) => settings.open_zoom = z,
            ViewIntent::ShowNotes(on) => settings.show_notes = on,
            ViewIntent::OpenComments(on) => settings.open_comments = on,
            ViewIntent::OpenAnimations(on) => settings.open_animations = on,
            ViewIntent::MarkChanged(on) => settings.mark_changed = on,
            ViewIntent::FollowChanges(on) => settings.follow_changes = on,
            ViewIntent::StatusBar(size) => settings.status_bar = size,
            ViewIntent::TouchDraw(on) => settings.touch_draw = on,
        }
    }
}

use crate::Viewer;
use crate::components::SettingGroup;
use crate::keys::{
    VIEWER_COMMAND_NORMAL, VIEWER_COMMAND_SORTER, VIEWER_COMMAND_ZOOM_FIT,
    VIEWER_SETTINGS_FOLLOW_CHANGES, VIEWER_SETTINGS_FOLLOW_CHANGES__DESCRIPTION,
    VIEWER_SETTINGS_GROUP_CHANGES, VIEWER_SETTINGS_GROUP_DRAW, VIEWER_SETTINGS_GROUP_ON_OPEN,
    VIEWER_SETTINGS_GROUP_WINDOW, VIEWER_SETTINGS_MARK_CHANGED,
    VIEWER_SETTINGS_MARK_CHANGED__DESCRIPTION, VIEWER_SETTINGS_ON_OPEN_LAST_VIEW,
    VIEWER_SETTINGS_ON_OPEN_LAST_ZOOM, VIEWER_SETTINGS_ON_OPEN_VIEW, VIEWER_SETTINGS_ON_OPEN_ZOOM,
    VIEWER_SETTINGS_OPEN_ANIMATIONS, VIEWER_SETTINGS_OPEN_ANIMATIONS__DESCRIPTION,
    VIEWER_SETTINGS_OPEN_COMMENTS, VIEWER_SETTINGS_OPEN_COMMENTS__DESCRIPTION,
    VIEWER_SETTINGS_SHOW_NOTES, VIEWER_SETTINGS_SHOW_NOTES__DESCRIPTION,
    VIEWER_SETTINGS_STATUS_BAR, VIEWER_SETTINGS_STATUS_BAR__DESCRIPTION,
    VIEWER_SETTINGS_STATUS_BAR_COMPACT, VIEWER_SETTINGS_STATUS_BAR_LARGE,
    VIEWER_SETTINGS_STATUS_BAR_STANDARD, VIEWER_SETTINGS_TOUCH_DRAW,
    VIEWER_SETTINGS_TOUCH_DRAW__DESCRIPTION,
};
use egui::Ui;
use typecore_look::tokens::settings::SETTING_VALUE_WIDTH;
use typecore_look::widgets::{Dropdown, SettingRow};

impl Viewer {
    /// 「보기」: the rows of its three groups; what the user changed.
    pub(crate) fn view_rows(&self, ui: &mut Ui) -> Vec<ViewIntent> {
        let (look, l10n, s) = (&self.app.look(), &self.app.l10n(), &self.slides.settings);
        let mut intents = Vec::new();
        ui.spacing_mut().item_spacing.y = 0.0;
        SettingGroup::titled(l10n.text(VIEWER_SETTINGS_GROUP_ON_OPEN)).show(ui, |ui| {
            let name = l10n.text(VIEWER_SETTINGS_ON_OPEN_VIEW);
            let options = vec![
                (OpenView::Normal, l10n.text(VIEWER_COMMAND_NORMAL)),
                (OpenView::Sorter, l10n.text(VIEWER_COMMAND_SORTER)),
                (OpenView::Last, l10n.text(VIEWER_SETTINGS_ON_OPEN_LAST_VIEW)),
            ];
            let chosen = options
                .iter()
                .position(|(v, _)| *v == s.open_view)
                .unwrap_or(0);
            let (_, picked) = SettingRow::new(name.clone()).show(ui, |ui| {
                Dropdown::new(look, name, options, chosen, SETTING_VALUE_WIDTH).show(ui)
            });
            intents.extend(picked.map(ViewIntent::OpenView));
            let name = l10n.text(VIEWER_SETTINGS_ON_OPEN_ZOOM);
            let options = vec![
                (OpenZoom::Fit, l10n.text(VIEWER_COMMAND_ZOOM_FIT)),
                (OpenZoom::Last, l10n.text(VIEWER_SETTINGS_ON_OPEN_LAST_ZOOM)),
            ];
            let chosen = options
                .iter()
                .position(|(z, _)| *z == s.open_zoom)
                .unwrap_or(0);
            let (_, picked) = SettingRow::new(name.clone()).show(ui, |ui| {
                Dropdown::new(look, name, options, chosen, SETTING_VALUE_WIDTH).show(ui)
            });
            intents.extend(picked.map(ViewIntent::OpenZoom));
            let mut notes = s.show_notes;
            SettingRow::new(l10n.text(VIEWER_SETTINGS_SHOW_NOTES))
                .description(l10n.text(VIEWER_SETTINGS_SHOW_NOTES__DESCRIPTION))
                .checkbox(ui, look, &mut notes);
            if notes != s.show_notes {
                intents.push(ViewIntent::ShowNotes(notes));
            }
            let mut comments = s.open_comments;
            SettingRow::new(l10n.text(VIEWER_SETTINGS_OPEN_COMMENTS))
                .description(l10n.text(VIEWER_SETTINGS_OPEN_COMMENTS__DESCRIPTION))
                .checkbox(ui, look, &mut comments);
            if comments != s.open_comments {
                intents.push(ViewIntent::OpenComments(comments));
            }
            let mut animations = s.open_animations;
            SettingRow::new(l10n.text(VIEWER_SETTINGS_OPEN_ANIMATIONS))
                .description(l10n.text(VIEWER_SETTINGS_OPEN_ANIMATIONS__DESCRIPTION))
                .checkbox(ui, look, &mut animations);
            if animations != s.open_animations {
                intents.push(ViewIntent::OpenAnimations(animations));
            }
        });
        SettingGroup::titled(l10n.text(VIEWER_SETTINGS_GROUP_CHANGES)).show(ui, |ui| {
            let mut mark = s.mark_changed;
            SettingRow::new(l10n.text(VIEWER_SETTINGS_MARK_CHANGED))
                .description(l10n.text(VIEWER_SETTINGS_MARK_CHANGED__DESCRIPTION))
                .checkbox(ui, look, &mut mark);
            if mark != s.mark_changed {
                intents.push(ViewIntent::MarkChanged(mark));
            }
            let mut follow = s.follow_changes;
            SettingRow::new(l10n.text(VIEWER_SETTINGS_FOLLOW_CHANGES))
                .description(l10n.text(VIEWER_SETTINGS_FOLLOW_CHANGES__DESCRIPTION))
                .checkbox(ui, look, &mut follow);
            if follow != s.follow_changes {
                intents.push(ViewIntent::FollowChanges(follow));
            }
        });
        // Drawing with a finger is a choice only where there is a touch screen.
        if self.app.window_form().touch_input() {
            SettingGroup::titled(l10n.text(VIEWER_SETTINGS_GROUP_DRAW)).show(ui, |ui| {
                let mut touch = s.touch_draw;
                SettingRow::new(l10n.text(VIEWER_SETTINGS_TOUCH_DRAW))
                    .description(l10n.text(VIEWER_SETTINGS_TOUCH_DRAW__DESCRIPTION))
                    .checkbox(ui, look, &mut touch);
                if touch != s.touch_draw {
                    intents.push(ViewIntent::TouchDraw(touch));
                }
            });
        }
        SettingGroup::titled(l10n.text(VIEWER_SETTINGS_GROUP_WINDOW)).show(ui, |ui| {
            let name = l10n.text(VIEWER_SETTINGS_STATUS_BAR);
            let options = vec![
                (
                    StatusBarSize::Compact,
                    l10n.text(VIEWER_SETTINGS_STATUS_BAR_COMPACT),
                ),
                (
                    StatusBarSize::Standard,
                    l10n.text(VIEWER_SETTINGS_STATUS_BAR_STANDARD),
                ),
                (
                    StatusBarSize::Large,
                    l10n.text(VIEWER_SETTINGS_STATUS_BAR_LARGE),
                ),
            ];
            let chosen = options
                .iter()
                .position(|(size, _)| *size == s.status_bar)
                .unwrap_or(1);
            let (_, picked) = SettingRow::new(name.clone())
                .description(l10n.text(VIEWER_SETTINGS_STATUS_BAR__DESCRIPTION))
                .show(ui, |ui| {
                    Dropdown::new(look, name, options, chosen, SETTING_VALUE_WIDTH).show(ui)
                });
            intents.extend(picked.map(ViewIntent::StatusBar));
        });
        intents
    }

    /// Applies a value of the 「보기」 section: kept in the settings, and, for the marks of
    /// changed slides turned off, the marks shown let go.
    pub(crate) fn apply_view_intent(&mut self, intent: ViewIntent) {
        self.change_settings(|s| intent.apply(s));
        if intent == ViewIntent::MarkChanged(false) {
            self.slides.deck_view.changed.clear();
        }
    }
}
