//! The viewer's copy rules (`viewer.md`, 「문구 규칙」), as checks over a text and over a
//! resource file's source. `copy.rs` runs them over every `.ftl` file and every message the
//! resources format; a test of a flow runs [`violations`] over the text the viewer showed.

#![allow(
    dead_code,
    reason = "shared by several test files, each of which uses part of it"
)]

use std::ops::RangeInclusive;

use typecore_l10n::Language;

/// Product names of other vendors. A screen text never names one.
const VENDORS: [&str; 7] = [
    "PowerPoint",
    "Office",
    "Word",
    "Microsoft",
    "MS",
    "파워포인트",
    "마이크로소프트",
];

/// Extensions of the files a message must not name (a source file, a resource file).
const FILE_EXTENSIONS: [&str; 11] = [
    "tsx", "ts", "jsx", "js", "rs", "json", "ftl", "toml", "lock", "xml", "rels",
];

/// Words that mark the text of an error as it prints.
const ERROR_SHAPES: [&str; 6] = [
    "Error:",
    "error:",
    "Exception",
    "panicked",
    "unwrap",
    "Option::",
];

/// Executable names a usage line states; a name of this kind is not a code name.
const EXECUTABLES: [&str; 1] = ["typeslides-viewer"];

/// What `text`, shown in `language`, breaks. `ignore` lists the values of the variables that
/// carry something a user wrote (a file name, a folder name): those are document content and
/// are removed before the text is read.
#[must_use]
pub fn violations(language: Language, text: &str, ignore: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    if text != text.trim() || text.contains("  ") || text.contains('\t') {
        found.push(format!("stray whitespace: {text:?}"));
    }
    // What a user wrote is content, not copy: a letter stands in for each such value.
    let mut stripped = text.to_owned();
    for value in ignore.iter().filter(|v| !v.is_empty()) {
        stripped = stripped.replace(value, "N");
    }
    let text = stripped.as_str();
    let mut add = |rule: &str| found.push(format!("{rule}: {text:?}"));

    if text.contains('\u{2014}') || text.contains('\u{2013}') {
        add("dash");
    }
    if text.contains('"') {
        add("straight double quote");
    }
    if text.chars().any(is_emoji) {
        add("emoji");
    }
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    // "By Word" names the unit a text is played in.
    let product = |i: usize| VENDORS.contains(&words[i]) && !words[..=i].ends_with(&["By", "Word"]);
    if (0..words.len()).any(product) {
        add("another vendor's product name");
    }
    match language {
        Language::Korean => {
            if text.contains('덱') {
                add("덱 (a deck is 프레젠테이션)");
            }
            if text.contains(['\u{201c}', '\u{201d}', '\u{2018}', '\u{2019}']) {
                add("curly quotes in Korean (names go in 「」)");
            }
            if text.contains("타입슬라이드") || text.contains("TypeSlides 뷰어") {
                add("the app name is not translated");
            }
        }
        Language::English | Language::Pseudo => {
            if words
                .iter()
                .any(|w| w.eq_ignore_ascii_case("deck") || w.eq_ignore_ascii_case("decks"))
            {
                add("deck (a deck is a presentation)");
            }
            if text.contains(['「', '」']) {
                add("Korean quotes in English (names go in “ ”)");
            }
            if text.chars().any(is_hangul) && language == Language::English {
                add("Korean text in English");
            }
        }
    }
    if names_a_file(text) {
        add("a file name");
    }
    if text.contains("::") || text.contains('`') || text.contains('\\') {
        add("a code name or a path");
    }
    if text.contains("/Users") || text.contains("~/") {
        add("a path");
    }
    if has_position(text) {
        add("a source position");
    }
    if has_path_slash(text) {
        add("a path or a code name with a slash");
    }
    if text
        .split_whitespace()
        .map(|t| t.trim_matches(|c: char| !c.is_alphanumeric()))
        .any(is_code_name)
    {
        add("a diagnostic code or a code name");
    }
    if ERROR_SHAPES.iter().any(|shape| text.contains(shape)) {
        add("an error's own text");
    }
    found
}

