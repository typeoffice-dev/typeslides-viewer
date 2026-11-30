//! Rules of hiding slides (viewer.md 「보기」 슬라이드 숨기기): what the viewer refuses to write
//! and why, what a signature survives, and the hidden slides a show plays.

mod support;

use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use egui::{Context, Key, Modifiers};
use slideglance_viewer::AppCore;
use slideglance_viewer::commands::Command;
use slideglance_viewer::commands::ViewerCommand;
use slideglance_viewer::dispatch::DispatchCore;
use slideglance_viewer::hosts::HostsCore;
use slideglance_viewer::keys::{VIEWER_HIDE_FAILED, VIEWER_SIGNATURE_DROPPED};
use slideglance_viewer::opening::OpeningCore;
use slideglance_viewer::{Viewer, resources};
use support::show::{key, run, show_in, viewer};
use support::{deck_in, scratch, signed_pptx_in, viewer_in};
use typecore_l10n::{Language, Localizer};
use typecore_look::widgets::MessageKind;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

/// Runs the viewer's logic until `done`, the session's thread answering.
fn until(ctx: &Context, v: &mut Viewer, done: impl Fn(&Viewer) -> bool) {
    let end = Instant::now() + Duration::from_secs(60);
    while !done(v) {
        assert!(Instant::now() < end, "the session never answered");
        std::thread::sleep(Duration::from_millis(5));
        v.logic(ctx);
    }
}

fn hidden(v: &Viewer) -> Vec<usize> {
    let deck = v.presentation().unwrap();
    (0..deck.slides.len())
        .filter(|i| deck.slides[*i].slide.show == Some(false))
        .collect()
}

/// Every file of the folder `deck`, by path, to see that nothing was written.
fn folder_bytes(deck: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut files = Vec::new();
    let mut stack = vec![deck.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let mut entries: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        entries.sort();
        for path in entries {
            match path.is_dir() {
                true => stack.push(path),
                false => files.push((path.clone(), std::fs::read(&path).unwrap())),
            }
        }
    }
    files.sort();
    files
}

/// The sentence of the warning bar a refused hiding shows, whole, with its reason.
fn refusal(v: &Viewer) -> String {
    let bar = v.bar().expect("the warning bar");
    assert_eq!(bar.kind, MessageKind::Warning);
    assert_eq!(bar.message.key, VIEWER_HIDE_FAILED);
    Localizer::new(Language::Korean, &resources())
        .text_with(bar.message.key, &bar.message.args)
        .as_str()
        .to_owned()
}

/// A viewer on a copy of the test deck whose file `file` is rewritten by `edit`.
fn edited(name: &str, file: &str, edit: impl Fn(String) -> String) -> (Viewer, PathBuf) {
    let dir = scratch(name);
    let deck = deck_in(&dir, "분기 보고");
    let path = deck.join(file);
    let source = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, edit(source)).unwrap();
    let mut v = viewer_in(&dir);
    v.open_path(&deck);
    support::opened(&mut v);
    (v, deck)
}

/// An element that makes several slides, or a hidden state the code computes, is not changed;
/// the bar says which, and nothing is written.
#[test]
fn a_slide_the_code_makes_for_others_or_hides_by_a_computation_is_left_as_it_is_with_its_reason() {
    let ctx = Context::default();
    let (mut v, deck) = edited("rules-b-hide-shared", "deck.tsx", |s| {
        s.replace(
            "<Aside />",
            "{[\"x\", \"y\"].map((k) => <Slide layout=\"title-content\" key={k} />)}",
        )
        .replace("import { Presentation }", "import { Presentation, Slide }")
    });
    let before = folder_bytes(&deck);
    assert!(
        v.presentation().unwrap().slides.len() >= 4,
        "two slides of one element"
    );
    v.pick_slide(3, Modifiers::NONE);
    assert!(v.run(&ctx, Command::Product(ViewerCommand::HideSlide)));
    until(&ctx, &mut v, |v| v.bar().is_some());
    let said = refusal(&v);
    assert!(
        said.contains("다른 슬라이드와 같은 코드로 만들어 따로 바꿀 수 없습니다"),
        "{said}"
    );
    assert!(said.contains("슬라이드 4"), "{said}");
    assert_eq!(folder_bytes(&deck), before, "nothing was written");
    assert!(!hidden(&v).contains(&3));

    let (mut v, deck) = edited("rules-b-hide-computed", "slides/words.tsx", |s| {
        s.replace(
            "<Slide layout=\"title-content\" key=\"words\">",
            "<Slide layout=\"title-content\" key=\"words\" hidden={flag}>",
        )
        .replace(
            "export default function Words",
            "const flag = false;\n\nexport default function Words",
        )
    });
    let before = folder_bytes(&deck);
    v.pick_slide(0, Modifiers::NONE);
    assert!(v.run(&ctx, Command::Product(ViewerCommand::HideSlide)));
    until(&ctx, &mut v, |v| v.bar().is_some());
    let said = refusal(&v);
    assert!(
        said.contains("숨김 여부는 코드가 계산하므로 여기서 바꿀 수 없습니다"),
        "{said}"
    );
    assert_eq!(folder_bytes(&deck), before, "nothing was written");
}

