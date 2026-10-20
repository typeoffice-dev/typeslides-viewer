//! The loader: the key check over every resource the workspace ships, the language chosen
//! from the system's, lookup and fallback, a run-time switch, formatters and the pseudo
//! language.

use std::path::Path;

use icu_calendar::{Date, Iso};
use icu_datetime::input::Time;
use slideglance_l10n::{
    Args, DateTime, Key, Language, Localizer, Message, RESOURCES, ResourceFile, Resources,
    SUPPORTED, Unit, choose,
};
use slideglance_l10n_build::{check_tree, strings_folders};

#[test]
fn every_ftl_the_workspace_ships_has_every_key_in_every_supported_language() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let folders = strings_folders(&root).unwrap();
    let names: Vec<_> = folders
        .iter()
        .filter_map(|f| f.parent()?.file_name()?.to_str())
        .collect();
    assert!(names.contains(&"slideglance-l10n"), "{names:?}");
    assert!(names.contains(&"slideglance-viewer"), "{names:?}");
    let problems = check_tree(&root, &SUPPORTED).unwrap();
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
fn korean_and_english_are_supported_first() {
    assert_eq!(SUPPORTED, ["ko", "en"]);
    assert_eq!(Language::CHOOSABLE.map(Language::tag), SUPPORTED);
}

#[test]
fn the_language_is_the_first_system_language_supported_on_its_fallback_chain() {
    assert_eq!(choose(["en-GB"]), Language::English);
    assert_eq!(choose(["ko-KR"]), Language::Korean);
    assert_eq!(choose(["ko-Kore-KR"]), Language::Korean);
    assert_eq!(
        choose(["fr-FR", "ko"]),
        Language::Korean,
        "the first supported, in order"
    );
    assert_eq!(choose(["zh-Hant-TW"]), Language::English, "none supported");
    assert_eq!(choose(["not a tag"]), Language::English);
    assert_eq!(choose([]), Language::English);
    assert_eq!(
        choose(["en-XA"]),
        Language::English,
        "the pseudo language is never chosen"
    );
    assert_eq!(Language::from_tag("en-XA"), Some(Language::Pseudo));
}

static TEST_FILES: [ResourceFile; 2] = [
    ResourceFile::new(
        "en",
        "t.ftl",
        "both = Both\nonly-en = Only English\ncount = { $n } items\nfixed = { NUMBER($n, minimumFractionDigits: 2) }\nname = Hello { $who }\n    .tooltip = Greets { $who }\nfailed = Failed. { $reason }\nreason-sheets = Only { $n } sheets left.\n",
    ),
    ResourceFile::new(
        "ko",
        "t.ftl",
        "both = 둘 다\ncount = 항목 { $n }개\nname = 안녕 { $who }\n    .tooltip = { $who } 인사\nfailed = 실패했습니다. { $reason }\nreason-sheets = 종이가 { $n }장 남았습니다.\n",
    ),
];
static TEST: Resources = Resources::new("test", &TEST_FILES);

fn l(language: Language) -> Localizer {
    Localizer::new(language, &[&TEST])
}

#[test]
fn a_text_is_found_in_the_ui_language_then_english_then_shown_as_its_key() {
    let ko = l(Language::Korean);
    assert_eq!(ko.text(Key::message("both")).as_str(), "둘 다");
    assert_eq!(ko.text(Key::message("only-en")).as_str(), "Only English");
    assert_eq!(ko.text(Key::message("nowhere")).as_str(), "nowhere");
    assert_eq!(
        ko.text(Key::attribute("both", "nope")).as_str(),
        "both.nope"
    );
    assert_eq!(
        ko.misses(),
        vec!["both.nope".to_string(), "nowhere".to_string()]
    );
    assert_eq!(
        ko.text_with(
            Key::attribute("name", "tooltip"),
            &Args::new().text("who", "민")
        )
        .as_str(),
        "민 인사"
    );
}

#[test]
fn a_reason_nested_in_a_message_is_written_in_the_language_the_message_is() {
    let mut loc = l(Language::English);
    let kept = Message::new(
        Key::message("failed"),
        Args::new().message(
            "reason",
            Message::new(Key::message("reason-sheets"), Args::new().number("n", 3.0)),
        ),
    );
    assert_eq!(loc.message(&kept).as_str(), "Failed. Only 3 sheets left.");
    loc.set_language(Language::Korean);
    assert_eq!(
        loc.message(&kept).as_str(),
        "실패했습니다. 종이가 3장 남았습니다."
    );
    loc.set_language(Language::Pseudo);
    let shown = loc.message(&kept);
    assert_eq!(
        shown.as_str().matches('\u{27e6}').count(),
        1,
        "the whole is wrapped once, not each piece: {shown}"
    );
    assert!(shown.as_str().contains('3'), "{shown}");
    assert!(loc.misses().is_empty(), "{:?}", loc.misses());
    let missing = Message::new(
        Key::message("failed"),
        Args::new().message("reason", Message::from(Key::message("no-such-reason"))),
    );
    loc.set_language(Language::English);
    assert_eq!(loc.message(&missing).as_str(), "Failed. no-such-reason");
    assert_eq!(loc.misses(), vec!["no-such-reason".to_string()]);
}

