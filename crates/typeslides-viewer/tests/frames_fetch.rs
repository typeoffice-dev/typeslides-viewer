//! The frames of fetching a font group on confirmation (mockup 「뷰어」 group, viewer.md
//! 「글꼴」), drawn by the viewer in the state each frame shows and kept as a snapshot under
//! `tests/snapshots/` (`UPDATE_SNAPSHOTS=1` writes them again):
//!
//! | Frame | Snapshot |
//! | --- | --- |
//! | 「뷰어 · 글꼴 받기 확인」 | `fonts_fetch_confirm` |
//! | 「뷰어 · 글꼴 받는 중」 | `fonts_fetch_downloading` |
//! | 「뷰어 · 글꼴을 받지 못함」 | `fonts_fetch_failed` |
//! | 「뷰어 · 슬라이드 쇼 · 받지 않은 글꼴」 | `fonts_fetch_question` |
//! | 「뷰어 · 설정 · 글꼴」 | `settings_fonts` |
//! | 「뷰어 태블릿 · 대화상자 · 좁은 폭」 | `touch_fonts_question_narrow` |
//! | 「뷰어 휴대폰 · 대화상자 시트」 | `phone_fonts_question` |
//!
//! Each opens the canvas's test deck with a run of Japanese on its first slide, over the app
//! font set as a packaged app reads it: the Japanese Gothic group is not fetched.

use crate::support;
use typecore_look::fit as pseudo;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

