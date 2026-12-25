//! One edit's work through the shared panels does not grow with the deck (viewer.md 「공용
//! 패널」 한 번의 편집 비용, 시험): the same edit on a deck of 20 slides and on a deck of 200 hands
//! the panels one changed slide, the canvas drops that slide alone, the find draws it again once
//! and keeps every other slide's hits, and the font files, the slide key index, the section runs
//! and the deck's parsed faces are kept. The session's own reading of the build is counted too
//! (its `ChangeWork`): one slide read and no walk over every slide.
//!
//! A show open adds the show's own reading of an edit: the timing of the slides the build changed,
//! nothing else of the deck.
//!
//! These drive a session, so they stand in the viewer's tests: the panels' sources never name it.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::Arc;

use crate::support::motion::record;
use crate::support::scratch;
use egui::accesskit::Role;
use egui::{Context, Event, RawInput, Rect, Ui, Vec2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use typeslides_session::SlidesSession;

use typecore_canvas::CanvasError;
use typecore_doc::Files;
use typecore_doc::face_parses;
use typecore_draw::Jump;
use typecore_font::{AppFonts, DirectorySource};
use typecore_l10n::{Language, Localizer, Message};
use typecore_look::Look;
use typecore_look::form::Form;
use typecore_look::widgets::MenuKind;
use typecore_panels::comments::{CommentsWork, Thread, threads};
use typecore_panels::shown::Shown;
use typecore_panels::stepping::free_replaced;
use typecore_panels::{FontWaits, PanelEnv};
use typecore_render::UiLanguage;
use typecore_session::SourcePatch;
use typecore_session::{Session, Snapshot};
use typeslides_canvas::Skipped;
use typeslides_doc::read_folder;
use typeslides_doc::{DeckModel, ENTRY};
use typeslides_model::deck::Deck;
use typeslides_panels::SlidesShownOf;
use typeslides_panels::keys::{VIEWER_REASON_SLIDE, VIEWER_SLIDES_STATE_PENDING};
use typeslides_panels::show::ink::path::PointerPath;
use typeslides_panels::show::{
    AHEAD, Caption, InkPicks, MediaFile, ShowCx, ShowHost, ShowOptions, ShowPrefs, ShowRows,
    ShowStart, ShowState, View, WindowScreen,
};
use typeslides_panels::{
    DeckComments, DeckView, STILL_AFTER, ShownZone, SlideListOptions, THUMBNAIL_WIDTH, slide_list,
};
use typeslides_playback::{CaptionTrack, MediaSource, Position};
use typeslides_registry::kinds::SLIDE;
use typeslides_viewer::reason::doc_error;
use typeslides_viewer::resources;

use typecore_look::fit as pseudo;

/// The app font set the slides are measured and drawn in (`TYPECORE_FONTS`).
fn font_dir() -> PathBuf {
    typecore_font::env::FONTS
        .get()
        .map(PathBuf::from)
        .expect("TYPECORE_FONTS names the app font set")
}

/// A deck of `n` slides, `slides/s<i>.tsx` each a title and a text box, all under one section
/// named 「Part」, with a font file of its own under `fonts/` the deck's faces are parsed from.
fn deck_of(n: usize) -> Files {
    let deck = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../typeslides-session/tests/deck");
    let mut files = read_folder(&deck).expect("the session's test deck reads");
    let font = std::fs::read(font_dir().join("Caladea-Regular.ttf")).expect("a font file reads");
    files.insert("fonts/Caladea-Regular.ttf".to_owned(), font);
    let mut imports = String::new();
    let mut uses = String::new();
    for i in 0..n {
        let source = format!(
            "import {{ P, Slide, TextBox, Title }} from \"@typeslides/components\";\n\n\
             export default function S{i}() {{\n  return (\n    <Slide layout=\"title-content\" key=\"s{i}\">\n      \
             <Title>Slide {i}</Title>\n      \
             <TextBox key=\"note\" frame={{{{ x: \"2cm\", y: \"5cm\", width: \"20cm\", height: \"4cm\" }}}}>\n        \
             <P>Note {i}</P>\n      </TextBox>\n    </Slide>\n  );\n}}\n"
        );
        files.insert(format!("slides/s{i}.tsx"), source.into_bytes());
        imports.push_str(&format!("import S{i} from \"./slides/s{i}\";\n"));
        uses.push_str(&format!("    <S{i} />\n"));
    }
    let deck = format!(
        "import {{ Presentation, Section }} from \"@typeslides/components\";\n\
         import {{ CorporateMaster }} from \"./masters/corporate\";\n{imports}\n\
         export default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    \
         <CorporateMaster />\n    <Section name=\"Part\">\n{uses}    </Section>\n  </Presentation>\n);\n"
    );
    files.insert("deck.tsx".to_owned(), deck.into_bytes());
    files
}

/// The patch retitling the slide `slides/s<i>.tsx`.
fn retitle(s: &Session, i: usize, title: &str) -> SourcePatch {
    let file = format!("slides/s{i}.tsx");
    let source = String::from_utf8(s.files().read(&file).unwrap().to_vec()).unwrap();
    let from = source.find("<Title>").unwrap() + "<Title>".len();
    let to = source.find("</Title>").unwrap();
    SourcePatch {
        file,
        range: from..to,
        text: title.to_owned(),
    }
}

/// A session on the window's thread frees what an edit replaced in the frames after it.
#[test]
fn a_frame_after_an_edit_frees_what_it_replaced() {
    let fonts = Arc::new(
        AppFonts::new(DirectorySource::new(font_dir())).expect("the app font set's lock reads"),
    );
    let mut s = Session::from_files(deck_of(20), ENTRY, Some(fonts));
    s.edit(&[retitle(&s, 10, "Replaced")])
        .expect("the edit applies");
    assert!(s.held_replaced() > 0, "the edit replaced a slide");
    let ctx = Context::default();
    for _ in 0..100 {
        free_replaced(&ctx, |parts| s.free_replaced(parts));
    }
    assert_eq!(s.held_replaced(), 0);
}

/// Edits the slide `i` to `title` and hands the build to the panels as an app does: the snapshot
/// into `shown`, then the view state's build hook, which has the find search the changed slides.
/// The keys of the slides the canvas was told to drop.
fn edit(
    s: &mut Session,
    shown: &mut Shown,
    view: &mut DeckView,
    i: usize,
    title: &str,
) -> (bool, Vec<String>) {
    s.edit(&[retitle(s, i, title)]).expect("the edit applies");
    shown.update(Snapshot::take(s, doc_error));
    let changes = shown.take_drawn_changes();
    let rebuilt = view.rebuilt(shown, &changes);
    assert!(rebuilt.failures.is_empty(), "every slide searched draws");
    (
        changes.all,
        changes.keys(SLIDE).map(str::to_owned).collect(),
    )
}

#[test]
fn one_edit_redraws_one_slide_through_the_panels_in_a_deck_of_20_and_of_200() {
    let fonts = Arc::new(
        AppFonts::new(DirectorySource::new(font_dir())).expect("the app font set's lock reads"),
    );
    for n in [20, 200] {
        let mut s = Session::from_files(deck_of(n), ENTRY, Some(Arc::clone(&fonts)));
        assert_eq!(
            DeckModel::of(s.built().expect("the deck builds"))
                .deck
                .slides
                .len(),
            n
        );
        let mut shown = Shown::new(Snapshot::take(&mut s, doc_error), UiLanguage::default());
        let mut view = DeckView::default();
        let changes = shown.take_drawn_changes();
        view.rebuilt(&shown, &changes);
        // The find draws every slide and every slide's notes once.
        assert!(view.search(Some(&shown), "Slide").is_empty());
        assert_eq!(view.find.hits().len(), n, "{n} slides: a hit on each");
        // A first edit settles what the first build after opening makes once.
        edit(&mut s, &mut shown, &mut view, n / 2, "Slide warm");
        let (runs, generation, parses) = (shown.runs_made(), shown.generation(), face_parses());
        let (files, keys) = (
            Arc::clone(shown.font_files()),
            Arc::clone(shown.slide_keys()),
        );
        let (drawn, notes) = (
            view.canvas.cache().work().drawn,
            view.canvas.notes.cache().work(),
        );
        let work = s.change_work();

        let (all, dropped) = edit(&mut s, &mut shown, &mut view, n / 2, "Slide edited");

        assert!(!all, "{n} slides: one slide changed, not every one");
        assert_eq!(
            dropped,
            vec![format!("s{}", n / 2)],
            "{n} slides: the canvas drops one"
        );
        assert_eq!(
            view.canvas.cache().work().drawn - drawn,
            1,
            "{n} slides: the find draws the edited slide again, and no other"
        );
        assert_eq!(
            view.canvas.notes.cache().work() - notes,
            1,
            "{n} slides: the edited slide's notes are drawn again, and no other's"
        );
        assert_eq!(
            view.find.hits().len(),
            n,
            "{n} slides: the other hits are kept"
        );
        assert_eq!(shown.generation(), generation + 1, "{n} slides");
        assert_eq!(
            shown.runs_made(),
            runs,
            "{n} slides: the section runs are kept"
        );
        assert!(
            Arc::ptr_eq(&files, shown.font_files()),
            "{n} slides: font files kept"
        );
        assert!(
            Arc::ptr_eq(&keys, shown.slide_keys()),
            "{n} slides: key index kept"
        );
        assert_eq!(face_parses(), parses, "{n} slides: no face parsed again");
        let after = s.change_work();
        eprintln!(
            "{n} slides: session read {} slides, compared {}, walked the deck {} times",
            after.slides_read - work.slides_read,
            after.slides_compared - work.slides_compared,
            after.whole_walks - work.whole_walks
        );
        assert_eq!(after.slides_read - work.slides_read, 1, "{n} slides");
        assert!(
            after.slides_compared - work.slides_compared <= 1,
            "{n} slides"
        );
        assert_eq!(after.whole_walks, work.whole_walks, "{n} slides");
    }
}

/// A section renamed keeps every slide and its key, so the slide key index stays; the section
/// runs are made again from the build's sections, and the slide list's header reads the new name.
#[test]
fn a_renamed_section_makes_the_runs_again_while_the_keys_stay() {
    let fonts = Arc::new(
        AppFonts::new(DirectorySource::new(font_dir())).expect("the app font set's lock reads"),
    );
    let mut s = Session::from_files(deck_of(20), ENTRY, Some(fonts));
    let mut shown = Shown::new(Snapshot::take(&mut s, doc_error), UiLanguage::default());
    let mut view = DeckView::default();
    let changes = shown.take_drawn_changes();
    view.rebuilt(&shown, &changes);
    edit(&mut s, &mut shown, &mut view, 3, "Slide warm");
    let names = |shown: &Shown| -> Vec<Option<String>> {
        shown.runs().iter().map(|run| run.name.clone()).collect()
    };
    assert_eq!(names(&shown), [Some("Part".to_owned())]);
    let (runs, keys) = (shown.runs_made(), Arc::clone(shown.slide_keys()));
    let source = String::from_utf8(s.files().read("deck.tsx").unwrap().to_vec()).unwrap();
    let from = source.find("name=\"Part\"").unwrap() + "name=\"".len();
    s.edit(&[SourcePatch {
        file: "deck.tsx".to_owned(),
        range: from..from + "Part".len(),
        text: "Results".to_owned(),
    }])
    .expect("the edit applies");
    shown.update(Snapshot::take(&mut s, doc_error));
    let changes = shown.take_drawn_changes();
    view.rebuilt(&shown, &changes);
    assert!(
        Arc::ptr_eq(&keys, shown.slide_keys()),
        "the key index is kept"
    );
    assert_eq!(shown.runs_made(), runs + 1, "the runs are made again");
    assert_eq!(names(&shown), [Some("Results".to_owned())]);
}

/// [`deck_of`] with a comment 「On i」 on every slide.
fn commented(n: usize) -> Files {
    let mut files = deck_of(n);
    for i in 0..n {
        let file = format!("slides/s{i}.tsx");
        let source = String::from_utf8(files[&file].clone()).unwrap();
        let source = source
            .replace("import { P,", "import { Comment, P,")
            .replace(
                "    </Slide>",
                &format!(
                    "      <Comment key=\"c\" author=\"Jiwon\" initials=\"JW\" \
                     created=\"2026-10-01T09:00:00.000\" pos={{{{ x: \"20cm\", y: \"5cm\" }}}}>\n        \
                     On {i}\n      </Comment>\n    </Slide>"
                ),
            );
        files.insert(file, source.into_bytes());
    }
    files
}

/// The threads of the deck `shown`, every slide's read.
fn threads_of(shown: &Shown) -> Vec<Thread> {
    let zone = ShownZone::default();
    threads(&DeckComments::of(shown, &zone).expect("the deck builds"))
}

/// Edits `patch` and hands the build to the panels as [`edit`] does.
fn patch(s: &mut Session, shown: &mut Shown, view: &mut DeckView, patch: SourcePatch) {
    s.edit(&[patch]).expect("the edit applies");
    shown.update(Snapshot::take(s, doc_error));
    let changes = shown.take_drawn_changes();
    view.rebuilt(shown, &changes);
}

/// One edit reads the comments of the slide it changed and goes through no other slide, in a
/// deck of 20 slides with a comment on each and in one of 2000: an edit of the slide's title
/// and an edit of its comment alike.
#[test]
fn one_edit_reads_the_comments_of_its_slide_alone_at_20_slides_and_at_2000() {
    let fonts = Arc::new(
        AppFonts::new(DirectorySource::new(font_dir())).expect("the app font set's lock reads"),
    );
    for n in [20, 2000] {
        let mut s = Session::from_files(commented(n), ENTRY, Some(Arc::clone(&fonts)));
        let mut shown = Shown::new(Snapshot::take(&mut s, doc_error), UiLanguage::default());
        let mut view = DeckView::default();
        let changes = shown.take_drawn_changes();
        view.rebuilt(&shown, &changes);
        assert_eq!(view.comments.threads.len(), n, "{n}: a thread on each");
        let (i, one) = (
            n / 2,
            CommentsWork {
                pages_read: 1,
                pages_walked: 0,
            },
        );
        let mut before = view.comments.work();
        let mut cost = |view: &DeckView| {
            let after = view.comments.work();
            let cost = CommentsWork {
                pages_read: after.pages_read - before.pages_read,
                pages_walked: after.pages_walked - before.pages_walked,
            };
            before = after;
            cost
        };

        edit(&mut s, &mut shown, &mut view, i, "Slide edited");
        assert_eq!(cost(&view), one, "{n}: the title");
        assert_eq!(view.comments.threads, threads_of(&shown), "{n}");

        let file = format!("slides/s{i}.tsx");
        let source = String::from_utf8(s.files().read(&file).unwrap().to_vec()).unwrap();
        let words = format!("On {i}");
        let from = source.find(&words).expect("the comment's words");
        let change = SourcePatch {
            file,
            range: from..from + words.len(),
            text: "Is this final?".to_owned(),
        };
        patch(&mut s, &mut shown, &mut view, change);
        assert_eq!(cost(&view), one, "{n}: the comment");
        assert_eq!(
            view.comments.threads[i].comment.text.trim(),
            "Is this final?"
        );
        assert_eq!(view.comments.threads, threads_of(&shown), "{n}");
    }
}

/// A slide taken out, put in or moved changes no other slide's content, so the build names no
/// slide or the new one alone: the threads still stand at the slides that hold them, and the
/// thread last shown stays the one shown.
#[test]
fn the_comments_follow_their_slides_when_a_slide_goes_comes_or_moves() {
    let fonts = Arc::new(
        AppFonts::new(DirectorySource::new(font_dir())).expect("the app font set's lock reads"),
    );
    let mut s = Session::from_files(commented(20), ENTRY, Some(fonts));
    let mut shown = Shown::new(Snapshot::take(&mut s, doc_error), UiLanguage::default());
    let mut view = DeckView::default();
    let changes = shown.take_drawn_changes();
    view.rebuilt(&shown, &changes);
    view.comments.current = Some(5);
    let mut entry = |what: &str, from: &str, to: &str| {
        let source = String::from_utf8(s.files().read("deck.tsx").unwrap().to_vec()).unwrap();
        let at = source.find(from).expect("the words changed");
        let change = SourcePatch {
            file: "deck.tsx".to_owned(),
            range: at..at + from.len(),
            text: to.to_owned(),
        };
        patch(&mut s, &mut shown, &mut view, change);
        assert_eq!(view.comments.threads, threads_of(&shown), "{what}");
        let shown = view.comments.current.map(|i| &view.comments.threads[i]);
        assert_eq!(
            shown.map(|t| t.comment.text.trim()),
            Some("On 5"),
            "{what}: the thread shown"
        );
    };
    entry("a slide in front taken out", "    <S1 />\n", "");
    entry(
        "a slide put back",
        "    <S2 />\n",
        "    <S2 />\n    <S1 />\n",
    );
    entry(
        "two slides swapped",
        "    <S5 />\n    <S6 />\n",
        "    <S6 />\n    <S5 />\n",
    );
    entry("the first slide taken out", "    <S0 />\n", "");
}

/// The app's records a show writes while it draws, which these tests do not read.
struct Records;

impl ShowHost for Records {
    fn drew(&mut self, _: usize, _: Option<&CanvasError>) {}

    fn drew_without(&mut self, _: usize, _: &str, _: &[Skipped]) {}

    fn asks_for_fonts(&self, _: Option<&CanvasError>) -> bool {
        false
    }

    fn waiting_card(&mut self, _: &mut egui::Ui, _: egui::Rect, _: usize, _: &[String]) {}

    fn failed_reason(&self, _: &CanvasError) -> Message {
        Message::from(VIEWER_REASON_SLIDE)
    }

    fn media_file(&self, _: &Deck, _: &MediaSource) -> Result<MediaFile, Message> {
        Err(Message::from(VIEWER_REASON_SLIDE))
    }

    fn captions(&self, _: &Deck, _: &[CaptionTrack]) -> Vec<Caption> {
        Vec::new()
    }
}

/// Runs `f` on the shared show of `view` over `shown`, as an app does with its own state.
fn with_show<T>(
    shown: &Shown,
    view: &mut DeckView,
    app_view: &mut View,
    f: impl FnOnce(&mut ShowCx<'_, u8>) -> T,
) -> T {
    let look = Look::new();
    let l10n = Localizer::new(Language::Korean, &resources());
    let mut prefs = ShowPrefs::default();
    let opts = ShowOptions {
        touch: false,
        reduced_motion: false,
        frameless: false,
        keep_pointer: false,
        keeps_ink: true,
        ahead: AHEAD,
        title_bar: None,
        window: WindowScreen::Window,
        menu: MenuKind::Dark,
    };
    let rows = ShowRows::default();
    let (mut picks, mut pointer, mut replay) = (InkPicks::default(), PointerPath::default(), None);
    let DeckView {
        show,
        canvas,
        slide,
        ..
    } = view;
    let mut cx = ShowCx {
        shown: Some(shown),
        view: app_view,
        show,
        canvas,
        slide,
        look: &look,
        l10n: &l10n,
        form: Form::default(),
        prefs: &mut prefs,
        opts: &opts,
        rows: &rows,
        normal: None,
        picks: &mut picks,
        saved: None,
        pointer: &mut pointer,
        pen_pressure: None,
        replay: &mut replay,
        media: None,
        host: &mut Records,
        answers: Vec::new(),
    };
    f(&mut cx)
}

/// One edit with a show open, on a deck of 20 slides and of 200: the build hook has the show read
/// the timing of the edited slide again and nothing else of the deck; the show stays on the
/// slide and step it stands on; the canvas drops the edited slide alone; an edit of the slide the
/// show stands on keeps it there too.
#[test]
fn a_show_open_reads_the_edited_slide_again_in_a_deck_of_20_and_of_200() {
    let fonts = Arc::new(
        AppFonts::new(DirectorySource::new(font_dir())).expect("the app font set's lock reads"),
    );
    for n in [20, 200] {
        let mut s = Session::from_files(deck_of(n), ENTRY, Some(Arc::clone(&fonts)));
        let mut shown = Shown::new(Snapshot::take(&mut s, doc_error), UiLanguage::default());
        let mut view = DeckView::default();
        let changes = shown.take_drawn_changes();
        view.rebuilt(&shown, &changes);
        view.go_to(Some(&shown), 3);
        let mut app_view = View::Normal;
        with_show(&shown, &mut view, &mut app_view, |cx| {
            cx.set_view(View::Show, &ShowStart::default());
        });
        assert_eq!(app_view, View::Show, "{n} slides: the show runs");
        // A first edit settles what the first build after opening makes once.
        edit(&mut s, &mut shown, &mut view, n / 2, "Slide warm");
        let position = view.show.as_ref().map(|show| show.position().clone());
        let held = view.show.as_ref().map(ShowState::timelines);
        let drawn = view.canvas.cache().work().drawn;

        let (all, dropped) = edit(&mut s, &mut shown, &mut view, n / 2, "Slide edited");

        assert!(!all, "{n} slides: one slide changed");
        assert_eq!(dropped, vec![format!("s{}", n / 2)], "{n} slides");
        assert_eq!(
            view.show.as_ref().map(|show| show.position().clone()),
            position,
            "{n} slides: the show stays where it stands"
        );
        assert_eq!(view.slide, 3, "{n} slides: on its slide");
        assert_eq!(
            view.show.as_ref().map(ShowState::timelines),
            held,
            "{n} slides: no timeline of another slide read or let go"
        );
        assert_eq!(
            view.canvas.cache().work().drawn,
            drawn,
            "{n} slides: nothing drawn by the build itself"
        );
        // The slide the show stands on edited: the show reads it again and stays on it.
        let (_, dropped) = edit(&mut s, &mut shown, &mut view, 3, "Slide shown edited");
        assert_eq!(dropped, vec!["s3".to_owned()], "{n} slides");
        assert_eq!(view.show.as_ref().and_then(ShowState::slide), Some(3));
        assert_eq!(view.slide, 3, "{n} slides: on its slide");
    }
}

/// Shows a deck of four slides, the ones `transitions` names with theirs, without drawing threads,
/// as on the web. `play` is given a frame at a time in seconds, the show moved on in it when the
/// second value says so, and has back where the show stands then and how many pictures of slides have
/// been rasterised, at rest and played.
fn without_threads(
    transitions: &[(usize, &str)],
    play: impl FnOnce(&mut dyn FnMut(f64, bool) -> (Position, u64)),
) {
    without_threads_in(four_slides(transitions), |frame| {
        play(&mut |time, press| frame(vec2(1280.0, 720.0), time, press));
    });
}

/// A deck of four slides, the ones `transitions` names with theirs.
fn four_slides(transitions: &[(usize, &str)]) -> Files {
    let mut files = deck_of(4);
    for (i, transition) in transitions {
        let slide = files.get_mut(&format!("slides/s{i}.tsx")).expect("a slide");
        let source = String::from_utf8(slide.clone()).expect("the source is text");
        let key = format!("key=\"s{i}\"");
        assert!(source.contains(&key), "{source}");
        *slide = source
            .replace(&key, &format!("{key} transition={{{{ {transition} }}}}"))
            .into_bytes();
    }
    files
}

/// [`without_threads`] over the deck `files`, in a window whose size each frame is given first.
fn without_threads_in(
    files: Files,
    play: impl FnOnce(&mut dyn FnMut(Vec2, f64, bool) -> (Position, u64)),
) {
    without_threads_moved(files, |frame| {
        play(&mut |size, time, press| frame(size, time, press.then_some(Move::Press)));
    });
}

/// What moves a show on.
#[derive(Clone, Copy)]
enum Move {
    /// A press: the next step, or the next slide after the last.
    Press,
    /// A link to a slide, whatever steps the slide shown has left.
    Link(Jump),
}

/// [`without_threads_in`], each frame given what moves the show on in it.
fn without_threads_moved(
    files: Files,
    play: impl FnOnce(&mut dyn FnMut(Vec2, f64, Option<Move>) -> (Position, u64)),
) {
    let fonts = Arc::new(
        AppFonts::new(DirectorySource::new(font_dir())).expect("the app font set's lock reads"),
    );
    let mut s = Session::from_files(files, ENTRY, Some(fonts));
    let mut shown = Shown::new(Snapshot::take(&mut s, doc_error), UiLanguage::default());
    let mut view = DeckView::default();
    let changes = shown.take_drawn_changes();
    view.rebuilt(&shown, &changes);
    let mut app_view = View::Normal;
    with_show(&shown, &mut view, &mut app_view, |cx| {
        cx.set_view(View::Show, &ShowStart::default());
    });
    let ctx = Context::default();
    ctx.set_fonts(pseudo::ui_fonts());
    play(&mut |size, time, moved| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
            time: Some(time),
            ..RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            with_show(&shown, &mut view, &mut app_view, |cx| {
                cx.show_tick(ui.ctx());
                match moved {
                    Some(Move::Press) => {
                        cx.advance(true);
                    }
                    Some(Move::Link(jump)) => cx.jump(jump),
                    None => {}
                }
                if cx.show_frame(ui) {
                    cx.show_view(ui);
                }
            });
        });
        output.textures_delta.clear();
        assert!(view.canvas.cache().source().is_none(), "no drawing threads");
        let show = view.show.as_ref().expect("the show runs");
        let pictures = view.canvas.cache().work().rastered + view.canvas.played().work().layers;
        (show.position().clone(), pictures)
    });
}