#[test]
fn arguments_are_formatted_without_isolation_marks_and_numbers_in_the_ui_language() {
    let en = l(Language::English);
    let args = Args::new().text("who", "Ann");
    assert_eq!(
        en.text_with(Key::message("name"), &args).as_str(),
        "Hello Ann"
    );
    // Fluent alone writes 1234567; the icu_decimal formatter groups the digits.
    let n = Args::new().number("n", 1_234_567.0);
    assert_eq!(
        en.text_with(Key::message("count"), &n).as_str(),
        "1,234,567 items"
    );
    assert_eq!(
        l(Language::Korean)
            .text_with(Key::message("count"), &n)
            .as_str(),
        "항목 1,234,567개"
    );
    let n = Args::new().number("n", 1234.5);
    assert_eq!(en.text_with(Key::message("fixed"), &n).as_str(), "1,234.50");
    assert_eq!(en.number(1234.5678, Some(2)).as_str(), "1,234.57");
    assert_eq!(en.number(3.0, Some(0)).as_str(), "3");
}

#[test]
fn a_message_kept_is_written_in_the_language_it_is_shown_in() {
    let mut loc = l(Language::English);
    let kept = Message::new(Key::message("name"), Args::new().text("who", "Ann"));
    assert_eq!(loc.message(&kept).as_str(), "Hello Ann");
    loc.set_language(Language::Korean);
    assert_eq!(loc.message(&kept).as_str(), "안녕 Ann");
}

#[test]
fn a_switch_reads_the_other_bundle_and_parses_each_language_once() {
    let mut loc = l(Language::English);
    assert_eq!(loc.loaded(), 0, "nothing parsed before a lookup");
    let both = Key::message("both");
    assert_eq!(loc.text(both).as_str(), "Both");
    assert_eq!(loc.loaded(), 1);
    for i in 0..1000 {
        let language = if i % 2 == 0 {
            Language::Korean
        } else {
            Language::English
        };
        loc.set_language(language);
        let _ = loc.text(both);
    }
    assert_eq!(loc.loaded(), 2, "a language parsed once and kept");
    assert_eq!(loc.revision(), 1000);
    loc.set_language(Language::English);
    assert_eq!(loc.revision(), 1000, "the same language is no switch");
    assert_eq!(loc.text(both).as_str(), "Both");
}

#[test]
fn the_pseudo_language_wraps_and_stretches_the_english_text() {
    let pseudo = l(Language::Pseudo);
    for id in ["both", "only-en"] {
        let en = l(Language::English).text(Key::message(id));
        let shown = pseudo.text(Key::message(id));
        let inner = shown
            .as_str()
            .strip_prefix('\u{27e6}')
            .and_then(|s| s.strip_suffix('\u{27e7}'))
            .unwrap_or_else(|| panic!("not wrapped: {shown}"));
        let (en_len, inner_len) = (en.as_str().chars().count(), inner.chars().count());
        assert!(
            inner_len as f32 >= en_len as f32 * 1.4,
            "{inner:?} against {en}"
        );
        assert_ne!(inner, en.as_str());
    }
    let shown = pseudo.text_with(Key::message("name"), &Args::new().text("who", "Ann"));
    assert!(
        shown.as_str().contains("Ann"),
        "a value is not transformed: {shown}"
    );
}

#[test]
fn dates_are_written_in_the_ui_language() {
    let at = DateTime {
        date: Date::try_new_iso(2026, 10, 18).unwrap(),
        time: Time::try_new(13, 5, 0, 0).unwrap(),
    };
    let _: &Date<Iso> = &at.date;
    let en = l(Language::English).date_time(&at);
    let ko = l(Language::Korean).date_time(&at);
    assert!(
        en.as_str().contains("Oct") && en.as_str().contains("2026"),
        "{en}"
    );
    assert!(
        ko.as_str().contains("2026") && ko.as_str().contains("10"),
        "{ko}"
    );
    assert_ne!(en, ko);
}

#[test]
fn every_unit_has_text_in_every_supported_language() {
    for language in Language::CHOOSABLE {
        let loc = Localizer::new(language, &[&RESOURCES]);
        for unit in Unit::ALL {
            let name = loc.unit(unit);
            assert_ne!(
                name.as_str(),
                unit.key().to_string(),
                "{language:?} {unit:?}"
            );
            let symbol = loc.text(unit.symbol_key());
            assert!(!symbol.as_str().is_empty());
        }
        assert!(loc.misses().is_empty(), "{:?}", loc.misses());
    }
    assert_eq!(
        Localizer::new(Language::Korean, &[&RESOURCES])
            .unit(Unit::Inch)
            .as_str(),
        "인치"
    );
}

#[test]
fn the_default_unit_is_the_inch_where_cldr_measures_in_us_units() {
    assert_eq!(Unit::default_for_region(Some("US")), Unit::Inch);
    assert_eq!(Unit::default_for_region(Some("mm")), Unit::Inch);
    assert_eq!(Unit::default_for_region(Some("KR")), Unit::Centimeter);
    assert_eq!(Unit::default_for_region(None), Unit::Centimeter);
}

#[test]
fn two_crates_declaring_one_id_are_refused() {
    static DUP_FILES: [ResourceFile; 1] = [ResourceFile::new("en", "d.ftl", "both = Again\n")];
    static DUP: Resources = Resources::new("dup", &DUP_FILES);
    let loc = Localizer::new(Language::English, &[&TEST, &DUP]);
    assert!(loc.bundle_status(Language::English).is_err());
}
