//! Why something failed, as a sentence in the UI language. Every error the viewer reports
//! reaches the screen through one of these: the kind of failure picks a message of
//! `errors.ftl`, and nothing of the error's own text (a path, a source position, a code name)
//! is shown. A message that reports a failure holds the sentence as its `$reason`
//! ([`Args::message`]), so a language switch reaches it.
//!
//! The matches below name every variant of the builder's error types, so a kind added there
//! fails to compile here until it has a sentence.

use std::io::{Error, ErrorKind};

use slideglance_canvas::CanvasError;
use slideglance_doc::{Diagnostic, DocError, HiddenError, InkEditError, Severity};
use slideglance_l10n::{Args, Message};
use slideglance_pptx::{
    CryptoError, DisassembleError, Limit, LimitExceeded, MergeError, PptxError,
};
use slideglance_render::RenderError;
use slideglance_session::SessionError;

use crate::keys;
use crate::pptx_export::PptxExportError;

const MIB: f64 = 1_048_576.0;

/// A size in bytes as the megabytes the screen states, to one decimal.
fn megabytes(bytes: u64) -> f64 {
    (bytes as f64 / MIB * 10.0).round() / 10.0
}

/// Why the presentation could not be built.
#[must_use]
pub fn doc_error(error: &DocError) -> Message {
    match error {
        DocError::Author(diagnostics) | DocError::Model(diagnostics) => {
            source_problems(diagnostics)
        }
        DocError::Script(_) => source_problems(&error.diagnostics()),
        DocError::Assemble(_) => Message::from(keys::VIEWER_REASON_STRUCTURE),
        DocError::Write(e) | DocError::Read(e) => pptx_error(e),
        DocError::Disassemble(e) => disassemble_error(e),
        DocError::Layout(_) => Message::from(keys::VIEWER_REASON_LAYOUT),
        // A clipboard package is not the viewer's to read.
        DocError::Clip(_) => Message::from(keys::VIEWER_REASON_UNKNOWN),
        DocError::Merge(e) => merge_error(e),
    }
}

/// The source's problems: the errors among `diagnostics`, or all of them when none is an
/// error; a script that failed without any is a failure of the script itself.
fn source_problems(diagnostics: &[Diagnostic]) -> Message {
    let errors = diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .count();
    let count = match (diagnostics.len(), errors) {
        (0, _) => return Message::from(keys::VIEWER_REASON_SCRIPT),
        (all, 0) => all,
        (_, errors) => errors,
    };
    Message::new(
        keys::VIEWER_REASON_SOURCE,
        Args::new().number("count", count as f64),
    )
}

fn disassemble_error(error: &DisassembleError) -> Message {
    match error {
        DisassembleError::NoPresentation => Message::from(keys::VIEWER_REASON_NO_PRESENTATION),
        DisassembleError::MissingPart(_) | DisassembleError::Relationships { .. } => {
            Message::from(keys::VIEWER_REASON_NOT_PACKAGE)
        }
    }
}

/// Why an edit could not be written into the package the presentation was imported from.
#[must_use]
pub fn merge_error(error: &MergeError) -> Message {
    match error {
        MergeError::Package(e) => pptx_error(e),
        MergeError::Xml { .. } | MergeError::Relationships(_) => {
            Message::from(keys::VIEWER_REASON_MERGE_PARTS)
        }
        MergeError::Strict => Message::from(keys::VIEWER_REASON_MERGE_STRICT),
    }
}

/// Why a PPTX package could not be read.
#[must_use]
pub fn pptx_error(error: &PptxError) -> Message {
    match error {
        PptxError::Zip(_) => Message::from(keys::VIEWER_REASON_NOT_PACKAGE),
        PptxError::Io(_) => Message::from(keys::VIEWER_REASON_READ_FAILED),
        PptxError::Encrypted => Message::from(keys::VIEWER_REASON_ENCRYPTED),
        PptxError::Encryption(e) => crypto_error(e),
        PptxError::OldFormat => Message::from(keys::VIEWER_REASON_OLD_FORMAT),
        PptxError::NeedsRepair(_) => Message::from(keys::VIEWER_REASON_NEEDS_REPAIR),
        PptxError::Limit(limit) => limit_exceeded(limit),
    }
}