use egui::{Rect, Role, Theme, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use support::{common, scratch, touch, viewer_in};
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_app::dispatch::Page;
use typecore_app::fonts_ui::FontsUiCore;
use typecore_app::hosts::HostsCore;
use typecore_app::keys::{
    APP_FONTS_CANCEL, APP_FONTS_CONFIRM_DOWNLOAD_START, APP_FONTS_CONFIRM_PRINT,
    APP_FONTS_CONFIRM_START, APP_FONTS_CONFIRM_TITLE, APP_FONTS_DOWNLOAD,
};
use typecore_app::opening::OpeningCore;
use typecore_app::refusal::RefusalCore;
use typecore_app::settings::Section;
use typecore_apphost::fetch::{Transport, TransportFailure};
use typecore_commands::CoreCommand;
use typecore_font::AppFonts;
use typecore_l10n::{Args, Key, Language, Localizer};
use typecore_look::tokens::window::WINDOW_BUTTONS_WIDTH;
use typeslides_panels::keys::VIEWER_FONTS_MISSING_TITLE;
use typeslides_panels::keys::VIEWER_SLIDES_SHOWN;
use typeslides_viewer::View;
use typeslides_viewer::Viewer;
use typeslides_viewer::commands::Command;
use typeslides_viewer::commands::ViewerCommand;
use typeslides_viewer::resources;

/// The window the frames are drawn in, as the mockup's frames are.
const WINDOW: (f32, f32) = (1280.0, 800.0);

/// The windows the fit run draws each frame in.
const WINDOWS: [(f32, f32); 3] = [(1280.0, 800.0), (1024.0, 640.0), (800.0, 600.0)];

/// How many bytes the gated transport hands over at a time.
const PART: usize = 4 << 20;

/// A transport over the app font set's folder that hands over at most `open` parts in all and
/// then holds the fetch, so a frame can show it under way; `missing` answers every file as
/// missing.
struct Gated {
    open: AtomicUsize,
    missing: bool,
    asked: Mutex<Vec<String>>,
}

impl Gated {
    fn new(open: usize, missing: bool) -> Arc<Self> {
        Arc::new(Gated {
            open: AtomicUsize::new(open),
            missing,
            asked: Mutex::new(Vec::new()),
        })
    }
}

impl Transport for Gated {
    fn get(
        &self,
        url: &str,
        part: &mut dyn FnMut(&[u8]) -> bool,
    ) -> Result<bool, TransportFailure> {
        self.asked.lock().unwrap().push(url.to_string());
        if self.missing {
            return Err(TransportFailure::Missing);
        }
        let name = url.rsplit('/').next().unwrap_or_default();
        let bytes =
            std::fs::read(support::font_dir().join(name)).map_err(|_| TransportFailure::Missing)?;
        for chunk in bytes.chunks(PART) {
            let end = Instant::now() + Duration::from_secs(30);
            // Holds while no part is left to hand over; a cancelled fetch answers false below.
            while self.open.load(Ordering::Acquire) == 0 {
                if Instant::now() > end || !part(&[]) {
                    return Ok(false);
                }
                sleep(Duration::from_millis(10));
            }
            self.open.fetch_sub(1, Ordering::AcqRel);
            if !part(chunk) {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

struct State {
    viewer: Viewer,
    ready: bool,
}

/// The viewer of `dir`'s app data with the Japanese deck opened over the store of the
/// essential groups, fetching through `transport`, drawing the title bar.
fn opened(dir: &Path, transport: Arc<Gated>) -> Viewer {
    let mut viewer = opened_bare(dir, transport);
    viewer.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    viewer
}

/// The deck opened as [`opened`] does, on a touch screen in a page: no title bar, the widgets
/// at their touch sizes.
fn opened_touch(dir: &Path, transport: Arc<Gated>) -> Viewer {
    let mut viewer = opened_bare(dir, transport);
    viewer.set_touch_input(true);
    viewer
}

fn opened_bare(dir: &Path, transport: Arc<Gated>) -> Viewer {
    opened_fetching(dir, &dir.join("fetched"), transport)
}

/// [`opened_bare`] keeping the fetched groups in `fetched`.
fn opened_fetching(dir: &Path, fetched: &Path, transport: Arc<Gated>) -> Viewer {
    let store = support::shipped_store_fetching(dir, fetched);
    let deck = support::japanese_deck_in(dir, "분기 보고");
    let mut viewer = viewer_in(dir);
    viewer.set_app_fonts(Some(Arc::new(
        AppFonts::new(store.clone()).expect("the lock reads"),
    )));
    viewer.set_font_store(store);
    viewer.set_font_transport(transport);
    viewer.open_path(&deck);
    support::opened(&mut viewer);
    viewer
}

/// `viewer` drawn in `language` in a window of `size`, its slides drawn.
fn harness_in(mut viewer: Viewer, language: Language, size: (f32, f32)) -> Harness<'static, State> {
    viewer.set_language(language);
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(size.0, size.1))
        .with_pixels_per_point(1.0)
        .build_ui_state(
            |ui, s: &mut State| {
                if !s.ready {
                    let language = s.viewer.language();
                    s.viewer
                        .look_mut()
                        .set_fonts(ui.ctx(), &common::app_fonts(), language);
                    s.viewer.look().apply(ui.ctx());
                    s.ready = true;
                }
                s.viewer.logic(ui.ctx());
                s.viewer.show(ui);
            },
            State {
                viewer,
                ready: false,
            },
        );
    support::settle(&mut h, |s| &s.viewer);
    h
}

/// Steps `h` until `done` holds of its viewer, for at most a minute.
fn until(h: &mut Harness<'static, State>, what: &str, done: impl Fn(&Viewer) -> bool) {
    let end = Instant::now() + Duration::from_secs(60);
    while !done(&h.state().viewer) {
        assert!(Instant::now() < end, "{what} did not happen");
        sleep(Duration::from_millis(10));
        h.step();
    }
    support::settle(h, |s| &s.viewer);
}

/// Each frame by its name in the fit run, and the harness in its state.
type Frame = (
    &'static str,
    fn(&Path, Language, (f32, f32)) -> Harness<'static, State>,
);

const FRAMES: [Frame; 5] = [
    ("confirm", confirm_state),
    ("downloading", downloading_state),
    ("failed", failed_state),
    ("question", question_state),
    ("settings", settings_state),
];

fn confirm_state(dir: &Path, language: Language, size: (f32, f32)) -> Harness<'static, State> {
    let mut h = harness_in(opened(dir, Gated::new(0, false)), language, size);
    until(&mut h, "the confirmation", |v| v.bar().is_some());
    h
}

fn downloading_state(dir: &Path, language: Language, size: (f32, f32)) -> Harness<'static, State> {
    let transport = Gated::new(1, false);
    let mut h = harness_in(opened(dir, Arc::clone(&transport)), language, size);
    until(&mut h, "the confirmation", |v| v.bar().is_some());
    h.state_mut().viewer.fetch_missing_fonts();
    // A fetch under way asks for a frame every tenth of a second, so the harness is stepped
    // rather than run to rest.
    let end = Instant::now() + Duration::from_secs(60);
    while !h
        .state()
        .viewer
        .font_downloads()
        .progress()
        .is_some_and(|(_, received, _)| received >= PART as u64)
    {
        assert!(Instant::now() < end, "the first part did not arrive");
        sleep(Duration::from_millis(10));
        h.step();
    }
    h.run_steps(4);
    h
}

fn failed_state(dir: &Path, language: Language, size: (f32, f32)) -> Harness<'static, State> {
    let mut h = harness_in(opened(dir, Gated::new(0, true)), language, size);
    until(&mut h, "the confirmation", |v| v.bar().is_some());
    h.state_mut().viewer.fetch_missing_fonts();
    until(&mut h, "the failure", |v| {
        v.font_downloads().failure().is_some()
    });
    h
}

