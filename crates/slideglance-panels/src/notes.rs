//! The speaker notes pane under the slide in the normal view (viewer.md 「창 구성」 발표자 노트 창,
//! 「공용 패널」): the notes of the slide shown, read only, set by
//! `slideglance_render::render_notes_pane` at the pane's width and drawn by the canvas's notes
//! cache, with the find's notes hits marked. The pane is resized at its top edge; its size and the
//! width the notes are set at are view state the panel keeps itself, and the find searches the
//! notes at that width again when it changes.
//!
//! What one edit does through the pane: the build that carries it has the canvas drop that slide's
//! notes ([`crate::DeckView::rebuilt`]); when that slide is shown, its notes are set and drawn once
//! again, and the other slides' notes drawings stay.
//!
//! Bound: the canvas's notes cache ([`slideglance_canvas::NOTES_LIMIT`] drawings, one picture).

use std::sync::Arc;

use crate::tokens::window::{NOTES_HEIGHT, NOTES_INSET, NOTES_MAX, NOTES_MIN};
use egui::{Ui, vec2};
use slideglance_color::{ResolvedColor, Rgb};
use slideglance_render::NotesPaneOptions;
use typecore_look::palette::{LIGHT, colors};
use typecore_look::tokens::text::NOTES as NOTES_TEXT;
use typecore_look::widgets::{Edge, Surface, WindowLayout};
use typecore_panels::PanelEnv;

use crate::SlidesShownOf;
use crate::keys::{VIEWER_NOTES_EMPTY_MESSAGE, VIEWER_NOTES_PANE_NAME, VIEWER_NOTES_RESIZE_NAME};
use crate::widgets::NotesView;
use crate::{DeckView, Panel};
use typecore_panels::find::SearchFailure;
use typecore_panels::shown::Shown;

/// How many screen points one px of the notes drawing takes: the notes are set in points
/// (13 pt in the pane) on a list whose px are 3/4 of a point, so a point of text is a point on
/// the screen.
pub const POINTS_PER_PX: f32 = 0.75;

/// The width the notes are set at before the pane was first drawn, in px.
const FIRST_WIDTH: f64 = 1600.0;

/// What the notes pane keeps between frames.
#[derive(Debug)]
pub struct NotesPane {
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
    #[must_use]
    pub fn options(&self) -> NotesPaneOptions {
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

/// What the notes pane answers: the slides the find could not draw when it searched the notes
/// again at a new width, `None` when it did not search.
pub type NotesAnswer = Option<Vec<SearchFailure>>;

/// The notes pane at the bottom of `layout`'s body, when open and the deck has slides: as high
/// as its edge was dragged, or `fixed` high (the height a portrait window leaves under the
/// strip).
pub fn notes_pane(
    layout: &mut WindowLayout<'_>,
    shown: &Shown,
    view: &mut DeckView,
    env: &PanelEnv<'_>,
    fixed: Option<f32>,
) -> NotesAnswer {
    let slides = shown.built().map_or(0, |b| b.deck.slides.len());
    if !view.notes.open || slides == 0 {
        return None;
    }
    if let Some(height) = fixed {
        return layout.pane(Edge::Bottom, height, Surface::Panel, |ui| {
            notes_body(ui, shown, view, env)
        });
    }
    let name = env.l10n.text(VIEWER_NOTES_RESIZE_NAME);
    let mut height = view.notes.height;
    let answer = layout.resizable_pane(
        Edge::Bottom,
        &mut height,
        NOTES_MIN..=NOTES_MAX,
        name.as_str(),
        Surface::Panel,
        |ui| notes_body(ui, shown, view, env),
    );
    view.notes.height = height;
    answer
}

/// The notes of the slide shown, drawn at the width of `ui` with the find's notes hits marked,
/// or the line saying it has none. A width another than the one the notes were set at sets them
/// again and has the find search the notes again there.
pub fn notes_body(
    ui: &mut Ui,
    shown: &Shown,
    view: &mut DeckView,
    env: &PanelEnv<'_>,
) -> NotesAnswer {
    let width = f64::from(ui.available_width() / POINTS_PER_PX)
        .round()
        .max(1.0);
    let mut answer = None;
    if (width - view.notes.width).abs() >= 1.0 {
        view.notes.width = width;
        // The notes hits' boxes are where the notes stand at the width searched at.
        answer = Some(view.search_notes_again(Some(shown)));
    }
    // A theme switch sets the notes again in the other theme's ink; the notes cache keys its
    // drawings by the pane options, so each slide's notes are drawn again once.
    view.notes.ink = ink_of(colors(ui).notes_ink.to_array());
    let (Some(built), Some(Ok(fonts))) = (shown.built(), shown.deck_fonts()) else {
        return answer;
    };
    view.drew(Panel::Notes, shown);
    let deck = Arc::clone(&built.deck);
    let options = fonts.options();
    let pane = view.notes.options();
    let scale = f64::from(POINTS_PER_PX * ui.ctx().pixels_per_point());
    let slide = view.slide;
    let (has_text, size) = match view.canvas.notes.drawn(&deck, slide, &pane, &options) {
        Ok(drawn) => (drawn.has_text, drawn.size()),
        Err(_) => (false, (0.0, 0.0)),
    };
    let points = vec2(size.0 as f32, size.1 as f32) * POINTS_PER_PX;
    let marks = view.notes_marks(ui.ctx().theme());
    let l10n = env.l10n;
    let name = l10n.text(VIEWER_NOTES_PANE_NAME);
    let notes = match has_text {
        true => match view
            .canvas
            .notes
            .picture(ui.ctx(), &deck, slide, &pane, &options, scale)
        {
            Ok((texture, _)) => NotesView::picture(name, texture, points, POINTS_PER_PX, marks),
            Err(_) => NotesView::empty(name, l10n.text(VIEWER_NOTES_EMPTY_MESSAGE)),
        },
        false => NotesView::empty(name, l10n.text(VIEWER_NOTES_EMPTY_MESSAGE)),
    };
    ui.add(notes);
    answer
}
