//! The viewer: `slideglance-canvas` in view mode, wrapped in the viewer's UI. It opens a deck
//! through `slideglance-session` and never edits it.
//!
//! Views, as PowerPoint names them ([`View`]): normal (slide list, navigation, zoom, find),
//! slide sorter (every slide as a picture in a grid), reading view (the slides one by one in
//! the window), slide show (the slides one by one on the whole screen) and presenter view
//! (the slide shown, the next one, the notes and the time the show has run). A show skips
//! the slides the deck hides. The whole deck exports to PDF through `slideglance-pdf`
//! ([`Viewer::export_pdf`]).
//!
//! Every view draws its slides through the one canvas state, so they share one bound
//! ([`slideglance_canvas::SlideCache`]) and one invalidation. A deck opened from a folder is
//! watched: [`Viewer::logic`] drains the session's watch every [`DRAIN_INTERVAL`], the cadence
//! the watch's bound is sized for, and asks for a frame at that cadence so a change made by
//! the writer is shown while nothing else moves. The slides a build redrew are dropped from
//! the canvas and drawn again from the new build, in whichever view shows them.

mod normal;
mod pdf;
mod show;
mod sorter;

use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

use egui::{Ui, ViewportCommand};
use slideglance_canvas::{CanvasState, DeckFonts, Zoom};
use slideglance_draw::Rect;
use slideglance_font::{AppFontError, AppFonts};
use slideglance_model::deck::Deck;
#[cfg(not(target_arch = "wasm32"))]
use slideglance_session::DRAIN_INTERVAL;
use slideglance_session::Session;

pub use pdf::PdfExportError;
pub use show::clock;
pub use sorter::SORTER_WIDTH;

/// The app font set a deck is laid out and drawn in, or why there is none. A layout refuses a
/// set that reads none of the faces every resolver chain ends in
/// ([`AppFonts::reads_a_face`]), so such a set is answered with its first unread file and the
/// deck is opened without one: its slides are drawn with no words and the reason is shown.
///
/// # Errors
///
/// The message to show when the set's lock does not read or the set reads no face.
pub fn readable_fonts(set: Result<AppFonts, AppFontError>) -> Result<Arc<AppFonts>, String> {
    let set = set.map_err(|e| format!("The app font set: {e}"))?;
    if !set.reads_a_face() {
        let first = set.failures().into_iter().next().unwrap_or_default();
        return Err(format!("The app font set reads no face: {first}"));
    }
    Ok(Arc::new(set))
}

/// How wide the slide list draws a slide, in screen points.
pub const THUMBNAIL_WIDTH: f32 = 160.0;

/// The zooms the viewer offers: as large as the window holds, or this many screen points a
/// slide px.
pub const ZOOMS: [(&str, Zoom); 5] = [
    ("Fit", Zoom::Fit),
    ("50%", Zoom::Scale(0.5)),
    ("100%", Zoom::Scale(1.0)),
    ("150%", Zoom::Scale(1.5)),
    ("200%", Zoom::Scale(2.0)),
];

/// How the viewer shows the deck.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// The slide shown, with the slide list beside it.
    Normal,
    /// Every slide as a picture in a grid.
    Sorter,
    /// The slides one by one, fitted to the window, with a bar to step through them.
    Reading,
    /// The slides one by one on the whole screen.
    Show,
    /// The slide shown, the next one, its notes and the time the show has run.
    Presenter,
}

impl View {
    /// Whether the view steps through the slides as a show does.
    #[must_use]
    pub fn is_show(self) -> bool {
        matches!(self, View::Reading | View::Show | View::Presenter)
    }
}

/// One place the words searched for were found.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    /// The slide, from 0.
    pub slide: usize,
    /// The boxes the found words cover on the slide, in slide px.
    pub boxes: Vec<Rect>,
    /// The found words with a little of what stands around them.
    pub excerpt: String,
}

/// The viewer's state: the session it shows, the view and the slide shown, the canvas, the
/// find and a show in progress.
///
/// Bound: the canvas's ([`slideglance_canvas::SlideCache`]), the session's, the hits of one
/// search (released when the deck changes or another search runs) and one PDF export until
/// the app takes it ([`Viewer::take_pdf`]).
pub struct Viewer {
    session: Option<Session>,
    fonts: Option<Result<DeckFonts, String>>,
    canvas: CanvasState,
    view: View,
    slide: usize,
    query: String,
    hits: Vec<Hit>,
    hit: Option<usize>,
    show: Option<show::Show>,
    /// The sorter's columns in its last frame, which its up and down keys step by.
    sorter_columns: usize,
    pdf: Option<Result<slideglance_pdf::PdfOutput, PdfExportError>>,
    /// Why the deck could not be opened, watched or drawn.
    message: Option<String>,
    /// What the app reports of something done: where an export went.
    notice: Option<String>,
    /// Whether the viewer asked for the whole screen.
    fullscreen: bool,
    #[cfg(not(target_arch = "wasm32"))]
    drained: Option<Instant>,
}

impl Default for Viewer {
    fn default() -> Self {
        Viewer {
            session: None,
            fonts: None,
            canvas: CanvasState::default(),
            view: View::Normal,
            slide: 0,
            query: String::new(),
            hits: Vec::new(),
            hit: None,
            show: None,
            sorter_columns: 1,
            pdf: None,
            message: None,
            notice: None,
            fullscreen: false,
            #[cfg(not(target_arch = "wasm32"))]
            drained: None,
        }
    }
}

impl Viewer {
    /// A viewer showing `session` from its first slide.
    #[must_use]
    pub fn new(session: Session) -> Self {
        let mut viewer = Viewer::default();
        viewer.open(session);
        viewer
    }

