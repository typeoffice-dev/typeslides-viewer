//! The build a window shows (viewer.md 「공용 패널」 패널이 받는 값): a snapshot of the
//! presentation's last build ([`typecore_session::Snapshot`]) and what the panels read of that
//! build, made once when the snapshot arrives. The panels read the presentation from it alone,
//! whether the session that built it is the app's own or lives on a thread of its own, so a build
//! running elsewhere never holds up a frame.
//!
//! What one build makes here, and what it reuses:
//!
//! - the deck, its sites and font files are the snapshot's, shared;
//! - the errors of a build that failed, one row per diagnostic;
//! - the deck's faces ([`DeckFonts`]), made for every build through the faces kept by content
//!   ([`DeckFaces`]), so only a font whose content changed is parsed again;
//! - the section runs ([`SlideRun`]), made again only when the slide key index changed or the
//!   deck's sections differ from the build before;
//! - a generation number, one more for every snapshot, which the panels note as they draw.
//!
//! Bound: one snapshot and what was made of its build, replaced by the next build's; the faces of
//! the deck's own fonts as [`DeckFaces`] bounds them.

use std::sync::Arc;

use slideglance_canvas::DeckFonts;
use slideglance_doc::SlideKeys;
use slideglance_doc::{LayoutFailure, VariantSelection};
use slideglance_font::AppFonts;
use slideglance_model::deck::Deck;
use slideglance_session::PackageNames;
use slideglance_session::SlidesSnapshotOf;
use typecore_doc::{DeckFaces, FolderFace, UnreadFace};
use typecore_l10n::Message;
use typecore_model::linked::LinkedSource;
use typecore_registry::part::PartChanges;
use typecore_registry::sites::Sites;
use typecore_registry::variants::VariantChoices;
use typecore_render::UiLanguage;
use typecore_session::FontFiles;
use typecore_session::{BuildState, Holder, SourceState};
use typecore_session::{ForeignProduct, Snapshot};

use typecore_panels::build_errors::BuildError;

use crate::build_errors::build_errors;
use crate::sections::{SlideRun, slide_runs};

/// What a window shows of a presentation's build.
pub struct Shown {
    snapshot: Snapshot<Message>,
    built: Option<ShownBuilt>,
    /// The errors the slide area lists while the files do not build.
    errors: Vec<BuildError>,
    /// The faces the deck's words are drawn in; `None` while no build succeeded.
    fonts: Option<Result<DeckFonts, LayoutFailure>>,
    /// The deck's own faces by content, which every build's [`DeckFonts`] takes from.
    faces: DeckFaces,
    /// The language the renderer draws its own text in.
    ui_language: UiLanguage,
    /// The section runs of the deck shown, and the slide key index they were made at.
    runs: Arc<[SlideRun]>,
    runs_keys: Option<Arc<SlideKeys>>,
    /// How many snapshots this window took since the presentation opened, the first being 0.
    generation: u64,
    /// How many times the section runs were made, the first included.
    runs_made: u64,
}

/// The last build that succeeded: its deck, shared with the snapshot.
pub struct ShownBuilt {
    pub deck: Arc<Deck>,
}

impl Shown {
    /// What `snapshot` holds, the first of a presentation opened, its renderer text drawn in
    /// `ui_language`.
    #[must_use]
    pub fn new(snapshot: Snapshot<Message>, ui_language: UiLanguage) -> Self {
        let mut shown = Shown {
            built: None,
            errors: Vec::new(),
            fonts: None,
            faces: DeckFaces::default(),
            ui_language,
            runs: Arc::from([]),
            runs_keys: None,
            generation: 0,
            runs_made: 0,
            snapshot,
        };
        shown.adopt();
        shown
    }

    /// Takes `snapshot`, the presentation's next build: its deck and errors, its faces made
    /// through the faces kept, the section runs made again only when they may have changed, and
    /// the generation one more.
    pub fn update(&mut self, snapshot: Snapshot<Message>) {
        self.snapshot = snapshot;
        self.generation += 1;
        self.adopt();
    }

