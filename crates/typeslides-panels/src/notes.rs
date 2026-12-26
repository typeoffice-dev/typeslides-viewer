//! The speaker notes pane under the slide in the normal view (viewer.md 「창 구성」 발표자 노트 창,
//! 「공용 패널」, 「노트 입력」): the notes of the slide shown, set by
//! `typeslides_render::render_notes_pane` at the pane's width and drawn by the canvas's notes
//! cache, with the find's notes hits marked. Read only unless the app makes the pane editable
//! ([`NotesPane::editable`]); then the notes are drawn on the shared canvas in words mode
//! (`typecore_canvas::Mode::Words`), whose caret, selection and input method are a slide's, and
//! the pane answers the canvas's intents for the app to apply. The pane is resized at its top
//! edge; its size and the width the notes are set at are view state the panel keeps itself, and
//! the find searches the notes at that width again when it changes.
//!
//! What one edit does through the pane: a letter typed is one replace the app applies, and the
//! canvas draws the notes' body alone with the letter until its build lands; the build that
//! carries it has the canvas drop that slide's notes ([`crate::DeckView::rebuilt`]); when that
//! slide is shown, its notes are set and drawn once again, and the other slides' notes drawings
//! stay.
//!
//! Bound: the canvas's notes cache (the picture cache's drawings and pictures).

use std::sync::Arc;

use crate::tokens::window::NOTES_TEXT;
use crate::tokens::window::{NOTES_HEIGHT, NOTES_INSET, NOTES_MAX, NOTES_MIN};
use egui::{Id, Ui, vec2};
use typecore_canvas::{Intent, Mode, Zoom};
use typecore_color::{ResolvedColor, Rgb};
use typecore_l10n::Language;
use typecore_look::fonts::{LATIN, cjk_first};
use typecore_look::palette::{LIGHT, colors};
use typecore_look::widgets::{Edge, Surface, WindowLayout, stands_for_pane};
use typecore_panels::PanelEnv;
use typeslides_canvas::{NotesCanvas, NotesPaneDrawer};
use typeslides_render::{NotesPaneOptions, RenderOptions};

use crate::SlidesShownOf;
use crate::find::SearchFailure;
use crate::keys::{
    VIEWER_NOTES_EMPTY_MESSAGE, VIEWER_NOTES_PANE_NAME, VIEWER_NOTES_PROMPT,
    VIEWER_NOTES_RESIZE_NAME,
};
use crate::widgets::NotesView;
use crate::{DeckView, Panel};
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
    /// The UI language, whose East Asian face the notes' East Asian characters are set in, as
    /// the UI sets them: PowerPoint 16.114's notes pane draws every run in its UI face whatever
    /// face the run states (PowerPoint 16.114에서 측정).
    pub language: Language,
    /// Whether the notes are typed into: an app that edits the deck sets it, and the pane then
    /// draws the notes on the canvas in words mode and answers its intents.
    pub editable: bool,
}

impl Default for NotesPane {
    fn default() -> Self {
        NotesPane {
            open: true,
            height: NOTES_HEIGHT,
            width: FIRST_WIDTH,
            ink: ink_of(LIGHT.notes_ink.to_array()),
            language: Language::Korean,
            editable: false,
        }
    }
}

/// The colour of a theme's notes ink, given as its RGBA bytes.
fn ink_of([r, g, b, _]: [u8; 4]) -> Rgb {
    Rgb::new(r, g, b)
}

impl NotesPane {
    /// How the notes are set: the pane's width, its insets, the notes' text size, the UI's faces
    /// and the pane's text colour.
    #[must_use]
    pub fn options(&self) -> NotesPaneOptions {
        NotesPaneOptions {
            width: self.width,
            inset: f64::from(NOTES_INSET / POINTS_PER_PX),
            font_size_pt: f64::from(NOTES_TEXT),
            font_family: Some(LATIN.to_owned()),
            font_family_ea: Some(cjk_first(self.language).to_owned()),
            colour: Some(ResolvedColor::opaque(self.ink)),
        }
    }

    /// `options` asking what the pane's canvas asks of the notes' drawing: their edit geometry
    /// while they are typed into, so the pane, its size and the find share one drawing a slide.
    #[must_use]
    pub fn drawn_with<'a>(&self, options: RenderOptions<'a>) -> RenderOptions<'a> {
        RenderOptions {
            edit_geometry: options.edit_geometry || self.editable,
            ..options
        }
    }
}

