//! The errors of a presentation that did not build, as the slide area lists them (viewer.md
//! 「빌드와 오류」 빌드하지 못함): each a sentence chosen by its diagnostic code and where it
//! stands (the slide, and the element by its words or its area), never the builder's own text, a
//! file name or a source position.
//!
//! The errors are made once per build ([`crate::Shown`]), so a frame reads them and an edit that
//! builds makes them again only when its build failed.
//!
//! Bound: one row per diagnostic of the build that failed.

use slideglance_doc::Severity;
use slideglance_l10n::{Args, Message};
use slideglance_registry::Registry;
use slideglance_registry::meta::Area;
use typecore_doc::PlacedDiagnostic;

use crate::keys::{
    VIEWER_DIAGNOSTIC, VIEWER_ELEMENT_AREA, VIEWER_SLIDES_LOCATION, VIEWER_SLIDES_LOCATION_SLIDE,
};

/// One error of a presentation that did not build, as the slide area lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct BuildError {
    /// The sentence its code picks.
    pub sentence: Message,
    /// The slide it stands on (「슬라이드 3 · 분기 핵심 지표」); `None` for one on no slide.
    pub place: Option<Message>,
    /// The slide's number, from 1.
    pub slide: Option<usize>,
}

/// The errors among `placed`, or every diagnostic when none is an error, in the order given.
#[must_use]
pub fn build_errors(placed: &[PlacedDiagnostic]) -> Vec<BuildError> {
    let any_error = placed
        .iter()
        .any(|p| p.diagnostic.severity == Severity::Error);
    placed
        .iter()
        .filter(|p| !any_error || p.diagnostic.severity == Severity::Error)
        .map(|p| BuildError {
            sentence: Message::new(
                VIEWER_DIAGNOSTIC,
                Args::new().text("code", p.diagnostic.code.as_str()),
            ),
            place: p.place.slide.map(|number| {
                let element = p.place.element.as_ref();
                let words = element.and_then(|e| e.words.clone());
                let area = element.and_then(|e| area_of(&e.component));
                let number = Args::new().number("number", number as f64);
                match (words, area) {
                    (Some(words), _) => {
                        Message::new(VIEWER_SLIDES_LOCATION, number.text("name", words))
                    }
                    (None, Some(area)) => Message::new(
                        VIEWER_SLIDES_LOCATION,
                        number.message(
                            "name",
                            Message::new(VIEWER_ELEMENT_AREA, Args::new().text("area", area)),
                        ),
                    ),
                    (None, None) => Message::new(VIEWER_SLIDES_LOCATION_SLIDE, number),
                }
            }),
            slide: p.place.slide,
        })
        .collect()
}

/// The area a component belongs to, as `viewer-element-area` selects its name: `None` for a
/// component the registry has no record of (a library or deck component) and for one that
/// belongs to no area.
fn area_of(component: &str) -> Option<&'static str> {
    Some(area_name(Registry::shared().meta(component)?.area?))
}

/// The name `viewer-element-area` selects `area` by.
fn area_name(area: Area) -> &'static str {
    match area {
        Area::Slide => "slide",
        Area::Shape => "shape",
        Area::Drawing => "drawing",
        Area::Text => "text",
        Area::Table => "table",
        Area::Theme => "theme",
        Area::Timing => "timing",
        Area::Media => "media",
        Area::Chart => "chart",
        Area::Diagram => "diagram",
        Area::Math => "math",
        Area::Revision => "revision",
    }
}

#[cfg(test)]
mod tests {
    use slideglance_doc::Code;
    use slideglance_l10n::{Language, Localizer};
    use slideglance_registry::meta::AREAS;

    use super::*;
    use crate::RESOURCES;

    /// Every diagnostic code has a sentence of its own in every language, never the one the
    /// list falls back to, and every area a name of its own.
    #[test]
    fn every_code_and_every_area_has_its_own_text_in_every_language() {
        for language in [Language::Korean, Language::English] {
            let l10n = Localizer::new(language, &[&slideglance_l10n::RESOURCES, &RESOURCES]);
            let text = |key, name, value: &str| {
                l10n.text_with(key, &Args::new().text(name, value))
                    .as_str()
                    .to_owned()
            };
            let fallback = text(VIEWER_DIAGNOSTIC, "code", "no-such-code");
            for code in Code::ALL {
                let sentence = text(VIEWER_DIAGNOSTIC, "code", code.as_str());
                assert_ne!(sentence, fallback, "{language:?} {code:?} has no sentence");
            }
            let fallback = text(VIEWER_ELEMENT_AREA, "area", "no-such-area");
            for area in AREAS {
                let name = area_name(*area);
                assert_ne!(
                    text(VIEWER_ELEMENT_AREA, "area", name),
                    fallback,
                    "{language:?} {area:?} has no name"
                );
            }
        }
    }
}
