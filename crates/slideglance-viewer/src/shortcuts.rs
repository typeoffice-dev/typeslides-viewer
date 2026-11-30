//! The keyboard shortcuts page: the product's sheet of every command with an input below the
//! title bar. 「돌아가기」 and Escape go back to the view it covers.

use egui::Ui;
use typecore_look::widgets::{Surface, WindowLayout};

use crate::hooks::AppHooks;
use crate::shell::ShellCore;

/// The app's code of this module, written over what the product hands it ([`AppHooks`]).
pub(crate) trait ShortcutsCore: AppHooks {
    /// The shortcuts page over the whole window below the title bar.
    fn shortcuts_page(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let mut layout = WindowLayout::new(ui, "shortcuts");
        self.title_bar(&ctx, &mut layout);
        if layout.body(Surface::Panel, |ui| self.show_shortcuts(ui)) {
            self.app_mut().page = None;
        }
    }
}

impl<H: AppHooks + ?Sized> ShortcutsCore for H {}
