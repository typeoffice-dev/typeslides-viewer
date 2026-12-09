//! What the presentation's panels read of a build ([`SlidesShown`], the presentation's part of
//! [`typecore_panels::shown::Shown`]): the deck, shared with the snapshot; the deck's faces
//! ([`DeckFonts`]), made for every build through the faces kept by content ([`DocumentFaces`]), so
//! only a font whose content changed is parsed again; and the section runs ([`SlideRun`]), made
//! again only when the slide key index changed or the deck's sections differ from the build
//! before. Whether the deck's ink is drawn ([`SlidesShownOf::set_hide_ink`]) is kept across
//! builds and given to every build's faces.
//!
//! Bound: one build's deck, faces and runs, replaced by the next build's; the faces of the deck's
//! own fonts as [`DocumentFaces`] bounds them.

use std::any::Any;
use std::sync::{Arc, LazyLock};

use typecore_doc::DocumentFaces;
use typecore_l10n::Message;
use typecore_panels::shown::{Shown, ShownPart};
use typecore_render::UiLanguage;
use typecore_session::{ForeignProduct, Snapshot};
use typeslides_canvas::DeckFonts;
use typeslides_doc::LayoutFailure;
use typeslides_doc::SlideKeys;
use typeslides_model::deck::Deck;
use typeslides_session::PackageNames;
use typeslides_session::SlidesSnapshotOf;

use crate::build_errors::SlidePlaces;
use crate::sections::{SlideRun, slide_runs};

/// The last build that succeeded: its deck, shared with the snapshot.
pub struct ShownBuilt {
    pub deck: Arc<Deck>,
}

/// What the presentation's panels read of a build.
pub struct SlidesShown {
    built: Option<ShownBuilt>,
    /// The faces the deck's words are drawn in; `None` while no build succeeded.
    fonts: Option<Result<DeckFonts, LayoutFailure>>,
    /// The deck's own faces by content, which every build's [`DeckFonts`] takes from.
    faces: DocumentFaces,
    /// The language the renderer draws its own text in.
    ui_language: UiLanguage,
    /// The section runs of the deck shown, and the slide key index they were made at.
    runs: Arc<[SlideRun]>,
    runs_keys: Option<Arc<SlideKeys>>,
    /// How many times the section runs were made, the first included.
    runs_made: u64,
    /// Whether the deck's ink is left undrawn, which every build's [`DeckFonts`] takes.
    hide_ink: bool,
}

