//! Opening on the desktop: a presentation folder, a PPTX file and what is neither, chosen,
//! dropped or picked from the recent list; the recent list kept in its file within its bound;
//! a refusal that leaves the presentation shown as it was.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::support;

use egui::{Context, DroppedFile, RawInput, Rect, pos2, vec2};
use support::{app_data, common, deck_in, pptx_in, scratch, slides, viewer_in, with_part};
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_app::hosts::BarCommand;
use typecore_app::hosts::HostsCore;
use typecore_app::keys::{APP_FONTS_PLACE_PAGE, APP_FONTS_UNFETCHED, APP_OPEN_OTHER_FOLDER};
use typecore_app::opening::OpeningCore;
use typecore_app::refusal::OpenAgain;
use typecore_app::refusal::OpenRefusal;
use typecore_app::refusal::RefusalCore;
use typecore_apphost::recent::RECENT_MAX;
use typecore_apphost::recent::RECENT_SCHEMA;
use typecore_apphost::recent::RECENT_SHOWN;
use typecore_apphost::recent::RecentList;
use typecore_commands::CoreCommand;
use typecore_doc::DocError;
use typecore_l10n::{Args, Language, Localizer, Message};
use typecore_look::widgets::{BarOutcome, MessageKind};
use typecore_session::Session;
use typeslides_doc::DeckError;
use typeslides_doc::ENTRY;
use typeslides_pptx::PptxError;
use typeslides_session::SlidesSession;
use typeslides_session::{FOLDER, PPTX};
use typeslides_viewer::SLIDES_TEXTS;
use typeslides_viewer::SlidesRefusal;
use typeslides_viewer::View;
use typeslides_viewer::Viewer;
use typeslides_viewer::commands::Command;
use typeslides_viewer::reason;
use typeslides_viewer::resources;

/// The recent list the app data in `dir` holds.
fn stored(dir: &Path) -> RecentList {
    let loaded = app_data(dir).load::<RecentList>();
    assert!(loaded.fallback.is_none(), "{:?}", loaded.fallback);
    loaded.value
}

/// The kind of the bar `v` shows and its English sentence.
fn bar_of(v: &Viewer) -> Option<(MessageKind, String)> {
    let english = Localizer::new(Language::English, &resources());
    v.bar()
        .map(|bar| (bar.kind, english.message(&bar.message).as_str().to_owned()))
}

/// The English text of `refusal`'s bar.
fn english(refusal: &OpenRefusal) -> String {
    Localizer::new(Language::English, &resources())
        .message(&refusal.message(&SLIDES_TEXTS))
        .as_str()
        .to_owned()
}

#[test]
fn a_presentation_folder_opens_as_a_view_session_and_is_listed_first() {
    let dir = scratch("folder");
    let deck = deck_in(&dir, "quarterly");
    let mut v = viewer_in(&dir);
    assert!(v.presentation().is_none());
    v.set_language(Language::English);
    assert_eq!(v.window_title().as_str(), "TypeSlides Viewer");

    v.open_path(&deck);
    support::opened(&mut v);
    assert_eq!(v.open_refusal(), None);
    assert!(v.presentation().is_some());
    assert_eq!(slides(&v), 3);
    assert_eq!(v.opened(), Some((deck.as_path(), FOLDER)));
    assert_eq!(v.document_name().as_deref(), Some("quarterly"));
    // Nothing is written into the presentation folder: no lock is taken.
    assert!(!deck.join(".typeslides").join("lock").exists());

    let listed = v.recent().entries();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].path, deck);
    assert_eq!(listed[0].kind, FOLDER);
    // The list is in its file, in its schema, for the editor to read.
    let file = std::fs::read(dir.join("app-data").join("recent.json")).unwrap();
    let json: serde_json::Value = serde_json::from_slice(&file).unwrap();
    assert_eq!(json["schema"], RECENT_SCHEMA);
    assert_eq!(stored(&dir), *v.recent());
}