/// The question `command` asks over the deck whose slides wait for the Japanese group.
fn question_before(dir: &Path, command: Command) -> Harness<'static, State> {
    let mut h = harness_in(opened(dir, Gated::new(0, false)), Language::Korean, WINDOW);
    until(&mut h, "the confirmation", |v| v.bar().is_some());
    let ctx = h.ctx.clone();
    assert!(h.state_mut().viewer.run(&ctx, command));
    h.run();
    h
}

fn question_state(dir: &Path, language: Language, size: (f32, f32)) -> Harness<'static, State> {
    let mut h = harness_in(opened(dir, Gated::new(0, false)), language, size);
    until(&mut h, "the confirmation", |v| v.bar().is_some());
    // The third slide is shown, as the mockup's frame shows it: the question asks from there.
    let ctx = h.ctx.clone();
    assert!(
        h.state_mut()
            .viewer
            .run(&ctx, Command::Product(ViewerCommand::LastSlide))
    );
    support::settle(&mut h, |s| &s.viewer);
    assert!(
        h.state_mut()
            .viewer
            .run(&ctx, Command::Product(ViewerCommand::FromStart))
    );
    h.run();
    h
}

/// The question before a show on a touch screen: in the narrow class a dialog with its buttons
/// stacked, on a phone a sheet (mockup 「뷰어 태블릿 · 대화상자 · 좁은 폭」, 「뷰어 휴대폰 ·
/// 대화상자 시트」).
fn touch_question_state(
    dir: &Path,
    language: Language,
    size: (f32, f32),
) -> Harness<'static, State> {
    let mut h = harness_in(opened_touch(dir, Gated::new(0, false)), language, size);
    until(&mut h, "the confirmation", |v| v.bar().is_some());
    let ctx = h.ctx.clone();
    assert!(
        h.state_mut()
            .viewer
            .run(&ctx, Command::Product(ViewerCommand::LastSlide))
    );
    support::settle(&mut h, |s| &s.viewer);
    assert!(
        h.state_mut()
            .viewer
            .run(&ctx, Command::Product(ViewerCommand::FromStart))
    );
    support::settle(&mut h, |s| &s.viewer);
    h
}

fn settings_state(dir: &Path, language: Language, size: (f32, f32)) -> Harness<'static, State> {
    let fetched = settings_fetched();
    let mut viewer = opened_fetching(dir, &fetched, Gated::new(0, false));
    viewer.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    viewer.open_page(Page::Settings(Section::Fonts));
    harness_in(viewer, language, size)
}

/// The fetched groups' folder the settings page names: the same path in every checkout and on
/// every machine, so the page's snapshot does not hold where the tests were built. It holds the
/// Japanese Gothic group, as the mockup shows it; tests running at once link the same files and
/// none removes them.
fn settings_fetched() -> PathBuf {
    let fetched = PathBuf::from("/tmp/typeslides-viewer-frames/fetched");
    std::fs::create_dir_all(&fetched).unwrap();
    for file in ["NotoSansCJKjp-Regular.otf", "NotoSansCJKjp-Bold.otf"] {
        let link = fetched.join(file);
        if link.exists() {
            continue;
        }
        // A link left pointing at a font folder that is gone is made again.
        if std::fs::symlink_metadata(&link).is_ok() {
            std::fs::remove_file(&link).unwrap();
        }
        match std::os::unix::fs::symlink(support::font_dir().join(file), &link) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => panic!("cannot link {}: {e}", link.display()),
        }
    }
    fetched
}