/// What the notes pane answers.
#[derive(Debug, Default)]
pub struct NotesAnswer {
    /// The slides the find could not draw when it searched the notes again at a new width,
    /// `None` when it did not search.
    pub searched: Option<Vec<SearchFailure>>,
    /// What the editable pane's canvas asks of the app: the replaces of the notes' words and
    /// the words edited ([`Intent::Replace`], [`Intent::Text`]); none while read only.
    pub intents: Vec<Intent>,
    /// The editable pane's canvas, which holds the keyboard while the notes' words are typed
    /// into; `None` while read only.
    pub canvas: Option<Id>,
}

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
        return NotesAnswer::default();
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
    let mut answer = NotesAnswer::default();
    if (width - view.notes.width).abs() >= 1.0 {
        view.notes.width = width;
        // The notes hits' boxes are where the notes stand at the width searched at.
        answer.searched = Some(view.search_notes_again(Some(shown)));
    }
    // A theme switch sets the notes again in the other theme's ink; the notes cache keys its
    // drawings by the pane options, so each slide's notes are drawn again once.
    view.notes.ink = ink_of(colors(ui).notes_ink.to_array());
    // A UI language switch sets the notes again in that language's East Asian face, once.
    view.notes.language = env.l10n.language();
    let (Some(built), Some(Ok(fonts))) = (shown.built(), shown.deck_fonts()) else {
        return answer;
    };
    view.drew(Panel::Notes, shown);
    let deck = Arc::clone(&built.deck);
    let options = view.notes.drawn_with(match view.notes.editable {
        true => fonts.edit_options(),
        false => fonts.options(),
    });
    let pane = view.notes.options();
    let scale = f64::from(POINTS_PER_PX * ui.ctx().pixels_per_point());
    let slide = view.slide;
    let (has_text, size) = match view
        .canvas
        .notes
        .cache_mut()
        .drawn(&deck, slide, &pane, &options)
    {
        Ok(notes) => {
            // Letters typed and not built yet that take another line have its room at once.
            let typed = view.canvas.notes.composed_over(&notes.drawn);
            let size = typed.map_or_else(|| notes.size(), |typed| typed.size());
            (notes.has_text, size)
        }
        Err(_) => (false, (0.0, 0.0)),
    };
    let points = vec2(size.0 as f32, size.1 as f32) * POINTS_PER_PX;
    let marks = view.notes_marks(ui.ctx().theme());
    let l10n = env.l10n;
    let name = l10n.text(VIEWER_NOTES_PANE_NAME);
    // A slide with a notes page is typed into on the canvas; one without stays read only.
    // An editable pane is typed into on the canvas, a slide without notes from its empty body.
    if view.notes.editable {
        let state = &mut view.canvas.notes;
        state.zoom = Zoom::Scale(POINTS_PER_PX);
        state.highlights = marks;
        let prompt =
            (!has_text && state.edit.editing.is_none()).then(|| l10n.text(VIEWER_NOTES_PROMPT));
        // The pane is the keyboard's owner while it holds the words, the slide's canvas
        // otherwise: only the owner asks for the input method while no widget is focused.
        let owner = state.edit.editing.is_some();
        let out = NotesView::typed(ui, points, prompt, |ui| {
            // The canvas is the pane's node, so a press by assistive technology reaches the
            // words as a click does.
            NotesCanvas::new(NotesPaneDrawer::new(&deck, &options, &pane), slide)
                .mode(Mode::Words)
                .label(name.as_str())
                .zoom(Zoom::Scale(POINTS_PER_PX))
                .without_zoom_keys()
                .keyboard_when_free(owner)
                .show(ui, state)
        });
        stands_for_pane(ui.ctx(), out.response.id);
        answer.intents = out.intents;
        answer.canvas = Some(out.response.id);
        return answer;
    }
    let notes = match has_text {
        true => match view.canvas.notes.cache_mut().picture(
            ui.ctx(),
            &deck,
            slide,
            &pane,
            &options,
            scale,
        ) {
            Ok((texture, _)) => NotesView::picture(name, texture, points, POINTS_PER_PX, marks),
            Err(_) => NotesView::empty(name, l10n.text(VIEWER_NOTES_EMPTY_MESSAGE)),
        },
        false => NotesView::empty(name, l10n.text(VIEWER_NOTES_EMPTY_MESSAGE)),
    };
    ui.add(notes);
    answer
}
