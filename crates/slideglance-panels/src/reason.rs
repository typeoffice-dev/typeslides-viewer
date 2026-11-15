//! Why a slide could not be drawn, as a sentence in the UI language: the one answer both apps give
//! for a canvas error (the show's [`crate::show::ShowHost::failed_reason`], a slide card, an
//! export). Nothing of the error's own text is shown.
//!
//! The matches name every variant of the canvas's and the renderer's error types, so a kind added
//! there fails to compile here until it has a sentence.

use slideglance_canvas::CanvasError;
use slideglance_l10n::Message;
use slideglance_render::RenderError;

use crate::keys;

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
        // Only a layout gallery asks for a layout's picture.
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

#[cfg(test)]
mod tests {
    use slideglance_l10n::{Language, Localizer};

    use super::*;
    use crate::RESOURCES;

    /// A slide whose text waits for faces that have not arrived is told as not drawn for its
    /// font (viewer.md D11), not as a picture that cannot be read.
    #[test]
    fn a_slide_waiting_for_its_fonts_is_told_so() {
        let waiting = render_error(&RenderError::Waiting(vec!["sans-jp".to_owned()]));
        assert_eq!(waiting, Message::from(keys::VIEWER_REASON_SLIDE_WAITING));
        let l10n = Localizer::new(Language::Korean, &[&RESOURCES]);
        assert_eq!(
            l10n.message(&waiting).as_str(),
            "글꼴이 없어 그리지 않았습니다."
        );
        let failed = canvas_error(&CanvasError::Render(RenderError::Waiting(Vec::new())));
        assert_eq!(failed, waiting);
    }
}
