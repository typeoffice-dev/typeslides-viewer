//! The key check: each way a language can differ from `en` is reported, and the generated
//! code names every message and attribute.

use std::path::PathBuf;

use slideglance_l10n_build::{FtlFile, Problem, check, constant_name, generate_code};

fn file(lang: &str, name: &str, text: &str) -> FtlFile {
    FtlFile {
        lang: lang.into(),
        name: name.into(),
        path: PathBuf::from(format!("strings/{lang}/{name}")),
        text: text.into(),
    }
}

const EN: &str = "hello = Hello { $name }\n    .tooltip = Says hello\nbye = Bye\n";

fn problems(ko: &str) -> Vec<Problem> {
    check(
        &[file("en", "a.ftl", EN), file("ko", "a.ftl", ko)],
        &["ko", "en"],
    )
}

#[test]
fn a_language_with_every_key_passes() {
    let ko = "hello = 안녕 { $name }\n    .tooltip = 인사\nbye = 잘 가\n";
    assert_eq!(problems(ko), vec![]);
}

#[test]
fn a_missing_message_is_reported() {
    let p = problems("hello = 안녕 { $name }\n    .tooltip = 인사\n");
    assert!(
        matches!(&p[..], [Problem::Missing { key, .. }] if key == "bye"),
        "{p:?}"
    );
}

#[test]
fn a_missing_attribute_is_reported() {
    let p = problems("hello = 안녕 { $name }\nbye = 잘 가\n");
    assert!(
        matches!(&p[..], [Problem::Missing { key, .. }] if key == "hello.tooltip"),
        "{p:?}"
    );
}

#[test]
fn an_extra_message_and_attribute_are_reported() {
    let p =
        problems("hello = 안녕\n    .tooltip = 인사\n    .more = 더\nbye = 잘 가\nextra = 남음\n");
    let keys: Vec<_> = p
        .iter()
        .filter_map(|p| match p {
            Problem::Extra { key, .. } => Some(key.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(keys, vec!["hello.more", "extra"], "{p:?}");
}

#[test]
fn a_variable_en_does_not_give_is_reported() {
    let p = problems("hello = 안녕 { $who }\n    .tooltip = 인사\nbye = 잘 가 { $name }\n");
    let vars: Vec<_> = p
        .iter()
        .filter_map(|p| match p {
            Problem::Variable { key, variable, .. } => Some((key.as_str(), variable.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(vars, vec![("bye", "name"), ("hello", "who")], "{p:?}");
}

#[test]
fn variables_inside_selectors_and_functions_count() {
    let en =
        "n = { $count ->\n    [one] one { $what }\n   *[other] { NUMBER($count) } { $what }\n}\n";
    let ko = "n = { NUMBER($count) }개 { $what }\n";
    assert_eq!(
        check(
            &[file("en", "a.ftl", en), file("ko", "a.ftl", ko)],
            &["ko", "en"]
        ),
        vec![]
    );
    let ko = "n = { $count }개 { $other }\n";
    let p = check(
        &[file("en", "a.ftl", en), file("ko", "a.ftl", ko)],
        &["ko", "en"],
    );
    assert!(
        matches!(&p[..], [Problem::Variable { variable, .. }] if variable == "other"),
        "{p:?}"
    );
}

#[test]
fn a_missing_language_or_file_is_reported() {
    let p = check(&[file("en", "a.ftl", EN)], &["ko", "en"]);
    assert!(
        matches!(&p[..], [Problem::MissingFile { lang, .. }] if lang == "ko"),
        "{p:?}"
    );
    let p = check(
        &[
            file("en", "a.ftl", EN),
            file("ko", "a.ftl", EN),
            file("ko", "b.ftl", "x = y\n"),
        ],
        &["ko", "en"],
    );
    assert!(
        matches!(&p[..], [Problem::ExtraFile { name, .. }] if name == "b.ftl"),
        "{p:?}"
    );
}

#[test]
fn a_syntax_error_or_a_duplicate_is_reported() {
    let p = problems("hello = {\n");
    assert!(matches!(p.first(), Some(Problem::Syntax { .. })), "{p:?}");
    let p = problems("hello = 안녕 { $name }\n    .tooltip = 인사\nbye = 잘 가\nbye = 또\n");
    assert!(
        matches!(&p[..], [Problem::Duplicate { id, .. }] if id == "bye"),
        "{p:?}"
    );
}

#[test]
fn constants_name_messages_and_attributes() {
    assert_eq!(constant_name("viewer-exit", None), "VIEWER_EXIT");
    assert_eq!(
        constant_name("viewer-exit", Some("tooltip")),
        "VIEWER_EXIT__TOOLTIP"
    );
}

#[test]
fn the_generated_code_embeds_every_file_and_names_every_key() {
    let dir = std::env::temp_dir().join(format!("sg-l10n-build-{}", std::process::id()));
    for (lang, text) in [
        ("en", EN),
        (
            "ko",
            "hello = 안녕 { $name }\n    .tooltip = 인사\nbye = 잘 가\n",
        ),
    ] {
        std::fs::create_dir_all(dir.join(lang)).unwrap();
        std::fs::write(dir.join(lang).join("a.ftl"), text).unwrap();
    }
    let code = generate_code("demo", &dir, &["ko", "en"]).unwrap();
    assert!(
        code.contains("pub const HELLO: Key = Key::message(\"hello\");"),
        "{code}"
    );
    assert!(
        code.contains("pub const HELLO__TOOLTIP: Key = Key::attribute(\"hello\", \"tooltip\");"),
        "{code}"
    );
    assert!(code.contains("pub const BYE: Key"), "{code}");
    assert_eq!(code.matches("ResourceFile::new(").count(), 2, "{code}");
    std::fs::write(dir.join("ko").join("a.ftl"), "hello = 안녕\n").unwrap();
    assert!(
        generate_code("demo", &dir, &["ko", "en"]).is_err(),
        "a broken language fails the build"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
