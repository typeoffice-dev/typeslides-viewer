//! The viewer: `slideglance-canvas` in view mode, wrapped in the viewer's UI (slide list,
//! navigation, zoom, find). It opens a deck through `slideglance-session` and never edits it.
//!
//! A deck opened from a folder is watched: [`Viewer::logic`] drains the session's watch every
//! [`DRAIN_INTERVAL`], the cadence the watch's bound is sized for, and asks for a frame at
//! that cadence so a change made by the writer is shown while nothing else moves. The slides a
//! build redrew are dropped from the canvas and drawn again from the new build.

use std::fmt::Write as _;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

use egui::{CentralPanel, Key, Panel, RichText, ScrollArea, Sense, TextEdit, Ui, vec2};
use slideglance_canvas::{Canvas, CanvasState, DeckFonts, Zoom};
use slideglance_draw::Rect;
#[cfg(not(target_arch = "wasm32"))]
use slideglance_session::DRAIN_INTERVAL;
use slideglance_session::Session;

/// How wide the slide list draws a slide, in screen points.
pub const THUMBNAIL_WIDTH: f32 = 160.0;

/// The zooms the viewer offers: as large as the window holds, or this many screen points a
/// slide px.
pub const ZOOMS: [(&str, Option<f32>); 5] = [
    ("Fit", None),
    ("50%", Some(0.5)),
    ("100%", Some(1.0)),
    ("150%", Some(1.5)),
    ("200%", Some(2.0)),
];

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

/// The viewer's state: the session it shows, the slide shown, the canvas and the find.
///
/// Bound: the canvas's ([`slideglance_canvas::SlideCache`]), the session's, and the hits of
/// one search (released when the deck changes or another search runs).
#[derive(Default)]
pub struct Viewer {
    session: Option<Session>,
    fonts: Option<Result<DeckFonts, String>>,
    canvas: CanvasState,
    slide: usize,
    query: String,
    hits: Vec<Hit>,
    hit: Option<usize>,
    /// Why the deck could not be opened, watched or drawn.
    message: Option<String>,
    #[cfg(not(target_arch = "wasm32"))]
    drained: Option<Instant>,
}

impl Viewer {
    /// A viewer showing `session` from its first slide.
    #[must_use]
    pub fn new(session: Session) -> Self {
        let mut viewer = Viewer::default();
        viewer.open(session);
        viewer
    }

    /// Shows `session` from its first slide, in place of what was shown.
    pub fn open(&mut self, session: Session) {
        self.session = Some(session);
        self.slide = 0;
        self.hits.clear();
        self.hit = None;
        self.message = None;
        self.canvas = CanvasState::default();
        self.rebuilt();
    }

    /// Shows why a deck could not be opened.
    pub fn fail(&mut self, message: impl Into<String>) {
        self.message = Some(message.into());
    }

    /// The session shown.
    #[must_use]
    pub fn session(&self) -> Option<&Session> {
        self.session.as_ref()
    }

    /// The slide shown, from 0.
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

    fn slide_count(&self) -> usize {
        self.session
            .as_ref()
            .and_then(Session::built)
            .map_or(0, |b| b.deck.slides.len())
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
    /// again and drops the hits, which may stand elsewhere now.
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
    }

    /// Finds `query` on every slide and shows the first hit at or after the slide shown.
    pub fn search(&mut self, query: &str) {
        self.query = query.to_string();
        self.hits.clear();
        self.hit = None;
        let (Some(session), Some(Ok(fonts))) = (&self.session, &self.fonts) else {
            return;
        };
        let Some(built) = session.built() else {
            return;
        };
        if query.is_empty() {
            self.mark_hits();
            return;
        }
        let options = fonts.options();
        for slide in 0..built.deck.slides.len() {
            let drawn = match self.canvas.cache_mut().drawn(&built.deck, slide, &options) {
                Ok(d) => d,
                Err(e) => {
                    self.message = Some(format!("slide {}: {e}", slide + 1));
                    continue;
                }
            };
            for found in drawn.text().search(query) {
                let e = &found.excerpt;
                let mut excerpt = String::new();
                let _ = write!(
                    excerpt,
                    "{}{}{}{}{}",
                    if e.cut_before { "..." } else { "" },
                    e.before,
                    e.matched,
                    e.after,
                    if e.cut_after { "..." } else { "" }
                );
                self.hits.push(Hit {
                    slide,
                    boxes: found.boxes,
                    excerpt,
                });
            }
        }
        self.hit = self
            .hits
            .iter()
            .position(|h| h.slide >= self.slide)
            .or(if self.hits.is_empty() { None } else { Some(0) });
        if let Some(i) = self.hit {
            self.slide = self.hits[i].slide;
        }
        self.mark_hits();
    }

    /// Shows the next hit, or the previous one.
    pub fn next_hit(&mut self, forward: bool) {
        let n = self.hits.len();
        if n == 0 {
            return;
        }
        let i = match (self.hit, forward) {
            (None, _) => 0,
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
        };
        self.hit = Some(i);
        self.slide = self.hits[i].slide;
        self.mark_hits();
    }

    /// Marks on the canvas the hits on the slide shown.
    fn mark_hits(&mut self) {
        self.canvas.highlights = self
            .hits
            .iter()
            .filter(|h| h.slide == self.slide)
            .flat_map(|h| h.boxes.iter().copied())
            .collect();
    }

