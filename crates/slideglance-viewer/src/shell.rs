//! The window's shell around the views (viewer.md 「창 구성」): the title bar the app draws when
//! the platform lets its content run under the system's title bar, and the language the status
//! bar names.

use egui::Context;
use typecore_l10n::{Args, ScreenText};
use typecore_look::widgets::{TitleBar, TitleBarResponse, ToolbarCommand, WindowLayout};

use typecore_commands::Command as SharedCommand;
use typecore_look::icons::Icon;

use crate::App;
use crate::dispatch::DispatchCore;
use crate::hooks::AppHooks;
use crate::keys;
use crate::keys::{VIEWER_PRESENTER_TITLE, VIEWER_READING_TITLE};
use crate::{View, Viewer};
use typecore_commands::CoreCommand;

/// How the window's title bar stands for the view shown.
pub enum TitleView {
    /// The document's bar: its name and 「열기」.
    Document,
    /// A slim bar with `title`, dark when `dark`, over a view that shows the document alone.
    Slim {
        /// The view's title; `None` keeps the app's name.
        title: Option<ScreenText>,
        /// Whether the bar is dark.
        dark: bool,
    },
}

impl Viewer {
    /// The title bar the presentation's view asks for: slim over the reading view, slim and
    /// dark over the presenter view.
    pub(crate) fn presentation_title_view(&self) -> TitleView {
        match self.slides.view {
            View::Reading => TitleView::Slim {
                title: self.reading_title(),
                dark: false,
            },
            View::Presenter => TitleView::Slim {
                title: self.presenter_title(),
                dark: true,
            },
            _ => TitleView::Document,
        }
    }

    /// The presenter view's title in a window, 「발표자 보기 - [이름]」 with the presentation's
    /// name as its author wrote it, while it shows a presentation open from a path.
    pub(crate) fn presenter_title(&self) -> Option<ScreenText> {
        if self.slides.view != View::Presenter {
            return None;
        }
        let name = self.title_name()?;
        Some(
            self.app
                .l10n
                .text_with(VIEWER_PRESENTER_TITLE, &Args::new().text("name", name)),
        )
    }

    /// The reading view's title, 「슬라이드 쇼 - [이름]」 with the presentation's name as its
    /// author wrote it, while the reading view shows a presentation open from a path.
    pub(crate) fn reading_title(&self) -> Option<ScreenText> {
        if self.slides.view != View::Reading {
            return None;
        }
        let name = self.title_name()?;
        Some(
            self.app
                .l10n
                .text_with(VIEWER_READING_TITLE, &Args::new().text("name", name)),
        )
    }
}

impl App {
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
}

/// The app's code of this module, written over what the product hands it ([`AppHooks`]).
pub(crate) trait ShellCore: AppHooks {
    /// The title bar in `layout` when the viewer draws it: 「열기」, which runs through the
    /// command table in `ctx`, and the presentation's name with 「· 읽기 전용」, or the app's name
    /// with nothing open. Dragging it moves the window and a double click zooms it.
    fn title_bar(&mut self, ctx: &Context, layout: &mut WindowLayout<'_>) {
        let texts = self.app().texts;
        let Some(window_buttons) = self.app().title_bar else {
            return;
        };
        if let TitleView::Slim { title, dark } = self.title_view() {
            // A document read from files rather than a path has no name: the app's stands.
            let title = title.unwrap_or_else(|| self.app().l10n.text(texts.window_title));
            let bar = match dark {
                false => TitleBar::slim(&self.app().look, window_buttons, title),
                true => TitleBar::slim_dark(&self.app().look, window_buttons, title),
            };
            let answer = layout.title_bar(bar);
            self.title_bar_answer(ctx, answer);
            return;
        }
        // The presentation being opened names the title bar from the moment it was chosen.
        let name = self.title_name().or_else(|| {
            self.app()
                .reading
                .as_ref()
                .map(|reading| reading.name.clone())
        });
        let mut bar = match name {
            Some(name) => TitleBar::written(&self.app().look, window_buttons, name)
                .state(self.app().l10n.text(keys::VIEWER_TITLE_READ_ONLY)),
            None => TitleBar::new(
                &self.app().look,
                window_buttons,
                self.app().l10n.text(texts.window_title),
            ),
        };
        let open = SharedCommand::Core(CoreCommand::Open);
        let spec = self.command_spec(open);
        if let Some(icon) = spec.icon.and_then(|name| Icon::named(name.0)) {
            bar = bar.button(
                ToolbarCommand::new(icon, self.app().l10n.text(spec.label), open)
                    .enabled(self.enabled(open)),
            );
        }
        let answer = layout.title_bar(bar);
        self.title_bar_answer(ctx, answer);
    }

    /// Runs what the title bar's user did: a button's command, a drag that moves the window, a
    /// double click that zooms it.
    fn title_bar_answer(
        &mut self,
        ctx: &Context,
        answer: TitleBarResponse<SharedCommand<Self::Command>>,
    ) {
        if let Some(command) = answer.move_window(ctx) {
            self.run(ctx, command);
        }
    }

    /// The presentation's name the title bar shows, when one is open from a path.
    fn title_name(&self) -> Option<String> {
        // A linked document on top is titled with its own name.
        if let Some(name) = self.name_on_top() {
            return Some(name);
        }
        #[cfg(not(target_arch = "wasm32"))]
        return self.app().presentation_name();
        #[cfg(target_arch = "wasm32")]
        None
    }
}

impl<H: AppHooks + ?Sized> ShellCore for H {}
