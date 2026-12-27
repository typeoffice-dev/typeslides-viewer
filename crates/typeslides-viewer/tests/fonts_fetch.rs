//! A presentation that needs a font group the app does not include (viewer.md 「글꼴」): its
//! slide is not drawn with another face but waits, the viewer asks before fetching and fetches
//! nothing unasked, 「받기」 fetches the group, and its arrival lays out again only the slide
//! that waited.

use crate::support;

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

use egui::{Context, RawInput, Rect, pos2, vec2};
use typecore_app::AppCore;
use typecore_app::font_store::FontStore;
use typecore_app::fonts_ui::FontsUiCore;
use typecore_app::hosts::BarCommand;
use typecore_app::hosts::HostsCore;
use typecore_apphost::fetch::{Transport, TransportFailure};
use typecore_doc::Files;
use typecore_font::{AppFontSource, AppFonts};
use typecore_look::widgets::BarOutcome;
use typecore_session::Session;
use typeslides_doc::ENTRY;
use typeslides_doc::read_folder;
use typeslides_panels::keys::VIEWER_FONTS_DOWNLOAD_MESSAGE;
use typeslides_registry::kinds::SLIDE;
use typeslides_session::SlidesSession;
use typeslides_viewer::Viewer;

/// The deck of [`support::japanese_deck_in`] as files, read from a folder under `dir`.
fn deck(dir: &Path) -> Files {
    read_folder(&support::japanese_deck_in(dir, "deck")).unwrap()
}

/// A transport over the app font set's folder that records every address asked for.
struct Recorder {
    asked: Mutex<Vec<String>>,
    parts: AtomicUsize,
}

