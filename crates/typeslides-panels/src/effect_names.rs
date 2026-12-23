//! What screens call the options an effect component takes and the values of their closed lists,
//! by the names a deck's source gives them.

use typecore_l10n::{Key, Localizer, ScreenText};

use crate::keys::{
    VIEWER_ANIMATIONS_ACCEL, VIEWER_ANIMATIONS_ACCEL__DESCRIPTION, VIEWER_ANIMATIONS_AMOUNT,
    VIEWER_ANIMATIONS_AMOUNT__DESCRIPTION, VIEWER_ANIMATIONS_AUTO_REVERSE,
    VIEWER_ANIMATIONS_AUTO_REVERSE__DESCRIPTION, VIEWER_ANIMATIONS_BUILD,
    VIEWER_ANIMATIONS_BUILD__DESCRIPTION, VIEWER_ANIMATIONS_BUILD_LETTER,
    VIEWER_ANIMATIONS_BUILD_OBJECT, VIEWER_ANIMATIONS_BUILD_PARAGRAPH,
    VIEWER_ANIMATIONS_BUILD_WORD, VIEWER_ANIMATIONS_BY, VIEWER_ANIMATIONS_BY__DESCRIPTION,
    VIEWER_ANIMATIONS_COLOR, VIEWER_ANIMATIONS_COLOR__DESCRIPTION, VIEWER_ANIMATIONS_DECEL,
    VIEWER_ANIMATIONS_DECEL__DESCRIPTION, VIEWER_ANIMATIONS_DELAY,
    VIEWER_ANIMATIONS_DELAY__DESCRIPTION, VIEWER_ANIMATIONS_DURATION,
    VIEWER_ANIMATIONS_DURATION__DESCRIPTION, VIEWER_ANIMATIONS_FROM,
    VIEWER_ANIMATIONS_FROM__DESCRIPTION, VIEWER_ANIMATIONS_GAP, VIEWER_ANIMATIONS_GAP__DESCRIPTION,
    VIEWER_ANIMATIONS_KEPT, VIEWER_ANIMATIONS_KEPT__DESCRIPTION, VIEWER_ANIMATIONS_MARKS,
    VIEWER_ANIMATIONS_MARKS__DESCRIPTION, VIEWER_ANIMATIONS_PATH,
    VIEWER_ANIMATIONS_PATH__DESCRIPTION, VIEWER_ANIMATIONS_PRESET,
    VIEWER_ANIMATIONS_PRESET__DESCRIPTION, VIEWER_ANIMATIONS_REPEAT,
    VIEWER_ANIMATIONS_REPEAT__DESCRIPTION, VIEWER_ANIMATIONS_REPEAT_NEXT_CLICK,
    VIEWER_ANIMATIONS_REPEAT_SLIDE_END, VIEWER_ANIMATIONS_REWIND,
    VIEWER_ANIMATIONS_REWIND__DESCRIPTION, VIEWER_ANIMATIONS_SIDE_BOTTOM,
    VIEWER_ANIMATIONS_SIDE_LEFT, VIEWER_ANIMATIONS_SIDE_RIGHT, VIEWER_ANIMATIONS_SIDE_TOP,
    VIEWER_ANIMATIONS_SIZE, VIEWER_ANIMATIONS_SIZE__DESCRIPTION, VIEWER_ANIMATIONS_SPEED,
    VIEWER_ANIMATIONS_SPEED__DESCRIPTION, VIEWER_ANIMATIONS_START,
    VIEWER_ANIMATIONS_START__DESCRIPTION, VIEWER_ANIMATIONS_START_AFTER,
    VIEWER_ANIMATIONS_START_CLICK, VIEWER_ANIMATIONS_START_WITH, VIEWER_ANIMATIONS_TARGET,
    VIEWER_ANIMATIONS_TARGET__DESCRIPTION, VIEWER_ANIMATIONS_TRIGGER,
    VIEWER_ANIMATIONS_TRIGGER__DESCRIPTION,
};

/// What a screen shows for an option of an effect.
#[derive(Clone, Debug)]
pub struct EffectPropText {
    pub name: ScreenText,
    /// What the option does, for a tooltip or a screen reader.
    pub description: ScreenText,
}