/// How far the show is into the change to its second slide.
fn into_the_second(position: &Position) -> Option<u32> {
    match position {
        Position::Transition { slide: 1, t, .. } => Some(*t),
        _ => None,
    }
}

/// The slide the show stands on.
fn stands_on(position: &Position) -> Option<usize> {
    match position {
        Position::Step { slide, .. } => Some(*slide),
        _ => None,
    }
}

/// Without drawing threads what drawing a slide took is no time of the show: a fade of 1 s whose
/// first frame draws for 3 s begins after it, no later frame of it draws a slide, and it plays as
/// long as any. A slide that comes on by a cut and goes on after a set time stands that long
/// from when it is seen.
#[test]
fn without_drawing_threads_what_comes_on_is_drawn_in_one_frame_that_takes_no_time_of_the_show() {
    let transitions = [(1, "fade: true, spd: \"slow\""), (2, "advTm: \"1000\"")];
    without_threads(&transitions, |frame| {
        frame(0.0, false);
        let (at, begun) = frame(0.1, true);
        assert_eq!(into_the_second(&at), Some(0), "the press begins the fade");
        assert!(begun >= 2, "both slides are drawn: {begun}");
        for i in 0..=9_u32 {
            let time = 3.1 + 0.1 * f64::from(i);
            let (at, drawn) = frame(time, false);
            let t = into_the_second(&at).expect("the fade goes on");
            assert!(
                t.abs_diff(17 + 100 * i) <= 1,
                "{t} ms of the fade at {time} s"
            );
            assert_eq!(drawn, begun, "a slide drawn in the fade's course, {t} ms");
        }
        assert_eq!(stands_on(&frame(4.2, false).0), Some(1), "the fade is over");
        assert_eq!(stands_on(&frame(4.3, true).0), Some(2));
        frame(7.3, false);
        assert_eq!(stands_on(&frame(8.2, false).0), Some(2), "seen for 0.9 s");
        assert_eq!(stands_on(&frame(8.3, false).0), Some(3), "seen for 1 s");
    });
}