#[test]
fn a_folder_without_the_deck_module_is_refused_and_the_shown_one_stays() {
    let dir = scratch("not-a-deck");
    let deck = deck_in(&dir, "quarterly");
    let other = dir.join("자료");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("notes.txt"), "text").unwrap();
    let mut v = viewer_in(&dir);
    v.open_path(&deck);
    support::opened(&mut v);
    v.go_to(2);

    v.open_path(&other);
    support::opened(&mut v);
    let refusal = v.open_refusal().expect("the folder is refused");
    assert_eq!(
        refusal,
        &OpenRefusal::from(SlidesRefusal::NotAPresentationFolder {
            name: "자료".into()
        })
    );
    assert_eq!(refusal.again(), OpenAgain::Folder);
    assert_eq!(
        english(refusal),
        "The folder “자료” is not a TypeSlides presentation and cannot be opened."
    );
    let korean =
        Localizer::new(Language::Korean, &resources()).message(&refusal.message(&SLIDES_TEXTS));
    assert_eq!(
        korean.as_str(),
        "「자료」 폴더는 TypeSlides 프레젠테이션이 아니어서 열 수 없습니다."
    );
    // The presentation shown stays shown, on the slide it stood on, and the list is as it was.
    assert_eq!(v.opened(), Some((deck.as_path(), FOLDER)));
    assert_eq!(v.slide(), 2);
    assert_eq!(slides(&v), 3);
    assert_eq!(v.recent().entries().len(), 1);

    v.dismiss_open_refusal();
    assert_eq!(v.open_refusal(), None);
}

#[test]
fn a_pptx_file_opens_read_only_through_the_import_and_nothing_is_written() {
    let dir = scratch("pptx");
    let file = pptx_in(&dir, "Plan 2026.pptx");
    let before: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    let bytes = std::fs::read(&file).unwrap();
    let modified = std::fs::metadata(&file).unwrap().modified().unwrap();
    let mut v = Viewer::default();
    v.set_app_fonts(Some(common::app_fonts()));

    v.open_path(&file);
    support::opened(&mut v);
    assert_eq!(v.open_refusal(), None);
    assert!(v.presentation().is_some());
    assert_eq!(slides(&v), 3);
    assert_eq!(v.opened(), Some((file.as_path(), PPTX)));
    assert_eq!(v.document_name().as_deref(), Some("Plan 2026"));
    v.set_language(Language::English);
    assert_eq!(v.window_title().as_str(), "Plan 2026 · Read-only");
    v.set_language(Language::Korean);
    assert_eq!(v.window_title().as_str(), "Plan 2026 · 읽기 전용");
    assert_eq!(v.recent().entries()[0].kind, PPTX);
    // Nothing beside the file, nothing in it.
    let after: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(before, after);
    assert_eq!(std::fs::read(&file).unwrap(), bytes);
    assert_eq!(
        std::fs::metadata(&file).unwrap().modified().unwrap(),
        modified
    );
}

#[test]
fn a_pptx_that_does_not_import_is_refused_with_its_reason() {
    let dir = scratch("bad-pptx");
    let deck = deck_in(&dir, "quarterly");
    let broken = dir.join("broken.PPTX");
    std::fs::write(&broken, b"not a package").unwrap();
    let mut v = viewer_in(&dir);
    v.open_path(&deck);
    support::opened(&mut v);

    v.open_path(&broken);
    support::opened(&mut v);
    let refusal = v.open_refusal().expect("the file is refused");
    assert_eq!(
        refusal,
        &OpenRefusal::from(SlidesRefusal::UnreadablePptx {
            reason: reason::pptx_error(&PptxError::Zip("x".into()))
        })
    );
    assert_eq!(refusal.again(), OpenAgain::File);
    assert_eq!(
        english(refusal),
        "This PPTX file cannot be opened. The file is not a PPTX file or it is damaged."
    );
    assert_eq!(v.opened(), Some((deck.as_path(), FOLDER)));
    assert_eq!(v.recent().entries().len(), 1);
}

/// A PPTX the import refuses is told by the sentence of its kind of failure, never by the
/// error's own text.
#[test]
fn each_import_failure_names_its_kind() {
    let l10n = Localizer::new(Language::English, &resources());
    for (error, said) in [
        (
            DocError::from(DeckError::Read(PptxError::Encrypted)),
            "The file is protected with a password",
        ),
        (
            DocError::from(DeckError::Read(PptxError::Io(std::io::Error::other(
                "/secret/path",
            )))),
            "The file could not be read.",
        ),
        (
            DocError::from(DeckError::Read(PptxError::Zip("central directory".into()))),
            "The file is not a PPTX file or it is damaged.",
        ),
    ] {
        let refusal = OpenRefusal::from(SlidesRefusal::UnreadablePptx {
            reason: reason::doc_error(&error),
        });
        let text = l10n.message(&refusal.message(&SLIDES_TEXTS));
        assert!(
            text.as_str()
                .starts_with(&format!("This PPTX file cannot be opened. {said}")),
            "{text}"
        );
        assert!(!text.as_str().contains("/secret/path") && !text.as_str().contains("central"));
        assert!(l10n.misses().is_empty(), "{:?}", l10n.misses());
    }
}