/// `key` in Korean.
fn korean(key: Key) -> String {
    Localizer::new(Language::Korean, &resources())
        .text(key)
        .as_str()
        .to_owned()
}

/// The frame does not change how a waiting slide is drawn: the framed and the frameless
/// viewer draw it alike, pixel for pixel. The frameless window is sized so its slide stands
/// where the framed one does, since the renderer may blend a glyph's edge a level apart when
/// the same picture is drawn a whole pixel elsewhere.
#[test]
fn a_slide_waiting_for_a_font_group_is_drawn_alike_with_and_without_the_frame() {
    let slide_label = Localizer::new(Language::Korean, &resources())
        .text_with(VIEWER_SLIDES_SHOWN, &Args::new().number("number", 1.0))
        .as_str()
        .to_owned();
    let mut images = Vec::new();
    let mut size = WINDOW;
    let mut framed_at = None;
    for (name, frameless) in [("framed", false), ("frameless", true)] {
        let dir = scratch(&format!("frame-fetch-card-{name}"));
        let mut viewer = opened(&dir, Gated::new(0, false));
        viewer.set_frameless(frameless);
        viewer.set_zoom(Some(0.5));
        let mut h = harness_in(viewer, Language::Korean, size);
        until(&mut h, "the confirmation", |v| v.bar().is_some());
        let slide = h.get_by_label(&slide_label).rect();
        if let Some(at) = framed_at {
            assert_eq!(
                slide.min, at,
                "the frameless slide stands where the framed one does"
            );
        }
        let image = h.render().expect("the harness renders");
        let (x, y) = (slide.min.x.round() as u32, slide.min.y.round() as u32);
        let (w, hh) = (slide.width().round() as u32, slide.height().round() as u32);
        images.push(image::imageops::crop_imm(&image, x, y, w, hh).to_image());
        // The frameless viewer centres its slide in the window: a window as wide and as high
        // as the framed slide's place doubled puts it at the same point.
        size = (
            2.0 * slide.min.x + slide.width(),
            2.0 * slide.min.y + slide.height(),
        );
        framed_at = Some(slide.min);
    }
    let best = support::differing_within_a_pixel(&images[0], &images[1]);
    assert_eq!(
        best, 0,
        "the card on the waiting slide: {best} pixels differ at the best shift"
    );
}

/// 「인쇄」 over slides that wait for a font group asks first, as an export does. Printed without
/// the fonts, a slide that waits gives its page to the notice, and the pages are made.
#[test]
fn a_print_over_slides_waiting_for_fonts_asks_first_and_prints_the_notice() {
    let dir = scratch("frame-fetch-print");
    let mut h = question_before(&dir, Command::Core(CoreCommand::Print));
    let start = Localizer::new(Language::Korean, &resources())
        .text(APP_FONTS_CONFIRM_PRINT)
        .as_str()
        .to_owned();
    h.get_by_role_and_label(Role::Button, &start).click();
    h.run();
    // The dialog's own button is the last of that name: the toolbar has one too.
    h.get_all_by_role(Role::Button)
        .rfind(|n| n.accesskit_node().label().as_deref() == Some("인쇄"))
        .expect("the dialog's button")
        .click();
    h.run_steps(2);
    let end = Instant::now() + Duration::from_secs(60);
    let document = loop {
        if let Some(document) = h.state_mut().viewer.take_print_request() {
            break document;
        }
        assert!(Instant::now() < end, "the pages were never made");
        sleep(Duration::from_millis(10));
        h.step();
    };
    let pages = String::from_utf8_lossy(&document.pdf)
        .matches("/MediaBox")
        .count();
    let slides = &h.state().viewer.presentation().unwrap().slides;
    let shown = slides
        .iter()
        .filter(|s| s.slide.show != Some(false))
        .count();
    assert_eq!(pages, shown, "each slide shown has its page");
}

