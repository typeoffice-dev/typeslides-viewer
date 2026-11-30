//! The presentation's part of `refusal`.

use crate::Viewer;
use crate::refusal::DocumentBuild;
use crate::refusal::OpenRefusal;
use crate::refusal::SlidesRefusal;
use slideglance_doc::ENTRY;
use slideglance_font::AppFonts;
use slideglance_session::PPTX_EXTENSIONS;
use slideglance_session::SlidesSession;
use slideglance_session::pdf_file_name;
use std::sync::Arc;
use typecore_doc::DocError;
use typecore_doc::Files;
use typecore_package::ReadLimits;
use typecore_package::Unlocking;
use typecore_package::deferred::PackageOrigin;
use typecore_registry::BuildProgress;
use typecore_session::Session;

/// How the presentation makes its session from a package or files.
impl Viewer {
    /// The session of the PPTX package `origin`, named `name` when it has one.
    pub(crate) fn pptx_session(
        origin: PackageOrigin,
        limits: ReadLimits,
        unlocking: &Unlocking,
        fonts: Option<Arc<AppFonts>>,
        name: Option<&str>,
    ) -> Result<Session, DocError> {
        let mut session = Session::view_pptx_unlocked(origin, &limits, unlocking, fonts, None)?;
        if let Some(name) = name {
            session.name_package(name);
        }
        Ok(session)
    }

    /// The build of the PPTX package `origin` a step at a time, from the slide `start` first
    /// when one is given.
    pub(crate) fn pptx_build(
        origin: PackageOrigin,
        limits: ReadLimits,
        unlocking: Unlocking,
        fonts: Option<Arc<AppFonts>>,
        first: Option<Arc<BuildProgress>>,
        start: Option<usize>,
    ) -> DocumentBuild {
        match start {
            Some(start) => Box::pin(Session::view_pptx_preview_unlocked(
                origin, limits, unlocking, fonts, first, start,
            )),
            None => {
                let build =
                    Session::view_pptx_stepping_unlocked(origin, limits, unlocking, fonts, first);
                Box::pin(async move { build.await.map(|session| (session, None)) })
            }
        }
    }

    /// The build of the presentation folder `files` a step at a time, from the slide `start`
    /// first when one is given.
    pub(crate) fn folder_build(
        files: Files,
        fonts: Option<Arc<AppFonts>>,
        first: Option<Arc<BuildProgress>>,
        start: Option<usize>,
    ) -> DocumentBuild {
        match start {
            Some(start) => Box::pin(async move {
                Ok(Session::view_files_preview(files, ENTRY, fonts, first, start).await)
            }),
            None => Box::pin(async move {
                let session = Session::view_files_stepping(files, ENTRY, fonts, first).await;
                Ok((session, None))
            }),
        }
    }

    /// The refusal of `name`, which is not a presentation (a folder when `folder`).
    pub(crate) fn not_a_presentation(name: String, folder: bool) -> OpenRefusal {
        OpenRefusal::from(match folder {
            true => SlidesRefusal::NotAPresentationFolder { name },
            false => SlidesRefusal::NotAPresentation { name },
        })
    }
}

impl Viewer {
    /// The name a PDF exported from the presentation shown takes, as the desktop names it:
    /// the name of the folder or PPTX file it was opened from ([`presentation_name`]) and
    /// `.pdf`; `None` for a presentation handed over from no file or folder.
    #[must_use]
    pub fn pdf_name(&self) -> Option<String> {
        if let Some(name) = &self.slides.download_name {
            return Some(name.clone());
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(name) = self.presentation_name() {
            return Some(pdf_file_name(&name));
        }
        self.app.named().as_deref().map(pdf_file_name)
    }
}

/// Whether `extension` is one of a presentation package ([`PPTX_EXTENSIONS`]).
#[must_use]
pub fn is_pptx_extension(extension: &str) -> bool {
    PPTX_EXTENSIONS
        .iter()
        .any(|e| extension.eq_ignore_ascii_case(e))
}

/// Whether a file named `name` is a PPTX package, by its extension.
pub(crate) fn is_pptx(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, extension)| is_pptx_extension(extension))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Viewer;
    use crate::keys;
    use crate::refusal::ReadingBar;
    use slideglance_session::{FOLDER, PPTX};
    use typecore_l10n::Args;
    use typecore_l10n::Message;
    use typecore_registry::BuildPhase;
    use typecore_session::BuildState;

    fn building(phase: BuildPhase, done: usize, total: usize) -> Option<BuildState> {
        Some(BuildState::Building { phase, done, total })
    }

    /// The notice of a folder opened on the desktop moves through the build's steps as its
    /// thread reports them, and its bar fills with the slides built.
    #[test]
    fn the_opening_notice_follows_the_build_steps() {
        let mut v = Viewer::default();
        // A folder opened on the desktop: no bytes counted, made on its thread.
        v.read_progress("deck", FOLDER, 0, 0);
        v.read_all();
        let notice = |v: &Viewer| v.reading_notice().expect("being read");
        let first = notice(&v);
        assert_eq!(first.title, Message::from(keys::VIEWER_OPENING_TITLE));
        assert_eq!(first.bar, ReadingBar::Busy);

        let steps = [
            (
                building(BuildPhase::Evaluating, 0, 0),
                keys::VIEWER_MAKING_RUNNING,
            ),
            (
                building(BuildPhase::BuildingParts, 3, 12),
                keys::VIEWER_MAKING_SLIDES,
            ),
            (
                building(BuildPhase::LayingOut, 12, 12),
                keys::VIEWER_MAKING_LAYING_OUT,
            ),
        ];
        for (progress, key) in steps {
            v.app.reading.as_mut().expect("being read").progress = progress;
            let shown = notice(&v);
            assert_eq!(shown.title, Message::from(keys::VIEWER_MAKING_TITLE));
            assert_eq!(shown.hint.key, key);
        }

        v.app.reading.as_mut().expect("being read").progress =
            building(BuildPhase::BuildingParts, 3, 12);
        assert_eq!(notice(&v).bar, ReadingBar::Done(0.25));
        v.app.reading.as_mut().expect("being read").progress =
            building(BuildPhase::BuildingParts, 9, 12);
        assert_eq!(notice(&v).bar, ReadingBar::Done(0.75));
        assert_eq!(
            v.reading_status(),
            Some(Message::new(
                keys::VIEWER_STATUS_BUILDING,
                Args::new().number("number", 9.0).number("count", 12.0),
            ))
        );
    }

    /// A file handed over by name (the browser's) is a presentation package by any of its
    /// kinds' extensions, in any case.
    #[test]
    fn every_presentation_package_kind_is_handed_over_as_pptx() {
        for name in [
            "a.pptx", "a.PPTM", "a.ppsx", "a.ppsm", "a.potx", "a.Potm", "a.ppt", "a.PPS", "a.Pot",
        ] {
            assert!(is_pptx(name), "{name}");
        }
        for name in ["a.docx", "a.ppt.txt", "pptx", "a.pptx.txt"] {
            assert!(!is_pptx(name), "{name}");
        }
    }

    /// Bytes read into memory fill the bar as they come.
    #[test]
    fn bytes_read_fill_the_bar() {
        let mut v = Viewer::default();
        v.read_progress("a.pptx", PPTX, 25, 100);
        assert_eq!(
            v.reading_notice().map(|n| n.bar),
            Some(ReadingBar::Done(0.25))
        );
        v.read_all();
        assert_eq!(v.reading_notice().map(|n| n.bar), Some(ReadingBar::Busy));
    }
}
