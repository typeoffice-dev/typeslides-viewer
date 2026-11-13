//! What the speaker notes pane keeps between frames (viewer.md 「창 구성」 발표자 노트 창): whether
//! it is open, its height, the width the notes are set at and the ink they are drawn in. The find
//! sets the notes at that width to search them.

use slideglance_color::{ResolvedColor, Rgb};
use slideglance_look::palette::LIGHT;
use slideglance_look::tokens::text::NOTES as NOTES_TEXT;
use slideglance_look::tokens::window::{NOTES_HEIGHT, NOTES_INSET};
use slideglance_render::NotesPaneOptions;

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
#[must_use]
pub fn ink_of([r, g, b, _]: [u8; 4]) -> Rgb {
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