/// The Hangul syllables, in the order of their initial, vowel and final sound.
const SYLLABLES: RangeInclusive<char> = '\u{ac00}'..='\u{d7a3}';

fn is_hangul(c: char) -> bool {
    SYLLABLES.contains(&c) || ('\u{1100}'..='\u{11ff}').contains(&c)
}

fn is_emoji(c: char) -> bool {
    ('\u{1f000}'..='\u{1faff}').contains(&c) || ('\u{2600}'..='\u{27bf}').contains(&c)
}

/// A name with an extension of a source or resource file: `03.tsx`, `viewer.ftl`.
fn names_a_file(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        if *c != '.' || i == 0 {
            continue;
        }
        let before = chars[i - 1];
        if !(before.is_ascii_alphanumeric() || before == '_' || before == '-') {
            continue;
        }
        let tail: String = chars[i + 1..]
            .iter()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect();
        if FILE_EXTENSIONS.contains(&tail.as_str()) {
            return true;
        }
    }
    false
}

/// `16:4`: digits, a colon, digits. A time of day (`2:20`, `12:05`: one or two digits, a colon,
/// exactly two digits) is not one.
fn has_position(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    (0..chars.len()).any(|i| {
        if chars[i] != ':' || i == 0 || !chars[i - 1].is_ascii_digit() {
            return false;
        }
        let after: Vec<char> = chars[i + 1..]
            .iter()
            .take_while(|c| c.is_ascii_digit())
            .copied()
            .collect();
        if after.is_empty() {
            return false;
        }
        let before = chars[..i]
            .iter()
            .rev()
            .take_while(|c| c.is_ascii_digit())
            .count();
        let time_of_day = after.len() == 2 && before <= 2;
        !time_of_day
    })
}

/// A slash with a letter beside it and no space around it (`slides/03`); a fraction such as
/// `3/5` is not one, nor are two capitalized words one name offers (`Grow/Shrink`).
fn has_path_slash(text: &str) -> bool {
    let named = |word: &str| {
        word.starts_with(|c: char| c.is_ascii_uppercase())
            && word.chars().skip(1).all(|c| c.is_ascii_lowercase())
    };
    text.split_whitespace().any(|token| {
        let parts: Vec<&str> = token.split('/').collect();
        let pair = matches!(parts[..], [first, second] if named(first) && named(second));
        !pair
            && parts
                .windows(2)
                .any(|w| match (w[0].chars().next_back(), w[1].chars().next()) {
                    (Some(before), Some(after)) => {
                        before.is_ascii_alphabetic() || after.is_ascii_alphabetic()
                    }
                    _ => false,
                })
    })
}

/// A lower-case token joined by hyphens, as diagnostic codes (`prop-unknown`) and crate names
/// are written.
fn is_code_name(token: &str) -> bool {
    if EXECUTABLES.contains(&token) {
        return false;
    }
    token.contains('-')
        && token.len() >= 5
        && token
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && token.split('-').filter(|part| part.len() >= 2).count() >= 2
}

/// What a Korean resource's source line breaks that only the source shows: a particle (을/를,
/// 은/는, 이/가, 과/와, 으로/로) directly after a placeable or the quote that closes one.
/// A particle that varies with the value is the result of `JOSA`, which reads a number's
/// spoken final sound (`{ $number }{ JOSA($number, "을") }`); Fluent cannot choose it by the
/// last syllable of a name, so a name is followed by a fixed noun (「{ $file }」 파일을) or by a
/// particle that does not vary (에, 에서, 의, 도, 까지). A name in brackets right behind a noun
/// leaves the particle to that noun, whose last syllable it agrees with (글꼴({ $name })로).
#[must_use]
pub fn particle_after_placeable(source: &str) -> Vec<String> {
    const PARTICLES: [&str; 10] = ["으로", "은", "는", "이", "가", "을", "를", "과", "와", "로"];
    let mut found = Vec::new();
    for line in source.lines() {
        let mut rest = line;
        while let Some(at) = rest.find('}') {
            let mut after = &rest[at + 1..];
            let mut noun = None;
            if let Some(stripped) = after.strip_prefix('」') {
                after = stripped;
            } else if let Some(stripped) = after.strip_prefix(')') {
                after = stripped;
                noun = before_the_bracket(&line[..line.len() - rest.len() + at]);
            }
            if let Some(particle) = PARTICLES.iter().find(|p| after.starts_with(**p)) {
                // A particle that begins a longer word (「이 필요」 has a space, 「가능」 and
                // 「로그」 do not follow a variable) is not one.
                let next = after[particle.len()..].chars().next();
                let stands = next.is_none_or(|c| !is_hangul(c));
                if stands && !noun.is_some_and(|last| agrees(particle, last)) {
                    found.push(format!("particle {particle:?} after a placeable: {line}"));
                }
            }
            rest = &rest[at + 1..];
        }
    }
    found
}

