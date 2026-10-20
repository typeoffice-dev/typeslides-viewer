//! The viewer's copy rules (`viewer.md`, 「문구 규칙」), as checks over a text and over a
//! resource file's source. `copy.rs` runs them over every `.ftl` file and every message the
//! resources format; a test of a flow runs [`violations`] over the text the viewer showed.

#![allow(
    dead_code,
    reason = "shared by several test files, each of which uses part of it"
)]

use slideglance_l10n::Language;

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
const EXECUTABLES: [&str; 1] = ["slideglance-viewer"];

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
    if words.iter().any(|w| VENDORS.contains(w)) {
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
            if text.contains("슬라이드글랜스") || text.contains("SlideGlance 뷰어") {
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

fn is_hangul(c: char) -> bool {
    ('\u{ac00}'..='\u{d7a3}').contains(&c) || ('\u{1100}'..='\u{11ff}').contains(&c)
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

/// `16:4`: digits, a colon, digits.
fn has_position(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    chars
        .windows(3)
        .any(|w| w[0].is_ascii_digit() && w[1] == ':' && w[2].is_ascii_digit())
}

/// A slash with a letter beside it and no space around it (`slides/03`); a fraction such as
/// `3/5` is not one.
fn has_path_slash(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    chars.iter().enumerate().any(|(i, c)| {
        *c == '/'
            && i > 0
            && i + 1 < chars.len()
            && !chars[i - 1].is_whitespace()
            && !chars[i + 1].is_whitespace()
            && (chars[i - 1].is_ascii_alphabetic() || chars[i + 1].is_ascii_alphabetic())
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
/// 은/는, 이/가, 과/와, 으로/로) directly after a variable or the quote that closes one.
/// Fluent cannot choose a particle by the last syllable of a value, so the text follows a
/// variable with a fixed noun (「{ $file }」 파일을) or a particle that does not depend on it
/// (에, 에서, 의).
#[must_use]
pub fn particle_after_variable(source: &str) -> Vec<String> {
    const PARTICLES: [&str; 10] = ["으로", "은", "는", "이", "가", "을", "를", "과", "와", "로"];
    let mut found = Vec::new();
    for line in source.lines() {
        let mut rest = line;
        while let Some(at) = rest.find('}') {
            let mut after = &rest[at + 1..];
            if let Some(stripped) = after.strip_prefix('」').or_else(|| after.strip_prefix(')')) {
                after = stripped;
            }
            if let Some(particle) = PARTICLES.iter().find(|p| after.starts_with(**p)) {
                // A particle that begins a longer word (「이 필요」 has a space, 「가능」 and
                // 「로그」 do not follow a variable) is not one.
                let next = after[particle.len()..].chars().next();
                if next.is_none_or(|c| !is_hangul(c)) {
                    found.push(format!("particle {particle:?} after a variable: {line}"));
                }
            }
            rest = &rest[at + 1..];
        }
    }
    found
}
