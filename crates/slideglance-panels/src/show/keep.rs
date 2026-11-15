//! The question a show that drew ink asks as it ends (viewer.md 「잉크 저장」, PowerPoint 16.114's,
//! measured): whether to keep the ink in the presentation. The app shows it in its own dialog
//! host when the show answers [`super::ShowAnswer::KeepInk`], and ends the show with
//! [`super::ShowCx::finish_show`] once it is answered.

use egui::Ui;
use slideglance_l10n::Localizer;
use slideglance_look::widgets::{DialogButton, DialogKind, DialogSpec, Label};

use crate::keys::{
    VIEWER_SHOW_KEEP_INK, VIEWER_SHOW_KEEP_INK_DETAIL, VIEWER_SHOW_KEEP_INK_NO,
    VIEWER_SHOW_KEEP_INK_YES,
};

/// The keep prompt: its question as the title, 「아니요」 and 「예」, 「예」 the primary button
/// (the second, which keeps the ink).
#[must_use]
pub fn keep_ink_spec(l10n: &Localizer) -> DialogSpec {
    DialogSpec {
        title: l10n.text(VIEWER_SHOW_KEEP_INK),
        kind: DialogKind::Question,
        buttons: vec![
            DialogButton::secondary(l10n.text(VIEWER_SHOW_KEEP_INK_NO)),
            DialogButton::primary(l10n.text(VIEWER_SHOW_KEEP_INK_YES)),
        ],
    }
}

/// Draws what the keep prompt says beside its question: what each answer does with the ink.
pub fn keep_ink_body(ui: &mut Ui, l10n: &Localizer) {
    ui.add(Label::new(l10n.text(VIEWER_SHOW_KEEP_INK_DETAIL)).wrap());
}