/// `zip` with the references of the slide parts named in `unsigned` taken out of its signature:
/// those parts are no longer what the signature points at.
fn leaving_out(zip: &[u8], unsigned: &[&str]) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(zip)).unwrap();
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).unwrap();
        let name = file.name().unwrap().to_string();
        let mut data = Vec::new();
        file.read_to_end(&mut data).unwrap();
        if name == "_xmlsignatures/sig1.xml" {
            let mut text = String::from_utf8(data).unwrap();
            for part in unsigned {
                let start = text
                    .find(&format!("<Reference URI=\"/{part}?"))
                    .expect("the part is signed");
                let end =
                    start + text[start..].find("</Reference>").unwrap() + "</Reference>".len();
                text.replace_range(start..end, "");
            }
            data = text.into_bytes();
        }
        out.start_file(name, SimpleFileOptions::default()).unwrap();
        out.write_all(&data).unwrap();
    }
    out.finish().unwrap().into_inner()
}

fn signatures(file: &Path) -> Vec<String> {
    let mut archive = ZipArchive::new(Cursor::new(std::fs::read(file).unwrap())).unwrap();
    (0..archive.len())
        .map(|i| archive.by_index(i).unwrap().name().unwrap().to_string())
        .filter(|n| n.starts_with("_xmlsignatures/"))
        .collect()
}

/// A change to a part the signature does not point at leaves the signature and says nothing; a
/// change to a part it points at removes it and says so.
#[test]
fn hiding_a_slide_the_signature_does_not_point_at_keeps_the_signature() {
    let ctx = Context::default();
    let dir = scratch("rules-b-hide-keep-signature");
    let file = signed_pptx_in(&dir, "서명.pptx");
    let signed = std::fs::read(&file).unwrap();
    std::fs::write(&file, leaving_out(&signed, &["ppt/slides/slide1.xml"])).unwrap();
    let all = signatures(&file);
    assert!(all.contains(&"_xmlsignatures/sig1.xml".to_string()));
    let mut v = viewer_in(&dir);
    v.open_path(&file);
    support::opened(&mut v);
    v.pick_slide(0, Modifiers::NONE);
    assert!(v.run(&ctx, Command::Product(ViewerCommand::HideSlide)));
    until(&ctx, &mut v, |v| hidden(v).contains(&0));
    // Let the answer of the write land before looking for a bar it would raise.
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(5));
        v.logic(&ctx);
    }
    assert!(
        v.bar().is_none(),
        "no warning: {:?}",
        v.bar().map(|b| b.message.key)
    );
    assert_eq!(signatures(&file), all, "the signature stays");
    v.pick_slide(1, Modifiers::NONE);
    assert!(v.run(&ctx, Command::Product(ViewerCommand::HideSlide)));
    until(&ctx, &mut v, |v| v.bar().is_some());
    assert_eq!(v.bar().unwrap().message.key, VIEWER_SIGNATURE_DROPPED);
    assert!(
        signatures(&file).is_empty(),
        "a part it points at went: the signature went"
    );
}

/// The slide index the number `n` names in the frames' show, typed and confirmed.
fn go_to_number(h: &mut egui_kittest::Harness<'static, support::Framed>, n: Key) {
    key(h, n);
    key(h, Key::Enter);
}

const SCREEN: (f32, f32) = (1296.0, 736.0);

/// With 「숨긴 슬라이드 표시」 off, a number takes the show to a hidden slide and shows it, and
/// 「다음」 and 「이전」 go to the playable slides after and before it in the deck's order; turned
/// on or off during the show the setting leaves the slide shown where it is, and the next
/// move follows the new order.
#[test]
fn a_hidden_slide_reached_by_number_is_shown_and_the_steps_go_to_the_playable_slides_around_it() {
    let mut h = show_in("rules-b-hidden-by-number", SCREEN, 0.25, 0);
    assert!(!viewer(&h).checked(Command::Product(ViewerCommand::ShowHidden)));
    go_to_number(&mut h, Key::Num4);
    assert_eq!(viewer(&h).showing(), Some(3), "the hidden slide is shown");
    key(&mut h, Key::ArrowRight);
    assert_eq!(
        viewer(&h).showing(),
        Some(4),
        "next: the playable one after it"
    );
    go_to_number(&mut h, Key::Num4);
    key(&mut h, Key::ArrowLeft);
    assert_eq!(
        viewer(&h).showing(),
        Some(2),
        "previous: the playable one before it"
    );
    // Turned on while a hidden slide is shown: it stays, and the order now includes it.
    go_to_number(&mut h, Key::Num4);
    run(&mut h, Command::Product(ViewerCommand::ShowHidden));
    assert!(viewer(&h).checked(Command::Product(ViewerCommand::ShowHidden)));
    assert_eq!(viewer(&h).showing(), Some(3), "the slide shown stays");
    key(&mut h, Key::ArrowLeft);
    assert_eq!(viewer(&h).showing(), Some(2));
    key(&mut h, Key::ArrowRight);
    assert_eq!(viewer(&h).showing(), Some(3), "played in its place");
    // Turned off on a hidden slide: it stays; the next move skips it again.
    run(&mut h, Command::Product(ViewerCommand::ShowHidden));
    assert_eq!(viewer(&h).showing(), Some(3), "the slide shown stays");
    key(&mut h, Key::ArrowRight);
    assert_eq!(viewer(&h).showing(), Some(4));
}
