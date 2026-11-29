//! What the window shows of where the presentation's builds stand and of where it is read from
//! (viewer.md 「빌드와 오류」, 「바깥 변경」):
//!
//! - **빌드하지 못함**: files that never built show the slide area's notice with the list of
//!   errors ([`BuildError`]), each a sentence chosen by its diagnostic code and where it stands
//!   (the slide, and the element by its words or its area), never the builder's own text, a file
//!   name or a source position; the status bar says 「오류 n」.
//! - **다시 빌드가 깨짐**: files that stopped building keep the last build shown, and the bar says
//!   which slide is being fixed when an error stands on one.
//! - **쓰는 프로그램**: the program holding the folder's write lock, named in the status bar.
//! - **폴더가 없어짐 · PPTX 파일이 없어짐**: the error bar with 「다시 열기…」 while the folder or
//!   the file is gone; it comes back with the next one gone after it returned.
//!
//! The errors are made once per build (`slideglance_panels::Shown`), so a frame reads them and an edit that
//! builds makes them again only when its build failed.
//!
//! Bound: one row per diagnostic of the build that failed.

pub use slideglance_panels::build_errors;
use typecore_l10n::{Args, Message};
pub use typecore_panels::build_errors::BuildError;
use typecore_session::Holder;

use crate::keys::{VIEWER_STATUS_EDITING, VIEWER_STATUS_EDITOR_NAME};

/// The program file name the SlideGlance editor writes into the lock file it holds: the
/// status bar calls it 「편집기」 in the UI language.
pub const EDITOR_PROGRAM: &str = "slideglance";

/// What the status bar says of `holder`, the program writing the presentation: 「편집기에서
/// 고치는 중」 for the editor, else the program as its lock file names it.
#[must_use]
pub fn writer_message(holder: &Holder) -> Message {
    let args = match holder.program == EDITOR_PROGRAM {
        true => Args::new().message("name", Message::from(VIEWER_STATUS_EDITOR_NAME)),
        false => Args::new().text("name", &holder.program),
    };
    Message::new(VIEWER_STATUS_EDITING, args)
}
