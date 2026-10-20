//! The copy rules and the language coverage of C3: every `.ftl` file the workspace ships and
//! every message the resources format, in both languages, with the values a screen fills the
//! variables with. The rules are `viewer.md`'s 「문구 규칙」; `support/copy_rules.rs` holds them.

use std::collections::BTreeMap;
use std::path::Path;

use slideglance_l10n::{Args, Key, Language, Localizer, Message, SUPPORTED};
use slideglance_l10n_build::{FtlFile, check_tree, declared, read_strings, strings_folders};
use slideglance_viewer::{keys, resources};

#[path = "support/copy_rules.rs"]
mod copy_rules;

/// What a screen puts in a variable, by the variable's name: a number, a name a user wrote
/// (shown as given), or a sentence of `errors.ftl`. A variable not named here is refused,
/// which is how a `$path` or `$error` slot is kept out of the resources.
enum Fill {
    Number,
    Text(&'static str),
    Reason,
    Axis,
}

const NAME: &str = "SampleName";
const FILE: &str = "SampleFile";
const FOLDER: &str = "SampleFolder";
const FONT: &str = "SampleFont";
const VALUE: &str = "SampleValue";
const SLIDES: &str = "4, 9";
const VERSION: &str = "1.0.0";
const COMMIT: &str = "a1b2c3d";

/// The values of the variables that carry what a user wrote or a version: content, not copy.
const CONTENT: [&str; 8] = [NAME, FILE, FOLDER, FONT, VALUE, SLIDES, VERSION, COMMIT];

fn fill(variable: &str) -> Option<Fill> {
    Some(match variable {
        "number" | "count" | "index" | "percent" | "size" | "kinds" | "received" | "total"
        | "done" => Fill::Number,
        "name" => Fill::Text(NAME),
        "file" => Fill::Text(FILE),
        "folder" => Fill::Text(FOLDER),
        "replacement" => Fill::Text(FONT),
        "value" => Fill::Text(VALUE),
        "slides" | "pages" | "text_pages" | "svg_pages" => Fill::Text(SLIDES),
        "version" => Fill::Text(VERSION),
        "commit" => Fill::Text(COMMIT),
        "reason" => Fill::Reason,
        "axis" => Fill::Axis,
        _ => return None,
    })
}

/// The `strings` folders the apps ship: a folder under a `tests` directory holds the text a
/// crate's own tests draw with, not copy.
fn shipped_folders() -> Vec<std::path::PathBuf> {
    strings_folders(&workspace())
        .unwrap()
        .into_iter()
        .filter(|f| !f.components().any(|c| c.as_os_str() == "tests"))
        .collect()
}

fn workspace() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every `en` message and attribute of every `strings` folder: its key, with the variables
/// it uses.
fn keys_of_workspace() -> Vec<(Key, Vec<String>)> {
    let mut out = Vec::new();
    for folder in shipped_folders() {
        for file in read_strings(&folder)
            .unwrap()
            .into_iter()
            .filter(|f| f.lang == "en")
        {
            let declared = declared(&file.path, &file.text).unwrap();
            for (id, d) in declared.iter().filter(|(id, _)| !id.starts_with('-')) {
                let id: &'static str = Box::leak(id.clone().into_boxed_str());
                let variables: Vec<String> = d.variables.iter().cloned().collect();
                if d.value {
                    out.push((Key::message(id), variables.clone()));
                }
                for a in &d.attributes {
                    let a: &'static str = Box::leak(a.clone().into_boxed_str());
                    out.push((Key::attribute(id, a), variables.clone()));
                }
            }
        }
    }
    out
}

/// The arguments for `variables`, a number being `number` on every one.
fn args_for(key: Key, variables: &[String], number: f64) -> Args {
    let mut args = Args::new();
    for variable in variables {
        let name: &'static str = Box::leak(variable.clone().into_boxed_str());
        match fill(variable) {
            Some(Fill::Number) => args = args.number(name, number),
            Some(Fill::Text(text)) => args = args.text(name, text),
            Some(Fill::Reason) => {
                args = args.message(name, Message::from(keys::VIEWER_REASON_UNKNOWN));
            }
            Some(Fill::Axis) => {
                args = args.message(name, Message::from(keys::VIEWER_VARIANTS_AXIS_SIZE));
            }
            None => panic!(
                "`{key}` takes `${variable}`, which a screen text may not take: a variable \
                 carries a number, a name a user wrote or a reason sentence, never a path, an \
                 error or a position (add it to `fill` only when it is one of those)"
            ),
        }
    }
    args
}

fn localizer(language: Language) -> Localizer {
    Localizer::new(language, &resources())
}

#[test]
fn the_workspace_ships_the_viewers_resources_in_every_supported_language() {
    let folders = shipped_folders();
    let owners: Vec<_> = folders
        .iter()
        .filter_map(|f| f.parent()?.file_name()?.to_str())
        .collect();
    assert!(owners.contains(&"slideglance-viewer"), "{owners:?}");
    assert!(owners.contains(&"slideglance-l10n"), "{owners:?}");
    let problems = check_tree(&workspace(), &SUPPORTED).unwrap();
    assert!(
        problems.is_empty(),
        "{}",
        problems
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[test]
fn every_key_has_its_own_text_in_every_supported_language() {
    let keys = keys_of_workspace();
    assert!(keys.len() > 100, "{} keys", keys.len());
    for language in [Language::Korean, Language::English] {
        let l10n = localizer(language);
        for (key, variables) in &keys {
            let text = l10n.text_with(*key, &args_for(*key, variables, 3.0));
            assert_ne!(
                text.as_str(),
                key.to_string(),
                "{key} has no text in {language:?}"
            );
        }
        assert!(
            l10n.misses().is_empty(),
            "{language:?}: {:?}",
            l10n.misses()
        );
    }
}

#[test]
fn the_copy_rules_hold_for_every_message_in_both_languages() {
    let keys = keys_of_workspace();
    let mut found = Vec::new();
    for (key, variables) in &keys {
        for number in [1.0, 3.0] {
            for language in [Language::Korean, Language::English] {
                let text = localizer(language)
                    .text_with(*key, &args_for(*key, variables, number))
                    .to_string();
                // The measurement symbols of the unit names are not copy: an inch is `"`.
                let symbol = key.id().starts_with("unit-");
                for v in copy_rules::violations(language, &text, &CONTENT)
                    .into_iter()
                    .filter(|v| !(symbol && v.starts_with("straight double quote")))
                {
                    found.push(format!("{key} ({language:?}): {v}"));
                }
            }
        }
    }
    found.sort();
    found.dedup();
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// A sentence ends with a period and a title does not, in both languages alike; a Korean
/// text that ends in a polite verb without one is a title, and its key says so.
#[test]
fn a_sentence_ends_with_a_period_and_a_title_does_not() {
    let (ko, en) = (localizer(Language::Korean), localizer(Language::English));
    let mut found = Vec::new();
    for (key, variables) in keys_of_workspace() {
        let args = args_for(key, &variables, 3.0);
        let (ko, en) = (ko.text_with(key, &args), en.text_with(key, &args));
        let (ko, en) = (ko.as_str(), en.as_str());
        let period = |s: &str| s.ends_with('.');
        if period(ko) != period(en) {
            found.push(format!("{key}: the final period differs: {ko:?} / {en:?}"));
        }
        let title = (key.attribute_name().is_none() && key.id().ends_with("-title"))
            || key.attribute_name() == Some("title");
        if !period(ko) && ko.ends_with("니다") && !title {
            found.push(format!(
                "{key}: ends in a verb without a period but is not a `-title`: {ko:?}"
            ));
        }
        if title && period(ko) {
            found.push(format!("{key}: a title has no final period: {ko:?}"));
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// A particle directly after a variable cannot agree with every value the variable takes.
#[test]
fn no_korean_particle_follows_a_variable_directly() {
    let mut found = Vec::new();
    for folder in shipped_folders() {
        for file in read_strings(&folder).unwrap() {
            if file.lang == "ko" {
                found.extend(
                    copy_rules::particle_after_variable(&file.text)
                        .into_iter()
                        .map(|v| format!("{}: {v}", file.path.display())),
                );
            }
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// Each file of a language is written in that language: the Korean files hold Korean, and
/// the English files hold none.
#[test]
fn each_language_folder_is_written_in_its_language() {
    let files: Vec<FtlFile> = shipped_folders()
        .iter()
        .flat_map(|f| read_strings(f).unwrap())
        .collect();
    let mut hangul: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    for f in &files {
        let count = f
            .text
            .lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .flat_map(str::chars)
            .filter(|c| ('\u{ac00}'..='\u{d7a3}').contains(c))
            .count();
        hangul.insert((f.lang.as_str(), f.name.as_str()), count);
    }
    for ((lang, name), count) in &hangul {
        match *lang {
            "en" => assert_eq!(*count, 0, "en/{name} holds Korean text"),
            "ko" => assert!(*count > 0, "ko/{name} holds no Korean text"),
            _ => {}
        }
    }
}
