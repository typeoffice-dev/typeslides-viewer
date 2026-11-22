//! The loader: the key check over every resource the workspace ships, the language chosen
//! from the system's, lookup and fallback, a run-time switch, formatters and the pseudo
//! language.

use std::path::Path;

use icu_calendar::{Date, Iso};
use icu_datetime::input::Time;
use slideglance_l10n::{
    Args, DateTime, KEEP_TOGETHER, Key, Language, Localizer, Message, RESOURCES, ResourceFile,
    Resources, SUPPORTED, Unit, choose,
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
        "both = Both\nonly-en = Only English\ncount = { $n } items\nfixed = { NUMBER($n, minimumFractionDigits: 2) }\nname = Hello { $who }\n    .tooltip = Greets { $who }\nfailed = Failed. { $reason }\nreason-sheets = Only { $n } sheets left.\njosa = Slide { $n }\n",
    ),
    ResourceFile::new(
        "ko",
        "t.ftl",
        "both = 둘 다\nkept = 효과\u{a0}옵션\ncount = 항목 { $n }개\nname = 안녕 { $who }\n    .tooltip = { $who } 인사\nfailed = 실패했습니다. { $reason }\nreason-sheets = 종이가 { $n }장 남았습니다.\njosa = 슬라이드 { $n }{ JOSA($n, \"을\") } 고칩니다.\n    .list = 슬라이드 { $list }{ JOSA($list, \"를\") } 고칩니다.\n",
    ),
];
static TEST: Resources = Resources::new("test", &TEST_FILES);