#[test]
fn a_frameless_viewer_asks_before_a_pdf_as_a_prompt_and_exports_after_the_answer() {
    use typeslides_viewer::frameless::{ArgValue, CallArgs, FrameEvent, PromptKind};
    let dir = scratch("frame-fetch-frameless-pdf");
    let mut viewer = opened(&dir, Gated::new(0, false));
    viewer.set_frameless(true);
    let mut h = harness_in(viewer, Language::English, WINDOW);
    until(&mut h, "the confirmation", |v| v.bar().is_some());
    h.state_mut().viewer.take_events();
    // The Japanese group was not fetched: the viewer asks before it makes the PDF.
    assert!(!h.state_mut().viewer.begin_pdf());
    h.run();
    let asked: Vec<PromptKind> = h
        .state_mut()
        .viewer
        .take_events()
        .into_iter()
        .filter_map(|e| match e {
            FrameEvent::Prompt(p) => Some(p.kind),
            _ => None,
        })
        .collect();
    assert_eq!(asked, vec![PromptKind::Fonts]);
    assert!(
        !h.state_mut().viewer.take_pdf_ready(),
        "nothing is answered yet"
    );
    let ctx = h.ctx.clone();
    let start = CallArgs::none().with("choice", ArgValue::Text("start".into()));
    h.state_mut()
        .viewer
        .run_by_id(&ctx, "answer-fonts", &start)
        .unwrap();
    h.run();
    assert!(
        h.state_mut().viewer.take_pdf_ready(),
        "the answer lets the export go on"
    );
    assert!(h.state().viewer.export_pdf(false).is_ok());
}

#[test]
fn confirm() {
    let dir = scratch("frame-fetch-confirm");
    let mut h = confirm_state(&dir, Language::Korean, WINDOW);
    assert_eq!(h.state().viewer.font_downloads().started(), 0);
    // The bar's 「받기」 and the card's.
    assert_eq!(h.query_all_by_label(&korean(APP_FONTS_DOWNLOAD)).count(), 2);
    h.snapshot("fonts_fetch_confirm");
}

#[test]
fn downloading() {
    let dir = scratch("frame-fetch-downloading");
    let mut h = downloading_state(&dir, Language::Korean, WINDOW);
    h.snapshot("fonts_fetch_downloading");
    h.state_mut().viewer.font_downloads_mut().cancel();
    h.run();
    assert!(h.state().viewer.font_downloads().progress().is_none());
}

#[test]
fn failed() {
    let dir = scratch("frame-fetch-failed");
    let mut h = failed_state(&dir, Language::Korean, WINDOW);
    h.snapshot("fonts_fetch_failed");
}

#[test]
fn question() {
    let dir = scratch("frame-fetch-question");
    let mut h = question_state(&dir, Language::Korean, WINDOW);
    assert_eq!(h.state().viewer.view(), View::Normal);
    h.get_by_role_and_label(Role::Dialog, &korean(APP_FONTS_CONFIRM_TITLE));
    h.snapshot("fonts_fetch_question");
    // 「그대로 시작」 starts the show, the slide that waits standing as a card on its black.
    h.get_by_label(&korean(APP_FONTS_CONFIRM_START)).click();
    h.step();
    support::settle(&mut h, |s| &s.viewer);
    assert_eq!(h.state().viewer.view(), View::Show);
    // The show starts on the first slide, whose card stands on the show's black.
    let title = Localizer::new(Language::Korean, &resources())
        .text_with(
            VIEWER_FONTS_MISSING_TITLE,
            &Args::new().number("number", 1.0),
        )
        .as_str()
        .to_owned();
    let end = Instant::now() + Duration::from_secs(60);
    while h.query_by_label(&title).is_none() {
        assert!(Instant::now() < end, "the show shows no card for slide 1");
        sleep(Duration::from_millis(20));
        h.step();
    }
}

#[test]
fn settings() {
    let dir = scratch("frame-fetch-settings");
    let mut h = settings_state(&dir, Language::Korean, WINDOW);
    h.snapshot("settings_fonts");
}

/// Every frame fits in the pseudo language, Korean and English, in every window: no text is
/// cut, runs out of its clip, leaves the screen or lies over another, save a status bar text
/// on the left that ends in an ellipsis and the settings rows a scroll reaches.
/// The touch screens' sizes of the question: the narrow class (590 x 740) and the phone held
/// upright (393 x 659).
const TOUCH_QUESTIONS: [(&str, (f32, f32)); 2] = [
    ("touch_fonts_question_narrow", (590.0, 740.0)),
    ("phone_fonts_question", (393.0, 659.0)),
];

#[test]
fn touch_question_narrow() {
    touch_question(TOUCH_QUESTIONS[0]);
}

