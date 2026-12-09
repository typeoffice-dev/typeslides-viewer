//! What a deck's words are drawn with ([`DeckFonts`]): the document's font chain
//! ([`FontChain`]) made from the deck, adapted to the options a slide is drawn with.

use std::sync::Arc;

use typecore_canvas::fonts::FontChain;
use typecore_doc::DocumentFaces;
use typecore_font::AppFonts;
use typecore_model::linked::LinkedSource;
use typecore_render::UiLanguage;
use typecore_text::LayoutMemo;
use typeslides_doc::{DeckEmbedded, DocumentFiles, LayoutFailure};
use typeslides_model::deck::Deck;
use typeslides_render::RenderOptions;

/// The faces a build's words are drawn in: the deck's [`FontChain`]. Made again when the build
/// changes, since the deck's embedded faces and the fonts in its folder are part of the chain.
/// A copy shares the chain, so the threads that draw the slides draw them in the faces the
/// screen does.
#[derive(Clone)]
pub struct DeckFonts {
    chain: FontChain,
    /// Whether the deck's ink is left undrawn ([`RenderOptions::hide_ink`]).
    hide_ink: bool,
}

impl DeckFonts {
    /// The chain `deck` was measured with (`typeslides_doc::text_resolver`): its embedded
    /// faces, the fonts under `files`' `fonts/`, then `app`.
    ///
    /// # Errors
    ///
    /// [`LayoutFailure`] when one of the deck's faces does not parse.
    pub fn new(
        deck: &Deck,
        files: &dyn DocumentFiles,
        app: Option<&Arc<AppFonts>>,
    ) -> Result<Self, LayoutFailure> {
        DeckFonts::with_faces(deck, files, app, &mut DocumentFaces::default())
    }

    /// [`DeckFonts::new`] taking the deck's own faces (its embedded fonts and the files under
    /// `fonts/`) from `faces` where their content is unchanged and keeping what it parses
    /// there (`typeslides_doc::text_resolver_with`): a window that makes the chain again for
    /// every build of one deck parses only the fonts whose content changed.
    ///
    /// # Errors
    ///
    /// [`LayoutFailure`] when one of the deck's faces does not parse.
    pub fn with_faces(
        deck: &Deck,
        files: &dyn DocumentFiles,
        app: Option<&Arc<AppFonts>>,
        faces: &mut DocumentFaces,
    ) -> Result<Self, LayoutFailure> {
        let chain = FontChain::with_faces(&DeckEmbedded(deck), files, app, faces)?;
        Ok(DeckFonts {
            chain,
            hide_ink: false,
        })
    }

    /// The deck's font chain.
    #[must_use]
    pub fn chain(&self) -> &FontChain {
        &self.chain
    }

    /// The language the renderer's own text is drawn in.
    #[must_use]
    pub fn ui_language(&self) -> UiLanguage {
        self.chain.ui_language()
    }

    /// Draws the renderer's own text in `language` from the next drawing. What the canvas
    /// keeps was drawn in the language before; the caller drops it
    /// ([`crate::CanvasState::invalidate`]).
    pub fn set_ui_language(&mut self, language: UiLanguage) {
        self.chain.set_ui_language(language);
    }

    /// Draws the deck's linked pictures from `linked`, the source its owner made
    /// (`typecore_session::Session::linked`), from the next drawing; `None` draws every link
    /// as one reaching no file. What the canvas keeps was drawn with the source before; the
    /// caller drops it ([`crate::CanvasState::invalidate`]) when it changed.
    pub fn set_linked(&mut self, linked: Option<Arc<dyn LinkedSource>>) {
        self.chain.set_linked(linked);
    }

    /// Whether the deck's ink is left undrawn.
    #[must_use]
    pub fn hides_ink(&self) -> bool {
        self.hide_ink
    }

    /// Leaves the deck's ink undrawn (`true`) or draws it, from the next drawing. What the
    /// canvas keeps was drawn the way before; the caller drops it
    /// ([`crate::CanvasState::invalidate`]) when it changed.
    pub fn set_hide_ink(&mut self, hide: bool) {
        self.hide_ink = hide;
    }

    /// The options a slide is drawn with ([`FontChain::text`]).
    #[must_use]
    pub fn options(&self) -> RenderOptions<'_> {
        RenderOptions {
            linked: self.chain.linked(),
            hide_ink: self.hide_ink,
            ..RenderOptions::default()
        }
        .with_text(self.chain.text())
    }

    /// The options edit mode draws the slide it edits with ([`FontChain::edit_text`]): what
    /// its drawings measure and lay out is kept from one drawing to the next. Only edit mode
    /// passes them.
    #[must_use]
    pub fn edit_options(&self) -> RenderOptions<'_> {
        RenderOptions {
            linked: self.chain.linked(),
            hide_ink: self.hide_ink,
            ..RenderOptions::default()
        }
        .with_text(self.chain.edit_text())
    }

    /// What edit mode's drawings keep ([`Self::edit_options`]), as they last left it.
    #[must_use]
    pub fn memo(&self) -> &LayoutMemo {
        self.chain.memo()
    }
}