/// A fade through black shows the slide before in its first half and the next one in its second.
/// Without drawing threads its first frame draws both, so none of its later frames stops to draw
/// the slide that comes on.
#[test]
fn without_drawing_threads_a_change_draws_a_slide_it_shows_later_in_its_first_frame() {
    let transitions = [(1, "fade: { thruBlk: true }, spd: \"slow\"")];
    without_threads(&transitions, |frame| {
        let (_, before) = frame(0.0, false);
        let (at, begun) = frame(0.1, true);
        assert_eq!(into_the_second(&at), Some(0), "the press begins the fade");
        assert!(begun >= before + 2, "{before} layers, then {begun}");
        for i in 1..=11_u32 {
            let (at, drawn) = frame(0.1 + 0.09 * f64::from(i), false);
            let t = into_the_second(&at).expect("the fade goes on");
            assert_eq!(drawn, begun, "a slide drawn {t} ms into the fade");
        }
        assert_eq!(stands_on(&frame(1.2, false).0), Some(1), "the fade is over");
    });
}

/// Plays the show from `from` s on, a frame each 0.1 s, until it stands on `slide`; the time of that
/// frame. Every frame leaves the pictures rasterised at `pictures`.
fn plays_on(
    frame: &mut dyn FnMut(f64, bool) -> (Position, u64),
    from: f64,
    slide: usize,
    pictures: u64,
    change: &str,
) -> f64 {
    for i in 1..=60 {
        let time = from + 0.1 * f64::from(i);
        let (at, drawn) = frame(time, false);
        assert_eq!(drawn, pictures, "{change}: a picture drawn at {time} s");
        if stands_on(&at) == Some(slide) {
            return time;
        }
    }
    panic!("{change}: slide {slide} never stands");
}

