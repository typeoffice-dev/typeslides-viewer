//! The calls only the presentation's embedding answers: the slide shown, a slide drawn ahead,
//! the PDF and the thumbnails of the page's own list.

use std::sync::Arc;

use slideglance_viewer::web_media::WebMedia;
use wasm_bindgen::prelude::JsValue;

use crate::protocol::calls::{ProductCall, Settle};

/// A call of the presentation's own, waiting for the next frame.
pub(super) enum SlidesCall {
    /// Shows the slide `index`, built first when the rest of the presentation is still being
    /// built; settles at once, or once the slide is drawn when `drawn`.
    GoTo {
        index: usize,
        drawn: bool,
        settle: Settle,
    },
    /// Draws the slide `index` ahead, at the size the canvas shows; settles once it is drawn.
    Prepare { index: usize, settle: Settle },
    /// Makes the PDF of the presentation.
    ExportPdf { hidden: bool, settle: Settle },
    /// Draws a slide for the page's own list: the pixels of the slide at a width.
    Thumbnail {
        index: usize,
        width: usize,
        priority: i32,
        /// The page's `AbortSignal`, read each frame while the request waits.
        signal: Option<JsValue>,
        settle: Settle,
    },
}

impl ProductCall for SlidesCall {
    fn needs_whole(&self) -> bool {
        matches!(self, SlidesCall::ExportPdf { .. })
    }

    fn named(&self) -> (&'static str, Option<&str>) {
        match self {
            SlidesCall::ExportPdf { .. } => ("export-pdf", None),
            SlidesCall::Thumbnail { .. } => ("thumbnail", None),
            _ => ("call", None),
        }
    }

    fn into_settle(self) -> Settle {
        match self {
            SlidesCall::GoTo { settle, .. }
            | SlidesCall::Prepare { settle, .. }
            | SlidesCall::ExportPdf { settle, .. }
            | SlidesCall::Thumbnail { settle, .. } => settle,
        }
    }
}

/// What the presentation's calls and callbacks share with its frames.
#[derive(Default)]
pub(super) struct SlidesShared {
    /// The media host of the view, which the page primes and resumes inside its own gestures.
    pub(super) media: Option<Arc<WebMedia>>,
}
