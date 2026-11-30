//! The status bar's rules (viewer.md 「창 구성」 상태 표시줄): the indicators stand in their
//! table's order and only while they hold, and a sentence the bar shortens is whole in its
//! tooltip.

mod support;

use slideglance_panels::keys::VIEWER_SLIDE_POSITION;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{Pos2, Rect, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use slideglance_font::InstalledFonts;
use slideglance_viewer::EDITOR_PROGRAM;
use slideglance_viewer::{Viewer, resources};
use support::{Framed, fonts_with, framed, hold_lock, installed_in, scratch, settle, viewer_in};
use typecore_app::AppCore;
use typecore_app::keys::{
    VIEWER_PDF_DONE, VIEWER_STATUS_FONTS_INSTALLED, VIEWER_STATUS_FONTS_SUBSTITUTED,
};
use typecore_app::normal::writer_message;
use typecore_app::opening::OpeningCore;
use typecore_l10n::{Args, Language, Localizer, Message};
use typecore_look::tokens::window::WINDOW_BUTTONS_WIDTH;

/// A family installed nowhere and absent from the app font set.
const ABSENT: &str = "Pretendard";

fn l10n() -> Localizer {
    Localizer::new(Language::Korean, &resources())
}

/// The canvas's test deck whose first slide also sets a run in [`ABSENT`], its own face
/// installed on the machine: the installed-fonts indicator and the substituted-fonts indicator
/// both hold.
fn two_font_indicators(dir: &Path) -> (PathBuf, Arc<InstalledFonts>) {
    let (deck, installed) = installed_in(dir);
    let words = deck.join("slides/words.tsx");
    let text = std::fs::read_to_string(&words).unwrap();
    assert!(text.contains("<P>Costs held.</P>"));
    let text = text
        .replace(
            "import { Notes, P, Slide, TextBox, Title }",
            "import { Notes, P, R, Slide, TextBox, Title }",
        )
        .replace(
            "<P>Costs held.</P>",
            &format!(
                "<P><R font={{{{ latin: \"{ABSENT}\", ea: \"{ABSENT}\" }}}}>Costs held.</R></P>"
            ),
        );
    std::fs::write(&words, text).unwrap();
    (deck, installed)
}

/// Runs `viewer`'s logic until `done` holds of it.
fn until(viewer: &mut Viewer, done: impl Fn(&Viewer) -> bool) {
    let ctx = egui::Context::default();
    let end = Instant::now() + Duration::from_secs(60);
    while !done(viewer) {
        assert!(Instant::now() < end, "the viewer never came to the state");
        std::thread::sleep(Duration::from_millis(10));
        viewer.logic(&ctx);
    }
}

/// The left end of the one node of `h` named `name`.
fn left_of(h: &Harness<'static, Framed>, name: &str) -> f32 {
    h.get_by_label(name).rect().left()
}

/// The indicators of the status bar stand after the slide's position and the language and
/// before the status line, in the order of the table: the program writing the presentation,
/// the substituted fonts, the fonts installed on the machine. One that does not hold is not
/// there.
#[test]
fn the_indicators_stand_in_the_tables_order_and_only_while_they_hold() {
    let dir = scratch("rules-status-order");
    let (deck, installed) = two_font_indicators(&dir);
    let lock = hold_lock(&deck, "slideglance");
    let mut viewer = viewer_in(&dir);
    viewer.set_app_fonts(Some(fonts_with(installed)));
    viewer.open_path(&deck);
    support::opened(&mut viewer);
    viewer.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    let mut h = framed(viewer, Language::Korean, (1296.0, 816.0));
    settle(&mut h, |s| &s.viewer);
    until(&mut h.state_mut().viewer, |v| v.writer().is_some());
    h.run();

    let l10n = l10n();
    let report = h.state().viewer.font_report().clone();
    let position = l10n
        .text_with(
            VIEWER_SLIDE_POSITION,
            &Args::new()
                .number("number", 1.0)
                .number("count", support::slides(&h.state().viewer) as f64),
        )
        .as_str()
        .to_owned();
    let writing = {
        let holder = h.state().viewer.writer().expect("a writer holds the lock");
        l10n.message(&writer_message(holder, EDITOR_PROGRAM))
            .as_str()
            .to_owned()
    };
    let substituted = l10n
        .text_with(
            VIEWER_STATUS_FONTS_SUBSTITUTED,
            &Args::new().number("count", report.count() as f64),
        )
        .as_str()
        .to_owned();
    let on_machine = l10n
        .text_with(
            VIEWER_STATUS_FONTS_INSTALLED,
            &Args::new().number("count", report.installed.len() as f64),
        )
        .as_str()
        .to_owned();
    assert!(
        report.count() > 0 && !report.installed.is_empty(),
        "{report:?}"
    );

    let order = [&position, &writing, &substituted, &on_machine];
    let xs: Vec<f32> = order.iter().map(|name| left_of(&h, name)).collect();
    assert!(
        xs.windows(2).all(|w| w[0] < w[1]),
        "position, writer, substituted, installed stand left to right: {xs:?}"
    );

    // Without the writer the others keep their order and its place is not left empty.
    drop(lock);
    std::fs::write(deck.join(".slideglance/lock"), b"").unwrap();
    until(&mut h.state_mut().viewer, |v| v.writer().is_none());
    h.run();
    assert_eq!(h.query_all_by_label(&writing).count(), 0);
    let after = [&position, &substituted, &on_machine].map(|name| left_of(&h, name));
    assert!(after.windows(2).all(|w| w[0] < w[1]), "{after:?}");
    assert!(
        after[1] < xs[2],
        "the substituted fonts moved left into the writer's place: {after:?} against {xs:?}"
    );
}

/// The viewer showing a notice whose file name is far longer than any status bar, in a window
/// of `width`.
fn long_notice(width: f32) -> (Harness<'static, Framed>, String) {
    let dir = scratch(&format!("rules-status-tooltip-{width}"));
    let deck = support::deck_in(&dir, "분기 보고");
    let mut viewer = viewer_in(&dir);
    viewer.open_path(&deck);
    support::opened(&mut viewer);
    viewer.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    let file = format!("{}.pdf", "A long presentation name ".repeat(12));
    let notice = Message::new(
        VIEWER_PDF_DONE,
        Args::new().text("file", &file).text("folder", "Documents"),
    );
    let whole = l10n().message(&notice).as_str().to_owned();
    viewer.notify(notice);
    let mut h = framed(viewer, Language::Korean, (width, 800.0));
    settle(&mut h, |s| &s.viewer);
    (h, whole)
}

/// Rests the pointer on `at` long enough for a tooltip to open.
fn rest_on(h: &mut Harness<'static, Framed>, at: Pos2) {
    h.hover_at(at);
    for _ in 0..12 {
        h.step();
    }
}

/// A status sentence the bar shortens with an ellipsis is whole in its tooltip; one that fits
/// has none.
#[test]
fn a_shortened_status_sentence_is_whole_in_its_tooltip() {
    let (mut h, whole) = long_notice(900.0);
    let sentence = h.get_by_label(&whole).rect();
    assert_eq!(
        h.query_all_by_label(&whole).count(),
        1,
        "no tooltip before the pointer rests"
    );
    rest_on(&mut h, sentence.center());
    assert_eq!(
        h.query_all_by_label(&whole).count(),
        2,
        "the sentence and its tooltip carry the whole text"
    );

    // The same kind of sentence that fits in the bar is not shortened and has no tooltip.
    let dir = scratch("rules-status-tooltip-short");
    let deck = support::deck_in(&dir, "분기 보고");
    let mut viewer = viewer_in(&dir);
    viewer.open_path(&deck);
    support::opened(&mut viewer);
    viewer.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    let notice = Message::new(
        VIEWER_PDF_DONE,
        Args::new()
            .text("file", "a.pdf")
            .text("folder", "Documents"),
    );
    let short = l10n().message(&notice).as_str().to_owned();
    viewer.notify(notice);
    let mut h = framed(viewer, Language::Korean, (1296.0, 816.0));
    settle(&mut h, |s| &s.viewer);
    let rect: Rect = h.get_by_label(&short).rect();
    rest_on(&mut h, pos2(rect.center().x, rect.center().y));
    assert_eq!(
        h.query_all_by_label(&short).count(),
        1,
        "a sentence that fits has no tooltip"
    );
}