/// A presentation that holds its slide, but one that cannot be read, is refused with what is
/// wrong with the slide.
#[test]
fn a_slide_that_cannot_be_read_is_told_with_its_reason() {
    let dir = scratch("unread-slide");
    let package = std::fs::read(pptx_in(&dir, "whole.pptx")).unwrap();
    let group = r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="9" name="g"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>"#;
    let deep = format!("{}{}", group.repeat(200), "</p:grpSp>".repeat(200));
    let declared: String = (0..200)
        .map(|i| format!(r#" xmlns:n{i}="urn:n{i}""#))
        .collect();
    for (name, inside, said) in [
        (
            "deep.pptx",
            deep,
            "The slide data of the file is nested deeper than can be read.",
        ),
        (
            "large.pptx",
            format!("<n0:a{declared}/>"),
            "A part of the file holds more than can be read.",
        ),
        (
            "damaged.pptx",
            "<none:a/>".to_owned(),
            "The slide data of the file is damaged and cannot be read.",
        ),
    ] {
        let file = dir.join(name);
        let edited = with_part(&package, "ppt/slides/slide1.xml", |text| {
            text.replacen("</p:spTree>", &format!("{inside}</p:spTree>"), 1)
        });
        std::fs::write(&file, edited).unwrap();
        let mut v = viewer_in(&dir);
        v.open_path(&file);
        support::opened(&mut v);
        let refusal = v.open_refusal().expect("the file is refused");
        assert_eq!(
            english(refusal),
            format!("This PPTX file cannot be opened. {said}")
        );
    }
}

#[test]
fn a_file_that_is_no_presentation_is_refused() {
    let dir = scratch("other-file");
    let sheet = dir.join("매출.xlsx");
    std::fs::write(&sheet, b"sheet").unwrap();
    let mut v = viewer_in(&dir);
    v.open_path(&sheet);
    support::opened(&mut v);
    let refusal = v.open_refusal().unwrap();
    assert_eq!(
        refusal,
        &OpenRefusal::from(SlidesRefusal::NotAPresentation {
            name: "매출.xlsx".into()
        })
    );
    assert_eq!(refusal.again(), OpenAgain::File);
    assert!(v.presentation().is_none());
    assert!(v.recent().entries().is_empty());
}

#[test]
fn the_deck_module_chosen_on_its_own_opens_its_folder() {
    let dir = scratch("entry");
    let deck = deck_in(&dir, "quarterly");
    let mut v = viewer_in(&dir);
    v.open_path(&deck.join(ENTRY));
    support::opened(&mut v);
    assert_eq!(v.open_refusal(), None);
    assert_eq!(v.opened(), Some((deck.as_path(), FOLDER)));
}

#[test]
fn a_path_that_is_gone_is_refused_and_a_gone_recent_entry_leaves_the_list() {
    let dir = scratch("gone");
    let kept = deck_in(&dir, "kept");
    let gone = deck_in(&dir, "제품 소개");
    let mut v = viewer_in(&dir);
    v.open_path(&gone);
    support::opened(&mut v);
    v.open_path(&kept);
    support::opened(&mut v);
    assert_eq!(v.recent().entries().len(), 2);

    std::fs::remove_dir_all(&gone).unwrap();
    v.open_path(&gone);
    support::opened(&mut v);
    assert_eq!(
        v.open_refusal(),
        Some(&OpenRefusal::NotFound {
            name: "제품 소개".into(),
            kind: FOLDER,
            listed: false,
        })
    );
    assert_eq!(v.recent().entries().len(), 2);

    // The second row is the presentation that is gone.
    assert_eq!(v.recent().entries()[1].path, gone);
    v.open_recent(1);
    support::opened(&mut v);
    let refusal = v.open_refusal().unwrap();
    assert_eq!(
        refusal,
        &OpenRefusal::NotFound {
            name: "제품 소개".into(),
            kind: FOLDER,
            listed: true,
        }
    );
    assert_eq!(refusal.again(), OpenAgain::Folder);
    let korean =
        Localizer::new(Language::Korean, &resources()).message(&refusal.message(&SLIDES_TEXTS));
    assert_eq!(
        korean.as_str(),
        "「제품 소개」 프레젠테이션을 찾을 수 없어 최근 목록에서 뺐습니다. 옮기거나 삭제했을 수 있습니다."
    );
    let paths: Vec<_> = v
        .recent()
        .entries()
        .iter()
        .map(|e| e.path.clone())
        .collect();
    assert_eq!(paths, std::slice::from_ref(&kept));
    // The file holds what the window holds.
    assert_eq!(stored(&dir), *v.recent());
    assert_eq!(v.opened(), Some((kept.as_path(), FOLDER)));
}

#[test]
fn a_recent_row_opens_its_presentation() {
    let dir = scratch("recent-row");
    let a = deck_in(&dir, "a");
    let b = pptx_in(&dir, "b.pptx");
    let mut v = viewer_in(&dir);
    v.open_path(&a);
    support::opened(&mut v);
    v.open_path(&b);
    support::opened(&mut v);
    assert_eq!(v.recent().entries()[1].path, a);
    v.open_recent(1);
    support::opened(&mut v);
    assert_eq!(v.opened(), Some((a.as_path(), FOLDER)));
    assert_eq!(v.recent().entries()[0].path, a);
    // A row past the list opens nothing.
    v.open_recent(99);
    support::opened(&mut v);
    assert_eq!(v.opened(), Some((a.as_path(), FOLDER)));
    assert_eq!(v.open_refusal(), None);
}

/// A dropped file is opened as a chosen one: the first of several.
#[derive(Debug)]
struct Dropped(PathBuf);

impl DroppedFile for Dropped {
    fn path(&self) -> &Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

fn drop_frame(ctx: &Context, v: &mut Viewer, files: Vec<PathBuf>) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
        dropped_files: files
            .into_iter()
            .map(|p| Arc::new(Dropped(p)) as Arc<dyn DroppedFile + Send + Sync>)
            .collect(),
        ..RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        v.logic(ui.ctx());
        v.show(ui);
    });
    output.textures_delta.clear();
    support::opened(v);
}