/// Without drawing threads the one picture drawn of a slide serves the change it comes on in, the
/// slide at rest after it and the change it goes in, whatever shape the change shows it through: a
/// turn of the page rasterises the slide that comes and nothing else, in its first frame when it
/// follows at once, and ahead of it when the slide before has stood a while.
#[test]
fn without_drawing_threads_a_turn_of_the_page_draws_the_slide_that_comes_and_nothing_else() {
    for change in [
        "fade: true",
        "push: true",
        "dissolve: true",
        "circle: true",
        "diamond: true",
        "plus: true",
        "wedge: true",
        "wheel: true",
        "strips: true",
    ] {
        for stands_a_second in [false, true] {
            let change = format!("{change}, spd: \"slow\"");
            without_threads(&[(1, &change), (2, &change)], |frame| {
                frame(0.0, false);
                frame(0.1, true);
                let (at, came) = frame(0.2, false);
                assert!(into_the_second(&at).is_some(), "{change}: it plays");
                let mut time = plays_on(frame, 0.2, 1, came, &change);
                if stands_a_second {
                    let mut drawn = came;
                    for _ in 0..10 {
                        time += 0.1;
                        drawn = frame(time, false).1;
                        assert!(drawn <= came + 1, "{change}: {drawn} pictures from {came}");
                    }
                    assert_eq!(drawn, came + 1, "{change}: the next slide is drawn ahead");
                }
                let (_, drawn) = frame(time + 0.1, true);
                assert_eq!(drawn, came + 1, "{change}: the next slide alone is drawn");
                plays_on(frame, time + 0.1, 2, came + 1, &change);
            });
        }
    }
}

