//! The pseudo language `en-XA` run over a screen: the English text stretched 1.4 times and
//! wrapped in 「⟦」「⟧」, so a text that does not fit its place shows. [`findings`] reads the
//! shapes of a frame and names each text that is cut, runs out of its clip, leaves the
//! screen or lies over another text; a screen test calls [`assert_fits`] on its harness's
//! output, in [`every_language`] for each language the screen is drawn in.

#![allow(
    dead_code,
    reason = "shared by several test files, each of which uses part of it"
)]
#![allow(
    clippy::disallowed_types,
    reason = "reads the shapes a frame holds to place its texts; it draws nothing"
)]

use std::path::PathBuf;
use std::sync::Arc;

use egui::epaint::TextShape;
use egui::{FontData, FontDefinitions, FontFamily, FullOutput, Rect, Shape};
use slideglance_l10n::Language;

/// The faces of the app font set the UI is drawn in (`viewer.md`, 「UI 글꼴」): Selawik for
/// Latin, Noto Sans CJK KR for Korean, and STIX Two Math for the brackets of the pseudo
/// language. The test harness has no font of its own, and a width measured with no font
/// says nothing about a width on screen.
const UI_FACES: [&str; 3] = [
    "Selawik-Regular.ttf",
    "NotoSansCJKkr-Regular.otf",
    "STIXTwoMath-Regular.ttf",
];

/// The font definitions of the UI faces, read from the app font set `$SLIDEGLANCE_FONTS`
/// names.
///
/// # Panics
///
/// When the variable is not set or a face is not in the set.
#[must_use]
pub fn ui_fonts() -> FontDefinitions {
    let dir = std::env::var_os("SLIDEGLANCE_FONTS")
        .map(PathBuf::from)
        .expect("SLIDEGLANCE_FONTS names the app font set");
    let mut definitions = FontDefinitions::default();
    let mut names = Vec::new();
    for face in UI_FACES {
        let bytes = std::fs::read(dir.join(face))
            .unwrap_or_else(|e| panic!("the app font set holds no {face}: {e}"));
        definitions
            .font_data
            .insert(face.to_owned(), Arc::new(FontData::from_owned(bytes)));
        names.push(face.to_owned());
    }
    definitions
        .families
        .insert(FontFamily::Proportional, names.clone());
    definitions.families.insert(FontFamily::Monospace, names);
    definitions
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
}

struct Placed {
    text: String,
    rect: Rect,
    clip: Rect,
    elided: bool,
}

fn collect(shape: &Shape, clip: Rect, out: &mut Vec<Placed>) {
    match shape {
        Shape::Text(TextShape { pos, galley, .. }) => {
            let text = galley.text().to_string();
            // The glyphs' own bounds: the room a wrapped row keeps for what stands before it
            // in a wrapping layout is not part of the text.
            let mut rect = Rect::NOTHING;
            for row in galley.rows.iter().filter(|r| !r.glyphs.is_empty()) {
                rect = rect.union(row.rect_without_leading_space().translate(pos.to_vec2()));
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

/// Fails with every finding of `output` on `screen`, naming `what` the frame shows.
///
/// # Panics
///
/// When a text does not fit.
pub fn assert_fits(output: &FullOutput, screen: Rect, what: &str) {
    let found = findings(output, screen);
    assert!(found.is_empty(), "{what}: {found:#?}");
}

/// Runs `screen` once for each language of [`LANGUAGES`].
pub fn every_language(mut screen: impl FnMut(Language)) {
    for language in LANGUAGES {
        screen(language);
    }
}
