//! The UI fonts, from the app font set: Selawik for Latin, then the UI language's Noto Sans CJK,
//! then the other Noto Sans CJK faces the set can read (viewer.md 「UI 글꼴」), and last STIX Two
//! Math for the shortcut notation's keys ([`SYMBOLS`]). No font file is
//! fetched for the UI: the faces are the ones the set already pins and checks, and egui reads
//! the bytes the set holds without copying them.
//!
//! A face of a group the app does not ship joins the chain only once the set can read it: the
//! set answers as absent for a file its source does not hold, so a group fetched later enters
//! the chain the next time the definitions are made ([`ui_fonts`]).

use std::sync::Arc;

use egui::{FontData, FontDefinitions, FontFamily};
use slideglance_font::{AppFonts, FontFace, FontStyle};
use slideglance_l10n::Language;

/// The Latin UI face's family.
pub const LATIN: &str = "Selawik";

/// The Noto Sans CJK families, the one a UI language takes first ([`cjk_first`]) moved to the
/// front of the chain.
pub const CJK: [&str; 4] = [
    "Noto Sans CJK KR",
    "Noto Sans CJK JP",
    "Noto Sans CJK SC",
    "Noto Sans CJK TC",
];

/// The family every UI language's chain ends in: it holds the shortcut notation's keys
/// (⌃ ⌥ ⇧ ⌘ − ↩ ⎋ ⌫) and the brackets 「⟦」 and 「⟧」 the pseudo language wraps every text in,
/// which Selawik lacks and Noto Sans CJK has only in part. It is a face of the app font set,
/// so no font is added for the UI.
pub const SYMBOLS: &str = "STIX Two Math";

/// The name of the family bold UI text is set in (headings, a dialog's title).
pub const BOLD_FAMILY: &str = "slideglance-bold";

/// The family bold UI text is set in.
#[must_use]
pub fn bold() -> FontFamily {
    FontFamily::Name(BOLD_FAMILY.into())
}

/// The fonts the UI draws with before the app font set gives it any face, or when the set
/// cannot be read: egui's own faces in every family, the bold one included, so a space and
/// every Latin letter has a face; the browser draws what they lack.
#[must_use]
pub fn base_fonts() -> FontDefinitions {
    let mut definitions = FontDefinitions::default();
    let proportional = definitions
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    definitions.families.insert(bold(), proportional);
    definitions
}

/// The Noto Sans CJK family a UI language reads first: its own script's. A UI language with
/// no CJK script of its own takes the Korean face, the one the app ships.
#[must_use]
pub fn cjk_first(language: Language) -> &'static str {
    match language {
        Language::Korean | Language::English | Language::Pseudo => CJK[0],
    }
}

/// The UI fonts made from the app font set for one UI language.
#[derive(Clone, Debug)]
pub struct UiFonts {
    /// What egui is given: egui's own faces with the UI faces at the head of every family.
    pub definitions: FontDefinitions,
    /// The families of the chain, in order, each with whether its regular face was read.
    pub chain: Vec<(&'static str, bool)>,
}

impl UiFonts {
    /// Whether the Latin face and the UI language's CJK face were both read.
    #[must_use]
    pub fn complete(&self) -> bool {
        self.chain.iter().take(2).all(|(_, read)| *read)
    }
}

/// The UI fonts for `language` from `app`: the regular family is Selawik, the UI language's
/// Noto Sans CJK and the other Noto Sans CJK faces `app` reads, in that order; the bold family
/// is Selawik Bold and the UI language's Noto Sans CJK Bold, then the regular chain. A set that
/// reads none of these takes the faces its chains end in ([`AppFonts::last_resort_faces`]), and
/// egui's own faces stay last, so the UI's text is drawn whatever the set reads.
#[must_use]
pub fn ui_fonts(app: &AppFonts, language: Language) -> UiFonts {
    let regular = FontStyle::default();
    let bold_style = FontStyle {
        bold: true,
        italic: false,
    };
    let first = cjk_first(language);
    let mut order: Vec<&'static str> = vec![LATIN, first];
    order.extend(CJK.iter().copied().filter(|f| *f != first));
    order.push(SYMBOLS);

    let mut definitions = FontDefinitions::default();
    let mut regular_names = Vec::new();
    let mut chain = Vec::new();
    for family in &order {
        let face = app.face(family, regular);
        chain.push((*family, face.is_some()));
        if let Some(face) = face {
            let name = format!("{family} Regular");
            definitions.font_data.insert(name.clone(), font_data(&face));
            regular_names.push(name);
        }
    }
    // A set that reads none of these faces (its files are missing on the desktop) ends in the
    // faces its chains end in, the installed fonts' last resort, so the UI's Korean text is
    // drawn as the slides' is.
    if regular_names.is_empty() {
        for (index, face) in app.last_resort_faces().iter().enumerate() {
            let name = format!("last resort {index}");
            definitions.font_data.insert(name.clone(), font_data(face));
            regular_names.push(name);
        }
    }
    let mut bold_names = Vec::new();
    for family in [LATIN, first] {
        if let Some(face) = app.face(family, bold_style) {
            let name = format!("{family} Bold");
            definitions.font_data.insert(name.clone(), font_data(&face));
            bold_names.push(name);
        }
    }
    let egui_proportional = definitions
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let proportional: Vec<String> = regular_names
        .iter()
        .cloned()
        .chain(egui_proportional)
        .collect();
    let bold_chain: Vec<String> = bold_names
        .into_iter()
        .chain(proportional.iter().cloned())
        .collect();
    let monospace = definitions
        .families
        .entry(FontFamily::Monospace)
        .or_default();
    monospace.extend(regular_names);
    definitions
        .families
        .insert(FontFamily::Proportional, proportional);
    definitions.families.insert(bold(), bold_chain);
    UiFonts { definitions, chain }
}

/// The face's bytes as egui reads them: the buffer the set holds, shared, not copied.
fn font_data(face: &FontFace) -> Arc<FontData> {
    Arc::new(FontData::from_blob(face.shared_data(), face.face_index()))
}
