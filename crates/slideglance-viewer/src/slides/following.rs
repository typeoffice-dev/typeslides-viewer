//! The presentation's part of `following`.

use crate::Viewer;
use slideglance_session::SlidesEvent;

impl Viewer {
    /// Takes what the presentation's own jobs reported: hidden slides and ink this window asked
    /// for, whose builds are its own, and a file to ask the integrity question of again.
    pub(crate) fn slides_answered(&mut self, event: SlidesEvent) {
        match event {
            SlidesEvent::Hidden { result, .. } => {
                self.app.expect_own_build(result.is_ok());
                self.hidden_answered(result);
            }
            SlidesEvent::Ink { result, .. } => {
                self.app.expect_own_build(result.is_ok());
                self.ink_answered(result);
            }
            // The build that follows has the ink gone: this window's own, not a change from
            // outside.
            SlidesEvent::InkUnsaved { reason, .. } => {
                self.app.expect_own_build(true);
                self.ink_unsaved(&reason);
            }
            SlidesEvent::InkSignatureDropped => self.ink_signature_dropped(),
            // The answer to the integrity question was for other bytes: asked again.
            SlidesEvent::Unverified { file, unlocking } => {
                self.app.ask_integrity_of(file, unlocking);
            }
        }
    }
}
