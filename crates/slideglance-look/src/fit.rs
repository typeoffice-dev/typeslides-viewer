//! The fit check of a screen: whether every text a frame draws fits its place. The pseudo
//! language `en-XA` is the English text stretched 1.4 times and wrapped in 「⟦」「⟧」, so a text
//! that does not fit shows. [`findings`] reads the shapes of a frame and names each text that
//! is cut, runs out of its clip, leaves the screen or lies over another text; a screen test of
//! either app calls [`assert_fits`] on its harness's output, in [`every_language`] for each
//! language the screen is drawn in. The module is built with the crate's `fit` feature, which
//! the tests of the look and of the apps turn on, and for the desktop targets only: the UI fonts
//! it measures with are read from a folder.

use std::path::PathBuf;

use egui::emath::Rot2;
use egui::epaint::TextShape;
use egui::{FontDefinitions, FullOutput, Pos2, Rect, Shape};
use slideglance_font::{AppFonts, DirectorySource};
use slideglance_l10n::Language;

/// The UI fonts of the pseudo language, read from the app font set `$SLIDEGLANCE_FONTS`
/// names: the chain `slideglance-look` makes ([`crate::ui_fonts`]: Selawik, the Noto
/// Sans CJK faces and STIX Two Math, and the bold family), which draws every language a test
/// draws in. A width measured with no font says nothing about a width on screen.
///
/// # Panics
///
/// When the variable is not set or the set's lock does not read.
#[must_use]
pub fn ui_fonts() -> FontDefinitions {
    let dir = std::env::var_os("SLIDEGLANCE_FONTS")
        .map(PathBuf::from)
        .expect("SLIDEGLANCE_FONTS names the app font set");
    let app = AppFonts::new(DirectorySource::new(dir)).expect("the app font set's lock reads");
    crate::ui_fonts(&app, Language::Pseudo).definitions
}

/// The languages a screen test draws in: the pseudo language first, since it is the one that
/// shows a cut text, then the two a user can choose.
pub const LANGUAGES: [Language; 3] = [Language::Pseudo, Language::Korean, Language::English];

/// How a text fails to fit.
#[derive(Clone, Debug, PartialEq)]
pub enum Cut {
    /// egui shortened it with an ellipsis (`Galley::elided`).
    Elided,
    /// It runs out of the clip rectangle it is drawn in.
    Clipped,
    /// It lies outside the screen.
    OffScreen,
    /// It lies over another text.
    Overlaps(String),
}

/// One text that does not fit.
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    /// The text.
    pub text: String,
    /// How it fails.
    pub cut: Cut,
    /// Where it is drawn.
    pub at: Rect,
    /// The area it is clipped to.
    pub clip: Rect,
}

impl Finding {
    /// Whether the text stands past the bottom edge of the area it is clipped to, cut by it or
    /// wholly under it, as a scrolled page leaves the rows under its lower edge: they are read
    /// by scrolling.
    #[must_use]
    pub fn cut_at_scroll_edge(&self) -> bool {
        let clip = self.clip.expand(1.0);
        matches!(self.cut, Cut::Clipped | Cut::OffScreen)
            && self.at.top() >= clip.top()
            && self.at.bottom() > clip.bottom()
            && self.at.left() >= clip.left()
            && self.at.right() <= clip.right()
    }
}

struct Placed {
    text: String,
    rect: Rect,
    clip: Rect,
    elided: bool,
}

/// The bounds of `rect` turned by `angle` (radians, clockwise) about `pivot`, as a text drawn
/// at an angle is turned about its top left corner.
fn turned(rect: Rect, pivot: Pos2, angle: f32) -> Rect {
    let turn = Rot2::from_angle(angle);
    let corners = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ];
    Rect::from_points(&corners.map(|corner| pivot + turn * (corner - pivot)))
}

fn collect(shape: &Shape, clip: Rect, out: &mut Vec<Placed>) {
    match shape {
        Shape::Text(TextShape {
            pos, galley, angle, ..
        }) => {
            let text = galley.text().to_string();
            // The glyphs' own bounds: the room a wrapped row keeps for what stands before it
            // in a wrapping layout is not part of the text.
            let mut rect = Rect::NOTHING;
            for row in galley.rows.iter().filter(|r| !r.glyphs.is_empty()) {
                rect = rect.union(row.rect_without_leading_space().translate(pos.to_vec2()));
            }
            if *angle != 0.0 && rect.is_positive() {
                rect = turned(rect, *pos, *angle);
            }
            if !text.trim().is_empty() && rect.is_positive() {
                out.push(Placed {
                    text,
                    rect,
                    clip,
                    elided: galley.elided,
                });
            }
        }
        Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, clip, out)),
        _ => {}
    }
}

