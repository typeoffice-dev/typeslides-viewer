//! The presentation's part of `shell`.

use crate::keys::{VIEWER_PRESENTER_TITLE, VIEWER_READING_TITLE};
use crate::{View, Viewer};
use typecore_app::shell::ShellCore;
use typecore_app::shell::TitleView;
use typecore_l10n::{Args, ScreenText};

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
                .l10n()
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
                .l10n()
                .text_with(VIEWER_READING_TITLE, &Args::new().text("name", name)),
        )
    }
}
