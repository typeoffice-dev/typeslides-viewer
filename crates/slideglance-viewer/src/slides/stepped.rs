//! The presentation's part of `stepped`.

use crate::Viewer;
use crate::stepped::SteppedCore;

impl Viewer {
    /// Wants the slide `index` (kept within the deck) built whole now, ahead of the rest of the
    /// presentation ([`SteppedCore::want_page`]). Answers whether the slide is built whole now.
    pub fn want_slide(&mut self, index: usize) -> bool {
        self.want_page(index)
    }

    /// Whether the slide `index` (kept within the deck) is built whole: always, once the rest of
    /// the presentation is built; before, only the slide shown first and those asked for since.
    #[must_use]
    pub fn slide_is_built(&self, index: usize) -> bool {
        self.page_is_built(index)
    }
}

#[cfg(test)]
mod tests {
    use crate::AppCore;
    use crate::Viewer;
    use crate::stepped::Completing;
    use slideglance_session::SlidesSession;
    use typecore_session::Session;

    /// A slide asked for while the first step of the rest waits for the slide shown first ends
    /// that wait: the rest starts again from its first step, which waits for the slide asked for.
    #[test]
    fn a_slide_asked_for_ends_the_wait_of_the_rest() {
        let dir = std::env::var_os("SLIDEGLANCE_FONTS").expect("SLIDEGLANCE_FONTS names the fonts");
        let fonts = std::sync::Arc::new(
            slideglance_font::AppFonts::checked(slideglance_font::DirectorySource::new(dir))
                .expect("the app fonts read a face"),
        );
        let files = slideglance_doc::read_folder(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../slideglance-canvas/tests/deck"),
        )
        .unwrap();
        let (session, completion) = slideglance_doc::steps::block_on(Session::view_files_preview(
            files,
            slideglance_doc::ENTRY,
            Some(fonts),
            None,
            0,
        ));
        let mut viewer = Viewer::default();
        viewer.open(session);
        viewer.app.completing = Some(Completing {
            completion: completion.expect("a rest"),
            wanted: vec![0],
        });
        viewer.app.completion_waiting_since = Some(5.0);
        let last = viewer.slide_count() - 1;
        assert!(viewer.want_slide(last));
        assert_eq!(viewer.app.completion_waiting_since, None);
        let completing = viewer.app.completing.as_ref().expect("the rest goes on");
        assert!(!completing.completion.has_started());
        assert_eq!(completing.wanted, vec![0, last]);
    }
}
