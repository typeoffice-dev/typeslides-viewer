//! The gallery of the shared panels' own widgets: every widget of [`CATALOGUE`] drawn in its
//! variants and states with the look's UI fonts, a snapshot of each written to `tests/snapshots/`
//! (`UPDATE_SNAPSHOTS=1` writes them anew), and a widget this module defines but the catalogue
//! or the gallery lacks fails a test.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use egui::{Frame, Theme, Ui, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use slideglance_font::{AppFonts, DirectorySource};
use typecore_l10n::{Args, Key, Language, Localizer, ResourceFile, Resources};
use typecore_look::Look;
use typecore_look::palette::colors;
use typecore_look::widgets::Surface;
use typecore_render::boxes::search::SearchExcerpt;

use super::{
    CATALOGUE, CommentWriting, CommentsAnswer, CommentsList, DraftCard, FindResults, ResultRow,
    ThreadCard,
};

/// Which snapshot draws which widget of the catalogue.
const GALLERY: &[(&str, &[&str])] = &[
    ("viewer_find_results", &["FindResults"]),
    ("viewer_comments_list", &["CommentsList"]),
    (
        "viewer_comments_writing",
        &["CommentsList", "CommentWriting", "DraftCard"],
    ),
];

/// A product's wording the gallery draws, for the tests only: where a hit or a comment stands.
static GALLERY_COPY: Resources = Resources::new(
    "typecore-panels gallery",
    &[
        ResourceFile::new(
            "ko",
            "gallery.ftl",
            include_str!("../../tests/strings/ko/gallery.ftl"),
        ),
        ResourceFile::new(
            "en",
            "gallery.ftl",
            include_str!("../../tests/strings/en/gallery.ftl"),
        ),
    ],
);

/// The app font set the crate's own kittests measure with, from `$SLIDEGLANCE_FONTS`.
fn test_app_fonts() -> Arc<AppFonts> {
    let dir = std::env::var_os("SLIDEGLANCE_FONTS")
        .map(PathBuf::from)
        .expect("SLIDEGLANCE_FONTS names the app font set");
    Arc::new(AppFonts::new(DirectorySource::new(dir)).expect("the app font set's lock reads"))
}

/// The screen text the gallery draws: the units', the look's, the panels' and the product's
/// copy.
fn test_resources() -> [&'static Resources; 4] {
    [
        &typecore_l10n::RESOURCES,
        &typecore_look::RESOURCES,
        &crate::RESOURCES,
        &GALLERY_COPY,
    ]
}

struct State {
    look: Look,
    l10n: Localizer,
    app: Arc<AppFonts>,
}

fn harness(
    width: f32,
    height: f32,
    mut draw: impl FnMut(&mut Ui, &mut State) + 'static,
) -> Harness<'static, State> {
    let state = State {
        look: Look::new(),
        l10n: Localizer::new(Language::Korean, &test_resources()),
        app: test_app_fonts(),
    };
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(width, height))
        .build_ui_state(
            move |ui, s: &mut State| {
                if s.look.fonts().is_none() {
                    let app = Arc::clone(&s.app);
                    s.look.set_fonts(ui.ctx(), &app, Language::Korean);
                }
                s.look.apply_once(ui.ctx());
                draw(ui, s);
            },
            state,
        );
    h.run();
    h
}

fn excerpt(before: &str, matched: &str, after: &str) -> SearchExcerpt {
    SearchExcerpt {
        before: before.to_owned(),
        matched: matched.to_owned(),
        after: after.to_owned(),
        cut_before: false,
        cut_after: true,
    }
}

