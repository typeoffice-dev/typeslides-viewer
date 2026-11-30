//! Rules of what text selection and copying read (viewer.md 「보기」 텍스트 선택과 복사): the
//! words and their range come from the text layout of the drawing the canvas keeps, and the
//! element's text and locator are read only when a command runs.

mod support;

use egui::{Event, OutputCommand, Pos2, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use slideglance_panels::keys::VIEWER_SLIDES_SHOWN;
use slideglance_viewer::commands::COMMANDS;
use slideglance_viewer::dispatch::DispatchCore;
use slideglance_viewer::opening::OpeningCore;
use slideglance_viewer::resources;
use support::{Framed, deck_in, framed, scratch, viewer_in};
use typecore_l10n::{Args, Language, Localizer};

const WINDOW: (f32, f32) = (1280.0, 800.0);

/// The start of the note's first line, its middle down, in slide px (slides are 1280 by 720).
const LINE: (f32, f32) = (88.0, 207.0);

fn at(h: &Harness<'static, Framed>, x: f32, y: f32) -> Pos2 {
    let name = Localizer::new(Language::Korean, &resources())
        .text_with(VIEWER_SLIDES_SHOWN, &Args::new().number("number", 1.0))
        .as_str()
        .to_owned();
    let r: Rect = h.get_by_label(&name).rect();
    r.min + vec2(x, y) * (r.width() / 1280.0)
}

fn copied(h: &Harness<'static, Framed>) -> Option<String> {
    h.output()
        .platform_output
        .commands
        .iter()
        .find_map(|c| match c {
            OutputCommand::CopyText(t) => Some(t.clone()),
            _ => None,
        })
}

/// With words selected, asking every command for its state and copying read the selection from
/// the drawing the canvas keeps: no slide is built or drawn again, and the words are those of
/// the layout the drag crossed.
#[test]
fn the_words_selected_are_read_from_the_drawing_the_canvas_kept() {
    let dir = scratch("rules-b-select-words");
    let mut viewer = viewer_in(&dir);
    viewer.open_path(&deck_in(&dir, "분기 보고"));
    support::opened(&mut viewer);
    let mut h = framed(viewer, Language::Korean, WINDOW);
    support::settle(&mut h, |s| &s.viewer);
    let (from, to) = (at(&h, LINE.0 + 2.0, LINE.1), at(&h, LINE.0 + 70.0, LINE.1));
    h.hover_at(from);
    h.run();
    h.drag_at(from);
    h.run();
    h.hover_at(to);
    h.run();
    h.drop_at(to);
    h.run();
    let key = h
        .state()
        .viewer
        .presentation()
        .and_then(|d| d.slides.first().map(|s| s.key.clone()))
        .expect("the first slide");
    assert!(
        h.state().viewer.canvas().cache().holds_drawing(&key),
        "the canvas keeps the drawing the words are laid out in"
    );
    let work = h.state().viewer.canvas().cache().work();
    for _ in 0..30 {
        for spec in COMMANDS {
            let _ = h.state().viewer.enabled(spec.command);
            let _ = h.state().viewer.checked(spec.command);
        }
        h.step();
    }
    h.event(Event::Copy);
    h.step();
    let words = copied(&h).expect("the words are copied");
    h.run();
    assert!(words.starts_with("Sales"), "{words:?}");
    assert_eq!(
        h.state().viewer.canvas().cache().work(),
        work,
        "reading the selection draws nothing"
    );
}