#[test]
fn phone_question() {
    touch_question(TOUCH_QUESTIONS[1]);
}

/// The question at `size`, kept as the snapshot `name`: its buttons stacked, a press outside
/// leaving it open.
fn touch_question((name, _): (&str, (f32, f32))) {
    let dir = scratch(&format!("frame-fetch-{name}"));
    let (frame, size) = match name {
        "touch_fonts_question_narrow" => (
            "뷰어 태블릿 · 대화상자 · 좁은 폭",
            support::board::screen("뷰어 태블릿 · 대화상자 · 좁은 폭"),
        ),
        _ => (
            "뷰어 휴대폰 · 대화상자 시트",
            support::board::window("뷰어 휴대폰 · 대화상자 시트"),
        ),
    };
    let mut h = touch_question_state(&dir, Language::Korean, size);
    h.get_by_role_and_label(Role::Dialog, &korean(APP_FONTS_CONFIRM_TITLE));
    // The slides the frame names and the numbers of its list are its example deck's.
    let options = support::board::Options::new().ignore(&[
        "2",
        "3",
        "4",
        "슬라이드 4 · 9를*",
        "1",
        "노트",
        "메모",
        "받지 않고 시작하면 두 슬라이드*",
    ]);
    let options = match name {
        "touch_fonts_question_narrow" => options.page_as_screen(),
        _ => options,
    };
    support::board::hold(&mut h, frame, &options);
    h.snapshot(name);
    // The buttons stand one under the next, the primary one on top.
    let start = h.get_by_label(&korean(APP_FONTS_CONFIRM_START)).rect();
    let fetch = h
        .get_by_label(&korean(APP_FONTS_CONFIRM_DOWNLOAD_START))
        .rect();
    assert!(
        fetch.bottom() <= start.top(),
        "{name}: 「받고 시작」 stands above 「그대로 시작」"
    );
    assert_eq!(h.state().viewer.view(), View::Normal);
    // The question closes by its buttons only: a press outside leaves it.
    touch::tap(&mut h, pos2(size.0 / 2.0, 30.0));
    h.get_by_role_and_label(Role::Dialog, &korean(APP_FONTS_CONFIRM_TITLE));
}

#[test]
fn touch_questions_fit_in_every_language() {
    pseudo::every_language(|language| {
        let title = Localizer::new(language, &resources())
            .text(APP_FONTS_CONFIRM_TITLE)
            .as_str()
            .to_owned();
        let cancel = Localizer::new(language, &resources())
            .text(APP_FONTS_CANCEL)
            .as_str()
            .to_owned();
        for (name, size) in TOUCH_QUESTIONS {
            let dir = scratch(&format!("fetch-fits-{name}-{language:?}"));
            let h = touch_question_state(&dir, language, size);
            let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0, size.1));
            // The question's own texts: those clipped to its frame, from its title to 「취소」.
            // The page's texts under it (the phone's sheet covers the notes and the status bar)
            // are covered, not cut.
            let frame = h
                .get_by_role_and_label(Role::Label, &title)
                .rect()
                .union(h.get_by_label(&cancel).rect());
            let found: Vec<_> = pseudo::findings(h.output(), screen)
                .into_iter()
                .filter(|f| f.clip.expand(1.0).contains_rect(frame))
                .collect();
            assert!(found.is_empty(), "{name}, {language:?}: {found:#?}");
        }
    });
}

#[test]
fn every_fetch_frame_fits_in_every_language() {
    pseudo::every_language(|language| {
        for size in WINDOWS {
            for (name, state) in FRAMES {
                let dir = scratch(&format!("fetch-fits-{name}-{language:?}-{}", size.0));
                let h = state(&dir, language, size);
                let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0, size.1));
                let what = format!("{name}, {language:?}, {size:?}");
                // The settings page scrolls: its rows under the lower edge are read by scrolling.
                match name {
                    "settings" => pseudo::assert_fits_scrolled(h.output(), screen, &what),
                    _ => pseudo::assert_fits_with_status_bar(h.output(), screen, &what),
                }
            }
        }
    });
}