#[test]
fn find_results_snapshot() {
    let mut h = harness(420.0, 260.0, |ui, s| {
        let l10n = &s.l10n;
        let place = |key: &'static str, n: f64| {
            l10n.text_with(Key::message(key), &Args::new().number("number", n))
        };
        let rows = vec![
            ResultRow {
                place: place("gallery-place", 2.0),
                excerpt: excerpt("", "매출", " 412억 원, 전년 같은 분기보다"),
            },
            ResultRow {
                place: place("gallery-place", 3.0),
                excerpt: excerpt("3분기 ", "매출", "은 신규 계약"),
            },
            ResultRow {
                place: place("gallery-place-notes", 3.0),
                excerpt: excerpt("", "매출", "은 신규 계약 34건이"),
            },
        ];
        let title = l10n.text_with(
            Key::message("viewer-find-results-title"),
            &Args::new().text("name", "매출").number("count", 3.0),
        );
        let name = l10n.text(Key::message("viewer-find-results-name"));
        Frame::new()
            .fill(Surface::Workspace.fill(colors(ui)))
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                FindResults::new(&s.look, name, title, &rows, Some(1)).show(ui);
            });
    });
    h.snapshot("viewer_find_results");
}

#[test]
fn comments_list_snapshot() {
    let mut h = harness(320.0, 420.0, |ui, s| {
        let l10n = &s.l10n;
        let text = |key: &'static str| l10n.text(Key::message(key));
        let place = l10n.text_with(
            Key::message("gallery-place-named"),
            &Args::new().number("number", 3.0).text("name", "매출"),
        );
        let cards = vec![
            ThreadCard {
                author: "박서연".to_owned(),
                initials: None,
                when: Some(l10n.number(2026.0, Some(0))),
                place: place.clone(),
                text: "412억은 결산 확정치인가요?".to_owned(),
                replies: vec![("김민준".to_owned(), None, "확정치입니다.".to_owned())],
                resolved: false,
            },
            ThreadCard {
                author: "최도윤".to_owned(),
                initials: Some("CD".to_owned()),
                when: None,
                place,
                text: "요약을 고쳐 주세요.".to_owned(),
                replies: Vec::new(),
                resolved: true,
            },
        ];
        Frame::new()
            .fill(Surface::Pane.fill(colors(ui)))
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                CommentsList::new(
                    &s.look,
                    text("viewer-comments-pane-name"),
                    text("viewer-comments-close"),
                    [
                        text("viewer-comments-previous"),
                        text("viewer-comments-next"),
                    ],
                    &cards,
                    Some(0),
                )
                .show(ui);
            });
    });
    h.snapshot("viewer_comments_list");
}

/// The pane of an app that writes comments, with a comment being written: 「새 메모」 before the
/// steps, and the new comment's card above the threads holding the words typed so far.
fn writing_pane(ui: &mut Ui, s: &mut State, draft: &mut String, answers: &mut Vec<CommentsAnswer>) {
    let l10n = &s.l10n;
    let text = |key: &'static str| l10n.text(Key::message(key));
    let place = l10n.text_with(
        Key::message("gallery-place"),
        &Args::new().number("number", 3.0),
    );
    let cards = [ThreadCard {
        author: "최도윤".to_owned(),
        initials: Some("CD".to_owned()),
        when: None,
        place: place.clone(),
        text: "요약을 고쳐 주세요.".to_owned(),
        replies: Vec::new(),
        resolved: false,
    }];
    Frame::new()
        .fill(Surface::Pane.fill(colors(ui)))
        .show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            let list = CommentsList::new(
                &s.look,
                text("viewer-comments-pane-name"),
                text("viewer-comments-close"),
                [
                    text("viewer-comments-previous"),
                    text("viewer-comments-next"),
                ],
                &cards,
                None,
            )
            .headless()
            .writing(CommentWriting {
                new_comment: text("viewer-comments-new"),
                draft: Some(DraftCard {
                    author: "박서연".to_owned(),
                    initials: None,
                    place,
                    text: draft,
                    field: text("viewer-comments-field"),
                    post: text("viewer-comments-post"),
                    cancel: text("viewer-comments-cancel"),
                    focus: false,
                }),
            });
            answers.extend(list.show(ui));
        });
}

#[test]
fn comments_writing_snapshot() {
    let mut draft = "12%는 잠정치인가요?".to_owned();
    let mut h = harness(320.0, 420.0, move |ui, s| {
        writing_pane(ui, s, &mut draft, &mut Vec::new());
    });
    h.run();
    h.snapshot("viewer_comments_writing");
}

