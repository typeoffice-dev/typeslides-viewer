//! The text the web page shows before the viewer runs is the viewer's own: what
//! `scripts/page-text.py` writes into the page (scripts/build-web.sh) is, for every supported
//! language and every `viewer-web-loading-*` and `viewer-web-startup-*` message and attribute,
//! the text the viewer's localizer gives it, its variables left as `{name}` for the page to fill;
//! and the page falls back to the localizer's fallback language.

use crate::typecore;

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use serde_json::Value;
use typecore_l10n::{Args, FALLBACK, Key, Language, Localizer, Message};
use typeslides_viewer::resources;

/// The page's variables, filled with their own `{name}` so the localizer's text can be
/// compared with the page's pattern.
const VARIABLES: [&str; 3] = ["received", "total", "percent"];

fn page_text() -> Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = Command::new("python3")
        .arg("-I")
        .arg(root.join("scripts/page-text.py"))
        .arg(root.join("crates/typeslides-viewer/strings"))
        .arg(typecore::crate_dir("typecore-l10n").join("src/lib.rs"))
        .args(["viewer-web-loading-", "viewer-web-startup-"])
        .output()
        .expect("python3 runs");
    assert!(
        out.status.success(),
        "page-text.py: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).expect("page-text.py writes JSON")
}

#[test]
fn the_page_text_is_the_viewers_text_in_every_language() {
    let page = page_text();
    assert_eq!(page["fallback"], FALLBACK.tag());
    let languages: Vec<&str> = page["languages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l.as_str().unwrap())
        .collect();
    let mut wanted: Vec<&str> = Language::CHOOSABLE.iter().map(|l| l.tag()).collect();
    wanted.sort_unstable();
    assert_eq!(languages, wanted, "every supported language, nothing else");

    let mut args = Args::new();
    for name in VARIABLES {
        let filled: &'static str = Box::leak(format!("{{{name}}}").into_boxed_str());
        args = args.text(name, filled);
    }
    for language in Language::CHOOSABLE {
        let localizer = Localizer::new(language, &resources());
        let texts: BTreeMap<String, String> =
            serde_json::from_value(page["text"][language.tag()].clone()).unwrap();
        assert!(texts.len() >= 9, "{}: {texts:?}", language.tag());
        for (key, pattern) in &texts {
            let leaked: &'static str = Box::leak(key.clone().into_boxed_str());
            let key = match leaked.split_once('.') {
                Some((id, attribute)) => Key::attribute(id, attribute),
                None => Key::message(leaked),
            };
            let own = localizer.message(&Message::new(key, args.clone()));
            assert_eq!(own.as_str(), pattern, "{} {key}", language.tag());
        }
    }
}
