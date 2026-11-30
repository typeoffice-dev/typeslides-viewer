//! The presentation's part of `refusal`.

use crate::Viewer;
use crate::refusal::DocumentBuild;
use crate::refusal::OpenRefusal;
use crate::refusal::SlidesRefusal;
use slideglance_doc::ENTRY;
use slideglance_font::AppFonts;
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
