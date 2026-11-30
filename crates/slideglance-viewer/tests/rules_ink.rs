//! Rules of the ink a window holds (viewer.md 「상태의 소유와 한도」): picked ink is let go when
//! the window goes to another slide.

mod support;

use egui::{Key, vec2};
use slideglance_viewer::AppCore;
use slideglance_viewer::View;
use slideglance_viewer::commands::Command;
use slideglance_viewer::commands::ViewerCommand;
use slideglance_viewer::dispatch::DispatchCore;
use support::draw::{WINDOW, drawing, run, traces, until};
use support::framed;
use support::pointer::{drag, line};
use support::show::{key, viewer};
use typecore_l10n::Language;

/// Picked ink is the window's for as long as it stands on the slide: going to another slide
/// lets it go, and coming back does not pick it again.
#[test]
fn picked_ink_is_let_go_when_the_window_goes_to_another_slide() {
    let (mut h, _, slide) = drawing("rules-ink-picked");
    drag(&mut h, &line(slide, 0.2, 0.6, 0.5));
    until(&mut h, |v| traces(v) == [1]);
    support::settle(&mut h, |s| &s.viewer);
    run(&mut h, Command::Product(ViewerCommand::PenOff));
    let on_stroke = slide.min + vec2(0.4 * slide.width(), 0.5 * slide.height());
    h.hover_at(on_stroke);
    h.run();
    h.drag_at(on_stroke);
    h.drop_at(on_stroke);
    h.run();
    assert!(
        viewer(&h).enabled(Command::Product(ViewerCommand::DeleteInk)),
        "a press on the stroke picked it"
    );
    h.state_mut().viewer.go_to(1);
    support::settle(&mut h, |s| &s.viewer);
    assert!(
        !viewer(&h).enabled(Command::Product(ViewerCommand::DeleteInk)),
        "left on slide 1"
    );
    h.state_mut().viewer.go_to(0);
    support::settle(&mut h, |s| &s.viewer);
    assert!(
        !viewer(&h).enabled(Command::Product(ViewerCommand::DeleteInk)),
        "coming back picks nothing again"
    );
}

/// The show's slide in a window of [`WINDOW`]: 16:9, fitted and centred.
fn show_slide() -> egui::Rect {
    let (w, h) = (
        WINDOW.0 - 2.0 * support::KITTEST_MARGIN,
        WINDOW.1 - 2.0 * support::KITTEST_MARGIN,
    );
    let height = (w * 9.0 / 16.0).min(h);
    egui::Rect::from_center_size(
        egui::pos2(WINDOW.0 / 2.0, WINDOW.1 / 2.0),
        vec2(height * 16.0 / 9.0, height),
    )
}

/// Ink drawn in a show and not kept is not in the PDF: the PDF exported after the show ends on
/// 「아니요」 is the one exported before it, and the one exported after the ink was kept is not.
#[test]
fn the_ink_a_show_did_not_keep_is_not_in_the_pdf() {
    let (v, _) = support::draw::opened("rules-ink-pdf");
    let mut h = framed(v, Language::Korean, WINDOW);
    support::settle(&mut h, |s| &s.viewer);
    let before = viewer(&h).export_pdf(false).expect("a PDF").pdf;
    for keep in [false, true] {
        h.state_mut().viewer.go_to(0);
        h.state_mut().viewer.set_view(View::Show);
        support::settle(&mut h, |s| &s.viewer);
        run(&mut h, Command::Product(ViewerCommand::Pen));
        drag(&mut h, &line(show_slide(), 0.2, 0.6, 0.5));
        run(&mut h, Command::Product(ViewerCommand::EndShow));
        key(&mut h, if keep { Key::Enter } else { Key::Escape });
        assert_eq!(viewer(&h).view(), View::Normal);
        if keep {
            until(&mut h, |v| !traces(v).is_empty());
            assert_ne!(
                viewer(&h).export_pdf(false).expect("a PDF").pdf,
                before,
                "the ink that was kept is in the PDF"
            );
        } else {
            // Long enough for a write of the ink to land, were it asked for.
            let end = std::time::Instant::now() + std::time::Duration::from_millis(1500);
            while std::time::Instant::now() < end {
                std::thread::sleep(std::time::Duration::from_millis(20));
                let ctx = h.ctx.clone();
                h.state_mut().viewer.logic(&ctx);
                h.step();
            }
            assert_eq!(
                viewer(&h).export_pdf(false).expect("a PDF").pdf,
                before,
                "the ink that was dropped is not in the PDF"
            );
        }
    }
}
