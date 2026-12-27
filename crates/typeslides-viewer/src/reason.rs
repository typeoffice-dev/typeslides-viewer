//! Why something failed, as a sentence in the UI language. Every error the viewer reports
//! reaches the screen through one of these: the kind of failure picks a message of
//! `errors.ftl`, and nothing of the error's own text (a path, a source position, a code name)
//! is shown. A message that reports a failure holds the sentence as its `$reason`
//! ([`Args::message`]), so a language switch reaches it.
//!
//! The matches below name every variant of the builder's error types, so a kind added there
//! fails to compile here until it has a sentence.

use std::io::{Error, ErrorKind};

#[cfg(test)]
use typecore_doc::DocError;
use typecore_l10n::{Args, Message};
use typecore_session::SessionError;
use typeslides_doc::{HiddenError, InkEditError};
#[cfg(test)]
use typeslides_pptx::{MergeError, PptxError};
use typeslides_session::SlidesError;

pub use typeslides_panels::reason::{
    canvas_error, doc_error, merge_error, pptx_error, render_error,
};

use crate::keys;
use crate::pptx_export::PptxExportError;
use typecore_app::keys::{APP_REASON_FOLDER_UNREADABLE, APP_REASON_WRITE};

/// Why the presentation could not be exported as PPTX.
#[must_use]
pub fn pptx_export_error(error: &PptxExportError) -> Message {
    match error {
        PptxExportError::Session(e) => session_error(e),
        PptxExportError::Random => Message::from(keys::VIEWER_REASON_NO_RANDOM),
    }
}

/// Why a presentation folder could not be opened or watched.
#[must_use]
pub fn session_error(error: &SessionError) -> Message {
    if let Some(slides) = error.product::<SlidesError>() {
        return slides_error(slides);
    }
    match error {
        SessionError::Locked { .. } => Message::from(keys::VIEWER_REASON_LOCKED),
        // A browser folder the browser refused to read or write.
        #[cfg(target_arch = "wasm32")]
        SessionError::Browser { .. } => Message::from(APP_REASON_FOLDER_UNREADABLE),
        #[cfg(not(target_arch = "wasm32"))]
        SessionError::Io { .. } => Message::from(APP_REASON_FOLDER_UNREADABLE),
        #[cfg(not(target_arch = "wasm32"))]
        SessionError::Watch(_) => Message::from(keys::VIEWER_REASON_FOLDER_WATCH),
        SessionError::Asset(_) => Message::from(keys::VIEWER_REASON_ASSET),
        SessionError::Unbuilt => Message::from(keys::VIEWER_REASON_HIDE_UNBUILT),
        SessionError::Patch(_)
        | SessionError::BadPath(_)
        | SessionError::Viewing
        | SessionError::Part(_)
        | SessionError::Product(_) => Message::from(keys::PANELS_REASON_UNKNOWN),
    }
}

/// Why the presentation's own change (a slide's hidden state or ink) was refused.
fn slides_error(error: &SlidesError) -> Message {
    match error {
        SlidesError::Hidden(HiddenError::Shared(slide)) => Message::new(
            keys::VIEWER_REASON_HIDE_SHARED,
            Args::new().number("number", *slide as f64 + 1.0),
        ),
        SlidesError::Hidden(HiddenError::Source { slide, .. }) => Message::new(
            keys::VIEWER_REASON_HIDE_WRITTEN,
            Args::new().number("number", *slide as f64 + 1.0),
        ),
        SlidesError::Package(_) | SlidesError::Unidentified(_) => {
            Message::from(keys::VIEWER_REASON_HIDE_PACKAGE)
        }
        SlidesError::Ink(InkEditError::Shared(slide)) => Message::new(
            keys::VIEWER_REASON_HIDE_SHARED,
            Args::new().number("number", *slide as f64 + 1.0),
        ),
        SlidesError::Ink(InkEditError::Source { slide, .. }) => Message::new(
            keys::VIEWER_REASON_INK_WRITTEN,
            Args::new().number("number", *slide as f64 + 1.0),
        ),
        SlidesError::Ink(InkEditError::Authored(slide)) => Message::new(
            keys::VIEWER_REASON_INK_AUTHORED,
            Args::new().number("number", *slide as f64 + 1.0),
        ),
        SlidesError::InkPackage(_) => Message::from(keys::VIEWER_REASON_INK_PACKAGE),
        SlidesError::Unverified => Message::from(keys::VIEWER_REASON_UNVERIFIED),
        SlidesError::Hidden(_) | SlidesError::Ink(_) | SlidesError::NoPackage => {
            Message::from(keys::PANELS_REASON_UNKNOWN)
        }
    }
}