/// What the text of the frame `name` says about where the fonts come from and how big they
/// are, as one string: the labels of a bar or a dialog, and for 설정 › 글꼴 the description of
/// the row 「글꼴 받는 곳」 beside the sizes of the table.
fn fetch_text(h: &Harness<'static, State>, name: &str) -> String {
    if name == "settings" {
        let row = h.get_by_label("Download source");
        let description = row
            .accesskit_node()
            .description()
            .map(|d| d.to_string())
            .unwrap_or_default();
        let addresses = h
            .get_by_label("Download addresses")
            .accesskit_node()
            .description()
            .map(|d| d.to_string())
            .unwrap_or_default();
        let sizes = h.query_all_by_label_contains("33.5").count();
        return format!("{description} {addresses} {}", "33.5 MB ".repeat(sizes));
    }
    [
        "raw.githubusercontent.com",
        "fonts.example.test",
        "this page",
        "33.5",
        ":8443",
        "/set",
        "secret",
        "token",
    ]
    .iter()
    .flat_map(|told| {
        h.query_all_by_label_contains(told)
            .filter_map(|n| {
                let n = n.accesskit_node();
                n.label().or_else(|| n.value()).map(|t| t.to_string())
            })
            .collect::<Vec<_>>()
    })
    .collect::<Vec<_>>()
    .join(" ")
}

/// Every place the viewer fetches a font set from names the domain it contacts, and a text that
/// states the set states its size: the confirmation bar, the bar while the set downloads, the
/// failure bar, the question before a show, and 설정 › 글꼴.
#[test]
fn every_fetch_text_names_the_domain_and_the_size() {
    for (name, state) in FRAMES {
        let dir = scratch(&format!("frame-fetch-domain-{name}"));
        let h = state(&dir, Language::English, WINDOW);
        let text = fetch_text(&h, name);
        assert!(
            text.contains(
                "https://raw.githubusercontent.com/notofonts/noto-cjk/Sans2.004/Sans/OTF/Japanese/"
            ),
            "{name} does not give the base address: {text}"
        );
        assert!(
            !text.contains("NotoSansCJKjp-Regular.otf"),
            "{name} names the file: {text}"
        );
        if name != "settings" {
            assert!(
                text.contains("the notofonts/noto-cjk repository on GitHub"),
                "{name} does not say what the address is: {text}"
            );
        }
        assert!(
            text.contains("33.5"),
            "{name} does not state the size: {text}"
        );
    }
}

/// The mirror `font-origin.json` names is the place every text names, in place of the domain
/// the lock gives, and 설정 › 글꼴 says it is the mirror.
#[test]
fn the_mirror_the_app_data_names_is_the_place_every_text_names() {
    for (name, state) in FRAMES {
        let dir = scratch(&format!("frame-fetch-mirror-{name}"));
        std::fs::create_dir_all(dir.join("app-data")).unwrap();
        std::fs::write(
            dir.join("app-data").join("font-origin.json"),
            r#"{"schema": 1, "mirror": "https://user:secret@fonts.example.test:8443/set/?token=abc"}"#,
        )
        .unwrap();
        let h = state(&dir, Language::English, WINDOW);
        let text = fetch_text(&h, name);
        assert!(
            text.contains("the mirror https://fonts.example.test:8443/set/"),
            "{name} does not name the mirror: {text}"
        );
        for told in ["raw.githubusercontent.com", "secret", "token", "user:"] {
            assert!(
                !text.contains(told),
                "{name} tells {told}: no credentials, query or other origin: {text}"
            );
        }
    }
}

/// The page's own server is the place on the web, and a folder on another domain is that domain.
#[test]
fn the_web_page_names_its_own_server_or_the_domain_of_its_folder() {
    use typecore_app::font_fetch::FontPlace;
    for (name, place) in [
        (
            "own",
            FontPlace::Page(Some("https://viewer.example.org/fonts/".to_owned())),
        ),
        (
            "other",
            FontPlace::Lock(vec!["https://cdn.example.net/fonts/".to_owned()]),
        ),
    ] {
        let dir = scratch(&format!("frame-fetch-web-{name}"));
        let mut viewer = opened(&dir, Gated::new(0, false));
        viewer.font_downloads_mut().set_web_place(place);
        let mut h = harness_in(viewer, Language::English, WINDOW);
        until(&mut h, "the confirmation", |v| v.bar().is_some());
        let want = match name {
            "own" => "this page's server (https://viewer.example.org/fonts/)",
            _ => "cdn.example.net",
        };
        assert!(
            h.query_all_by_label_contains(want).count() > 0,
            "{name}: no text names {want}"
        );
    }
}

