//! What a deck's words are drawn with: the resolver chain its layout measured them with and
//! the substitution table, made once for a build and lent to every drawing of its slides.

use std::sync::{Arc, Mutex, PoisonError};

use slideglance_doc::{DeckFiles, LayoutFailure, text_resolver_with};
use slideglance_font::{AppFonts, CjkPlatform, FontMapping, FontResolver, default_font_mapping};
use slideglance_model::deck::Deck;
use slideglance_render::{RenderOptions, TextFonts};
use typecore_doc::DeckFaces;
use typecore_model::linked::LinkedSource;
use typecore_render::UiLanguage;
use typecore_text::LayoutMemo;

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
    /// What edit mode's drawings through the chain keep from one drawing to the next
    /// ([`DeckFonts::edit_options`]): made with the chain and dropped with it, and cleared when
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
/// `InstalledFonts::index`). The deck's own faces and its folder's are read when the chain is
/// made, so a change of theirs makes a new chain.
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
        DeckFonts::with_faces(deck, files, app, &mut DeckFaces::default())
    }

    /// [`DeckFonts::new`] taking the deck's own faces (its embedded fonts and the files under
    /// `fonts/`) from `faces` where their content is unchanged and keeping what it parses
    /// there (`slideglance_doc::text_resolver_with`): a window that makes the chain again for
    /// every build of one deck parses only the fonts whose content changed.
    ///
    /// # Errors
    ///
    /// [`LayoutFailure`] when one of the deck's faces does not parse.
    pub fn with_faces(
        deck: &Deck,
        files: &dyn DeckFiles,
        app: Option<&Arc<AppFonts>>,
        faces: &mut DeckFaces,
    ) -> Result<Self, LayoutFailure> {
        let resolver = app
            .map(|app| text_resolver_with(deck, files, app, faces).map(Arc::from))
            .transpose()?;
        Ok(DeckFonts {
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

    /// The options edit mode draws the slide it edits with: [`Self::options`] keeping, through
    /// [`RenderOptions::text_memo`], the runs measured and the lines laid from one drawing to
    /// the next, so a drawing after a typed letter or a composition key lays out and measures
    /// again only the lines it changed. The drawing is the one [`Self::options`] makes. Only
    /// edit mode passes them: a view, a show or an export draws each text once, and its
    /// drawings would push the edited paragraph's lines out of the memo's bound.
    #[must_use]
    pub fn edit_options(&self) -> RenderOptions<'_> {
        RenderOptions {
            text_memo: self.resolver.as_ref().map(|_| self.memo.current()),
            ..self.options()
        }
    }

    /// What edit mode's drawings keep ([`Self::edit_options`]), as they last left it.
    #[must_use]
    pub fn memo(&self) -> &LayoutMemo {
        &self.memo.memo
    }
}
