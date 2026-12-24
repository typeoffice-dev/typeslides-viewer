//! The settings page's 「슬라이드 쇼」 section (mockup 「뷰어 · 설정 · 슬라이드 쇼」): the shared rows
//! ([`ShowSettings`]) over the show's settings the viewer keeps. A show running follows what it
//! reads of them at once (the hidden slides, the tools bar, how it ends).

use egui::Ui;
use typeslides_panels::show::{ShowPrefs, ShowSettings};

use crate::Viewer;

impl Viewer {
    /// 「슬라이드 쇼」: the rows of its groups; the show's settings as the user changed them.
    pub(crate) fn show_rows(&self, ui: &mut Ui) -> Option<ShowPrefs> {
        let (look, l10n, prefs) = (&self.app.look(), &self.app.l10n(), self.show_prefs());
        let rows = ShowSettings::new(look, l10n, &prefs)
            .on_device(
                self.app.pointer_device(),
                self.app.window_form().touch_input(),
            )
            .with_normal_tools();
        #[cfg(not(target_arch = "wasm32"))]
        let displays: Vec<String> = self.displays().into_iter().map(|d| d.name).collect();
        #[cfg(not(target_arch = "wasm32"))]
        let rows = rows.on_displays(&displays);
        rows.show(ui)
    }
}
