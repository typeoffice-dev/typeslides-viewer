//! The copy rules and the language coverage of C3: every `.ftl` file the workspace ships and
//! every message the resources format, in both languages, with the values a screen fills the
//! variables with. The rules are `viewer.md`'s 「문구 규칙」; `support/copy_rules.rs` holds them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

#[allow(
    clippy::disallowed_types,
    reason = "the glyph check asks the UI fonts by face, as no widget does"
)]
use egui::FontId;
use egui::{FontDefinitions, FontFamily, RawInput};
use typecore_look::fonts::{bold, ui_fonts};

use typecore_l10n::keys::DATE_YESTERDAY;
use typecore_l10n::{Args, Key, Language, Localizer, Message, SUPPORTED};
use typecore_l10n_build::{FtlFile, check_tree, declared, read_strings, strings_folders};
use typeslides_viewer::{keys, resources};

use crate::common;
use crate::copy_rules;

/// What a screen puts in a variable, by the variable's name: a number, a name a user wrote
/// (shown as given), or a sentence of `errors.ftl`. A variable not named here is refused,
/// which is how a `$path` or `$error` slot is kept out of the resources.
enum Fill {
    Number,
    /// A date as the UI language writes it.
    Date,
    Text(&'static str),
    Reason,
    Axis,
    /// Where a font set is downloaded from, as `viewer-fonts-place-*` write it.
    Place,
}

const NAME: &str = "SampleName";
/// The bold lead a message bar puts before its sentence: another message's title.
const LEAD: &str = "SampleLead";
const FILE: &str = "SampleFile";
const FOLDER: &str = "SampleFolder";
const FONT: &str = "SampleFont";
const VALUE: &str = "SampleValue";
const SLIDES: &str = "4, 9";
const ADDRESS: &str = "https://sample.example.org/fonts/";
const REPO: &str = "sample/fonts";
const LINES: &str = "https://sample.example.org/fonts/";
const VERSION: &str = "1.0.0";
const COMMIT: &str = "a1b2c3d";
/// The names of the libraries that use another one, as the license list writes them.
const NAMES: &str = "SampleLibrary, OtherLibrary";
/// A command's keys as the shortcuts page and a tooltip write them: the table's key names in
/// the UI language, joined.
const KEYS: &str = "⇧⌘E · Esc";

/// The values of the variables that carry what a user wrote or a version: content, not copy.
const CONTENT: [&str; 12] = [
    NAME, FILE, FOLDER, FONT, VALUE, SLIDES, VERSION, COMMIT, NAMES, ADDRESS, REPO, LINES,
];

fn fill(variable: &str) -> Option<Fill> {
    Some(match variable {
        "number" | "count" | "index" | "percent" | "size" | "kinds" | "received" | "total"
        | "more" | "done" | "meridiem" | "hour" | "month" | "day" | "year" | "saturation"
        | "brightness" | "times" => Fill::Number,
        "minute" => Fill::Text("05"),
        // A length of time in minutes and seconds.
        "time" => Fill::Text("00:05"),
        "name" | "author" | "bookmark" => Fill::Text(NAME),
        "file" | "files" => Fill::Text(FILE),
        "folder" => Fill::Text(FOLDER),
        "replacement" | "family" => Fill::Text(FONT),
        "value" => Fill::Text(VALUE),
        "slides" | "pages" | "text_pages" | "svg_pages" => Fill::Text(SLIDES),
        "version" => Fill::Text(VERSION),
        "commit" => Fill::Text(COMMIT),
        "names" => Fill::Text(NAMES),
        "lead" => Fill::Text(LEAD),
        "set" => Fill::Text("sans-jp"),
        // A domain, never a path or a file: the address stops at the host.
        "address" | "addresses" => Fill::Text(ADDRESS),
        "repo" => Fill::Text(REPO),
        "place" | "first" => Fill::Place,
        // Select a sentence or a name by a diagnostic's code or an element's area, and are
        // never shown themselves.
        "code" => Fill::Text("part-invalid"),
        "area" => Fill::Text("chart"),
        "keys" => Fill::Text(KEYS),
        "date" => Fill::Date,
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
            Some(Fill::Date) => {
                args = args.message(name, Message::from(DATE_YESTERDAY));
            }
            Some(Fill::Reason) => {
                args = args.message(name, Message::from(keys::PANELS_REASON_UNKNOWN));
            }
            Some(Fill::Place) => {
                args = args.message(
                    name,
                    Message::new(
                        Key::message("app-fonts-place-address"),
                        Args::new().text("address", ADDRESS),
                    ),
                );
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

/// The Noto CJK Japanese Gothic folder as the sentences name its place.
fn github_place() -> Message {
    Message::new(
        Key::message("app-fonts-place-more"),
        Args::new()
            .message(
                "first",
                Message::new(
                    Key::message("app-fonts-place-github"),
                    Args::new()
                        .text("repo", "notofonts/noto-cjk")
                        .text(
                            "address",
                            "https://raw.githubusercontent.com/notofonts/noto-cjk/Sans2.004/Sans/OTF/Japanese/",
                        ),
                ),
            )
            .number("more", 0.0),
    )
}

/// The Noto CJK repository as the sentences name it when the address stands on its own line.
fn github_repo_place() -> Message {
    Message::new(
        Key::message("app-fonts-place-more"),
        Args::new()
            .message(
                "first",
                Message::new(
                    Key::message("app-fonts-place-repo"),
                    Args::new().text("repo", "notofonts/noto-cjk"),
                ),
            )
            .number("more", 0.0),
    )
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
    assert!(owners.contains(&"typeslides-viewer"), "{owners:?}");
    // TypeCORE's resources live in its own repository, outside this workspace.
    assert!(owners.contains(&"typeslides-panels"), "{owners:?}");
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

/// A particle directly after a placeable cannot agree with every value it takes, unless the
/// placeable is `JOSA`, which chooses it by the value's spoken final sound; and a `JOSA` stands
/// right after the placeable of the value it reads.
#[test]
fn no_varying_korean_particle_follows_a_placeable_directly() {
    let mut found = Vec::new();
    for folder in shipped_folders() {
        for file in read_strings(&folder).unwrap() {
            if file.lang == "ko" {
                found.extend(
                    copy_rules::particle_after_placeable(&file.text)
                        .into_iter()
                        .chain(copy_rules::josa_follows_its_value(&file.text))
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

/// The two checks refuse what they guard: a particle after a placeable with no `JOSA`, one after a
/// name in brackets that does not agree with the noun before them, a `JOSA` that is not behind its
/// value or names no pair; and let the right form pass.
#[test]
fn the_particle_checks_refuse_what_they_guard() {
    let bad = [
        "a = 슬라이드 { $number }을 고칩니다.",
        "a = { $file }」를 고칩니다.",
        "a = 글꼴({ $name })으로 배치했습니다.",
        "a = 파일({ $name })를 엽니다.",
        "a = { $kind }({ $name })로 배치했습니다.",
        "a = 슬라이드 { $number }{ JOSA($count, \"을\") } 고칩니다.",
        "a = 슬라이드 { $number } { JOSA($number, \"을\") } 고칩니다.",
        "a = 슬라이드 { $number }{ JOSA($number, \"에\") } 고칩니다.",
        "a = 슬라이드 { $number }{ JOSA(3, \"을\") } 고칩니다.",
    ];
    for line in bad {
        let found: Vec<String> = copy_rules::particle_after_placeable(line)
            .into_iter()
            .chain(copy_rules::josa_follows_its_value(line))
            .collect();
        assert!(!found.is_empty(), "not refused: {line}");
    }
    let good = [
        "a = 슬라이드 { $number }{ JOSA($number, \"을\") } 고칩니다.",
        "a = 슬라이드 { $slides }{ JOSA($slides, \"으로\") } 이동합니다.",
        "a = 「{ $file }」 파일을 열 수 없습니다.",
        "a = { $number }번 슬라이드에서 고칩니다.",
        "a = 글꼴({ $name })로 배치했습니다.",
        "a = 파일({ $name })을 엽니다.",
    ];
    for line in good {
        let found: Vec<String> = copy_rules::particle_after_placeable(line)
            .into_iter()
            .chain(copy_rules::josa_follows_its_value(line))
            .collect();
        assert!(found.is_empty(), "refused: {line}: {found:?}");
    }
}

/// Each message formatted with the example values `viewer.md` uses is the sentence
/// `viewer.md` quotes for its state (Korean), so the design's wording is the wording shipped.
#[test]
fn the_korean_messages_read_as_viewer_md_quotes_them() {
    let loc = localizer(Language::Korean);
    let reason = || Message::from(keys::PANELS_REASON_UNKNOWN);
    let table: Vec<(Message, &str)> = vec![
        (
            Message::new(
                Key::message("viewer-slides-rebuild-broken-message"),
                Args::new().number("number", 3.0),
            ),
            "슬라이드 3을 고치는 중이라 마지막으로 만든 슬라이드를 표시합니다.",
        ),
        (
            Message::new(
                Key::message("viewer-slides-rebuild-broken-message"),
                Args::new().number("number", 2.0),
            ),
            "슬라이드 2를 고치는 중이라 마지막으로 만든 슬라이드를 표시합니다.",
        ),
        (
            Message::new(
                Key::message("viewer-slides-failed-title"),
                Args::new().number("number", 3.0),
            ),
            "슬라이드 3을 그리지 못했습니다",
        ),
        (
            Message::new(
                Key::message("viewer-slides-failed-title"),
                Args::new().number("number", 10.0),
            ),
            "슬라이드 10을 그리지 못했습니다",
        ),
        (
            Message::new(
                Key::message("viewer-fonts-download-message"),
                Args::new()
                    .number("count", 2.0)
                    .text("pages", "4 · 9")
                    .text("name", "일본어 고딕")
                    .text("set", "sans-jp")
                    .text("size", "33.5")
                    .message("place", github_place()),
            ),
            "이 프레젠테이션의 슬라이드 4 · 9를 그리려면 일본어 고딕(33.5 MB)을 받아야 합니다. GitHub의 notofonts/noto-cjk 저장소(https://raw.githubusercontent.com/notofonts/noto-cjk/Sans2.004/Sans/OTF/Japanese/)에서 받습니다.",
        ),
        (
            Message::new(
                Key::message("viewer-fonts-confirm-message"),
                Args::new()
                    .number("count", 2.0)
                    .text("pages", "4 · 9")
                    .text("name", "일본어 고딕")
                    .text("set", "sans-jp")
                    .text("size", "33.5")
                    .message("place", github_repo_place()),
            ),
            "슬라이드 4 · 9를 그리려면 일본어 고딕(33.5 MB)이 필요합니다. GitHub의 notofonts/noto-cjk 저장소에서 받습니다.",
        ),
        (
            Message::new(
                Key::attribute("viewer-fonts-missing-title", "hint"),
                Args::new()
                    .number("number", 4.0)
                    .text("name", "일본어 고딕")
                    .text("set", "sans-jp")
                    .text("size", "33.5")
                    .message("place", github_place()),
            ),
            "GitHub의 notofonts/noto-cjk 저장소(https://raw.githubusercontent.com/notofonts/noto-cjk/Sans2.004/Sans/OTF/Japanese/)에서 일본어 고딕(33.5 MB)을 받으면 그립니다.",
        ),
        (
            Message::new(
                Key::message("viewer-fonts-missing-title"),
                Args::new().number("number", 4.0),
            ),
            "글꼴이 없어 슬라이드 4를 그리지 않았습니다",
        ),
        (
            Message::new(
                Key::attribute("viewer-fonts-downloading-title", "hint"),
                Args::new().number("number", 4.0),
            ),
            "받으면 슬라이드 4를 그립니다.",
        ),
        (
            Message::new(
                Key::message("app-fonts-downloading-message"),
                Args::new()
                    .text("name", "일본어 고딕")
                    .text("set", "sans-jp")
                    .number("received", 14.1)
                    .number("total", 33.5)
                    .message("place", github_place()),
            ),
            "일본어 고딕을 받는 중 · 14.1/33.5 MB · GitHub의 notofonts/noto-cjk 저장소(https://raw.githubusercontent.com/notofonts/noto-cjk/Sans2.004/Sans/OTF/Japanese/)에서",
        ),
        (
            Message::new(
                Key::message("app-fonts-failed-message"),
                Args::new()
                    .text("name", "중국어 간체 명조")
                    .text("set", "serif-sc")
                    .number("size", 51.1)
                    .message(
                        "place",
                        Message::new(
                            Key::message("app-fonts-place-mirror"),
                            Args::new().text("address", "https://fonts.example.org/set/"),
                        ),
                    )
                    .message("reason", reason()),
            ),
            "미러 https://fonts.example.org/set/에서 중국어 간체 명조(51.1 MB)를 받지 못했습니다. 예기치 않은 문제가 발생했습니다.",
        ),
        (
            Message::new(
                Key::message("app-fonts-place-page"),
                Args::new().text("address", "https://viewer.example.org/fonts/"),
            ),
            "이 페이지의 서버(https://viewer.example.org/fonts/)",
        ),
        (
            Message::new(Key::message("app-fonts-place-page-bare"), Args::new()),
            "이 페이지의 서버",
        ),
        (
            Message::new(
                Key::message("viewer-fetching-fonts"),
                Args::new().message(
                    "place",
                    Message::new(
                        Key::message("app-fonts-place-page"),
                        Args::new().text("address", "https://viewer.example.org/fonts/"),
                    ),
                ),
            ),
            "앱 글꼴을 이 페이지의 서버(https://viewer.example.org/fonts/)에서 받는 중",
        ),
        (
            Message::new(
                Key::attribute("app-settings-font-source", "mirror"),
                Args::new().message(
                    "place",
                    Message::new(
                        Key::message("app-fonts-place-mirror"),
                        Args::new().text("address", "https://fonts.example.org/set/"),
                    ),
                ),
            ),
            "앱에 포함하지 않은 글꼴은 미러 https://fonts.example.org/set/에서 받습니다. 기관이 앱 데이터에 정한 미러입니다.",
        ),
        (
            Message::new(
                Key::message("viewer-fonts-confirm-hint"),
                Args::new().number("count", 2.0),
            ),
            "받지 않고 시작하면 두 슬라이드에는 슬라이드 대신 글꼴이 없다는 안내를 보입니다.",
        ),
        (
            Message::new(
                Key::message("app-pdf-done"),
                Args::new()
                    .text("file", "분기 보고.pdf")
                    .text("folder", "문서"),
            ),
            "「분기 보고.pdf」 파일을 문서 폴더에 저장했습니다.",
        ),
        (
            Message::new(
                Key::message("viewer-open-pptx"),
                Args::new().message("reason", reason()),
            ),
            "이 PPTX 파일을 열 수 없습니다. 예기치 않은 문제가 발생했습니다.",
        ),
        (
            Message::new(
                Key::attribute("viewer-web-fonts-failed-title", "hint"),
                Args::new(),
            ),
            "네트워크를 확인한 뒤 다시 시도합니다.",
        ),
        // 「웹」: the page bar, the open menu, the empty page and the status line.
        (
            Message::new(Key::message("viewer-web-open"), Args::new()),
            "프레젠테이션 열기…",
        ),
        (
            Message::new(Key::message("viewer-web-open-folder"), Args::new()),
            "폴더 열기…",
        ),
        (
            Message::new(Key::message("viewer-web-open-file"), Args::new()),
            "파일 열기…",
        ),
        (
            Message::new(Key::message("viewer-web-no-deck-title"), Args::new()),
            "열린 프레젠테이션이 없습니다",
        ),
        (
            Message::new(
                Key::attribute("viewer-web-no-deck-title", "hint"),
                Args::new(),
            ),
            "프레젠테이션 폴더나 PPTX 파일을 고르거나 이 페이지에 끌어 놓으면 이 브라우저 안에서만 읽습니다. 파일은 어디에도 올리지 않습니다.",
        ),
        (
            Message::new(Key::message("viewer-web-file-only-hint"), Args::new()),
            "PPTX 파일을 고르거나 이 페이지에 끌어 놓으면 이 브라우저 안에서만 읽습니다. 파일은 어디에도 올리지 않습니다.",
        ),
        (
            Message::new(Key::message("viewer-status-snapshot"), Args::new()),
            "열 때의 프레젠테이션",
        ),
        (
            Message::new(Key::message("viewer-show-ended"), Args::new()),
            "슬라이드 쇼를 마쳤습니다. 클릭하면 끝냅니다.",
        ),
        // 「PDF로 내보내기」: the dialog, the question, the progress and the bars.
        (
            Message::new(Key::message("viewer-pdf-dialog"), Args::new()),
            "PDF로 내보내기",
        ),
        (
            Message::new(Key::message("viewer-pdf-file-name"), Args::new()),
            "파일 이름",
        ),
        (
            Message::new(Key::message("viewer-pdf-location"), Args::new()),
            "위치",
        ),
        (
            Message::new(
                Key::message("viewer-pdf-hidden"),
                Args::new().number("count", 2.0),
            ),
            "숨긴 슬라이드 포함 (슬라이드 2개)",
        ),
        (
            Message::new(
                Key::message("viewer-pdf-hint"),
                Args::new().number("count", 4.0),
            ),
            "슬라이드 4장을 한 쪽에 한 장씩 내보냅니다. 글자는 PDF에서 선택하고 찾을 수 있습니다.",
        ),
        (
            Message::new(Key::message("viewer-pdf-cancel"), Args::new()),
            "취소",
        ),
        (
            Message::new(Key::message("viewer-pdf-run"), Args::new()),
            "내보내기",
        ),
        (
            Message::new(Key::message("viewer-pdf-exists-title"), Args::new()),
            "같은 이름의 파일이 있습니다",
        ),
        (
            Message::new(
                Key::message("viewer-pdf-exists"),
                Args::new()
                    .text("file", "분기 보고.pdf")
                    .text("folder", "문서"),
            ),
            "「분기 보고.pdf」 파일이 문서 폴더에 이미 있습니다. 바꾸시겠습니까?",
        ),
        (
            Message::new(Key::attribute("viewer-pdf-exists", "hint"), Args::new()),
            "바꾸면 이전 파일은 되돌릴 수 없습니다. 이전 파일을 두려면 취소하고 파일 이름을 바꿉니다.",
        ),
        (
            Message::new(Key::message("viewer-pdf-replace"), Args::new()),
            "바꾸기",
        ),
        (
            Message::new(
                Key::message("app-pdf-progress"),
                Args::new().number("done", 2.0).number("total", 4.0),
            ),
            "PDF로 내보내는 중 · 2/4",
        ),
        (
            Message::new(
                Key::message("app-pdf-left-out-text"),
                Args::new().text("pages", "3쪽 · 5쪽"),
            ),
            "3쪽 · 5쪽의 일부 글자는 윤곽선으로만 그려 PDF에서 선택하거나 찾을 수 없습니다.",
        ),
        (
            Message::new(
                Key::message("app-pdf-left-out-svg"),
                Args::new().text("pages", "4쪽"),
            ),
            "4쪽의 SVG 그림은 일부를 그리지 못했습니다.",
        ),
        (
            Message::new(
                Key::message("app-pdf-done-partly"),
                Args::new()
                    .text("file", "분기 보고.pdf")
                    .text("folder", "문서")
                    .message(
                        "reason",
                        Message::new(
                            Key::message("app-pdf-left-out-svg"),
                            Args::new().text("pages", "4쪽"),
                        ),
                    ),
            ),
            "「분기 보고.pdf」 파일을 문서 폴더에 저장했습니다. 4쪽의 SVG 그림은 일부를 그리지 못했습니다.",
        ),
        (
            Message::new(
                Key::message("app-pdf-page"),
                Args::new().number("number", 3.0),
            ),
            "3쪽",
        ),
        (
            Message::new(
                Key::message("app-pdf-failure"),
                Args::new().text("reason", "파일을 쓰지 못했습니다."),
            ),
            "PDF를 만들지 못했습니다. 파일을 쓰지 못했습니다.",
        ),
        (
            Message::new(Key::message("app-pdf-reveal"), Args::new()),
            "Finder에서 보기",
        ),
        (
            Message::new(Key::message("app-pdf-open"), Args::new()),
            "열기",
        ),
        (
            Message::new(Key::message("app-pdf-retry"), Args::new()),
            "다시 시도",
        ),
        // 「열기」: the window title and what cannot be opened.
        (
            Message::new(
                Key::message("app-window-title-open"),
                Args::new().text("name", "분기 보고"),
            ),
            "분기 보고 · 읽기 전용",
        ),
        (
            Message::new(
                Key::message("viewer-open-not-a-presentation-folder"),
                Args::new().text("name", "분기 보고"),
            ),
            "「분기 보고」 폴더는 TypeSlides 프레젠테이션이 아니어서 열 수 없습니다.",
        ),
        (
            Message::new(
                Key::message("app-open-folder-unreadable"),
                Args::new().text("name", "분기 보고"),
            ),
            "「분기 보고」 폴더를 읽을 수 없습니다.",
        ),
        (
            Message::new(
                Key::message("viewer-open-not-a-presentation"),
                Args::new().text("name", "메모.txt"),
            ),
            "「메모.txt」 파일은 프레젠테이션 폴더나 PPTX 파일이 아니어서 열 수 없습니다.",
        ),
        (
            Message::new(
                Key::message("viewer-open-not-found-listed"),
                Args::new().text("name", "분기 보고"),
            ),
            "「분기 보고」 프레젠테이션을 찾을 수 없어 최근 목록에서 뺐습니다. 옮기거나 삭제했을 수 있습니다.",
        ),
        (
            Message::new(Key::message("app-open-other-folder"), Args::new()),
            "다른 폴더 열기…",
        ),
        (
            Message::new(Key::message("app-open-other-file"), Args::new()),
            "다른 파일 열기…",
        ),
    ];
    let mut wrong = Vec::new();
    for (message, quoted) in table {
        let shown = loc.message(&message).to_string();
        if shown != quoted {
            wrong.push(format!("{}: {shown:?} is not {quoted:?}", message.key));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Every character of every message in every UI language has a face in that language's UI
/// fonts, regular and bold, read with the app font set's faces alone (egui's own left out): a
/// character no face draws would show as a box.
#[test]
#[allow(
    clippy::disallowed_types,
    clippy::disallowed_methods,
    reason = "the glyph check asks the UI fonts by face, as no widget does"
)]
fn every_character_of_every_message_has_a_ui_face() {
    let app = common::app_fonts();
    let keys = keys_of_workspace();
    let mut missing = BTreeSet::new();
    for language in [Language::Korean, Language::English, Language::Pseudo] {
        let mut used = BTreeSet::new();
        let l10n = localizer(language);
        for (key, variables) in &keys {
            for number in [1.0, 3.0] {
                used.extend(
                    l10n.text_with(*key, &args_for(*key, variables, number))
                        .as_str()
                        .chars(),
                );
            }
        }
        used.retain(|c| !c.is_control());
        let fonts = ui_fonts(&app, language);
        let mut own = FontDefinitions::empty();
        for (family, names) in [
            (
                FontFamily::Proportional,
                &fonts.definitions.families[&FontFamily::Proportional],
            ),
            (bold(), &fonts.definitions.families[&bold()]),
        ] {
            let ours: Vec<String> = names
                .iter()
                .filter(|n| {
                    fonts
                        .chain
                        .iter()
                        .any(|(f, read)| *read && n.starts_with(f))
                })
                .cloned()
                .collect();
            for n in &ours {
                own.font_data
                    .insert(n.clone(), Arc::clone(&fonts.definitions.font_data[n]));
            }
            own.families.insert(family, ours);
        }
        let ctx = egui::Context::default();
        ctx.set_fonts(own);
        let mut out = ctx.run_ui(RawInput::default(), |_| {});
        out.textures_delta.clear();
        for font in [FontId::proportional(14.0), FontId::new(14.0, bold())] {
            for &c in &used {
                if !ctx.fonts_mut(|f| f.has_glyph(&font, c)) {
                    missing.insert(format!(
                        "{language:?} {:?} U+{:04X} {c:?}",
                        font.family,
                        u32::from(c)
                    ));
                }
            }
        }
    }
    assert!(missing.is_empty(), "no UI face draws: {missing:#?}");
}