#[test]
fn a_folder_or_file_dropped_on_the_window_opens() {
    let dir = scratch("drop");
    let deck = deck_in(&dir, "quarterly");
    let file = pptx_in(&dir, "b.pptx");
    let ctx = Context::default();
    let mut v = viewer_in(&dir);

    drop_frame(&ctx, &mut v, vec![deck.clone(), file.clone()]);
    assert_eq!(v.opened(), Some((deck.as_path(), FOLDER)));
    drop_frame(&ctx, &mut v, Vec::new());
    assert_eq!(v.opened(), Some((deck.as_path(), FOLDER)));
    drop_frame(&ctx, &mut v, vec![file.clone()]);
    assert_eq!(v.opened(), Some((file.as_path(), PPTX)));
    let sheet = dir.join("x.xlsx");
    std::fs::write(&sheet, b"x").unwrap();
    drop_frame(&ctx, &mut v, vec![sheet]);
    assert!(matches!(
        v.open_refusal()
            .and_then(OpenRefusal::product::<SlidesRefusal>),
        Some(SlidesRefusal::NotAPresentation { .. })
    ));
    assert_eq!(v.opened(), Some((file.as_path(), PPTX)));
}

#[test]
fn the_open_dialog_is_asked_for_once() {
    let mut v = Viewer::default();
    assert!(!v.take_open_request());
    v.request_open();
    v.request_open();
    assert!(v.take_open_request());
    assert!(!v.take_open_request());
}

/// Opening the same presentations again and again keeps one entry each, within the bound,
/// in the window and in the file; the rows the start page shows stay within the shown count.
#[test]
fn opening_k_times_keeps_the_list_within_its_bound() {
    let dir = scratch("k-repeat");
    let decks: Vec<_> = (0..3)
        .map(|k| deck_in(&dir, &format!("deck-{k}")))
        .collect();
    let mut v = viewer_in(&dir);
    for k in 0..30 {
        v.open_path(&decks[k % decks.len()]);
        support::opened(&mut v);
        assert_eq!(v.open_refusal(), None);
        assert!(v.recent().entries().len() <= decks.len());
        assert!(v.recent_rows().len() <= RECENT_SHOWN);
    }
    assert_eq!(v.recent().entries().len(), decks.len());
    assert_eq!(stored(&dir).entries().len(), decks.len());

    // Entries another program wrote past the bound are kept to it when this one writes.
    let entries: Vec<String> = (0..(2 * RECENT_MAX))
        .map(|k| {
            let path = serde_json::to_string(&dir.join(format!("elsewhere-{k}"))).unwrap();
            format!(r#"{{"path":{path},"kind":"folder","opened":{k}}}"#)
        })
        .collect();
    std::fs::write(
        dir.join("app-data").join("recent.json"),
        format!(r#"{{"schema":1,"entries":[{}]}}"#, entries.join(",")),
    )
    .unwrap();
    v.open_path(&decks[0]);
    support::opened(&mut v);
    assert_eq!(v.recent().entries().len(), RECENT_MAX);
    assert_eq!(v.recent().entries()[0].path, decks[0]);
    let file: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("app-data").join("recent.json")).unwrap())
            .unwrap();
    assert_eq!(file["entries"].as_array().unwrap().len(), RECENT_MAX);
    assert_eq!(v.recent_rows().len(), RECENT_SHOWN);
    v.set_recent_shown(5);
    assert_eq!(v.recent_rows().len(), 5);
    v.set_recent_shown(500);
    assert_eq!(v.recent_rows().len(), RECENT_MAX);
}

