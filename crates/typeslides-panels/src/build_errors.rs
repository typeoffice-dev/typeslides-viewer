//! The errors of a presentation that did not build, as the slide area lists them (viewer.md
//! 「빌드와 오류」 빌드하지 못함): the sentence its diagnostic code picks, and where it stands (the
//! slide, and the element by its words or its area). The list itself is
//! [`typecore_panels::build_errors`]'s.

use typecore_doc::{DiagnosticPlace, PlacedDiagnostic};
use typecore_l10n::{Args, Message};
use typeslides_registry::Registry;
use typeslides_registry::meta::Area;
// The shared module holds a function of the same name, which this gives the slides' places.
use typecore_panels::build_errors as shared;
use typecore_panels::build_errors::{BuildError, DiagnosticPlaces};
use typecore_registry::diagnostic::{Code, Diagnostic};

use crate::keys::{
    VIEWER_DIAGNOSTIC, VIEWER_ELEMENT_AREA, VIEWER_SLIDES_LOCATION, VIEWER_SLIDES_LOCATION_SLIDE,
};

/// Where a presentation's diagnostics stand: on a slide by its number, the element by its words
/// or its area.
#[derive(Clone, Copy, Debug, Default)]
pub struct SlidePlaces;

impl SlidePlaces {
    /// The name of the area `component` belongs to, which an element with no words is called by:
    /// `None` for a component the registry has no record of (a library or deck component) and
    /// for one that belongs to no area.
    #[must_use]
    pub fn area(component: &str) -> Option<Message> {
        let area = Registry::shared().meta(component)?.area?;
        let args = Args::new().text("area", area_name(area));
        Some(Message::new(VIEWER_ELEMENT_AREA, args))
    }
}

impl DiagnosticPlaces for SlidePlaces {
    fn sentence(&self, diagnostic: &Diagnostic) -> Message {
        diagnostic_sentence(diagnostic.code, diagnostic.expected.len())
    }

    fn place(&self, place: &DiagnosticPlace) -> Option<Message> {
        let number = place.page?;
        let element = place.element.as_ref();
        let words = element.and_then(|e| e.words.clone());
        let area = element.and_then(|e| SlidePlaces::area(&e.component));
        let number = Args::new().number("number", number as f64);
        Some(match (words, area) {
            (Some(words), _) => Message::new(VIEWER_SLIDES_LOCATION, number.text("name", words)),
            (None, Some(area)) => {
                Message::new(VIEWER_SLIDES_LOCATION, number.message("name", area))
            }
            (None, None) => Message::new(VIEWER_SLIDES_LOCATION_SLIDE, number),
        })
    }
}

/// The sentence of a diagnostic with `code` that names `count` things.
#[must_use]
pub fn diagnostic_sentence(code: Code, count: usize) -> Message {
    let args = Args::new().text("code", code.as_str());
    Message::new(VIEWER_DIAGNOSTIC, args.number("count", count as f64))
}

/// The errors among `placed`, or every diagnostic when none is an error, in the order given,
/// each placed on its slide.
#[must_use]
pub fn build_errors(placed: &[PlacedDiagnostic]) -> Vec<BuildError> {
    shared::build_errors(placed, &SlidePlaces)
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
    use typecore_l10n::{Language, Localizer};
    use typeslides_registry::meta::AREAS;

    use super::*;
    use crate::RESOURCES;

    /// Every diagnostic code has a sentence of its own in every language, never the one the
    /// list falls back to, and every area a name of its own.
    #[test]
    fn every_code_and_every_area_has_its_own_text_in_every_language() {
        for language in [Language::Korean, Language::English] {
            let l10n = Localizer::new(language, &[&typecore_l10n::RESOURCES, &RESOURCES]);
            let text = |key, name, value: &str| {
                l10n.text_with(key, &Args::new().text(name, value))
                    .as_str()
                    .to_owned()
            };
            let fallback = text(VIEWER_DIAGNOSTIC, "code", "no-such-code");
            for code in Code::ALL {
                let sentence = l10n.message(&diagnostic_sentence(*code, 1));
                assert_ne!(
                    sentence.as_str(),
                    fallback,
                    "{language:?} {code:?} has no sentence"
                );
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

    /// What a design leaves out is counted as the diagnostic names it.
    #[test]
    fn a_design_that_leaves_content_out_is_told_with_how_much() {
        let left = Diagnostic::new(Code::DesignContentHidden, "").expected(["delta", "items[6]"]);
        let told = |language| {
            let l10n = Localizer::new(language, &[&typecore_l10n::RESOURCES, &RESOURCES]);
            let text = l10n.message(&SlidePlaces.sentence(&left));
            text.as_str().to_owned()
        };
        assert_eq!(
            told(Language::Korean),
            "내용 2개가 이 디자인에 표시되지 않습니다."
        );
        assert_eq!(
            told(Language::English),
            "2 items of content are not shown in this design."
        );
    }
}