fn l(language: Language) -> Localizer {
    Localizer::new(language, &[&TEST, &slideglance_l10n::RESOURCES])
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

/// A no-break space in a resource marks where a text laid out in lines does not break: the layout
/// text keeps it, every other text shows it as a space.
#[test]
fn a_layout_mark_is_kept_for_the_layout_and_a_space_elsewhere() {
    let ko = l(Language::Korean);
    assert_eq!(ko.text(Key::message("kept")).as_str(), "효과 옵션");
    assert_eq!(
        ko.layout_text(Key::message("kept")).as_str(),
        format!("효과{KEEP_TOGETHER}옵션")
    );
    assert_eq!(ko.layout_text(Key::message("both")).as_str(), "둘 다");
    assert_eq!(
        ko.layout_text(Key::message("kept")).plain().as_str(),
        "효과 옵션"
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

mod josa {
    use slideglance_l10n::{particle_for_number, particle_for_text};

    /// The particle of each pair after `n`: 을/를, 이/가, 은/는, 과/와, 으로/로.
    fn all(n: f64) -> [&'static str; 5] {
        ["을", "이", "은", "과", "으로"].map(|p| particle_for_number(n, p).unwrap())
    }

    #[test]
    fn a_number_takes_the_particle_of_its_spoken_final_sound() {
        assert_eq!(all(3.0), ["을", "이", "은", "과", "으로"], "삼");
        assert_eq!(all(2.0), ["를", "가", "는", "와", "로"], "이");
        assert_eq!(all(10.0), ["을", "이", "은", "과", "으로"], "십");
        assert_eq!(all(100.0), ["을", "이", "은", "과", "으로"], "백");
        assert_eq!(all(1000.0), ["을", "이", "은", "과", "으로"], "천");
        assert_eq!(all(10000.0), ["을", "이", "은", "과", "으로"], "만");
        assert_eq!(all(20.0), ["을", "이", "은", "과", "으로"], "이십");
        assert_eq!(all(12.0), ["를", "가", "는", "와", "로"], "십이");
        assert_eq!(all(0.0), ["을", "이", "은", "과", "으로"], "영");
        assert_eq!(all(1000000000000.0), ["를", "가", "는", "와", "로"], "일조");
    }

    #[test]
    fn every_last_digit_is_the_sound_it_is_spoken_with() {
        // 영 일 이 삼 사 오 육 칠 팔 구, after 1x so that the tens never decide.
        let ending = ["영", "일", "이", "삼", "사", "오", "육", "칠", "팔", "구"];
        let vowel = [
            false, false, true, false, true, true, false, false, false, true,
        ];
        let rieul = [
            false, true, false, false, false, false, false, true, true, false,
        ];
        for digit in 1..10 {
            let n = f64::from(10 + digit);
            let has_vowel = particle_for_number(n, "을") == Some("를");
            assert_eq!(
                has_vowel, vowel[digit as usize],
                "{} {}",
                n, ending[digit as usize]
            );
            let ro = particle_for_number(n, "으로") == Some("로");
            assert_eq!(ro, vowel[digit as usize] || rieul[digit as usize], "{n}");
        }
        assert_eq!(
            particle_for_number(0.0, "으로"),
            Some("으로"),
            "영 is a consonant"
        );
        assert_eq!(
            particle_for_number(6.0, "으로"),
            Some("으로"),
            "육 is ㄱ, not ㄹ"
        );
        assert_eq!(particle_for_number(8.0, "으로"), Some("로"), "팔 is ㄹ");
    }

    #[test]
    fn a_list_is_read_by_its_last_number_and_a_text_with_no_number_gets_none() {
        assert_eq!(particle_for_text("4, 9", "를"), Some("를"));
        assert_eq!(particle_for_text("4, 9, 12", "을"), Some("를"));
        assert_eq!(particle_for_text("4, 3", "을"), Some("을"));
        assert_eq!(particle_for_text("Report", "을"), None);
        assert_eq!(particle_for_number(f64::NAN, "을"), None);
        assert_eq!(particle_for_number(3.0, "에"), None, "에 does not vary");
    }
}

#[test]
fn the_josa_function_is_in_every_bundle_and_follows_the_value() {
    let loc = l(Language::Korean);
    let text = |n: f64| {
        loc.message(&Message::new(
            Key::message("josa"),
            Args::new().number("n", n),
        ))
        .to_string()
    };
    assert_eq!(text(3.0), "슬라이드 3을 고칩니다.");
    assert_eq!(text(2.0), "슬라이드 2를 고칩니다.");
    assert_eq!(text(10.0), "슬라이드 10을 고칩니다.");
    let list = loc.message(&Message::new(
        Key::attribute("josa", "list"),
        Args::new().text("list", "4, 9"),
    ));
    assert_eq!(list.as_str(), "슬라이드 4, 9를 고칩니다.");
    assert!(loc.misses().is_empty(), "{:?}", loc.misses());
}

mod relative_date {
    use icu_calendar::{Date, Iso};
    use icu_datetime::input::Time;
    use slideglance_l10n::{DateTime, Language, Localizer, RESOURCES};

    fn at(y: i32, m: u8, d: u8, h: u8, min: u8) -> DateTime {
        DateTime {
            date: Date::<Iso>::try_new_iso(y, m, d).unwrap(),
            time: Time::try_new(h, min, 0, 0).unwrap(),
        }
    }

    fn shown(language: Language, then: &DateTime, now: &DateTime) -> String {
        Localizer::new(language, &[&RESOURCES])
            .relative_date(then, now)
            .to_string()
    }

    fn both(then: &DateTime, now: &DateTime) -> (String, String) {
        (
            shown(Language::Korean, then, now),
            shown(Language::English, then, now),
        )
    }

    #[test]
    fn every_bucket_reads_as_viewer_md_writes_it() {
        let now = at(2026, 10, 20, 15, 0);
        let pairs = |then: DateTime, ko: &str, en: &str| {
            assert_eq!(both(&then, &now), (ko.to_string(), en.to_string()));
        };
        pairs(at(2026, 10, 20, 14, 20), "오늘 오후 2:20", "Today 2:20 PM");
        pairs(at(2026, 10, 19, 23, 59), "어제", "Yesterday");
        pairs(at(2026, 10, 14, 9, 0), "10월 14일", "Oct 14");
        pairs(at(2025, 10, 14, 9, 0), "2025년 10월 14일", "Oct 14, 2025");
    }

    #[test]
    fn the_day_boundaries_are_calendar_days_not_24_hours() {
        let now = at(2026, 10, 20, 0, 5);
        let (ko, _) = both(&at(2026, 10, 20, 0, 1), &now);
        assert_eq!(ko, "오늘 오전 12:01");
        let (ko, _) = both(&at(2026, 10, 19, 23, 59), &now);
        assert_eq!(ko, "어제", "four minutes earlier is yesterday");
        let (ko, _) = both(&at(2026, 10, 18, 23, 59), &now);
        assert_eq!(ko, "10월 18일");
        let (_, en) = both(&at(2026, 10, 20, 12, 0), &now);
        assert_eq!(en, "Today 12:00 PM", "noon is 12 PM");
        let (_, en) = both(&at(2026, 10, 20, 0, 0), &now);
        assert_eq!(en, "Today 12:00 AM", "midnight is 12 AM");
    }

    #[test]
    fn yesterday_crosses_month_and_year_ends() {
        let jan1 = at(2026, 1, 1, 8, 0);
        assert_eq!(both(&at(2025, 12, 31, 23, 0), &jan1).0, "어제");
        let mar1 = at(2026, 3, 1, 8, 0);
        assert_eq!(both(&at(2026, 2, 28, 23, 0), &mar1).0, "어제");
        let leap = at(2028, 3, 1, 8, 0);
        assert_eq!(both(&at(2028, 2, 29, 23, 0), &leap).0, "어제");
        assert_eq!(both(&at(2028, 2, 28, 23, 0), &leap).0, "2월 28일");
    }

    #[test]
    fn the_last_day_of_the_previous_year_is_earlier_not_this_year() {
        let now = at(2026, 1, 2, 8, 0);
        assert_eq!(both(&at(2025, 12, 30, 8, 0), &now).0, "2025년 12월 30일");
    }
}