/// The last syllable of the noun right before the bracket that `text` leaves open; none where no
/// Hangul syllable stands there.
fn before_the_bracket(text: &str) -> Option<char> {
    let (before, _) = text.rsplit_once('(')?;
    before.chars().next_back().filter(|c| SYLLABLES.contains(c))
}

/// Whether `particle` is the member of its pair that follows a word ending in `last`: 으로 after a
/// final consonant other than ㄹ and 로 after any other sound, the rest by whether there is one.
fn agrees(particle: &str, last: char) -> bool {
    const FINALS: u32 = 28;
    const RIEUL: u32 = 8;
    let last = (u32::from(last) - u32::from(*SYLLABLES.start())) % FINALS;
    match particle {
        "은" | "이" | "을" | "과" => last != 0,
        "는" | "가" | "를" | "와" => last == 0,
        "으로" => last != 0 && last != RIEUL,
        "로" => last == 0 || last == RIEUL,
        _ => false,
    }
}

/// The pairs `JOSA` takes, by their first member.
const JOSA_PAIRS: [&str; 10] = ["을", "를", "이", "가", "은", "는", "과", "와", "으로", "로"];

/// What a use of `JOSA` breaks: it stands directly after the placeable of the value it reads
/// (`{ $number }{ JOSA($number, "을") }`), and names one of the five pairs.
#[must_use]
pub fn josa_follows_its_value(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    for line in source.lines() {
        let mut from = 0;
        while let Some(at) = line[from..].find("{ JOSA(") {
            let start = from + at;
            let call = &line[start + "{ JOSA(".len()..];
            let end = call.find(") }").unwrap_or(call.len());
            let (value, pair) = call[..end].split_once(',').unwrap_or((&call[..end], ""));
            let value = value.trim();
            let pair = pair.trim().trim_matches('"');
            let before = line[..start].trim_end_matches(' ');
            let placeable = format!("{{ {value} }}");
            if !value.starts_with('$')
                || !before.ends_with(&placeable)
                || line[..start].ends_with(" ")
            {
                found.push(format!(
                    "JOSA does not follow the placeable of {value}: {line}"
                ));
            }
            if !JOSA_PAIRS.contains(&pair) {
                found.push(format!("JOSA names no particle pair ({pair:?}): {line}"));
            }
            from = start + 1;
        }
    }
    found
}

#[cfg(test)]
mod position_tests {
    use super::{has_path_slash, has_position};

    #[test]
    fn two_words_of_a_name_are_not_a_path() {
        assert!(!has_path_slash("Grow/Shrink"));
        assert!(!has_path_slash("3/5"));
        assert!(!has_path_slash("and / or"));
        assert!(has_path_slash("in slides/03"));
        assert!(has_path_slash("Slides/Title/One"));
        assert!(has_path_slash("Slides/intro.tsx"));
    }

    #[test]
    fn a_time_of_day_is_not_a_source_position() {
        assert!(!has_position("오늘 오후 2:20"));
        assert!(!has_position("Today 12:05 PM"));
        assert!(has_position("main.rs 16:4"));
        assert!(has_position("line 120:7"));
        assert!(has_position("at 3:2"));
    }
}
