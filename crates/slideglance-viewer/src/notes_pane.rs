//! The speaker notes pane under the slide in the normal view (viewer.md 「창 구성」 발표자 노트 창):
//! the notes of the slide shown, read only, set by `slideglance_render::render_notes_pane` at
//! the pane's width and drawn by the canvas's notes cache, with the find's notes hits marked.
//! The pane folds from the status bar's 「노트」 and is resized at its top edge.
//!
//! Bound: the canvas's notes cache ([`slideglance_canvas::NOTES_LIMIT`] drawings, one picture).

use std::sync::Arc;

use egui::{Ui, vec2};
use slideglance_color::{ResolvedColor, Rgb};
use slideglance_look::palette::{LIGHT, colors};
use slideglance_look::tokens::text::NOTES as NOTES_TEXT;
use slideglance_look::tokens::window::{NOTES_HEIGHT, NOTES_INSET, NOTES_MAX, NOTES_MIN};
use slideglance_look::widgets::{Edge, Surface, WindowLayout};
use slideglance_panels::Shown;
use slideglance_render::NotesPaneOptions;

use crate::Viewer;
use crate::components::NotesView;
use crate::keys::{VIEWER_NOTES_EMPTY_MESSAGE, VIEWER_NOTES_PANE_NAME, VIEWER_NOTES_RESIZE_NAME};

/// How many screen points one px of the notes drawing takes: the notes are set in points
/// (13 pt in the pane) on a list whose px are 3/4 of a point, so a point of text is a point on
/// the screen.
pub(crate) const POINTS_PER_PX: f32 = 0.75;

/// The width the notes are set at before the pane was first drawn, in px.
const FIRST_WIDTH: f64 = 1600.0;

/// What the notes pane keeps between frames.
#[derive(Debug)]
pub(crate) struct NotesPane {
    /// Whether the pane is open (the status bar's 「노트」 on).
    pub open: bool,
    /// Its height in points, which a drag at its top edge changes.
    pub height: f32,
    /// The width the notes are set at, in px: the pane's width in the last frame that drew it.
    pub width: f64,
    /// The colour the notes' words are drawn in: the theme's notes ink in the last frame that
    /// drew the pane, every run colour alike, as PowerPoint draws its notes pane.
    pub ink: Rgb,
}

impl Default for NotesPane {
    fn default() -> Self {
        NotesPane {
            open: true,
            height: NOTES_HEIGHT,
            width: FIRST_WIDTH,
            ink: ink_of(LIGHT.notes_ink.to_array()),
        }
    }
}

/// The colour of a theme's notes ink, given as its RGBA bytes.
fn ink_of([r, g, b, _]: [u8; 4]) -> Rgb {
    Rgb::new(r, g, b)
}

impl NotesPane {
    /// How the notes are set: the pane's width, its insets, the notes' text size and colour.
    pub(crate) fn options(&self) -> NotesPaneOptions {
        NotesPaneOptions {
            width: self.width,
            inset: f64::from(NOTES_INSET / POINTS_PER_PX),
            font_size_pt: f64::from(NOTES_TEXT),
            font_family: None,
            font_family_ea: None,
            colour: Some(ResolvedColor::opaque(self.ink)),
        }
    }
}

impl Viewer {
    /// Whether the notes pane is open.
    #[must_use]
    pub fn notes_open(&self) -> bool {
        self.notes_pane.open
    }

    /// The notes pane at the bottom of the normal view's body, when open and a slide is shown:
    /// as high as its edge was dragged, or `fixed` high (the height a portrait window leaves
    /// under the strip).
    pub(crate) fn notes_pane(&mut self, layout: &mut WindowLayout<'_>, fixed: Option<f32>) {
        if !self.notes_pane.open || self.slide_count() == 0 {
            return;
        }
        if let Some(height) = fixed {
            layout.pane(Edge::Bottom, height, Surface::Panel, |ui| {
                self.notes_body(ui)
            });
            return;
        }
        let name = self.l10n.text(VIEWER_NOTES_RESIZE_NAME);
        let mut height = self.notes_pane.height;
        layout.resizable_pane(
            Edge::Bottom,
            &mut height,
            NOTES_MIN..=NOTES_MAX,
            name.as_str(),
            Surface::Panel,
            |ui| self.notes_body(ui),
        );
        self.notes_pane.height = height;
    }

    /// The notes of the slide shown, drawn at the pane's width, or the line saying it has none.
    pub(crate) fn notes_body(&mut self, ui: &mut Ui) {
        let width = f64::from(ui.available_width() / POINTS_PER_PX)
            .round()
            .max(1.0);
        if (width - self.notes_pane.width).abs() >= 1.0 {
            self.notes_pane.width = width;
            // The notes hits' boxes are where the notes stand at the width searched at.
            self.search_notes_again();
        }
        // A theme switch sets the notes again in the other theme's ink; the notes cache keys its
        // drawings by the pane options, so each slide's notes are drawn again once.
        self.notes_pane.ink = ink_of(colors(ui).notes_ink.to_array());
        let (Some(session), Some(Ok(fonts))) =
            (&self.shown, self.shown.as_ref().and_then(Shown::deck_fonts))
        else {
            return;
        };
        let Some(built) = session.built() else {
            return;
        };
        let deck = Arc::clone(&built.deck);
        let options = fonts.options();
        let pane = self.notes_pane.options();
        let scale = f64::from(POINTS_PER_PX * ui.ctx().pixels_per_point());
        let (has_text, size) =
            match self
                .deck_view
                .canvas
                .notes
                .drawn(&deck, self.deck_view.slide, &pane, &options)
            {
                Ok(drawn) => (drawn.has_text, drawn.size()),
                Err(_) => (false, (0.0, 0.0)),
            };
        let points = vec2(size.0 as f32, size.1 as f32) * POINTS_PER_PX;
        let marks = self.notes_marks();
        let name = self.l10n.text(VIEWER_NOTES_PANE_NAME);
        let view = match has_text {
            true => {
                match self.deck_view.canvas.notes.picture(
                    ui.ctx(),
                    &deck,
                    self.deck_view.slide,
                    &pane,
                    &options,
                    scale,
                ) {
                    Ok((texture, _)) => {
                        NotesView::picture(name, texture, points, POINTS_PER_PX, marks)
                    }
                    Err(_) => NotesView::empty(name, self.l10n.text(VIEWER_NOTES_EMPTY_MESSAGE)),
                }
            }
            false => NotesView::empty(name, self.l10n.text(VIEWER_NOTES_EMPTY_MESSAGE)),
        };
        ui.add(view);
    }
}