/// A slide that goes otherwise than it came is drawn for the change it goes in: a link leaves the
/// slide before its effect has played, and the change shows it as the effect leaves it, grown. The
/// same slide without the effect goes from the picture it came as.
#[test]
fn without_drawing_threads_a_slide_an_effect_leaves_changed_is_drawn_for_the_change_it_goes_in() {
    for (effect, slides) in [(None, 1), (Some("GrowShrink"), 2)] {
        let fade = "fade: true, spd: \"slow\"";
        let mut files = four_slides(&[(1, fade), (2, fade)]);
        if let Some(effect) = effect {
            let slide = files.get_mut("slides/s1.tsx").expect("a slide");
            let source = String::from_utf8(slide.clone()).expect("the source is text");
            let played = source.replace("import { P,", &format!("import {{ Animate, {effect}, P,"));
            let effects = format!("<Animate><{effect} target=\"note\" /></Animate></Slide>");
            let played = played.replace("</Slide>", &effects);
            assert!(played.contains("import { Animate"), "{played}");
            *slide = played.into_bytes();
        }
        let size = vec2(1280.0, 720.0);
        without_threads_moved(files, |frame| {
            frame(size, 0.0, None);
            frame(size, 0.1, Some(Move::Press));
            let (_, came) = frame(size, 0.2, None);
            let mut still = |time: f64, _: bool| frame(size, time, None);
            let time = plays_on(&mut still, 0.2, 1, came, "the fade");
            let third = Jump::Part(NonZeroU32::new(3).expect("a slide's number"));
            let (at, drawn) = frame(size, time + 0.1, Some(Move::Link(third)));
            assert!(
                matches!(at, Position::Transition { slide: 2, .. }),
                "{effect:?}: {at:?}"
            );
            assert_eq!(drawn, came + slides, "{effect:?}: slides drawn");
        });
    }
}

