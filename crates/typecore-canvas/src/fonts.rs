//! What a document's words are drawn with: the resolver chain its layout measured them with
//! and the substitution table, made once for a build and lent to every drawing of its pages.

use std::sync::{Arc, Mutex, PoisonError};

use slideglance_font::{
    AppFonts, CjkPlatform, FontMapping, FontReport, FontResolver, default_font_mapping,
};
use typecore_doc::{ChainError, DeckFaces, EmbeddedSource, text_resolver};
use typecore_model::assets::DeckFiles;
use typecore_model::linked::LinkedSource;
use typecore_render::UiLanguage;
use typecore_render::text::{TextFonts, TextOptions};
use typecore_text::LayoutMemo;

/// The faces a build's words are drawn in. Made again when the build changes, since the
/// document's embedded faces and the fonts in its folder are part of the chain. A copy shares
/// the chain, so the threads that draw the pages draw them in the faces the screen does.
#[derive(Clone)]
pub struct FontChain {
    /// `None` without an app font set: the pages are drawn with no words, as the renderer
    /// reports.
    resolver: Option<Arc<dyn FontResolver + Send + Sync>>,
    mapping: FontMapping,
    /// The language the renderer's own text (a chart's display-unit name) is drawn in.
    ui_language: UiLanguage,
    /// Where the files the document's pictures link are read from; `None` reaches none.
    linked: Option<Arc<dyn LinkedSource>>,
    /// What edit mode's drawings through the chain keep from one drawing to the next
    /// ([`FontChain::edit_text`]): made with the chain and dropped with it, and cleared when
    /// the app set's faces it reads change under it ([`chain_stamp`]). A copy shares it. Held:
    /// the bounds of [`LayoutMemo`].
    memo: Arc<ChainMemo>,
}

/// A [`LayoutMemo`] with the stamp of the faces its answers were measured in.
struct ChainMemo {
    memo: LayoutMemo,
    app: Option<Arc<AppFonts>>,
    /// The [`chain_stamp`] of `app` the memo's answers were measured at.
    seen: Mutex<(u64, u64)>,
}

/// What of the app font set a chain reads can change while the chain stands: the faces that
/// arrived ([`AppFonts::generation`]) and the installed faces read again (the generation of
/// `InstalledFonts::index`). The document's own faces and its folder's are read when the chain
/// is made, so a change of theirs makes a new chain.
fn chain_stamp(app: Option<&Arc<AppFonts>>) -> (u64, u64) {
    app.map_or((0, 0), |app| (app.generation(), installed_generation(app)))
}

#[cfg(not(target_arch = "wasm32"))]
fn installed_generation(app: &AppFonts) -> u64 {
    app.installed().map_or(0, |i| i.index().generation())
}

/// The web build reads no installed faces.
#[cfg(target_arch = "wasm32")]
fn installed_generation(_: &AppFonts) -> u64 {
    0
}

impl ChainMemo {
    fn new(app: Option<&Arc<AppFonts>>) -> Self {
        ChainMemo {
            memo: LayoutMemo::default(),
            app: app.cloned(),
            seen: Mutex::new(chain_stamp(app)),
        }
    }

    /// The memo, cleared first when the faces the chain reads changed since its answers were
    /// measured.
    fn current(&self) -> &LayoutMemo {
        let now = chain_stamp(self.app.as_ref());
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        if *seen != now {
            self.memo.clear();
            *seen = now;
        }
        &self.memo
    }
}

impl FontChain {
    /// The chain the document was measured with ([`text_resolver`]): its own faces (those
    /// `source` embeds and the fonts under `files`' `fonts/`), then `app`.
    ///
    /// # Errors
    ///
    /// [`ChainError`] when one of the document's faces does not parse or `app` reads no face.
    pub fn new(
        source: &dyn EmbeddedSource,
        files: &dyn DeckFiles,
        app: Option<&Arc<AppFonts>>,
    ) -> Result<Self, ChainError> {
        FontChain::with_faces(source, files, app, &mut DeckFaces::default())
    }

    /// [`FontChain::new`] taking the document's own faces from `faces` where their content is
    /// unchanged and keeping what it parses there: a window that makes the chain again for
    /// every build of one document parses only the fonts whose content changed.
    ///
    /// # Errors
    ///
    /// [`ChainError`] when one of the document's faces does not parse or `app` reads no face.
    pub fn with_faces(
        source: &dyn EmbeddedSource,
        files: &dyn DeckFiles,
        app: Option<&Arc<AppFonts>>,
        faces: &mut DeckFaces,
    ) -> Result<Self, ChainError> {
        let report = Arc::new(FontReport::default());
        let resolver = app
            .map(|app| text_resolver(source, files, app, faces, &report).map(Arc::from))
            .transpose()?;
        Ok(FontChain {
            resolver,
            mapping: default_font_mapping(),
            ui_language: UiLanguage::default(),
            linked: None,
            memo: Arc::new(ChainMemo::new(app)),
        })
    }

    /// The language the renderer's own text is drawn in.
    #[must_use]
    pub fn ui_language(&self) -> UiLanguage {
        self.ui_language
    }

    /// Draws the renderer's own text in `language` from the next drawing. What the canvas
    /// keeps was drawn in the language before; the caller drops it.
    pub fn set_ui_language(&mut self, language: UiLanguage) {
        self.ui_language = language;
    }

    /// Draws the document's linked pictures from `linked`, the source its owner made
    /// (`typecore_session::Session::linked`), from the next drawing; `None` draws every link
    /// as one reaching no file. What the canvas keeps was drawn with the source before; the
    /// caller drops it when it changed.
    pub fn set_linked(&mut self, linked: Option<Arc<dyn LinkedSource>>) {
        self.linked = linked;
    }

    /// Where the document's linked pictures are read from; `None` reaches none.
    #[must_use]
    pub fn linked(&self) -> Option<&dyn LinkedSource> {
        self.linked.as_deref()
    }

    /// What a page's text is drawn with. The fallback lists are PowerPoint for Mac's
    /// wherever the canvas runs, as the layout measures them.
    #[must_use]
    pub fn text(&self) -> TextOptions<'_> {
        TextOptions {
            text: self.resolver.as_deref().map(|resolver| TextFonts {
                resolver,
                mapping: &self.mapping,
                platform: CjkPlatform::MacOs,
            }),
            text_memo: None,
            ui_language: self.ui_language,
        }
    }

    /// What edit mode draws the page it edits with: [`Self::text`] keeping, through
    /// [`TextOptions::text_memo`], the runs measured and the lines laid from one drawing to
    /// the next, so a drawing after a typed letter or a composition key lays out and measures
    /// again only the lines it changed. The drawing is the one [`Self::text`] makes. Only
    /// edit mode passes it: a view, a show or an export draws each text once, and its
    /// drawings would push the edited paragraph's lines out of the memo's bound.
    #[must_use]
    pub fn edit_text(&self) -> TextOptions<'_> {
        TextOptions {
            text_memo: self.resolver.as_ref().map(|_| self.memo.current()),
            ..self.text()
        }
    }

    /// What edit mode's drawings keep ([`Self::edit_text`]), as they last left it.
    #[must_use]
    pub fn memo(&self) -> &LayoutMemo {
        &self.memo.memo
    }
}