/// The texts of `prop`, an option an effect component takes; none for a name no effect takes.
#[must_use]
pub fn effect_prop_text(prop: &str, l10n: &Localizer) -> Option<EffectPropText> {
    let (name, description) = match prop {
        "target" => (
            VIEWER_ANIMATIONS_TARGET,
            VIEWER_ANIMATIONS_TARGET__DESCRIPTION,
        ),
        "start" => (
            VIEWER_ANIMATIONS_START,
            VIEWER_ANIMATIONS_START__DESCRIPTION,
        ),
        "trigger" => (
            VIEWER_ANIMATIONS_TRIGGER,
            VIEWER_ANIMATIONS_TRIGGER__DESCRIPTION,
        ),
        "duration" => (
            VIEWER_ANIMATIONS_DURATION,
            VIEWER_ANIMATIONS_DURATION__DESCRIPTION,
        ),
        "delay" => (
            VIEWER_ANIMATIONS_DELAY,
            VIEWER_ANIMATIONS_DELAY__DESCRIPTION,
        ),
        "from" => (VIEWER_ANIMATIONS_FROM, VIEWER_ANIMATIONS_FROM__DESCRIPTION),
        "repeat" => (
            VIEWER_ANIMATIONS_REPEAT,
            VIEWER_ANIMATIONS_REPEAT__DESCRIPTION,
        ),
        "autoReverse" => (
            VIEWER_ANIMATIONS_AUTO_REVERSE,
            VIEWER_ANIMATIONS_AUTO_REVERSE__DESCRIPTION,
        ),
        "rewind" => (
            VIEWER_ANIMATIONS_REWIND,
            VIEWER_ANIMATIONS_REWIND__DESCRIPTION,
        ),
        "accel" => (
            VIEWER_ANIMATIONS_ACCEL,
            VIEWER_ANIMATIONS_ACCEL__DESCRIPTION,
        ),
        "decel" => (
            VIEWER_ANIMATIONS_DECEL,
            VIEWER_ANIMATIONS_DECEL__DESCRIPTION,
        ),
        "speed" => (
            VIEWER_ANIMATIONS_SPEED,
            VIEWER_ANIMATIONS_SPEED__DESCRIPTION,
        ),
        "build" => (
            VIEWER_ANIMATIONS_BUILD,
            VIEWER_ANIMATIONS_BUILD__DESCRIPTION,
        ),
        "gap" => (VIEWER_ANIMATIONS_GAP, VIEWER_ANIMATIONS_GAP__DESCRIPTION),
        "by" => (VIEWER_ANIMATIONS_BY, VIEWER_ANIMATIONS_BY__DESCRIPTION),
        "size" => (VIEWER_ANIMATIONS_SIZE, VIEWER_ANIMATIONS_SIZE__DESCRIPTION),
        "amount" => (
            VIEWER_ANIMATIONS_AMOUNT,
            VIEWER_ANIMATIONS_AMOUNT__DESCRIPTION,
        ),
        "color" => (
            VIEWER_ANIMATIONS_COLOR,
            VIEWER_ANIMATIONS_COLOR__DESCRIPTION,
        ),
        "path" => (VIEWER_ANIMATIONS_PATH, VIEWER_ANIMATIONS_PATH__DESCRIPTION),
        "preset" => (
            VIEWER_ANIMATIONS_PRESET,
            VIEWER_ANIMATIONS_PRESET__DESCRIPTION,
        ),
        "marks" => (
            VIEWER_ANIMATIONS_MARKS,
            VIEWER_ANIMATIONS_MARKS__DESCRIPTION,
        ),
        "effect" => (VIEWER_ANIMATIONS_KEPT, VIEWER_ANIMATIONS_KEPT__DESCRIPTION),
        _ => return None,
    };
    Some(EffectPropText {
        name: l10n.text(name),
        description: l10n.text(description),
    })
}

/// The name of `value` among the values of a closed list the options of effects take; none for
/// any other value.
#[must_use]
pub fn effect_value_text(value: &str, l10n: &Localizer) -> Option<ScreenText> {
    let key: Key = match value {
        "onClick" => VIEWER_ANIMATIONS_START_CLICK,
        "withPrevious" => VIEWER_ANIMATIONS_START_WITH,
        "afterPrevious" => VIEWER_ANIMATIONS_START_AFTER,
        "top" => VIEWER_ANIMATIONS_SIDE_TOP,
        "right" => VIEWER_ANIMATIONS_SIDE_RIGHT,
        "bottom" => VIEWER_ANIMATIONS_SIDE_BOTTOM,
        "left" => VIEWER_ANIMATIONS_SIDE_LEFT,
        "untilNextClick" => VIEWER_ANIMATIONS_REPEAT_NEXT_CLICK,
        "untilSlideEnd" => VIEWER_ANIMATIONS_REPEAT_SLIDE_END,
        "object" => VIEWER_ANIMATIONS_BUILD_OBJECT,
        "paragraph" => VIEWER_ANIMATIONS_BUILD_PARAGRAPH,
        "word" => VIEWER_ANIMATIONS_BUILD_WORD,
        "letter" => VIEWER_ANIMATIONS_BUILD_LETTER,
        _ => return None,
    };
    Some(l10n.text(key))
}

#[cfg(test)]
mod tests {
    use typecore_l10n::Language;
    use typeslides_registry::meta::{Category, PropSource, Tier};
    use typeslides_registry::{PRESENTATION_COMPONENTS, Registry};

    use super::*;
    use crate::RESOURCES;

    /// Every option of every effect component, and every value of a closed list it takes, has
    /// its text in every language.
    #[test]
    fn every_option_of_an_effect_and_its_values_have_texts_in_every_language() {
        let effects: Vec<_> = Registry::new(&PRESENTATION_COMPONENTS)
            .metas()
            .into_iter()
            .filter(|m| {
                m.category == Category::Animation
                    && m.tier != Tier::Primitive
                    && m.expands_to.is_none()
            })
            .collect();
        assert!(effects.iter().any(|m| m.name == "Fade"));
        for language in [Language::Korean, Language::English] {
            let l10n = Localizer::new(language, &[&RESOURCES]);
            for effect in &effects {
                let PropSource::Declared(props) = effect.props else {
                    panic!("{} declares its options", effect.name);
                };
                for prop in props {
                    let place = format!("{language:?} {} {}", effect.name, prop.name);
                    let text = effect_prop_text(prop.name, &l10n)
                        .unwrap_or_else(|| panic!("{place} has no text"));
                    assert!(!text.name.as_str().is_empty(), "{place}");
                    assert!(!text.description.as_str().is_empty(), "{place}");
                    for value in prop.ts.values() {
                        assert!(
                            effect_value_text(value, &l10n).is_some_and(|t| !t.as_str().is_empty()),
                            "{place} {value} has no text"
                        );
                    }
                }
            }
        }
    }
}