    /// Reads what the panels need of the snapshot just taken.
    fn adopt(&mut self) {
        let before = self.built.take();
        self.built = self
            .snapshot
            .deck()
            .cloned()
            .map(|deck| ShownBuilt { deck });
        self.errors = build_errors(&self.snapshot.placed);
        let language = self.ui_language;
        let (files, app, linked) = (
            &self.snapshot.font_files,
            self.snapshot.fonts.as_ref(),
            self.snapshot.linked.clone(),
        );
        let faces = &mut self.faces;
        self.fonts = self.built.as_ref().map(|built| {
            DeckFonts::with_faces(&built.deck, &**files, app, faces).map(|mut fonts| {
                fonts.set_ui_language(language);
                fonts.set_linked(linked);
                fonts
            })
        });
        let Some(built) = &self.built else {
            return;
        };
        let keys = self.snapshot.slide_keys();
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

    /// The last build that succeeded.
    #[must_use]
    pub fn built(&self) -> Option<&ShownBuilt> {
        self.built.as_ref()
    }

    /// The faces the deck's words are drawn in: `None` while no build succeeded, an error when
    /// one of the deck's faces does not parse.
    #[must_use]
    pub fn deck_fonts(&self) -> Option<&Result<DeckFonts, LayoutFailure>> {
        self.fonts.as_ref()
    }

    /// Draws the renderer's own text (a chart's display-unit name) in `language` from the next
    /// drawing; whether it changed, in which case the caller drops what the canvas drew
    /// ([`slideglance_canvas::CanvasState::invalidate`]).
    pub fn set_ui_language(&mut self, language: UiLanguage) -> bool {
        self.ui_language = language;
        match &mut self.fonts {
            Some(Ok(fonts)) if fonts.ui_language() != language => {
                fonts.set_ui_language(language);
                true
            }
            _ => false,
        }
    }

    /// The deck's slides by section, in slide order.
    #[must_use]
    pub fn runs(&self) -> &Arc<[SlideRun]> {
        &self.runs
    }

    /// How many snapshots the window took since the presentation opened, the first being 0.
    #[must_use]
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// How many times the section runs were made since the presentation opened.
    #[must_use]
    pub fn runs_made(&self) -> u64 {
        self.runs_made
    }

    /// Where the elements of the last build were written, to name one
    /// (`slideglance_doc::locate`).
    #[must_use]
    pub fn sites(&self) -> Option<&Arc<Sites>> {
        self.snapshot.sites.as_ref()
    }

    /// What names the slides of the PPTX package shown; `None` for a deck folder. Refused when
    /// the session is another product's.
    pub fn package(&self) -> Result<Option<&PackageNames>, ForeignProduct> {
        Ok(self.snapshot.slides()?.and_then(|s| s.package.as_deref()))
    }

    /// The presentation's document variants; none for one without them.
    #[must_use]
    pub fn variants(&self) -> &VariantChoices {
        &self.snapshot.variants
    }

    /// The document variant the presentation was built in.
    #[must_use]
    pub fn variant(&self) -> &VariantSelection {
        &self.snapshot.variant
    }

    /// The presentation's own font files as its last build read them.
    #[must_use]
    pub fn font_files(&self) -> &Arc<FontFiles> {
        &self.snapshot.font_files
    }

    /// Where the presentation's linked pictures are read from.
    #[must_use]
    pub fn linked(&self) -> Option<&Arc<dyn LinkedSource>> {
        self.snapshot.linked.as_ref()
    }

    /// The app font set the presentation is measured in.
    #[must_use]
    pub fn fonts(&self) -> Option<&Arc<AppFonts>> {
        self.snapshot.fonts.as_ref()
    }

    /// The font files of the deck folder's `fonts/` the last build that succeeded was measured
    /// with.
    #[must_use]
    pub fn folder_faces(&self) -> &[FolderFace] {
        &self.snapshot.folder_faces
    }

    /// The fonts the deck shown supplies that gave nothing to measure with, and why.
    #[must_use]
    pub fn unread_faces(&self) -> &[UnreadFace] {
        &self.snapshot.unread_faces
    }

    /// Why the files do not build; `None` when the deck shown is theirs.
    #[must_use]
    pub fn problem(&self) -> Option<&Message> {
        self.snapshot.problem.as_ref()
    }

    /// The errors of the files that do not build, as the slide area lists them.
    #[must_use]
    pub fn errors(&self) -> &[BuildError] {
        &self.errors
    }

    /// Where the builds stand.
    #[must_use]
    pub fn build(&self) -> BuildState {
        self.snapshot.build
    }

    /// The program holding the presentation folder's write lock.
    #[must_use]
    pub fn writer(&self) -> Option<&Holder> {
        self.snapshot.writer.as_ref()
    }

    /// Where the presentation is read from.
    #[must_use]
    pub fn source(&self) -> SourceState {
        self.snapshot.source
    }

    /// The slide key index of the build shown.
    #[must_use]
    pub fn slide_keys(&self) -> &Arc<SlideKeys> {
        self.snapshot.slide_keys()
    }

    /// The slides whose drawing changed since the snapshot before, taken.
    pub fn take_drawn_changes(&mut self) -> PartChanges {
        std::mem::take(&mut self.snapshot.drawn_changes)
    }
}
