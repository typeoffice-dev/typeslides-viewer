//! What a deck's words are drawn with: the resolver chain its layout measured them with and
//! the substitution table, made once for a build and lent to every drawing of its slides.

use std::sync::Arc;

use slideglance_doc::{DeckFiles, LayoutFailure, text_resolver};
use slideglance_font::{AppFonts, CjkPlatform, FontMapping, FontResolver, default_font_mapping};
use slideglance_model::deck::Deck;
use slideglance_model::linked::LinkedSource;
use slideglance_render::{RenderOptions, TextFonts, UiLanguage};

/// The faces a build's words are drawn in. Made again when the build changes, since the
/// deck's embedded faces and the fonts in its folder are part of the chain. A copy shares
/// the chain, so the threads that draw the slides draw them in the faces the screen does.
#[derive(Clone)]
pub struct DeckFonts {
    /// `None` without an app font set: the slides are drawn with no words, as the
    /// renderer reports.
    resolver: Option<Arc<dyn FontResolver + Send + Sync>>,
    mapping: FontMapping,
    /// The language the renderer's own text (a chart's display-unit name) is drawn in.
    ui_language: UiLanguage,
    /// Where the files the deck's pictures link are read from; `None` reaches none.
    linked: Option<Arc<dyn LinkedSource>>,
}

impl DeckFonts {
    /// The chain `deck` was measured with (`slideglance_doc::text_resolver`): its embedded
    /// faces, the fonts under `files`' `fonts/`, then `app`.
    ///
    /// # Errors
    ///
    /// [`LayoutFailure`] when one of the deck's faces does not parse.
    pub fn new(
        deck: &Deck,
        files: &dyn DeckFiles,
        app: Option<&Arc<AppFonts>>,
    ) -> Result<Self, LayoutFailure> {
        let resolver = app
            .map(|app| text_resolver(deck, files, app).map(Arc::from))
            .transpose()?;
        Ok(DeckFonts {
            resolver,
            mapping: default_font_mapping(),
            ui_language: UiLanguage::default(),
            linked: None,
        })
    }

    /// The language the renderer's own text is drawn in.
    #[must_use]
    pub fn ui_language(&self) -> UiLanguage {
        self.ui_language
    }

    /// Draws the renderer's own text in `language` from the next drawing. What the canvas
    /// keeps was drawn in the language before; the caller drops it
    /// ([`crate::CanvasState::invalidate`]).
    pub fn set_ui_language(&mut self, language: UiLanguage) {
        self.ui_language = language;
    }

    /// Draws the deck's linked pictures from `linked`, the source its owner made
    /// (`slideglance_session::Session::linked`), from the next drawing; `None` draws every link
    /// as one reaching no file. What the canvas keeps was drawn with the source before; the
    /// caller drops it ([`crate::CanvasState::invalidate`]) when it changed.
    pub fn set_linked(&mut self, linked: Option<Arc<dyn LinkedSource>>) {
        self.linked = linked;
    }

    /// The options a slide is drawn with. The fallback lists are PowerPoint for Mac's
    /// wherever the canvas runs, as the layout measures them.
    #[must_use]
    pub fn options(&self) -> RenderOptions<'_> {
        RenderOptions {
            text: self.resolver.as_deref().map(|resolver| TextFonts {
                resolver,
                mapping: &self.mapping,
                platform: CjkPlatform::MacOs,
            }),
            ui_language: self.ui_language,
            linked: self.linked.as_deref(),
            ..RenderOptions::default()
        }
    }
}
