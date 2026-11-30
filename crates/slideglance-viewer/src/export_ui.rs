//! What the PDF export shows: the dialog, the question when the file exists, and the content
//! of the bar that says where the file went or why there is none, which the window's one bar
//! host shows (`hosts.rs`). Every text is a key of `pdf.ftl`; the state they show is
//! `export.rs`'s.

use std::path::Path;

use typecore_l10n::{Args, Key, Message};
use typecore_look::widgets::MessageKind;

use crate::App;
use crate::export::{LeftOut, LeftOutKind, Stage, cause_text};
use crate::keys;
use crate::recent::shown_name;

/// What a button of the export bar asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportBarAction {
    /// 「Finder에서 보기」: shows the saved file in the file manager.
    Reveal,
    /// 「열기」: opens the saved file in the system's PDF app.
    Open,
    /// 「다시 시도」: exports again with the same settings.
    Retry,
}

/// The bar the export shows once it ended: how it reads, what it says, its buttons.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ExportBar {
    pub kind: MessageKind,
    pub message: Message,
    pub actions: Vec<(Key, ExportBarAction)>,
}

impl App {
    /// The bar the export shows once it ended, if it did.
    pub(crate) fn export_bar(&self) -> Option<ExportBar> {
        match &self.export.stage {
            Stage::Saved(done) => {
                let args = Args::new()
                    .text("file", &done.file)
                    .text("folder", &done.folder);
                let (kind, message) = if done.left_out.is_empty() {
                    (MessageKind::Info, Message::new(keys::VIEWER_PDF_DONE, args))
                } else {
                    (
                        MessageKind::Warning,
                        Message::new(
                            keys::VIEWER_PDF_DONE_PARTLY,
                            args.message("reason", self.left_out_message(&done.left_out)),
                        ),
                    )
                };
                Some(ExportBar {
                    kind,
                    message,
                    actions: vec![
                        (keys::VIEWER_PDF_REVEAL, ExportBarAction::Reveal),
                        (keys::VIEWER_PDF_OPEN, ExportBarAction::Open),
                    ],
                })
            }
            Stage::Failed(failed) => Some(ExportBar {
                kind: MessageKind::Error,
                message: Message::new(
                    keys::VIEWER_PDF_FAILURE,
                    Args::new().text("reason", cause_text(&self.l10n, self.texts, &failed.cause)),
                ),
                actions: vec![(keys::VIEWER_PDF_RETRY, ExportBarAction::Retry)],
            }),
            _ => None,
        }
    }

    /// The message that says, for each kind of content the document left out, which pages
    /// it concerns.
    fn left_out_message(&self, left_out: &[LeftOut]) -> Message {
        let pages = |kind: LeftOutKind| {
            left_out.iter().find(|l| l.kind == kind).map(|l| {
                l.pages
                    .iter()
                    .map(|number| {
                        self.l10n
                            .text_with(
                                keys::VIEWER_PDF_PAGE,
                                &Args::new().number("number", *number as f64),
                            )
                            .to_string()
                    })
                    .collect::<Vec<_>>()
                    .join(" \u{b7} ")
            })
        };
        match (pages(LeftOutKind::Text), pages(LeftOutKind::SvgPicture)) {
            (Some(text), Some(svg)) => Message::new(
                keys::VIEWER_PDF_LEFT_OUT_BOTH,
                Args::new().text("text_pages", text).text("svg_pages", svg),
            ),
            (Some(text), None) => Message::new(
                keys::VIEWER_PDF_LEFT_OUT_TEXT,
                Args::new().text("pages", text),
            ),
            (None, Some(svg)) => Message::new(
                keys::VIEWER_PDF_LEFT_OUT_SVG,
                Args::new().text("pages", svg),
            ),
            (None, None) => Message::new(keys::VIEWER_PDF_DONE, Args::new()),
        }
    }

    /// Closes the bar the export showed once it ended.
    pub(crate) fn close_export_bar(&mut self) {
        if matches!(self.export.stage, Stage::Saved(_) | Stage::Failed(_)) {
            self.export.stage = Stage::Idle;
        }
    }
}

/// The name of `folder` as the dialog and the bars say it: its last part.
pub(crate) fn folder_name(folder: &Path) -> String {
    folder.file_name().map_or_else(
        || shown_name(&folder.display().to_string()),
        |n| shown_name(&n.to_string_lossy()),
    )
}