/// Without drawing threads a window that takes another size, as a browser's does when a show takes
/// the whole screen, draws what the show stands in anew in one frame, and that is no time of the
/// show: a change goes on from where it stood, both its slides drawn, and a slide that goes on after
/// a set time stands that long still.
#[test]
fn without_drawing_threads_what_is_fitted_to_another_size_is_drawn_in_one_frame_that_takes_no_time()
{
    let transitions = [
        (1, "fade: { thruBlk: true }, spd: \"slow\""),
        (2, "advTm: \"1000\""),
    ];
    let (small, large) = (vec2(1200.0, 675.0), vec2(1280.0, 720.0));
    without_threads_in(four_slides(&transitions), |frame| {
        frame(small, 0.0, false);
        let (at, begun) = frame(small, 0.1, true);
        assert_eq!(into_the_second(&at), Some(0), "the press begins the fade");
        frame(small, 0.2, false);
        let (at, anew) = frame(large, 0.3, false);
        let stood = into_the_second(&at);
        assert!(
            matches!(stood, Some(116..=117)),
            "{stood:?} when the size changes"
        );
        assert!(
            anew >= begun + 2,
            "both slides are drawn anew: {begun}, then {anew}"
        );
        for i in 0..=8_u32 {
            let time = 3.3 + 0.1 * f64::from(i);
            let (at, drawn) = frame(large, time, false);
            let t = into_the_second(&at).expect("the fade goes on");
            assert!(
                t.abs_diff(133 + 100 * i) <= 1,
                "{t} ms of the fade at {time} s"
            );
            assert_eq!(drawn, anew, "a slide drawn again {t} ms into the fade");
        }
        assert_eq!(
            stands_on(&frame(large, 4.3, false).0),
            Some(1),
            "the fade is over"
        );
        frame(large, 4.4, true);
        frame(large, 4.5, false);
        assert_eq!(stands_on(&frame(small, 4.9, false).0), Some(2));
        frame(small, 7.9, false);
        assert_eq!(
            stands_on(&frame(small, 8.4, false).0),
            Some(2),
            "0.9 s of its time"
        );
        assert_eq!(
            stands_on(&frame(small, 8.6, false).0),
            Some(3),
            "its time is over"
        );
    });
}