/// Why a package encrypted with a password could not be opened.
fn crypto_error(error: &CryptoError) -> Message {
    match error {
        CryptoError::WrongPassword => Message::from(keys::VIEWER_REASON_WRONG_PASSWORD),
        CryptoError::Integrity => Message::from(keys::VIEWER_REASON_INTEGRITY),
        CryptoError::Unsupported(_) => Message::from(keys::VIEWER_REASON_ENCRYPTION_UNSUPPORTED),
        CryptoError::Damaged(_) => Message::from(keys::VIEWER_REASON_ENCRYPTION_DAMAGED),
    }
}

fn limit_exceeded(exceeded: &LimitExceeded) -> Message {
    let size = Args::new().number("size", megabytes(exceeded.bound));
    match exceeded.limit {
        Limit::InputBytes => Message::new(keys::VIEWER_REASON_TOO_LARGE, size),
        Limit::LoadedPartBytes => Message::new(keys::VIEWER_REASON_PART_TOO_LARGE, size),
        Limit::PartBytes | Limit::TotalBytes => {
            Message::new(keys::VIEWER_REASON_TOO_MUCH_CONTENT, size)
        }
        Limit::XmlPartBytes | Limit::TotalXmlBytes => {
            Message::new(keys::VIEWER_REASON_TOO_MUCH_STRUCTURE, size)
        }
        Limit::EndRecords | Limit::Entries | Limit::Relationships | Limit::DirectoryBytes => {
            Message::from(keys::VIEWER_REASON_TOO_MANY_PARTS)
        }
    }
}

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
    match error {
        SessionError::Locked { .. } => Message::from(keys::VIEWER_REASON_LOCKED),
        // A browser folder the browser refused to read or write.
        #[cfg(target_arch = "wasm32")]
        SessionError::Browser { .. } => Message::from(keys::VIEWER_REASON_FOLDER_UNREADABLE),
        #[cfg(not(target_arch = "wasm32"))]
        SessionError::Io { .. } => Message::from(keys::VIEWER_REASON_FOLDER_UNREADABLE),
        #[cfg(not(target_arch = "wasm32"))]
        SessionError::Watch(_) => Message::from(keys::VIEWER_REASON_FOLDER_WATCH),
        SessionError::Asset(_) => Message::from(keys::VIEWER_REASON_ASSET),
        SessionError::Unbuilt => Message::from(keys::VIEWER_REASON_HIDE_UNBUILT),
        SessionError::Hidden(HiddenError::Shared(slide)) => Message::new(
            keys::VIEWER_REASON_HIDE_SHARED,
            Args::new().number("number", *slide as f64 + 1.0),
        ),
        SessionError::Hidden(HiddenError::Source { slide, .. }) => Message::new(
            keys::VIEWER_REASON_HIDE_WRITTEN,
            Args::new().number("number", *slide as f64 + 1.0),
        ),
        SessionError::Package(_) => Message::from(keys::VIEWER_REASON_HIDE_PACKAGE),
        SessionError::Ink(InkEditError::Shared(slide)) => Message::new(
            keys::VIEWER_REASON_HIDE_SHARED,
            Args::new().number("number", *slide as f64 + 1.0),
        ),
        SessionError::Ink(InkEditError::Source { slide, .. }) => Message::new(
            keys::VIEWER_REASON_INK_WRITTEN,
            Args::new().number("number", *slide as f64 + 1.0),
        ),
        SessionError::Ink(InkEditError::Authored(slide)) => Message::new(
            keys::VIEWER_REASON_INK_AUTHORED,
            Args::new().number("number", *slide as f64 + 1.0),
        ),
        SessionError::InkPackage(_) => Message::from(keys::VIEWER_REASON_INK_PACKAGE),
        SessionError::Unverified => Message::from(keys::VIEWER_REASON_UNVERIFIED),
        SessionError::Patch(_)
        | SessionError::BadPath(_)
        | SessionError::Viewing
        | SessionError::Hidden(_)
        | SessionError::Ink(_)
        | SessionError::NoPackage
        | SessionError::Part(_) => Message::from(keys::VIEWER_REASON_UNKNOWN),
    }
}