    /// Shows `session` from its first slide in the normal view, in place of what was shown.
    pub fn open(&mut self, session: Session) {
        self.session = Some(session);
        self.slide = 0;
        self.view = View::Normal;
        self.show = None;
        self.hits.clear();
        self.hit = None;
        self.message = None;
        self.notice = None;
        self.canvas = CanvasState::default();
        self.rebuilt();
    }

    /// Builds the deck again after faces the app font set was waiting for arrived
    /// ([`Session::faces_arrived`]), keeping the slide and the view shown.
    pub fn faces_arrived(&mut self) {
        if let Some(session) = &mut self.session {
            session.faces_arrived();
        }
        self.rebuilt();
    }

    /// Shows why a deck could not be opened.
    pub fn fail(&mut self, message: impl Into<String>) {
        self.message = Some(message.into());
    }

    /// Shows what was done, in the status line, until the next notice.
    pub fn notify(&mut self, notice: impl Into<String>) {
        self.notice = Some(notice.into());
    }

    /// The session shown.
    #[must_use]
    pub fn session(&self) -> Option<&Session> {
        self.session.as_ref()
    }

    /// The view.
    #[must_use]
    pub fn view(&self) -> View {
        self.view
    }

    /// The slide shown, from 0. In a show, the slide the show stands on, or the last one it
    /// showed while it shows its end.
    #[must_use]
    pub fn slide(&self) -> usize {
        self.slide
    }

    /// The canvas's state.
    #[must_use]
    pub fn canvas(&self) -> &CanvasState {
        &self.canvas
    }

    /// The hits of the last search and the one shown.
    #[must_use]
    pub fn hits(&self) -> (&[Hit], Option<usize>) {
        (&self.hits, self.hit)
    }

    /// Why the deck could not be opened, watched or drawn.
    #[must_use]
    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    fn deck(&self) -> Option<&Deck> {
        self.session.as_ref()?.built().map(|b| &b.deck)
    }

    fn slide_count(&self) -> usize {
        self.deck().map_or(0, |d| d.slides.len())
    }

    /// Shows the slide `index`, kept within the deck.
    pub fn go_to(&mut self, index: usize) {
        self.slide = index.min(self.slide_count().saturating_sub(1));
        self.mark_hits();
    }

    /// Takes what the writer changed: drains the watch when [`DRAIN_INTERVAL`] has passed
    /// since the last drain, and asks `ctx` for a frame when the next one is due.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn logic(&mut self, ctx: &egui::Context) {
        self.logic_at(ctx, Instant::now());
    }

    /// [`Viewer::logic`] at the time `now`.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn logic_at(&mut self, ctx: &egui::Context, now: Instant) {
        let Some(session) = &mut self.session else {
            return;
        };
        if session.watch_pending().is_none() {
            return;
        }
        let due = self
            .drained
            .is_none_or(|at| now.duration_since(at) >= DRAIN_INTERVAL);
        if due {
            self.drained = Some(now);
            match session.poll() {
                Ok(true) => self.rebuilt(),
                Ok(false) => {}
                Err(e) => self.message = Some(e.to_string()),
            }
        }
        ctx.request_repaint_after(DRAIN_INTERVAL);
    }

    /// A deck in memory changes only when another is opened.
    #[cfg(target_arch = "wasm32")]
    pub fn logic(&mut self, _ctx: &egui::Context) {}

    /// After a build: drops the slides it redrew from the canvas, makes the deck's faces
    /// again, drops the hits, which may stand elsewhere now, and keeps a show on a slide the
    /// deck still has.
    fn rebuilt(&mut self) {
        let Some(session) = &mut self.session else {
            return;
        };
        let changes = session.take_drawn_changes();
        session.take_changes();
        if !changes.is_empty() {
            self.canvas.invalidate(changes.all, &changes.slides);
        }
        self.fonts = session.built().map(|built| {
            DeckFonts::new(&built.deck, session.files(), session.fonts()).map_err(|e| e.to_string())
        });
        if !self.hits.is_empty() {
            self.hits.clear();
            self.hit = None;
        }
        self.go_to(self.slide);
        self.keep_show_within();
    }

    /// Draws the viewer in `ui`, in its view. The window takes the whole screen while a
    /// slide show runs and gives it back when the show ends, however it ended.
    pub fn show(&mut self, ui: &mut Ui) {
        match self.view {
            View::Normal => self.normal(ui),
            View::Sorter => self.sorter(ui),
            View::Reading | View::Show | View::Presenter => self.show_view(ui),
        }
        let full = self.view == View::Show;
        if full != self.fullscreen {
            self.fullscreen = full;
            ui.send_viewport_cmd(ViewportCommand::Fullscreen(full));
        }
    }

    /// What the status line says: why the deck is not shown or not drawn, else what was
    /// done last.
    fn status(&self) -> Option<String> {
        if let Some(m) = &self.message {
            return Some(m.clone());
        }
        if let Some(session) = &self.session {
            if let Some(problem) = session.problem() {
                return Some(format!("The deck does not build: {problem}"));
            }
            if let Some(Err(e)) = &self.fonts {
                return Some(format!("The deck's faces: {e}"));
            }
        }
        self.notice.clone()
    }
}

/// Whether the slide at `index` of `deck` takes part in a show: every slide but those the
/// deck hides (`p:sld` `show="0"`).
fn shown_in_show(deck: &Deck, index: usize) -> bool {
    deck.slides
        .get(index)
        .is_some_and(|s| s.slide.show != Some(false))
}