/// Without drawing threads a window whose size changes with every frame, as one a person drags the
/// edge of does, draws the show anew in each. The show goes on by a frame's time in each of them and
/// at its own pace once the size stays.
#[test]
fn without_drawing_threads_a_window_that_keeps_changing_its_size_does_not_hold_the_show() {
    let transitions = [(1, "fade: { thruBlk: true }, spd: \"slow\"")];
    let size = |i: u32| vec2(1200.0, 675.0) + vec2(16.0, 9.0) * i as f32;
    without_threads_in(four_slides(&transitions), |frame| {
        frame(size(0), 0.0, false);
        let (at, mut drawn) = frame(size(0), 0.1, true);
        assert_eq!(into_the_second(&at), Some(0), "the press begins the fade");
        for i in 1..=10 {
            let (at, layers) = frame(size(i), 0.1 + 0.1 * f64::from(i), false);
            let t = into_the_second(&at).expect("the fade goes on");
            assert!(
                t.abs_diff(i * 1000 / 60) <= 1,
                "{t} ms of the fade after {i} sizes"
            );
            assert!(layers > drawn, "drawn for size {i}");
            drawn = layers;
        }
        for (time, passed) in [(1.2, 183), (1.3, 283), (1.4, 383)] {
            let (at, layers) = frame(size(10), time, false);
            let t = into_the_second(&at).expect("the fade goes on");
            assert!(t.abs_diff(passed) <= 1, "{t} ms of the fade at {time} s");
            assert_eq!(layers, drawn, "a slide drawn again {t} ms into the fade");
        }
    });
}

/// A sound goes on while the slide is drawn for another size, and the show's time with it: a slide
/// that lasts as long as its narration goes on when that has been heard.
#[test]
fn without_drawing_threads_a_narrated_slide_drawn_for_another_size_ends_with_its_narration() {
    let mut files = four_slides(&[(0, "advTm: \"5000\"")]);
    let root = scratch("narrated-size");
    let slide = files.get_mut("slides/s0.tsx").expect("a slide");
    let source = String::from_utf8(slide.clone()).expect("the source is text");
    *slide = record(&root, &source, 5000, 1000).into_bytes();
    for name in ["recorded.wav", "icon.png", "recorded-ink.xml"] {
        let file = format!("media/narration/{name}");
        let bytes = std::fs::read(root.join(&file)).expect("the recording's file");
        files.insert(file, bytes);
    }
    let (small, large) = (vec2(1200.0, 675.0), vec2(1280.0, 720.0));
    without_threads_in(files, |frame| {
        frame(small, 0.0, false);
        frame(small, 0.1, false);
        frame(large, 1.0, false);
        assert_eq!(stands_on(&frame(large, 4.0, false).0), Some(0));
        assert_eq!(
            stands_on(&frame(large, 5.0, false).0),
            Some(0),
            "0.1 s are left"
        );
        assert_eq!(
            stands_on(&frame(large, 5.2, false).0),
            Some(1),
            "it has been heard"
        );
    });
}

/// No font group waits for the user.
struct NoWaits;

impl FontWaits for NoWaits {
    fn waits_for_user(&self, _: &[String]) -> bool {
        false
    }
}

/// A window of the slide list alone over a build, drawn as an app draws it: the list, then the
/// frame's step of the pictures drawn ahead ([`DeckView::end_frame`]).
struct ListWindow {
    session: Session,
    shown: Shown,
    view: DeckView,
    look: Look,
    l10n: Localizer,
    /// The previews the app was asked to draw over in the last frame, and where each stands.
    over: RefCell<Vec<(usize, Rect)>>,
}

/// The size of [`list_window`]'s window: the slide list's width and a window's height.
const LIST_WINDOW: [f32; 2] = [260.0, 800.0];

