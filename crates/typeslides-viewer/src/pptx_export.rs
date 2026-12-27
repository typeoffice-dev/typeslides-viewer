//! The presentation exported as a PPTX package (viewer.md 「PPTX로 내보내기」): the package a
//! presentation read from memory was opened from, with the ink drawn on it and the slides hidden
//! from the show written into it ([`Session::export_package`]).
//!
//! A presentation read from a PPTX file writes each such change into the file as it is made, and a
//! deck folder writes its folder; only one opened from memory (the browser) has no place to write,
//! so the file is made on request and the app saves it: the page downloads it under the name
//! [`Viewer::pptx_name`] gives. A package protected with a password is protected again with the
//! same password, its salts and keys filled from the platform's source of random bytes.

use std::fmt;

use typecore_l10n::{Args, Message};
use typecore_look::widgets::MessageKind;
use typecore_session::Session;
use typecore_session::SessionError;
use typeslides_panels::show::platform::saved_now;
use typeslides_pptx::Written;
use typeslides_session::SlidesError;
use typeslides_session::SlidesSession;
use typeslides_session::pptx_file_name;

use crate::Viewer;
use crate::keys::{
    VIEWER_PPTX_DOWNLOAD_FAILED, VIEWER_PPTX_DOWNLOADED, VIEWER_PPTX_FAILURE,
    VIEWER_SIGNATURE_DROPPED,
};
use crate::reason::pptx_export_error;

/// The name the package is saved under when the presentation came from no named file.
pub const PPTX_NAME: &str = "deck.pptx";

/// Why the presentation could not be exported as PPTX.
#[derive(Debug)]
pub enum PptxExportError {
    /// The session could not write the package.
    Session(SessionError),
    /// The platform gave no random bytes to protect the package with.
    Random,
}

impl PptxExportError {
    /// The code a host tests: `no-package` when the presentation holds no package from memory,
    /// `unverified` for a protected package opened though its integrity check failed that holds
    /// changes, `random` when the platform gave no random bytes, else `export-failed`.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            PptxExportError::Session(e) => match e.product::<SlidesError>() {
                Some(SlidesError::NoPackage) => "no-package",
                Some(SlidesError::Unverified) => "unverified",
                _ => "export-failed",
            },
            PptxExportError::Random => "random",
        }
    }
}

impl fmt::Display for PptxExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PptxExportError::Session(e) => write!(f, "{e}"),
            PptxExportError::Random => write!(f, "the platform gave no random bytes"),
        }
    }
}

impl std::error::Error for PptxExportError {}

/// Fills `bytes` from the platform's source of random bytes, the browser's `crypto` on the web;
/// `false` when it gave none.
#[cfg(not(target_arch = "wasm32"))]
fn fill_random(bytes: &mut [u8]) -> bool {
    getrandom::fill(bytes).is_ok()
}

#[cfg(target_arch = "wasm32")]
fn fill_random(bytes: &mut [u8]) -> bool {
    web_sys::window()
        .and_then(|w| w.crypto().ok())
        .is_some_and(|c| c.get_random_values_with_u8_array(bytes).is_ok())
}

/// The bar that tells how an export ended (viewer.md 「PPTX로 내보내기」): an information bar
/// naming the file once `saved` handed the package to the browser's downloads, a warning bar when
/// the package lost a digital signature (the one thing the person has to be told; the download
/// itself needs no words then), an error bar naming the cause when the package could not be
/// made, and an error bar when the browser took no download. `saved` is called with the package
/// only when one was made.
pub fn pptx_download_notice(
    exported: &Result<Written, PptxExportError>,
    name: &str,
    saved: impl FnOnce(&Written) -> bool,
) -> (MessageKind, Message) {
    match exported {
        Ok(written) if !saved(written) => (
            MessageKind::Error,
            Message::from(VIEWER_PPTX_DOWNLOAD_FAILED),
        ),
        Ok(written) if !written.warnings.is_empty() => (
            MessageKind::Warning,
            Message::from(VIEWER_SIGNATURE_DROPPED),
        ),
        Ok(_) => (
            MessageKind::Info,
            Message::new(VIEWER_PPTX_DOWNLOADED, Args::new().text("file", name)),
        ),
        Err(e) => (
            MessageKind::Error,
            Message::new(
                VIEWER_PPTX_FAILURE,
                Args::new().message("reason", pptx_export_error(e)),
            ),
        ),
    }
}

impl Viewer {
    /// Whether the presentation shown was opened from memory as a PPTX package, which
    /// [`Viewer::export_pptx`] writes.
    #[must_use]
    pub fn holds_package(&self) -> bool {
        self.app.session().is_some_and(Session::holds_package)
    }

    /// Whether a change is waiting to be written into the package: ink drawn or slides hidden
    /// since it was opened or last exported.
    #[must_use]
    pub fn package_changed(&self) -> bool {
        self.app.session().is_some_and(Session::package_changed)
    }

    /// Writes the changes the presentation holds in memory only into the package it was opened
    /// from and returns the package, saved at the time on the platform's clock; `Written::warnings`
    /// names what the write lost (a digital
    /// signature over a part it changed).
    ///
    /// # Errors
    ///
    /// [`PptxExportError::Session`] when the session holds no package from memory or the package
    /// cannot take the change, [`PptxExportError::Random`] when the package is protected with a
    /// password and the platform gave no random bytes to protect it again.
    pub fn export_pptx(&mut self) -> Result<Written, PptxExportError> {
        let session = self
            .app
            .session_mut()
            .ok_or(PptxExportError::Session(SlidesError::NoPackage.into()))?;
        session.date_saves(saved_now);
        let mut random_failed = false;
        let written = session
            .export_package(&mut |bytes| random_failed |= !fill_random(bytes))
            .map_err(PptxExportError::Session)?;
        match random_failed {
            true => Err(PptxExportError::Random),
            false => Ok(written),
        }
    }

    /// The name the exported package is saved under: the presentation's name and `.pptx`, with
    /// no character a file name cannot hold.
    #[must_use]
    pub fn pptx_name(&self) -> String {
        self.app
            .named()
            .as_deref()
            .map_or_else(|| PPTX_NAME.to_string(), pptx_file_name)
    }

    /// 「PPTX로 내보내기」: makes the package and keeps it for the app ([`Viewer::take_pptx`]).
    pub(crate) fn begin_pptx_export(&mut self) {
        let exported = self.export_pptx();
        // The package handed over holds the ink that the notice of a presentation read from
        // memory says would be lost, so that notice goes and the download's own takes its place
        // (a warning about a dropped signature stays).
        if exported.is_ok() && matches!(self.slides.ink_bar, Some((MessageKind::Info, _))) {
            self.slides.ink_bar = None;
        }
        self.slides.pptx = Some(exported);
    }

    /// The package the viewer's 「Export as PPTX」 made, once; the app saves it where it saves
    /// files, under [`Viewer::pptx_name`], and tells the person where with
    /// `App::tell_download`.
    pub fn take_pptx(&mut self) -> Option<Result<Written, PptxExportError>> {
        self.slides.pptx.take()
    }
}