/// 「게시」 waits for words; with words it answers `Post`, and 「취소」 answers `Cancel`.
#[test]
fn the_comment_written_is_posted_once_it_holds_words() {
    let answers = Rc::new(RefCell::new(Vec::new()));
    let words = Rc::new(RefCell::new(String::new()));
    let (a, w) = (answers.clone(), words.clone());
    let mut h = harness(320.0, 420.0, move |ui, s| {
        let mut out = Vec::new();
        writing_pane(ui, s, &mut w.borrow_mut(), &mut out);
        a.borrow_mut().extend(out);
    });
    let post = h.state().l10n.text(Key::message("viewer-comments-post"));
    let cancel = h.state().l10n.text(Key::message("viewer-comments-cancel"));
    h.get_by_label(post.as_str()).click();
    h.run();
    assert!(
        answers.borrow().is_empty(),
        "an empty comment is not posted"
    );
    words.borrow_mut().push_str("확인했습니다");
    h.run();
    h.get_by_label(post.as_str()).click();
    h.run();
    assert_eq!(answers.borrow().as_slice(), [CommentsAnswer::Post]);
    h.get_by_label(cancel.as_str()).click();
    h.run();
    assert_eq!(
        answers.borrow().as_slice(),
        [CommentsAnswer::Post, CommentsAnswer::Cancel]
    );
}

/// Without its header the list keeps its steps and cards and draws no name and no close button
/// of its own: a host's header (the editor's right pane) names and closes it.
#[test]
fn the_comments_list_without_its_header_keeps_its_steps_and_cards() {
    for headless in [false, true] {
        let h = harness(320.0, 300.0, move |ui, s| {
            let text = |key: &'static str| s.l10n.text(Key::message(key));
            let cards = [ThreadCard {
                author: "김민준".to_owned(),
                initials: None,
                when: None,
                place: text("viewer-comments-pane-name"),
                text: "확정치입니다.".to_owned(),
                replies: Vec::new(),
                resolved: false,
            }];
            let list = CommentsList::new(
                &s.look,
                text("viewer-comments-pane-name"),
                text("viewer-comments-close"),
                [
                    text("viewer-comments-previous"),
                    text("viewer-comments-next"),
                ],
                &cards,
                None,
            );
            match headless {
                true => list.headless().show(ui),
                false => list.show(ui),
            };
        });
        let close = h.state().l10n.text(Key::message("viewer-comments-close"));
        let previous = h
            .state()
            .l10n
            .text(Key::message("viewer-comments-previous"));
        assert_eq!(
            h.query_by_label(close.as_str()).is_some(),
            !headless,
            "the close button stands only in the list's own header"
        );
        assert!(
            h.query_all_by_label_contains(previous.as_str())
                .next()
                .is_some()
        );
        assert!(
            h.query_all_by_label_contains("확정치입니다.")
                .next()
                .is_some()
        );
    }
}

#[test]
fn every_panel_widget_is_catalogued_and_in_the_gallery() {
    let snapshots = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots");
    let drawn: Vec<&str> = GALLERY
        .iter()
        .flat_map(|(_, w)| w.iter().copied())
        .collect();
    for entry in CATALOGUE {
        assert!(
            drawn.contains(&entry.widget),
            "{} is in no gallery snapshot",
            entry.widget
        );
    }
    for (name, _) in GALLERY {
        assert!(
            snapshots.join(format!("{name}.png")).is_file(),
            "the gallery names {name}, which no snapshot wrote"
        );
    }
    let source = [
        include_str!("mod.rs"),
        include_str!("find_results.rs"),
        include_str!("comments_list.rs"),
    ]
    .concat();
    let defined: Vec<&str> = source
        .lines()
        .filter_map(|l| {
            let rest = l
                .strip_prefix("pub struct ")
                .or_else(|| l.strip_prefix("pub enum "))?;
            rest.split(|c: char| !c.is_alphanumeric() && c != '_')
                .next()
        })
        // The catalogue's own type.
        .filter(|name| *name != "PanelWidget")
        .collect();
    for name in defined {
        assert!(
            CATALOGUE
                .iter()
                .any(|e| e.widget == name || e.parts.contains(&name)),
            "{name} is defined in the widget module but not in its CATALOGUE"
        );
    }
}