fn list_window(n: usize, language: Language) -> Harness<'static, ListWindow> {
    let fonts = Arc::new(
        AppFonts::new(DirectorySource::new(font_dir())).expect("the app font set's lock reads"),
    );
    let mut session = Session::from_files(deck_of(n), ENTRY, Some(fonts));
    let mut shown = Shown::new(
        Snapshot::take(&mut session, doc_error),
        UiLanguage::default(),
    );
    let mut view = DeckView::default();
    let changes = shown.take_drawn_changes();
    view.rebuilt(&shown, &changes);
    let window = ListWindow {
        session,
        shown,
        view,
        look: Look::new(),
        l10n: Localizer::new(language, &resources()),
        over: RefCell::default(),
    };
    Harness::builder()
        .with_step_dt(0.05)
        .with_size(vec2(LIST_WINDOW[0], LIST_WINDOW[1]))
        .with_context_setup(|ctx| ctx.set_fonts(pseudo::ui_fonts()))
        .build_ui_state(
            |ui, w: &mut ListWindow| {
                let menu = |_: &BTreeSet<usize>| Vec::new();
                w.over.borrow_mut().clear();
                let over = |_: &Ui, slide: usize, preview: Rect| {
                    w.over.borrow_mut().push((slide, preview));
                };
                let options = SlideListOptions::<()> {
                    across: false,
                    menu: &menu,
                    over: Some(&over),
                    editing: None,
                    titles: None,
                    dots: None,
                    faint: None,
                };
                let env = PanelEnv {
                    look: &w.look,
                    l10n: &w.l10n,
                    form: Form::default(),
                    waits: &NoWaits,
                };
                slide_list(ui, &w.shown, &mut w.view, &env, &options);
                w.view.end_frame(ui.ctx(), &w.shown, false);
            },
            window,
        )
}

/// The previews the list shows and how many of them wait to be drawn, read as a screen reader
/// reads them.
fn previews(h: &Harness<'static, ListWindow>) -> (usize, usize) {
    let pending = h.state().l10n.text(VIEWER_SLIDES_STATE_PENDING);
    let tiles: Vec<String> = h
        .query_all_by_role(Role::ListItem)
        .filter_map(|n| n.accesskit_node().label())
        .collect();
    let waiting = tiles
        .iter()
        .filter(|l| l.contains(pending.as_str()))
        .count();
    (tiles.len(), waiting)
}

/// What an app draws over the previews is asked for once a preview on the screen, where that
/// preview stands.
#[test]
fn an_app_draws_over_each_preview_on_the_screen() {
    let mut h = list_window(20, Language::Korean);
    h.step();
    let (shown, _) = previews(&h);
    let over = h.state().over.borrow().clone();
    let slides: Vec<usize> = over.iter().map(|(slide, _)| *slide).collect();
    assert_eq!(slides, (0..shown).collect::<Vec<_>>());
    for pair in over.windows(2) {
        let (above, below) = (pair[0].1, pair[1].1);
        assert!((above.width() - THUMBNAIL_WIDTH).abs() < 0.5, "{above}");
        assert!(above.bottom() < below.top(), "{above} {below}");
    }
}

/// Without drawing threads, as on the web, a preview is drawn in a frame only once nothing has
/// moved for [`STILL_AFTER`]: no frame that brings a key draws one, so typing is never held up by
/// a preview. With the input still every preview on the screen is drawn without a slide being
/// opened, and one edit draws the edited slide's preview again and no other.
#[test]
fn without_drawing_threads_previews_are_drawn_in_still_frames_and_one_edit_draws_one_again() {
    let mut h = list_window(20, Language::Korean);
    assert!(
        h.state().view.canvas.cache().source().is_none(),
        "no drawing threads"
    );
    // Typing: a key in every frame, for longer than the still time. The frames the harness
    // ran before the first key may have drawn.
    let opened = h.state().view.canvas.cache().work().drawn;
    let frames = (STILL_AFTER / 0.05) as usize * 4;
    for _ in 0..frames {
        h.input_mut().events.push(Event::Text("a".to_owned()));
        h.step();
    }
    assert_eq!(
        h.state().view.canvas.cache().work().drawn,
        opened,
        "no preview is drawn in a frame a key arrives in"
    );
    let (shown, waiting) = previews(&h);
    assert!(shown >= 4, "the list shows {shown} previews");
    assert!(waiting > 0, "previews wait while keys arrive");
    // Still: the previews are drawn one a frame.
    for _ in 0..200 {
        h.step();
        if previews(&h).1 == 0 {
            break;
        }
    }
    assert_eq!(previews(&h).1, 0, "every preview on the screen is drawn");
    // The previews asked for ahead come to rest too.
    for _ in 0..200 {
        h.step();
    }
    let before = h.state().view.canvas.cache().work();
    {
        let w = h.state_mut();
        edit(&mut w.session, &mut w.shown, &mut w.view, 1, "Slide two");
    }
    for _ in 0..200 {
        h.step();
    }
    let after = h.state().view.canvas.cache().work();
    assert_eq!(previews(&h).1, 0, "the edited preview is drawn again");
    assert_eq!(
        after.drawn - before.drawn,
        1,
        "the edited slide alone is drawn"
    );
    assert_eq!(
        after.rastered - before.rastered,
        1,
        "the edited slide's preview alone is rastered"
    );
}

/// The slide list drawn with its previews fits its window in the pseudo language and in both
/// real ones: a preview's number and its states.
#[test]
fn the_slide_list_with_its_previews_fits_in_every_language() {
    pseudo::every_language(|language| {
        let mut h = list_window(20, language);
        for _ in 0..200 {
            h.step();
            if previews(&h).1 == 0 {
                break;
            }
        }
        assert_eq!(previews(&h).1, 0, "{language:?}: every preview is drawn");
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(LIST_WINDOW[0], LIST_WINDOW[1]));
        pseudo::assert_fits(h.output(), screen, &format!("slide list, {language:?}"));
    });
}