/// A mirror at a very long address stays readable: the settings page gives the whole address
/// and neither it nor the bar or the question is cut, at every window, in every language.
#[test]
fn a_very_long_mirror_address_is_given_whole_and_fits_every_window() {
    let path = format!("{}/", "a-very-long-folder-name".repeat(3));
    let base = format!("https://fonts.example.test/{path}");
    pseudo::every_language(|language| {
        for size in WINDOWS {
            for (name, state) in FRAMES {
                let dir = scratch(&format!("fetch-long-{name}-{language:?}-{}", size.0));
                std::fs::create_dir_all(dir.join("app-data")).unwrap();
                std::fs::write(
                    dir.join("app-data").join("font-origin.json"),
                    format!(r#"{{"schema": 1, "mirror": "{base}"}}"#),
                )
                .unwrap();
                let mut h = state(&dir, language, size);
                // A bar this tall moves the slide area; the frames after it lay it out again.
                h.run_steps(4);
                let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0, size.1));
                let what = format!("long mirror, {name}, {language:?}, {size:?}");
                match name {
                    "settings" => {
                        pseudo::assert_fits_scrolled(h.output(), screen, &what);
                        if language == Language::English {
                            let text = fetch_text(&h, name);
                            assert!(text.contains(&base), "{what}: the address is cut: {text}");
                        }
                    }
                    _ => pseudo::assert_fits_with_status_bar(h.output(), screen, &what),
                }
            }
        }
    });
}

/// While the fonts a slide waits for are on their way (asked of the user, then fetched) the state's
/// `drawing` stays on and no `slideDrawn` is told; both change only once the slide is drawn with
/// them.
#[test]
fn a_slide_waiting_for_fonts_keeps_the_drawing_state_on_until_it_is_drawn_with_them() {
    use typeslides_viewer::frameless::{DrawnAt, FrameEvent};
    let dir = scratch("frame-fetch-drawing");
    let gate = Gated::new(0, false);
    // Opened from memory, as the browser opens a presentation: the session builds in the viewer.
    let store = support::shipped_store_fetching(&dir, &dir.join("fetched"));
    let deck = support::japanese_deck_in(&dir, "분기 보고");
    let mut viewer = viewer_in(&dir);
    let app = Arc::new(AppFonts::new(store.clone()).expect("the lock reads"));
    viewer.set_app_fonts(Some(Arc::clone(&app)));
    viewer.set_font_store(store);
    viewer.set_font_transport(Arc::clone(&gate) as Arc<dyn Transport>);
    viewer.set_frameless(true);
    let files = typeslides_doc::read_folder(&deck).unwrap();
    assert!(viewer.open_files("deck", files, Some(app)));
    let mut h = harness_in(viewer, Language::English, WINDOW);
    until(&mut h, "the confirmation", |v| v.bar().is_some());
    let mut told = Vec::new();
    let mut tell = |h: &mut Harness<'static, State>| {
        for event in h.state_mut().viewer.take_events() {
            if let FrameEvent::SlideDrawn(at) = event {
                told.push(at);
            }
        }
        told.clone()
    };
    assert!(
        tell(&mut h).is_empty(),
        "nothing is drawn while the fonts are waited for"
    );
    assert!(h.state().viewer.frame_state().drawing);
    assert!(h.state().viewer.fonts_waiting());
    // The person says to fetch the fonts; the fetch holds at the gate.
    h.state_mut().viewer.fetch_missing_fonts();
    for _ in 0..20 {
        h.step();
    }
    assert!(tell(&mut h).is_empty(), "the fetch is under way");
    assert!(
        h.state().viewer.frame_state().drawing,
        "still drawing while the fetch is under way"
    );
    // The fonts arrive.
    gate.open
        .store(usize::MAX / 2, std::sync::atomic::Ordering::Release);
    until(&mut h, "the slide drawn", |v| v.drawn_at().is_some());
    let drawn = tell(&mut h);
    assert!(
        drawn.contains(&DrawnAt {
            show: false,
            slide: 0,
            step: None
        }),
        "{drawn:?}"
    );
    assert!(!h.state().viewer.frame_state().drawing);
}
