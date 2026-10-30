//! A presentation that needs a font group the app does not include (viewer.md 「글꼴」): its
//! slide is not drawn with another face but waits, the viewer asks before fetching and fetches
//! nothing unasked, 「받기」 fetches the group, and its arrival lays out again only the slide
//! that waited.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

use egui::{Context, RawInput, Rect, pos2, vec2};
use slideglance_doc::{ENTRY, Files};
use slideglance_font::{AppFontSource, AppFonts};
use slideglance_look::widgets::BarOutcome;
use slideglance_session::Session;
use slideglance_viewer::font_fetch::{FetchFailure, FontTransport};
use slideglance_viewer::font_store::FontStore;
use slideglance_viewer::{BarCommand, Viewer, keys};

fn font_dir() -> PathBuf {
    std::env::var_os("SLIDEGLANCE_FONTS").map(PathBuf::from).expect(
        "SLIDEGLANCE_FONTS names the app font set; run slideglance-builder's scripts/fetch-fonts.py",
    )
}

/// A folder of its own for one test, removed after.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("fonts-fetch-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the scratch folder is made");
        Scratch(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The app's own font folder as a packaged app ships it: the essential groups of the set,
/// linked from `$SLIDEGLANCE_FONTS`.
fn shipped(dir: &Path) -> PathBuf {
    let shipped = dir.join("shipped");
    std::fs::create_dir_all(&shipped).expect("the folder is made");
    let store = FontStore::desktop(None, None).expect("the lock reads");
    for group in store.groups().iter().filter(|g| g.essential) {
        for file in &group.files {
            std::os::unix::fs::symlink(font_dir().join(file), shipped.join(file))
                .expect("the file is linked");
        }
    }
    shipped
}

/// The canvas's test deck set in Calibri, with a run of Japanese in Noto Sans JP on its first
/// slide only: only that slide needs the Japanese Gothic group.
fn deck() -> Files {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../slideglance-canvas/tests/deck");
    let mut files = slideglance_doc::read_folder(&root).unwrap();
    files.retain(|path, _| !path.starts_with("fonts/"));
    let theme = String::from_utf8(files["theme.ts"].clone()).unwrap();
    let theme = theme
        .replace("Slideglance Test Mtx Sample", "Calibri")
        .replace(
            "ea: { typeface: \"\" }",
            "ea: { typeface: \"Noto Sans JP\" }",
        );
    files.insert("theme.ts".to_string(), theme.into_bytes());
    let words = String::from_utf8(files["slides/words.tsx"].clone()).unwrap();
    assert!(words.contains("Costs held."));
    let words = words
        .replace(
            "import { Notes, P, Slide, TextBox, Title }",
            "import { Notes, P, R, Slide, TextBox, Title }",
        )
        .replace(
            "<P>Costs held.</P>",
            "<P><R font={{ latin: \"Noto Sans JP\", ea: \"Noto Sans JP\" }} lang=\"ja-JP\">コストは横ばい。</R></P>",
        );
    files.insert("slides/words.tsx".to_string(), words.into_bytes());
    files
}

/// A transport over the app font set's folder that records every address asked for.
struct Recorder {
    asked: Mutex<Vec<String>>,
    parts: AtomicUsize,
}

impl FontTransport for Recorder {
    fn get(&self, url: &str, part: &mut dyn FnMut(&[u8]) -> bool) -> Result<bool, FetchFailure> {
        self.asked.lock().unwrap().push(url.to_string());
        let name = url.rsplit('/').next().unwrap_or_default();
        let bytes = std::fs::read(font_dir().join(name)).map_err(|_| FetchFailure::Missing)?;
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

#[test]
fn a_group_is_fetched_only_once_confirmed_and_draws_only_its_slides_again() {
    let dir = Scratch::new("confirm");
    let store = FontStore::desktop(Some(shipped(&dir.0)), Some(dir.0.join("fetched")))
        .expect("the lock reads");
    let fonts = Arc::new(AppFonts::new(store.clone()).expect("the lock reads"));
    let transport = Arc::new(Recorder {
        asked: Mutex::new(Vec::new()),
        parts: AtomicUsize::new(0),
    });
    let mut v = Viewer::new(Session::view_files(deck(), ENTRY, Some(Arc::clone(&fonts))));
    v.set_font_store(store.clone());
    v.set_font_transport(Arc::clone(&transport) as Arc<dyn FontTransport>);
    let ctx = Context::default();
    until(&ctx, &mut v, "the first slide waiting", |v| {
        !v.missing_fonts().is_empty()
    });

    // The first slide waits for the Japanese Gothic group; nothing was fetched.
    let missing: Vec<(String, Vec<usize>)> = v
        .missing_fonts()
        .iter()
        .map(|w| (w.group.clone(), w.slides.clone()))
        .collect();
    assert_eq!(missing, vec![("sans-jp".to_string(), vec![0])]);
    let bar = v.bar().expect("the confirmation bar");
    assert_eq!(bar.message.key, keys::VIEWER_FONTS_DOWNLOAD_MESSAGE);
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
    // and no other.
    let before = v.canvas().cache().work().drawn;
    v.fetch_missing_fonts();
    let generation = store.generation();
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
    let dir = Scratch::new("count");
    let store = FontStore::desktop(Some(shipped(&dir.0)), Some(dir.0.join("fetched")))
        .expect("the lock reads");
    let fonts = Arc::new(AppFonts::new(store.clone()).expect("the lock reads"));
    let mut session = Session::view_files(deck(), ENTRY, Some(fonts));
    assert!(session.built().is_some());
    session.take_changes();
    for file in &store.group("sans-jp").expect("sans-jp").files {
        let bytes = std::fs::read(font_dir().join(file)).unwrap();
        store.take(file, Arc::new(bytes)).expect("the pinned file");
    }
    session.faces_arrived();
    let changes = session.take_changes();
    assert!(!changes.all, "not every slide is laid out again");
    assert_eq!(
        changes
            .slides
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        vec!["words"]
    );
}