#[test]
fn an_entry_the_editor_recorded_meanwhile_is_kept() {
    let dir = scratch("shared");
    let a = deck_in(&dir, "a");
    let b = deck_in(&dir, "b");
    let mut v = viewer_in(&dir);
    v.open_path(&a);
    support::opened(&mut v);
    // The editor records b in the same file while this window holds its list.
    let mut list = stored(&dir);
    list.record(typecore_apphost::recent::RecentEntry {
        path: b.clone(),
        kind: FOLDER,
        opened: 1,
    });
    app_data(&dir).save(&list).unwrap();
    let c = deck_in(&dir, "c");
    v.open_path(&c);
    support::opened(&mut v);
    let paths: Vec<_> = v
        .recent()
        .entries()
        .iter()
        .map(|e| e.path.clone())
        .collect();
    assert_eq!(paths, [c, b, a]);
}

/// A presentation folder the viewer may not read is refused as unreadable, not as a folder
/// without the deck module.
#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_read_is_refused_as_unreadable() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("unreadable-folder");
    let deck = deck_in(&dir, "quarterly");
    let mut v = viewer_in(&dir);
    std::fs::set_permissions(&deck, std::fs::Permissions::from_mode(0o000)).unwrap();
    v.open_path(&deck);
    support::opened(&mut v);
    std::fs::set_permissions(&deck, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(
        v.open_refusal(),
        Some(&OpenRefusal::UnreadableFolder {
            name: "quarterly".to_owned()
        })
    );
    assert!(v.presentation().is_none());
}

#[test]
fn a_file_damaged_meanwhile_keeps_the_list_the_window_holds() {
    let dir = scratch("damaged-meanwhile");
    let a = deck_in(&dir, "a");
    let b = deck_in(&dir, "b");
    let mut v = viewer_in(&dir);
    v.open_path(&a);
    support::opened(&mut v);
    std::fs::write(dir.join("app-data").join("recent.json"), b"{ broken").unwrap();
    v.open_path(&b);
    support::opened(&mut v);
    let paths: Vec<_> = stored(&dir)
        .entries()
        .iter()
        .map(|e| e.path.clone())
        .collect();
    assert_eq!(paths, [b, a]);
}

#[test]
fn the_rows_name_the_folder_it_is_in_and_when_it_changed() {
    let dir = scratch("rows");
    let deck = deck_in(&dir, "quarterly");
    let file = pptx_in(&dir, "Plan 2026.pptx");
    let mut v = viewer_in(&dir);
    v.open_path(&deck);
    support::opened(&mut v);
    v.open_path(&file);
    support::opened(&mut v);
    v.set_language(Language::Korean);
    let rows = v.recent_rows().to_vec();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].name, "Plan 2026");
    assert_eq!(rows[0].kind, PPTX);
    assert_eq!(rows[1].name, "quarterly");
    let parent = dir.canonicalize().unwrap();
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let shown = match home.as_deref().and_then(|h| parent.strip_prefix(h).ok()) {
        Some(rest) => format!("~/{}", rest.display()),
        None => parent.display().to_string(),
    };
    assert_eq!(rows[1].location, shown);
    let at = rows[0].modified.expect("the file has a time");
    assert!(at.date.era_year().extended_year >= 2026, "{at:?}");
    assert!(rows[1].modified.is_some());
    // Rows are kept until the list changes.
    v.set_language(Language::English);
    assert_eq!(v.recent_rows(), rows.as_slice());
}

#[test]
fn a_recent_file_that_does_not_read_starts_an_empty_list_and_is_written_again() {
    let dir = scratch("unread");
    let file = dir.join("app-data").join("recent.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let unread = Some((
        MessageKind::Info,
        "The recent list cannot be read, so it is shown empty. Opening a presentation starts \
         a new list."
            .to_owned(),
    ));
    let deck = deck_in(&dir, "quarterly");
    // A list of an older schema, and one that is not the list's JSON.
    for text in [&br#"{"schema": 0, "entries": []}"#[..], b"{ broken"] {
        std::fs::write(&file, text).unwrap();
        let mut v = viewer_in(&dir);
        assert!(v.recent().entries().is_empty());
        assert_eq!(bar_of(&v), unread);
        // The file is left as it was until a presentation is opened.
        assert_eq!(std::fs::read(&file).unwrap(), text);
        v.open_path(&deck);
        support::opened(&mut v);
        assert_eq!(bar_of(&v), None);
        assert_eq!(stored(&dir).entries().len(), 1);
    }

    std::fs::write(&file, b"{ broken").unwrap();
    let mut v = viewer_in(&dir);
    assert_eq!(bar_of(&v), unread);
    v.bar_pressed(&Context::default(), BarOutcome::Closed);
    assert_eq!(bar_of(&v), None);
}