    /// Draws the viewer in `ui`: the bar, the slide list and the slide.
    pub fn show(&mut self, ui: &mut Ui) {
        self.keys(ui);
        Panel::top("slideglance-viewer-bar").show(ui, |ui| self.bar(ui));
        if let Some(text) = self.status() {
            Panel::bottom("slideglance-viewer-status")
                .show(ui, |ui| ui.label(RichText::new(text).small()));
        }
        Panel::left("slideglance-viewer-slides")
            .resizable(false)
            .exact_size(THUMBNAIL_WIDTH + 24.0)
            .show(ui, |ui| self.slide_list(ui));
        CentralPanel::default().show(ui, |ui| self.slide_view(ui));
    }

    /// What the status line says: why the deck is not shown or not drawn, else nothing.
    fn status(&self) -> Option<String> {
        if let Some(m) = &self.message {
            return Some(m.clone());
        }
        let session = self.session.as_ref()?;
        if let Some(problem) = session.problem() {
            return Some(format!("The deck does not build: {problem}"));
        }
        match &self.fonts {
            Some(Err(e)) => Some(format!("The deck's faces: {e}")),
            _ => None,
        }
    }

    fn keys(&mut self, ui: &Ui) {
        if ui.ctx().memory(|m| m.focused().is_some()) {
            return;
        }
        let (next, previous, first, last) = ui.input(|i| {
            let any = |keys: &[Key]| keys.iter().any(|k| i.key_pressed(*k));
            (
                any(&[Key::ArrowRight, Key::ArrowDown, Key::PageDown, Key::Space]),
                any(&[Key::ArrowLeft, Key::ArrowUp, Key::PageUp]),
                i.key_pressed(Key::Home),
                i.key_pressed(Key::End),
            )
        });
        if next {
            self.go_to(self.slide + 1);
        } else if previous {
            self.go_to(self.slide.saturating_sub(1));
        } else if first {
            self.go_to(0);
        } else if last {
            self.go_to(usize::MAX);
        }
    }

    fn bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let count = self.slide_count();
            if ui.button("<").clicked() {
                self.go_to(self.slide.saturating_sub(1));
            }
            ui.label(match count {
                0 => "0 / 0".to_string(),
                n => format!("{} / {n}", self.slide + 1),
            });
            if ui.button(">").clicked() {
                self.go_to(self.slide + 1);
            }
            ui.separator();
            for (name, zoom) in ZOOMS {
                let selected = self.canvas.zoom == zoom.map(Zoom::Scale);
                if ui.selectable_label(selected, name).clicked() {
                    self.canvas.zoom = zoom.map(Zoom::Scale);
                }
            }
            ui.separator();
            let mut query = self.query.clone();
            let field = ui.add(
                TextEdit::singleline(&mut query)
                    .hint_text("Find")
                    .desired_width(180.0),
            );
            let entered = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if entered {
                match query == self.query && !self.hits.is_empty() {
                    true => self.next_hit(!ui.input(|i| i.modifiers.shift)),
                    false => self.search(&query),
                }
                field.request_focus();
            } else {
                self.query = query;
            }
            match (self.hits.len(), self.hit) {
                (0, _) if !self.query.is_empty() && entered => {
                    ui.label("No match");
                }
                (0, _) => {}
                (n, Some(i)) => {
                    ui.label(format!("{} of {n}", i + 1));
                    ui.label(RichText::new(&self.hits[i].excerpt).weak());
                }
                (n, None) => {
                    ui.label(format!("{n} found"));
                }
            }
        });
    }

    fn slide_list(&mut self, ui: &mut Ui) {
        let (Some(session), Some(Ok(fonts))) = (&self.session, &self.fonts) else {
            return;
        };
        let Some(built) = session.built() else {
            return;
        };
        let deck = &built.deck;
        let options = fonts.options();
        let Ok((width, slide_height)) = self.canvas.cache_mut().size(deck, 0, &options) else {
            return;
        };
        let height = match width > 0.0 {
            true => THUMBNAIL_WIDTH * (slide_height / width) as f32,
            false => THUMBNAIL_WIDTH * 0.75,
        };
        let mut picked = None;
        ScrollArea::vertical().show_rows(ui, height + 20.0, deck.slides.len(), |ui, rows| {
            for index in rows {
                ui.label(format!("{}", index + 1));
                let (rect, response) =
                    ui.allocate_exact_size(vec2(THUMBNAIL_WIDTH, height), Sense::click());
                let scale =
                    f64::from(THUMBNAIL_WIDTH * ui.ctx().pixels_per_point()) / width.max(1.0);
                if let Ok((texture, _)) =
                    self.canvas
                        .cache_mut()
                        .picture(ui.ctx(), deck, index, &options, scale)
                {
                    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                    ui.painter().image(texture, rect, uv, egui::Color32::WHITE);
                }
                let stroke = match index == self.slide {
                    true => ui.visuals().selection.stroke,
                    false => ui.visuals().widgets.noninteractive.bg_stroke,
                };
                ui.painter()
                    .rect_stroke(rect, 0.0, stroke, egui::StrokeKind::Outside);
                if response.clicked() {
                    picked = Some(index);
                }
            }
        });
        if let Some(index) = picked {
            self.go_to(index);
        }
    }

    fn slide_view(&mut self, ui: &mut Ui) {
        let (Some(session), Some(Ok(fonts))) = (&self.session, &self.fonts) else {
            ui.centered_and_justified(|ui| {
                ui.label(match &self.session {
                    None => "No deck is open.",
                    Some(_) => "The deck has not built.",
                });
            });
            return;
        };
        let Some(built) = session.built() else {
            return;
        };
        if built.deck.slides.is_empty() {
            ui.centered_and_justified(|ui| ui.label("The deck has no slides."));
            return;
        }
        let options = fonts.options();
        let out = Canvas::new(&built.deck, self.slide, &options).show(ui, &mut self.canvas);
        if let Some(e) = out.error {
            self.message = Some(format!("slide {}: {e}", self.slide + 1));
        }
    }
}