impl ShownPart for SlidesShown {
    fn adopt(&mut self, snapshot: &Snapshot<Message>) {
        let before = self.built.take();
        self.built = snapshot.deck().cloned().map(|deck| ShownBuilt { deck });
        let language = self.ui_language;
        let hide_ink = self.hide_ink;
        let (files, app, linked) = (
            &snapshot.font_files,
            snapshot.fonts.as_ref(),
            snapshot.linked.clone(),
        );
        let faces = &mut self.faces;
        self.fonts = self.built.as_ref().map(|built| {
            DeckFonts::with_faces(&built.deck, &**files, app, faces).map(|mut fonts| {
                fonts.set_ui_language(language);
                fonts.set_linked(linked);
                fonts.set_hide_ink(hide_ink);
                fonts
            })
        });
        let Some(built) = &self.built else {
            return;
        };
        let keys = snapshot.slide_keys();
        let same_keys = self
            .runs_keys
            .as_ref()
            .is_some_and(|k| Arc::ptr_eq(k, keys));
        let same_sections = before.as_ref().is_some_and(|b| {
            Arc::ptr_eq(&b.deck, &built.deck) || b.deck.sections == built.deck.sections
        });
        if !(same_keys && same_sections) {
            self.runs = Arc::from(slide_runs(&built.deck));
            self.runs_keys = Some(Arc::clone(keys));
            self.runs_made += 1;
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// The section runs of a window that shows another product's document: none.
static NO_RUNS: LazyLock<Arc<[SlideRun]>> = LazyLock::new(|| Arc::from([]));

/// What the presentation's panels read of a [`Shown`].
pub trait SlidesShownOf {
    /// What `snapshot` holds, the first of a presentation opened, its renderer text drawn in
    /// `ui_language`.
    fn new(snapshot: Snapshot<Message>, ui_language: UiLanguage) -> Self;

    /// The last build that succeeded.
    fn built(&self) -> Option<&ShownBuilt>;

    /// The faces the deck's words are drawn in: `None` while no build succeeded, an error when
    /// one of the deck's faces does not parse.
    fn deck_fonts(&self) -> Option<&Result<DeckFonts, LayoutFailure>>;

    /// Draws the renderer's own text (a chart's display-unit name) in `language` from the next
    /// drawing; whether it changed, in which case the caller drops what the canvas drew.
    fn set_ui_language(&mut self, language: UiLanguage) -> bool;

    /// The deck's slides by section, in slide order.
    fn runs(&self) -> &Arc<[SlideRun]>;

    /// How many times the section runs were made since the presentation opened.
    fn runs_made(&self) -> u64;

    /// What names the slides of the PPTX package shown; `None` for a deck folder. Refused when
    /// the session is another product's.
    fn package(&self) -> Result<Option<&PackageNames>, ForeignProduct>;

    /// The slide key index of the build shown.
    fn slide_keys(&self) -> &Arc<SlideKeys>;

    /// Whether the deck's ink is left undrawn.
    fn hides_ink(&self) -> bool;

    /// Leaves the deck's ink undrawn (`true`) or draws it, from the next drawing and in every
    /// build after; whether it changed, in which case the caller drops what the canvas drew.
    fn set_hide_ink(&mut self, hide: bool) -> bool;
}

impl SlidesShownOf for Shown {
    fn new(snapshot: Snapshot<Message>, ui_language: UiLanguage) -> Self {
        let part = SlidesShown {
            built: None,
            fonts: None,
            faces: DocumentFaces::default(),
            ui_language,
            runs: Arc::from([]),
            runs_keys: None,
            runs_made: 0,
            hide_ink: false,
        };
        Shown::with_part(snapshot, Box::new(part), &SlidePlaces)
    }

    fn built(&self) -> Option<&ShownBuilt> {
        self.part::<SlidesShown>()?.built.as_ref()
    }

    fn deck_fonts(&self) -> Option<&Result<DeckFonts, LayoutFailure>> {
        self.part::<SlidesShown>()?.fonts.as_ref()
    }

    fn set_ui_language(&mut self, language: UiLanguage) -> bool {
        let Some(part) = self.part_mut::<SlidesShown>() else {
            return false;
        };
        part.ui_language = language;
        match &mut part.fonts {
            Some(Ok(fonts)) if fonts.ui_language() != language => {
                fonts.set_ui_language(language);
                true
            }
            _ => false,
        }
    }

    fn runs(&self) -> &Arc<[SlideRun]> {
        self.part::<SlidesShown>().map_or(&NO_RUNS, |p| &p.runs)
    }

    fn runs_made(&self) -> u64 {
        self.part::<SlidesShown>().map_or(0, |p| p.runs_made)
    }

    fn package(&self) -> Result<Option<&PackageNames>, ForeignProduct> {
        Ok(self.snapshot().slides()?.and_then(|s| s.package.as_deref()))
    }

    fn slide_keys(&self) -> &Arc<SlideKeys> {
        self.snapshot().slide_keys()
    }

    fn hides_ink(&self) -> bool {
        self.part::<SlidesShown>().is_some_and(|p| p.hide_ink)
    }

    fn set_hide_ink(&mut self, hide: bool) -> bool {
        let Some(part) = self.part_mut::<SlidesShown>() else {
            return false;
        };
        if part.hide_ink == hide {
            return false;
        }
        part.hide_ink = hide;
        if let Some(Ok(fonts)) = &mut part.fonts {
            fonts.set_hide_ink(hide);
        }
        true
    }
}