#[test]
fn a_recent_list_a_newer_app_wrote_is_left_as_it_is() {
    let dir = scratch("newer");
    let file = dir.join("app-data").join("recent.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let newer = br#"{"schema": 2, "entries": [{"path": "/elsewhere", "kind": "folder", "opened": 1, "pinned": true}]}"#;
    std::fs::write(&file, newer).unwrap();
    let newer_bar = Some((
        MessageKind::Info,
        "The recent list was saved by a newer version of the app and cannot be read. The list \
         is left as it is."
            .to_owned(),
    ));
    let deck = deck_in(&dir, "quarterly");
    let other = deck_in(&dir, "other");
    let mut v = viewer_in(&dir);
    assert!(v.recent().entries().is_empty());
    assert_eq!(bar_of(&v), newer_bar);
    // Opening presentations adds nothing, writes nothing and raises no warning.
    v.open_path(&deck);
    support::opened(&mut v);
    v.open_path(&other);
    support::opened(&mut v);
    assert_eq!(v.open_refusal(), None);
    assert!(v.recent().entries().is_empty());
    assert!(v.recent_rows().is_empty());
    assert_eq!(bar_of(&v), newer_bar);
    drop(v);
    assert_eq!(std::fs::read(&file).unwrap(), newer);
    // A newer list that appears while the window is open is kept too.
    std::fs::write(&file, br#"{"schema": 1, "entries": []}"#).unwrap();
    let mut v = viewer_in(&dir);
    v.open_path(&deck);
    support::opened(&mut v);
    assert_eq!(v.recent().entries().len(), 1);
    std::fs::write(&file, newer).unwrap();
    v.open_path(&other);
    support::opened(&mut v);
    assert!(v.recent().entries().is_empty());
    assert_eq!(bar_of(&v), newer_bar);
    drop(v);
    assert_eq!(std::fs::read(&file).unwrap(), newer);
}

#[test]
fn a_recent_list_that_cannot_be_written_is_kept_for_the_window_and_said() {
    let dir = scratch("unsaved");
    let deck = deck_in(&dir, "quarterly");
    // The list's file is a folder, which a file cannot be renamed over.
    let file = dir.join("app-data").join("recent.json");
    std::fs::create_dir_all(file.join("in-the-way")).unwrap();
    let mut v = viewer_in(&dir);
    v.open_path(&deck);
    support::opened(&mut v);
    assert_eq!(v.open_refusal(), None);
    assert_eq!(
        bar_of(&v).map(|(kind, _)| kind),
        Some(MessageKind::Warning),
        "{:?}",
        bar_of(&v)
    );
    assert_eq!(v.recent().entries().len(), 1);
    // No temporary file is left beside it.
    let left: Vec<_> = std::fs::read_dir(file.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(left, ["recent.json"]);
    v.bar_pressed(&Context::default(), BarOutcome::Closed);
    // The list that did not read is told after the one not saved is closed.
    assert_eq!(bar_of(&v).map(|(kind, _)| kind), Some(MessageKind::Info));
    v.bar_pressed(&Context::default(), BarOutcome::Closed);
    assert_eq!(bar_of(&v), None);
}

/// Time to first paint: from the open to the end of the first frame that draws the
/// presentation, for each folder or PPTX file `$TYPESLIDES_FIRST_PAINT` lists (separated by
/// the platform's path separator), five times each; the median and the spread are printed.
/// Run on its own: `cargo test --release --test all -- --ignored first_paint`.
#[test]
#[ignore = "a measurement over presentations outside this repository"]
fn first_paint() {
    let Some(paths) = std::env::var_os("TYPESLIDES_FIRST_PAINT") else {
        panic!("TYPESLIDES_FIRST_PAINT names the presentations to open");
    };
    let fonts = common::app_fonts();
    for path in std::env::split_paths(&paths) {
        let mut times = Vec::new();
        let mut count = 0;
        for _ in 0..5 {
            let ctx = Context::default();
            let mut v = Viewer::default();
            v.set_app_fonts(Some(fonts.clone()));
            let start = std::time::Instant::now();
            v.open_path(&path);
            support::opened(&mut v);
            assert_eq!(v.open_refusal(), None, "{}", path.display());
            drop_frame(&ctx, &mut v, Vec::new());
            times.push(start.elapsed().as_secs_f64() * 1000.0);
            assert!(v.canvas().cache().drawn_count() > 0, "{}", path.display());
            count = slides(&v);
        }
        times.sort_by(f64::total_cmp);
        println!(
            "first paint {}: median {:.0} ms, min {:.0} ms, max {:.0} ms, {count} slides",
            path.display(),
            times[2],
            times[0],
            times[4],
        );
    }
}

/// The window's one bar: a refusal first, with the button that opens the dialog again, then
/// the recent list's notices; each closes from its close button.
#[test]
fn the_bar_shows_the_most_urgent_state_and_its_buttons_act() {
    let dir = scratch("bar");
    let file = dir.join("app-data").join("recent.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, b"{ broken").unwrap();
    let mut v = viewer_in(&dir);
    // The start page tells the list did not read.
    let bar = v.bar().expect("the unread list is told");
    assert_eq!(bar.kind, MessageKind::Info);
    assert!(bar.actions.is_empty());
    assert!(bar.closable);

    // A refusal comes before it, with its button.
    v.open_path(&dir.join("nothing-here"));
    support::opened(&mut v);
    let bar = v.bar().unwrap();
    assert_eq!(bar.kind, MessageKind::Error);
    assert_eq!(bar.actions[0].text, APP_OPEN_OTHER_FOLDER);
    v.bar_pressed(
        &Context::default(),
        BarOutcome::Action(BarCommand::OpenAgain),
    );
    assert!(v.take_open_request());
    assert_eq!(v.open_refusal(), None);
    // The unread notice is back once the refusal is closed, and closes on its own button.
    assert_eq!(v.bar().unwrap().kind, MessageKind::Info);
    v.bar_pressed(&Context::default(), BarOutcome::Closed);
    assert_eq!(v.bar(), None);

    // A list that cannot be written warns over the presentation shown.
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir_all(file.join("in-the-way")).unwrap();
    let deck = deck_in(&dir, "quarterly");
    v.open_path(&deck);
    support::opened(&mut v);
    let bar = v.bar().unwrap();
    assert_eq!(bar.kind, MessageKind::Warning);
    v.bar_pressed(&Context::default(), BarOutcome::Closed);
    assert_eq!(v.bar(), None);
    assert!(!v.take_open_request());
}

/// 「다른 폴더 열기…」 on a refusal runs 「열기」 through the command table: it asks the app for
/// its dialog only while the app answers 「열기」, and closes the bar either way.
#[test]
fn the_bar_asks_for_the_dialog_again_through_the_command_table() {
    let dir = scratch("open-again-command");
    let mut v = viewer_in(&dir);
    v.open_path(&dir.join("nothing-here"));
    support::opened(&mut v);
    v.bar_pressed(
        &Context::default(),
        BarOutcome::Action(BarCommand::OpenAgain),
    );
    assert!(v.take_open_request());
    let mut unanswered = Viewer::default();
    unanswered.open_path(&dir.join("nothing-here"));
    support::opened(&mut unanswered);
    unanswered.bar_pressed(
        &Context::default(),
        BarOutcome::Action(BarCommand::OpenAgain),
    );
    assert!(!unanswered.take_open_request(), "no app answers 「열기」");
    assert_eq!(unanswered.open_refusal(), None);
}

/// 「최근 사용한 파일 열기」 reads the recent list: disabled while it is empty or a show runs,
/// the command opens the most recent entry and a row of the menu bar's submenu its own.
#[test]
fn open_recent_runs_on_the_recent_list_through_the_command_table() {
    let dir = scratch("open-recent-command");
    let first = deck_in(&dir, "분기 보고");
    let second = deck_in(&dir, "제품 소개");
    let ctx = Context::default();
    let mut v = viewer_in(&dir);
    assert!(
        !v.enabled(Command::Core(CoreCommand::OpenRecent)),
        "an empty list"
    );
    assert!(!v.run_recent(0));
    v.open_path(&first);
    support::opened(&mut v);
    v.open_path(&second);
    support::opened(&mut v);
    let names: Vec<String> = v.recent_rows().iter().map(|r| r.name.clone()).collect();
    assert_eq!(names, ["제품 소개", "분기 보고"]);
    let files = typeslides_doc::read_folder(&first).unwrap();
    v.open(Session::view_files(files, ENTRY, Some(common::app_fonts())));
    assert_eq!(v.document_name(), None);
    assert!(v.enabled(Command::Core(CoreCommand::OpenRecent)));
    assert!(v.run(&ctx, Command::Core(CoreCommand::OpenRecent)));
    support::opened(&mut v);
    assert_eq!(v.document_name().as_deref(), Some("제품 소개"));
    assert!(v.run_recent(1));
    support::opened(&mut v);
    assert_eq!(v.document_name().as_deref(), Some("분기 보고"));
    v.set_view(View::Show);
    assert!(!v.run_recent(0), "not during a show");
}

/// A name in decomposed form (NFD), as macOS hands file names over.
fn decomposed(name: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    name.nfd().collect()
}

/// A presentation whose file name comes decomposed is shown by its composed name in the
/// window's title, the recent list and the PDF's name, and is still read from the path as given.
#[test]
fn a_decomposed_file_name_is_shown_composed() {
    let dir = scratch("decomposed-name");
    let file = pptx_in(&dir, &decomposed("가나 보고서.pptx"));
    assert_ne!(decomposed("가나 보고서"), "가나 보고서");
    let mut v = Viewer::default();
    v.set_app_fonts(Some(common::app_fonts()));
    v.open_path(&file);
    support::opened(&mut v);
    assert_eq!(v.open_refusal(), None);
    assert_eq!(v.opened(), Some((file.as_path(), PPTX)));
    assert_eq!(v.document_name().as_deref(), Some("가나 보고서"));
    v.set_language(Language::Korean);
    assert_eq!(v.window_title().as_str(), "가나 보고서 · 읽기 전용");
    assert_eq!(v.recent().entries()[0].name(), "가나 보고서");
    assert_eq!(v.pdf_name().as_deref(), Some("가나 보고서.pdf"));

    // The browser hands over names alone: a refused one is named composed too.
    let mut web = Viewer::default();
    assert!(!web.open_bytes(&decomposed("가나 보고서.txt"), b"text".to_vec(), None));
    assert_eq!(
        web.open_refusal(),
        Some(&OpenRefusal::from(SlidesRefusal::NotAPresentation {
            name: "가나 보고서.txt".into()
        }))
    );
}

/// The bar that says app fonts could not be fetched stays through an opening, since every
/// presentation opened meanwhile lacks them, names the files, asks for the retry once its
/// 「다시 시도」 is pressed, and goes when closed.
#[test]
fn the_fonts_bar_outlives_an_opening_retries_and_closes() {
    let dir = scratch("fonts-bar");
    let file = pptx_in(&dir, "Plan 2026.pptx");
    let mut v = Viewer::default();
    v.set_app_fonts(Some(common::app_fonts()));
    let unfetched = Message::new(
        APP_FONTS_UNFETCHED,
        Args::new()
            .text("files", "NotoSansCJKkr-Regular.otf")
            .message(
                "place",
                Message::new(
                    APP_FONTS_PLACE_PAGE,
                    Args::new().text("address", "https://viewer.example.org/fonts/"),
                ),
            ),
    );
    v.fonts_failed(unfetched.clone());
    v.open_path(&file);
    assert_eq!(
        bar_of(&v),
        Some((
            MessageKind::Error,
            "Some app fonts could not be downloaded from this page's server (https://viewer.example.org/fonts/). Not downloaded: NotoSansCJKkr-Regular.otf"
                .to_owned()
        ))
    );
    let ctx = Context::default();
    assert!(!v.take_fonts_retry());
    v.bar_pressed(&ctx, BarOutcome::Action(BarCommand::RetryFonts));
    assert_eq!(bar_of(&v), None);
    assert!(v.take_fonts_retry());
    assert!(!v.take_fonts_retry());

    v.fonts_failed(unfetched);
    v.bar_pressed(&ctx, BarOutcome::Closed);
    assert_eq!(bar_of(&v), None);
    assert!(!v.take_fonts_retry());
}

/// The bar that says the browser runs the viewer slowly at this address is a warning, says to
/// open the page at an HTTPS address, and goes when closed.
#[test]
fn the_slow_origin_bar_warns_and_closes() {
    let mut v = Viewer::default();
    assert_eq!(bar_of(&v), None);
    v.slow_origin();
    let (kind, text) = bar_of(&v).expect("a bar");
    assert_eq!(kind, MessageKind::Warning);
    assert!(text.contains("HTTPS"), "{text}");
    v.bar_pressed(&Context::default(), BarOutcome::Closed);
    assert_eq!(bar_of(&v), None);
}