/// Why the ink could not be kept: a file of the deck that could not be written is told as a
/// write (permission or not), every other cause as a session says it.
#[must_use]
pub fn ink_error(error: &SessionError) -> Message {
    match error {
        #[cfg(not(target_arch = "wasm32"))]
        SessionError::Io { error, .. } => write_error(error),
        other => session_error(other),
    }
}

/// Why a file could not be written.
#[must_use]
pub fn write_error(error: &Error) -> Message {
    match error.kind() {
        ErrorKind::PermissionDenied => Message::from(keys::VIEWER_REASON_WRITE_DENIED),
        _ => Message::from(APP_REASON_WRITE),
    }
}

#[cfg(test)]
mod tests {
    use typecore_l10n::{Language, Localizer};

    use typeslides_doc::DeckError;

    use super::*;
    use crate::resources;

    /// An edit the package cannot take is told by why: a Strict package, parts that do not fit,
    /// or the package's own read error.
    #[test]
    fn an_edit_a_package_cannot_take_is_told_by_why() {
        let l10n = Localizer::new(Language::Korean, &resources());
        let strict = doc_error(&DocError::from(DeckError::Merge(MergeError::Strict)));
        assert_eq!(strict, Message::from(keys::VIEWER_REASON_MERGE_STRICT));
        assert!(l10n.message(&strict).as_str().contains("Strict Open XML"));
        assert_eq!(
            doc_error(&DocError::from(DeckError::Merge(
                MergeError::Relationships("ppt/slides/slide1.xml".into())
            ))),
            Message::from(keys::VIEWER_REASON_MERGE_PARTS)
        );
        assert_eq!(
            doc_error(&DocError::from(DeckError::Merge(MergeError::Package(
                PptxError::Encrypted
            )))),
            Message::from(keys::PANELS_REASON_ENCRYPTED)
        );
    }

    /// The ink a file cannot take is told as a write that failed, with the permission when that is
    /// the cause, not as a folder that cannot be read.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn ink_a_file_cannot_take_is_told_as_a_failed_write() {
        let io = |kind| SessionError::Io {
            path: "deck.pptx".into(),
            error: Error::from(kind),
        };
        assert_eq!(
            ink_error(&io(ErrorKind::PermissionDenied)),
            Message::from(keys::VIEWER_REASON_WRITE_DENIED)
        );
        assert_eq!(
            ink_error(&io(ErrorKind::StorageFull)),
            Message::from(APP_REASON_WRITE)
        );
        assert_eq!(
            ink_error(&SlidesError::Unverified.into()),
            Message::from(keys::VIEWER_REASON_UNVERIFIED)
        );
    }

    /// The ink a folder another program writes refuses is told by that writer, and the ink of a
    /// slide written by hand by that slide.
    #[test]
    fn ink_a_folder_another_program_writes_or_a_slide_written_by_hand_cannot_take_is_told_why() {
        let l10n = Localizer::new(Language::Korean, &resources());
        let locked = ink_error(&SessionError::Locked { holder: None });
        assert_eq!(locked, Message::from(keys::VIEWER_REASON_LOCKED));
        let text = l10n.message(&locked).as_str().to_owned();
        assert!(
            text.starts_with("다른 프로그램이") && text.ends_with("쓰는 중입니다."),
            "{text}"
        );
        let authored = ink_error(&SlidesError::Ink(InkEditError::Authored(1)).into());
        assert_eq!(
            authored,
            Message::new(
                keys::VIEWER_REASON_INK_AUTHORED,
                Args::new().number("number", 2.0)
            )
        );
        let text = l10n.message(&authored).as_str().to_owned();
        assert!(
            text.contains("직접 작성한 슬라이드") && text.contains("잉크를 저장할 수 없습니다"),
            "{text}"
        );
    }
}