/// Every text of the frame `output` that does not fit on `screen`.
#[must_use]
pub fn findings(output: &FullOutput, screen: Rect) -> Vec<Finding> {
    let mut placed = Vec::new();
    for clipped in &output.shapes {
        collect(&clipped.shape, clipped.clip_rect, &mut placed);
    }
    let mut found = Vec::new();
    for (i, p) in placed.iter().enumerate() {
        let finding = |cut| Finding {
            text: p.text.clone(),
            cut,
            at: p.rect,
            clip: p.clip,
        };
        if p.elided {
            found.push(finding(Cut::Elided));
        }
        let clip = p.clip.expand(1.0);
        if !clip.contains_rect(p.rect) {
            found.push(finding(Cut::Clipped));
        }
        if !screen.expand(1.0).contains_rect(p.rect) {
            found.push(finding(Cut::OffScreen));
        }
        for other in &placed[i + 1..] {
            let overlap = p.rect.intersect(other.rect);
            if overlap.is_positive() && overlap.area() > 2.0 {
                found.push(finding(Cut::Overlaps(other.text.clone())));
            }
        }
    }
    found
}

/// Fails with every finding of `output` on `screen` as [`assert_fits`] does, but for the rows a
/// scrolled page leaves under its lower edge, which are read by scrolling.
///
/// # Panics
///
/// When a text does not fit.
pub fn assert_fits_scrolled(output: &FullOutput, screen: Rect, what: &str) {
    let found: Vec<_> = findings(output, screen)
        .into_iter()
        .filter(|f| !f.cut_at_scroll_edge())
        .collect();
    assert!(found.is_empty(), "{what}: {found:#?}");
}

/// Fails with every finding of `output` on `screen`, naming `what` the frame shows.
///
/// # Panics
///
/// When a text does not fit.
pub fn assert_fits(output: &FullOutput, screen: Rect, what: &str) {
    let found = findings(output, screen);
    assert!(found.is_empty(), "{what}: {found:#?}");
}

/// [`assert_fits`] for a window with a status bar along its bottom: a text there may end in an
/// ellipsis (viewer.md 「창 구성」 좁은 창: the status bar's left texts shorten, whole in their
/// tooltips), every other finding fails.
///
/// # Panics
///
/// When a text does not fit.
pub fn assert_fits_with_status_bar(output: &FullOutput, screen: Rect, what: &str) {
    let bar_top = screen.bottom() - crate::widgets::STATUS_BAR_HEIGHT;
    let found: Vec<Finding> = findings(output, screen)
        .into_iter()
        .filter(|f| !(f.cut == Cut::Elided && f.at.center().y >= bar_top))
        .collect();
    assert!(found.is_empty(), "{what}: {found:#?}");
}

/// [`assert_fits_with_status_bar`] that also holds the status bar's right group whole (viewer.md
/// 「창 구성」 좁은 창: 「노트」 · 「메모」, the view buttons and the zoom control always show):
/// every part of it, `right` as the screen reader sees them, lies in the status bar `bar` and on
/// the screen, and only a text left of the group may end in an ellipsis.
///
/// # Panics
///
/// When a part of the right group is missing, cut or off the screen, or a text does not fit.
pub fn assert_fits_with_status_bar_whole(
    output: &FullOutput,
    screen: Rect,
    bar: Rect,
    right: &[(String, Option<Rect>)],
    what: &str,
) {
    let bar_top = bar.top();
    let mut edge = screen.right();
    for (name, rect) in right {
        let Some(rect) = rect else {
            panic!("{what}: the status bar's right group has no {name}");
        };
        assert!(
            bar.expand(1.0).contains_rect(*rect) && screen.expand(1.0).contains_rect(*rect),
            "{what}: {name} of the status bar's right group stands at {rect:?}, outside the bar \
             {bar:?} on {screen:?}"
        );
        edge = edge.min(rect.left());
    }
    let found: Vec<Finding> = findings(output, screen)
        .into_iter()
        .filter(|f| {
            !(f.cut == Cut::Elided && f.at.center().y >= bar_top && f.at.right() <= edge + 1.0)
        })
        .collect();
    assert!(found.is_empty(), "{what}: {found:#?}");
}

/// Runs `screen` once for each language of [`LANGUAGES`].
pub fn every_language(mut screen: impl FnMut(Language)) {
    for language in LANGUAGES {
        screen(language);
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use egui::{pos2, vec2};

    use super::*;

    /// A text turned a quarter against the clock about its top left corner stands above that
    /// corner, as wide as it was high.
    #[test]
    fn a_turned_text_is_read_where_it_is_drawn() {
        let pivot = pos2(10.0, 50.0);
        let rect = Rect::from_min_size(pivot, vec2(30.0, 8.0));
        let turned = turned(rect, pivot, -FRAC_PI_2);
        let expected = Rect::from_min_max(pos2(10.0, 20.0), pos2(18.0, 50.0));
        for (got, want) in [
            (turned.min.x, expected.min.x),
            (turned.min.y, expected.min.y),
            (turned.max.x, expected.max.x),
            (turned.max.y, expected.max.y),
        ] {
            assert!((got - want).abs() < 1e-3, "{turned:?}");
        }
    }
}