/// Why a slide could not be drawn.
#[must_use]
pub fn canvas_error(error: &CanvasError) -> Message {
    match error {
        CanvasError::Render(e) => render_error(e),
        CanvasError::NoSlide(_)
        | CanvasError::MissingFace(_)
        | CanvasError::Raster(_)
        | CanvasError::Faces(_)
        | CanvasError::Playback(_)
        | CanvasError::Stopped
        // Only edit mode's words drawn before they are built fail so.
        | CanvasError::Merge(_)
        // Only a host's request for pixels fails so; no screen draws it.
        | CanvasError::BadWidth(_)
        | CanvasError::NoSize
        | CanvasError::Busy
        // Only a layout gallery asks for a layout's picture; no screen of the viewer draws one.
        | CanvasError::NoLayout(_, _) => Message::from(keys::VIEWER_REASON_SLIDE),
    }
}

/// Why the renderer refused a slide.
#[must_use]
pub fn render_error(error: &RenderError) -> Message {
    match error {
        RenderError::NotImplemented(_) => Message::from(keys::VIEWER_REASON_SLIDE_UNSUPPORTED),
        RenderError::Resolve(_)
        | RenderError::Color(_)
        | RenderError::Draw(_)
        | RenderError::Text(_) => Message::from(keys::VIEWER_REASON_SLIDE),
        // Its text waits for faces that have not arrived: it is not drawn in another face
        // (viewer.md D11).
        RenderError::Waiting(_) => Message::from(keys::VIEWER_REASON_SLIDE_WAITING),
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
        _ => Message::from(keys::VIEWER_REASON_WRITE),
    }
}

#[cfg(test)]
mod tests {
    use slideglance_l10n::{Language, Localizer};

    use super::*;
    use crate::resources;

    /// An edit the package cannot take is told by why: a Strict package, parts that do not fit,
    /// or the package's own read error.
    #[test]
    fn an_edit_a_package_cannot_take_is_told_by_why() {
        let l10n = Localizer::new(Language::Korean, &resources());
        let strict = doc_error(&DocError::Merge(MergeError::Strict));
        assert_eq!(strict, Message::from(keys::VIEWER_REASON_MERGE_STRICT));
        assert!(l10n.message(&strict).as_str().contains("Strict Open XML"));
        assert_eq!(
            doc_error(&DocError::Merge(MergeError::Relationships(
                "ppt/slides/slide1.xml".into()
            ))),
            Message::from(keys::VIEWER_REASON_MERGE_PARTS)
        );
        assert_eq!(
            doc_error(&DocError::Merge(MergeError::Package(PptxError::Encrypted))),
            Message::from(keys::VIEWER_REASON_ENCRYPTED)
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
            Message::from(keys::VIEWER_REASON_WRITE)
        );
        assert_eq!(
            ink_error(&SessionError::Unverified),
            Message::from(keys::VIEWER_REASON_UNVERIFIED)
        );
    }

    /// A slide whose text waits for faces that have not arrived is told as not drawn for its
    /// font (viewer.md D11), not as a picture that cannot be read.
    #[test]
    fn a_slide_waiting_for_its_fonts_is_told_so() {
        let waiting = render_error(&RenderError::Waiting(vec!["sans-jp".to_owned()]));
        assert_eq!(waiting, Message::from(keys::VIEWER_REASON_SLIDE_WAITING));
        let l10n = Localizer::new(Language::Korean, &resources());
        assert_eq!(
            l10n.message(&waiting).as_str(),
            "글꼴이 없어 그리지 않았습니다."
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
        let authored = ink_error(&SessionError::Ink(InkEditError::Authored(1)));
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
