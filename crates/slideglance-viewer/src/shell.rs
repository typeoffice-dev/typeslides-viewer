//! The window's shell around the views (viewer.md 「창 구성」): the title bar the app draws when
//! the platform lets its content run under the system's title bar, and the language the status
//! bar names.

use egui::{Context, ViewportCommand};
use typecore_l10n::{Args, ScreenText};
use typecore_look::widgets::{TitleBar, TitleBarResponse, ToolbarCommand, WindowLayout};

use crate::commands::Command;
use crate::commands::ViewerCommands;
use crate::keys::{
    VIEWER_PRESENTER_TITLE, VIEWER_READING_TITLE, VIEWER_TITLE_READ_ONLY, VIEWER_WINDOW_TITLE,
};
use crate::{View, Viewer};
use typecore_commands::CoreCommand;

impl Viewer {
    /// Draws the title bar in the window from the next frame, leaving `window_buttons` points at
    /// its left end to the system's window buttons. The desktop app on macOS asks for it, whose
    /// window runs its content under the system's title bar (a full-size content view); elsewhere
    /// the system draws the title bar and the window title names the presentation.
    pub fn draw_title_bar(&mut self, window_buttons: f32) {
        self.title_bar = Some(window_buttons);
    }

    /// Whether the viewer draws the title bar.
    #[must_use]
    pub fn draws_title_bar(&self) -> bool {
        self.title_bar.is_some()
    }

    /// The title bar in `layout` when the viewer draws it: 「열기」, which runs through the
    /// command table in `ctx`, and the presentation's name with 「· 읽기 전용」, or the app's name
    /// with nothing open. Dragging it moves the window and a double click zooms it.
    pub(crate) fn title_bar(&mut self, ctx: &Context, layout: &mut WindowLayout<'_>) {
        let Some(window_buttons) = self.title_bar else {
            return;
        };
        if self.view == View::Reading {
            // A presentation read from files rather than a path has no name: the app's stands.
            let title = self
                .reading_title()
                .unwrap_or_else(|| self.l10n.text(VIEWER_WINDOW_TITLE));
            let bar = TitleBar::slim(&self.look, window_buttons, title);
            self.title_bar_answer(ctx, layout.title_bar::<Command>(bar));
            return;
        }
        if self.view == View::Presenter {
            let title = self
                .presenter_title()
                .unwrap_or_else(|| self.l10n.text(VIEWER_WINDOW_TITLE));
            let bar = TitleBar::slim_dark(&self.look, window_buttons, title);
            self.title_bar_answer(ctx, layout.title_bar::<Command>(bar));
            return;
        }
        // The presentation being opened names the title bar from the moment it was chosen.
        let name = self
            .title_name()
            .or_else(|| self.reading.as_ref().map(|reading| reading.name.clone()));
        let mut bar = match name {
            Some(name) => TitleBar::written(&self.look, window_buttons, name)
                .state(self.l10n.text(VIEWER_TITLE_READ_ONLY)),
            None => TitleBar::new(
                &self.look,
                window_buttons,
                self.l10n.text(VIEWER_WINDOW_TITLE),
            ),
        };
        let open = Command::Core(CoreCommand::Open).spec();
        if let Some(icon) = Command::Core(CoreCommand::Open).icon() {
            bar = bar.button(
                ToolbarCommand::new(
                    icon,
                    self.l10n.text(open.label),
                    Command::Core(CoreCommand::Open),
                )
                .enabled(self.enabled(Command::Core(CoreCommand::Open))),
            );
        }
        let answer = layout.title_bar(bar);
        self.title_bar_answer(ctx, answer);
    }

    /// Runs what the title bar's user did: a button's command, a drag that moves the window, a
    /// double click that zooms it.
    fn title_bar_answer(&mut self, ctx: &Context, answer: TitleBarResponse<Command>) {
        if let Some(command) = answer.pressed {
            self.run(ctx, command);
        }
        if answer.drag_started {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if answer.double_clicked {
            let zoomed = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!zoomed));
        }
    }

    /// The presenter view's title in a window, 「발표자 보기 - [이름]」 with the presentation's
    /// name as its author wrote it, while it shows a presentation open from a path.
    pub(crate) fn presenter_title(&self) -> Option<ScreenText> {
        if self.view != View::Presenter {
            return None;
        }
        let name = self.title_name()?;
        Some(
            self.l10n
                .text_with(VIEWER_PRESENTER_TITLE, &Args::new().text("name", name)),
        )
    }

    /// The reading view's title, 「슬라이드 쇼 - [이름]」 with the presentation's name as its
    /// author wrote it, while the reading view shows a presentation open from a path.
    pub(crate) fn reading_title(&self) -> Option<ScreenText> {
        if self.view != View::Reading {
            return None;
        }
        let name = self.title_name()?;
        Some(
            self.l10n
                .text_with(VIEWER_READING_TITLE, &Args::new().text("name", name)),
        )
    }

    /// The presentation's name the title bar shows, when one is open from a path.
    pub(crate) fn title_name(&self) -> Option<String> {
        // A linked show on top is titled with its own presentation.
        if let Some(name) = self.linked_name() {
            return Some(name);
        }
        #[cfg(not(target_arch = "wasm32"))]
        return self.presentation_name();
        #[cfg(target_arch = "wasm32")]
        None
    }
}
