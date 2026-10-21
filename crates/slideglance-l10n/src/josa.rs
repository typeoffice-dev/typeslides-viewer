//! The Fluent function `JOSA($value, "을")`: the Korean particle that agrees with how a number
//! is spoken. The second argument names the pair (either member): 을/를, 이/가, 은/는, 과/와,
//! 으로/로.
//!
//! The final sound of a number is its last digit's (0 영, 1 일, 2 이, 3 삼, 4 사, 5 오, 6 육,
//! 7 칠, 8 팔, 9 구); a number ending in zeros ends in the unit its last non-zero group
//! closes with (10 십, 100 백, 1000 천, then 만, 억, 조 and 경 for each four digits more).
//! 으로/로 takes 로 after a vowel and after ㄹ (일, 칠, 팔).
//!
//! A value that is text (a list such as `4, 9`) is read by its last number. Text that holds no
//! digit has no spoken final sound the function can know, so it yields no particle: a name a
//! user wrote takes a fixed noun in the resource, and the particle follows the noun.

use std::borrow::Cow;

use fluent_bundle::{FluentArgs, FluentValue};

/// How the last sound of a spoken number ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// A vowel.
    Vowel,
    /// ㄹ.
    Rieul,
    /// Any other final consonant.
    Consonant,
}

/// The ending of the number `digits` (decimal digits, no sign) when spoken.
fn ending_of(digits: &str) -> Ending {
    let digits = digits.trim_start_matches('0');
    if digits.is_empty() {
        // 영.
        return Ending::Consonant;
    }
    let zeros = digits.len() - digits.trim_end_matches('0').len();
    if zeros == 0 {
        return match digits.as_bytes()[digits.len() - 1] {
            b'1' | b'7' | b'8' => Ending::Rieul,
            b'2' | b'4' | b'5' | b'9' => Ending::Vowel,
            _ => Ending::Consonant,
        };
    }
    match zeros {
        // 십 백 천.
        1..=3 => Ending::Consonant,
        // 만 억 조 경: the unit of the lowest group that holds a digit.
        _ => match zeros / 4 {
            // 조, 해, 자.
            3 | 5 | 6 => Ending::Vowel,
            // 만, 억, 경 and 양 end in a consonant.
            _ => Ending::Consonant,
        },
    }
}

/// The ending of the last number in `text`, or `None` when it holds no digit.
fn ending_of_text(text: &str) -> Option<Ending> {
    let end = text.rfind(|c: char| c.is_ascii_digit())? + 1;
    let start = text[..end]
        .rfind(|c: char| !c.is_ascii_digit())
        .map_or(0, |at| at + 1);
    Some(ending_of(&text[start..end]))
}

/// The ending of `value` when spoken: an integer by its digits, a fraction by its last digit.
fn ending_of_number(value: f64) -> Option<Ending> {
    if !value.is_finite() {
        return None;
    }
    ending_of_text(&value.abs().to_string())
}

/// The member of the pair `particle` names that agrees with `ending`, or `None` when
/// `particle` is not a member of a pair.
fn pick(particle: &str, ending: Ending) -> Option<&'static str> {
    let consonant = ending != Ending::Vowel;
    Some(match particle {
        "을" | "를" => {
            if consonant {
                "을"
            } else {
                "를"
            }
        }
        "이" | "가" => {
            if consonant {
                "이"
            } else {
                "가"
            }
        }
        "은" | "는" => {
            if consonant {
                "은"
            } else {
                "는"
            }
        }
        "과" | "와" => {
            if consonant {
                "과"
            } else {
                "와"
            }
        }
        "으로" | "로" => match ending {
            Ending::Consonant => "으로",
            Ending::Vowel | Ending::Rieul => "로",
        },
        _ => return None,
    })
}

/// The particle of the pair `particle` that follows `value` when it is spoken, for a number.
#[must_use]
pub fn particle_for_number(value: f64, particle: &str) -> Option<&'static str> {
    pick(particle, ending_of_number(value)?)
}

/// The particle of the pair `particle` that follows the last number written in `text`.
#[must_use]
pub fn particle_for_text(text: &str, particle: &str) -> Option<&'static str> {
    pick(particle, ending_of_text(text)?)
}

/// `JOSA($value, "을")` for a bundle.
pub(crate) fn function<'a>(positional: &[FluentValue<'a>], _named: &FluentArgs) -> FluentValue<'a> {
    let (Some(value), Some(FluentValue::String(pair))) = (positional.first(), positional.get(1))
    else {
        return FluentValue::Error;
    };
    let chosen = match value {
        FluentValue::Number(n) => particle_for_number(n.value, pair),
        FluentValue::String(text) => particle_for_text(text, pair),
        _ => None,
    };
    match chosen {
        Some(particle) => FluentValue::String(Cow::Borrowed(particle)),
        None => FluentValue::Error,
    }
}