impl Transport for Recorder {
    fn get(
        &self,
        url: &str,
        part: &mut dyn FnMut(&[u8]) -> bool,
    ) -> Result<bool, TransportFailure> {
        self.asked.lock().unwrap().push(url.to_string());
        let name = url.rsplit('/').next().unwrap_or_default();
        let bytes =
            std::fs::read(support::font_dir().join(name)).map_err(|_| TransportFailure::Missing)?;
        for chunk in bytes.chunks(4 << 20) {
            self.parts.fetch_add(1, Ordering::Relaxed);
            if !part(chunk) {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

fn frame(ctx: &Context, viewer: &mut Viewer) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
        ..RawInput::default()
    };
    viewer.logic(ctx);
    let mut output = ctx.run_ui(input, |ui| viewer.show(ui));
    output.textures_delta.clear();
}

/// Frames until `done` holds of the viewer and the canvas drew what the frames ask for.
fn until(ctx: &Context, viewer: &mut Viewer, what: &str, done: impl Fn(&Viewer) -> bool) {
    let end = Instant::now() + Duration::from_secs(120);
    frame(ctx, viewer);
    while !(done(viewer) && viewer.canvas().cache().ahead_count() == (0, 0)) {
        assert!(Instant::now() < end, "{what} did not happen");
        sleep(Duration::from_millis(5));
        frame(ctx, viewer);
    }
    frame(ctx, viewer);
}

/// Frames until the canvas asks for no slide on two frames in a row: a frame after a slide
/// lands asks for the slides beside it, so one quiet frame is not yet rest.
fn rest(ctx: &Context, viewer: &mut Viewer) {
    let end = Instant::now() + Duration::from_secs(120);
    let mut quiet = 0;
    while quiet < 2 {
        assert!(Instant::now() < end, "the canvas never came to rest");
        frame(ctx, viewer);
        quiet = match viewer.canvas().cache().ahead_count() {
            (0, 0) => quiet + 1,
            _ => {
                sleep(Duration::from_millis(5));
                0
            }
        };
    }
}

#[test]
fn a_group_is_fetched_only_once_confirmed_and_draws_only_its_slides_again() {
    let dir = support::scratch("fonts-fetch-confirm");
    let store = support::shipped_store(&dir);
    let fonts = Arc::new(AppFonts::new(store.clone()).expect("the lock reads"));
    let transport = Arc::new(Recorder {
        asked: Mutex::new(Vec::new()),
        parts: AtomicUsize::new(0),
    });
    let mut v = Viewer::new(Session::view_files(
        deck(&dir),
        ENTRY,
        Some(Arc::clone(&fonts)),
    ));
    v.set_font_store(store.clone());
    v.set_font_transport(Arc::clone(&transport) as Arc<dyn Transport>);
    let ctx = Context::default();
    until(&ctx, &mut v, "the first slide waiting", |v| {
        !v.missing_fonts().is_empty()
    });

    // The first slide waits for the Japanese Gothic group; nothing was fetched.
    let missing: Vec<(String, Vec<usize>)> = v
        .missing_fonts()
        .iter()
        .map(|w| (w.group.clone(), w.pages.clone()))
        .collect();
    assert_eq!(missing, vec![("sans-jp".to_string(), vec![0])]);
    let bar = v.bar().expect("the confirmation bar");
    assert_eq!(bar.message.key, VIEWER_FONTS_DOWNLOAD_MESSAGE);
    assert_eq!(v.font_downloads().started(), 0);
    assert!(transport.asked.lock().unwrap().is_empty());
    for _ in 0..30 {
        frame(&ctx, &mut v);
    }
    assert!(
        transport.asked.lock().unwrap().is_empty(),
        "no request leaves unasked"
    );

    // 「나중에」 closes the bar; the status bar keeps the count.
    v.bar_pressed(&ctx, BarOutcome::Action(BarCommand::LaterGroups));
    assert!(v.bar().is_none());
    assert_eq!(v.missing_fonts().len(), 1);

    // 「받기」 on the slide's card fetches the group; its arrival draws the first slide again
    // and no other. The slides drawn ahead before it land first, so the count starts at rest.
    rest(&ctx, &mut v);
    let before = v.canvas().cache().work().drawn;
    let generation = store.generation();
    v.fetch_missing_fonts();
    // The files arrive one at a time and a frame between two of them draws the slide with the
    // first alone, so only the app's logic runs, which draws nothing, until the whole group stands in the store.
    let files = store.group("sans-jp").expect("sans-jp").files.len() as u64;
    let end = Instant::now() + Duration::from_secs(120);
    while store.generation() < generation + files {
        assert!(Instant::now() < end, "the group never arrived");
        sleep(Duration::from_millis(5));
        v.logic(&ctx);
    }
    until(&ctx, &mut v, "the group arriving", |v| {
        !v.font_downloads().busy() && v.missing_fonts().is_empty()
    });
    assert!(store.holds_group("sans-jp"));
    assert!(store.generation() > generation);
    let asked = transport.asked.lock().unwrap().clone();
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert!(
        asked.iter().all(|u| u.contains("NotoSansCJKjp")),
        "{asked:?}"
    );
    assert!(v.bar().is_none());
    assert_eq!(v.slide_problem(), None, "the first slide is drawn");
    assert_eq!(
        v.canvas().cache().work().drawn - before,
        1,
        "only the slide that waited is drawn again"
    );
}

/// One fetched group lays out again only the slides that waited for it: the session's build
/// after the arrival changes no slide but the first.
#[test]
fn an_arrived_group_changes_only_the_slides_that_waited() {
    let dir = support::scratch("fonts-fetch-count");
    let store = support::shipped_store(&dir);
    let fonts = Arc::new(AppFonts::new(store.clone()).expect("the lock reads"));
    let mut session = Session::view_files(deck(&dir), ENTRY, Some(fonts));
    assert!(session.built().is_some());
    session.take_changes();
    for file in &store.group("sans-jp").expect("sans-jp").files {
        let bytes = std::fs::read(support::font_dir().join(file)).unwrap();
        store.take(file, Arc::new(bytes)).expect("the pinned file");
    }
    session.faces_arrived();
    let changes = session.take_changes();
    assert!(!changes.all, "not every slide is laid out again");
    assert!(
        changes.keys(SLIDE).all(|key| key == "words"),
        "{:?}",
        changes.keys(SLIDE).collect::<Vec<_>>()
    );
}

/// A PDF exported while a group is missing puts a page saying so in place of the slide that
/// waits, and exports the rest as drawn.
#[test]
fn a_pdf_exported_without_the_group_says_so_on_the_page() {
    let dir = support::scratch("fonts-fetch-pdf");
    let store = support::shipped_store(&dir);
    let fonts = Arc::new(AppFonts::new(store.clone()).expect("the lock reads"));
    let mut v = Viewer::new(Session::view_files(deck(&dir), ENTRY, Some(fonts)));
    v.set_font_store(store);
    let ctx = Context::default();
    frame(&ctx, &mut v);
    let out = v
        .export_pdf(true)
        .expect("the export ends with a page in place of the slide");
    assert!(out.undrawn.is_empty(), "{:?}", out.undrawn);

    // The same deck exported with the group at hand: the slide that waited is drawn, so the
    // document differs, and every page of both stands at the slide's size.
    let waiting = out.pdf;
    let dir = support::scratch("fonts-fetch-pdf-full");
    let store = support::shipped_store(&dir);
    for file in store_files(&store) {
        let bytes = std::fs::read(support::font_dir().join(&file)).unwrap();
        store.take(&file, Arc::new(bytes)).expect("the pinned file");
    }
    let fonts = Arc::new(AppFonts::new(store.clone()).expect("the lock reads"));
    let mut full = Viewer::new(Session::view_files(deck(&dir), ENTRY, Some(fonts)));
    full.set_font_store(store);
    frame(&ctx, &mut full);
    let drawn = full
        .export_pdf(true)
        .expect("the export draws every slide")
        .pdf;
    assert_ne!(waiting, drawn, "the page that stood in is not the slide");
    let boxes = |pdf: &[u8]| -> Vec<Vec<u8>> {
        let needle = b"/MediaBox";
        pdf.windows(needle.len())
            .enumerate()
            .filter(|(_, w)| *w == needle)
            .map(|(at, _)| {
                let rest = &pdf[at..];
                let end = rest.iter().position(|b| *b == b']').unwrap_or(rest.len());
                rest[..end].to_vec()
            })
            .collect()
    };
    let (standing, slides) = (boxes(&waiting), boxes(&drawn));
    assert_eq!(standing.len(), slides.len(), "a page for each slide");
    assert!(standing.len() >= 2);
    assert_eq!(standing, slides, "the stand-in page is the slide's size");
}

/// The files of the groups the app does not include.
fn store_files(store: &FontStore) -> Vec<String> {
    store
        .groups()
        .iter()
        .filter(|g| !g.essential)
        .flat_map(|g| g.files.clone())
        .collect()
}

/// The app data's `font-origin.json` names the mirror a group is fetched from; without it each
/// file comes from the address `fonts.lock` names.
#[test]
fn the_app_data_names_the_mirror_a_group_is_fetched_from() {
    for mirror in [Some("https://fonts.example.test/set"), None] {
        let dir = support::scratch(&format!("fonts-fetch-origin-{}", mirror.is_some()));
        if let Some(mirror) = mirror {
            std::fs::create_dir_all(dir.join("app-data")).unwrap();
            std::fs::write(
                dir.join("app-data").join("font-origin.json"),
                format!(r#"{{"schema": 1, "mirror": "{mirror}"}}"#),
            )
            .unwrap();
        }
        let store = support::shipped_store(&dir);
        let fonts = Arc::new(AppFonts::new(store.clone()).expect("the lock reads"));
        let transport = Arc::new(Recorder {
            asked: Mutex::new(Vec::new()),
            parts: AtomicUsize::new(0),
        });
        let mut v = Viewer::new(Session::view_files(deck(&dir), ENTRY, Some(fonts)));
        v.set_app_data(support::app_data(&dir));
        v.set_font_store(store);
        v.set_font_transport(Arc::clone(&transport) as Arc<dyn Transport>);
        let ctx = Context::default();
        until(&ctx, &mut v, "the first slide waiting", |v| {
            !v.missing_fonts().is_empty()
        });
        v.fetch_missing_fonts();
        until(&ctx, &mut v, "the group arriving", |v| {
            !v.font_downloads().busy() && v.missing_fonts().is_empty()
        });
        let asked = transport.asked.lock().unwrap().clone();
        let expected = match mirror {
            Some(mirror) => format!("{mirror}/NotoSansCJKjp-Regular.otf"),
            None => "https://raw.githubusercontent.com/notofonts/noto-cjk/Sans2.004/Sans/OTF/Japanese/NotoSansCJKjp-Regular.otf".to_string(),
        };
        assert_eq!(asked.first(), Some(&expected), "{asked:?}");
    }
}
