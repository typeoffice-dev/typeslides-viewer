//! Rules of the ink the viewer draws and keeps, held through the window (viewer.md 「보기」 쇼의
//! 잉크, 잉크 편집, 잉크 저장, 기본 보기에서 그리기): the eraser over the show's and the saved ink,
//! the slide zoom, the replay's end, what one edit rewrites and when it is saved, where a new
//! stroke goes and the inputs a stroke is drawn with.

mod support;

use std::path::{Path, PathBuf};

use egui::{
    Event, Key, Modifiers, PointerButton, Pos2, Rect, TouchDeviceId, TouchId, TouchPhase, pos2,
    vec2,
};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use slideglance_model::schema::p;
use slideglance_viewer::AppCore;
use slideglance_viewer::commands::Command;
use slideglance_viewer::commands::ViewerCommand;
use slideglance_viewer::dispatch::DispatchCore;
use slideglance_viewer::opening::OpeningCore;
use slideglance_viewer::{View, Viewer};
use support::draw::{WINDOW, drawing, opened, run, traces, until};
use support::pointer::{button, drag, line};
use support::{Framed, KITTEST_MARGIN, framed};
use typecore_l10n::Language;

/// The presentation's first slide in a window, nothing drawn yet.
fn window(name: &str) -> (Harness<'static, Framed>, PathBuf) {
    let (v, file) = opened(name);
    let mut h = framed(v, Language::Korean, WINDOW);
    support::settle(&mut h, |s| &s.viewer);
    (h, file)
}

/// The slide the show fits to the window, inside the margin kittest leaves.
fn show_slide() -> Rect {
    let w = WINDOW.0 - 2.0 * KITTEST_MARGIN;
    let h = WINDOW.1 - 2.0 * KITTEST_MARGIN;
    let height = (w * 9.0 / 16.0).min(h);
    let width = height * 16.0 / 9.0;
    Rect::from_center_size(pos2(WINDOW.0 / 2.0, WINDOW.1 / 2.0), vec2(width, height))
}

/// A point of the show's slide by its shares of the slide's width and height.
fn on_show(x: f32, y: f32) -> Pos2 {
    let s = show_slide();
    s.min + vec2(x * s.width(), y * s.height())
}

fn to_show(h: &mut Harness<'static, Framed>) {
    h.state_mut().viewer.go_to(0);
    h.state_mut().viewer.set_view(View::Show);
    support::settle(h, |s| &s.viewer);
}

/// A pen stroke across the show's slide at the share `y` of its height.
fn pen_line(h: &mut Harness<'static, Framed>, x0: f32, x1: f32, y: f32) {
    let points: Vec<Pos2> = (0..=6)
        .map(|i| on_show(x0 + (x1 - x0) * i as f32 / 6.0, y + 0.002 * (i % 2) as f32))
        .collect();
    drag(h, &points);
}

/// A drag straight down the show's slide at the share `x` of its width.
fn down(h: &mut Harness<'static, Framed>, x: f32, to: f32) {
    let points: Vec<Pos2> = (0..=80)
        .map(|i| on_show(x, 0.15 + (to - 0.15) * i as f32 / 80.0))
        .collect();
    drag(h, &points);
}

/// A drag through `points` that gives the session time to answer between the points, as the
/// frames of a person's drag do.
fn slow_drag(h: &mut Harness<'static, Framed>, points: &[Pos2]) {
    h.event(Event::PointerMoved(points[0]));
    h.run();
    h.event(button(points[0], true));
    h.run();
    for p in &points[1..] {
        h.event(Event::PointerMoved(*p));
        let ctx = h.ctx.clone();
        h.state_mut().viewer.logic(&ctx);
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    h.event(button(points[points.len() - 1], false));
    h.run();
}

/// Ends the show and keeps its ink.
fn keep(h: &mut Harness<'static, Framed>) {
    run(h, Command::Product(ViewerCommand::EndShow));
    h.get_by_label("예").click();
    h.run();
}

/// The box the pen's red covers within `area`.
fn red_box(h: &mut Harness<'static, Framed>, area: Rect) -> Option<Rect> {
    let image = h.render().expect("the frame renders");
    let mut found: Option<Rect> = None;
    for y in area.top() as u32..area.bottom() as u32 {
        for x in area.left() as u32..area.right() as u32 {
            let [r, g, b, _] = image.get_pixel(x, y).0;
            if r > 150 && g < 90 && b < 90 {
                let at = pos2(x as f32, y as f32);
                found = Some(found.map_or(Rect::from_min_max(at, at), |f| {
                    f.union(Rect::from_min_max(at, at))
                }));
            }
        }
    }
    found
}

fn red(h: &mut Harness<'static, Framed>, area: Rect) -> usize {
    support::draw::red_in(h, area)
}

/// How many ink parts the file holds.
fn file_inks(file: &Path) -> usize {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(file).unwrap()).unwrap();
    (0..zip.len())
        .filter(|i| {
            zip.by_index(*i)
                .unwrap()
                .name()
                .map(|n| n.starts_with("ppt/ink/"))
                .unwrap_or(false)
        })
        .count()
}

/// Steps the window until the file holds `n` ink parts.
fn until_file(h: &mut Harness<'static, Framed>, file: &Path, n: usize) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while file_inks(file) != n {
        assert!(
            std::time::Instant::now() < end,
            "the file never held {n} ink parts"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
        let ctx = h.ctx.clone();
        h.state_mut().viewer.logic(&ctx);
        h.step();
    }
}

fn press(h: &mut Harness<'static, Framed>, at: Pos2, button_: PointerButton) {
    h.event(Event::PointerMoved(at));
    h.run();
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: at,
            button: button_,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.step();
    }
    h.run();
}

fn on(slide: Rect, x: f32, y: f32) -> Pos2 {
    slide.min + vec2(x * slide.width(), y * slide.height())
}

/// A pen stroke across the normal view's slide, then until the session answered.
fn stroke(h: &mut Harness<'static, Framed>, slide: Rect, y: f32, parts: &[usize]) {
    drag(h, &line(slide, 0.2, 0.6, y));
    until(h, |v| traces(v) == parts);
    support::settle(h, |s| &s.viewer);
}

/// The show of a deck whose first slide holds a saved stroke at 0.3 of its height and, drawn in
/// the show, a stroke at 0.6.
fn saved_and_shown(name: &str) -> (Harness<'static, Framed>, PathBuf) {
    let (mut h, file) = window(name);
    to_show(&mut h);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    pen_line(&mut h, 0.2, 0.6, 0.3);
    keep(&mut h);
    until(&mut h, |v| traces(v) == [1]);
    to_show(&mut h);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    pen_line(&mut h, 0.2, 0.6, 0.6);
    (h, file)
}

/// The eraser takes the stroke it touches, and the part eraser the part it covers, of the ink
/// drawn in the show and of the ink saved in the presentation alike.
#[test]
fn the_eraser_and_the_part_eraser_take_the_show_s_ink_and_the_saved_ink_together() {
    let (mut h, _) = saved_and_shown("rules-e-erase-whole");
    let slide = show_slide();
    assert!(red(&mut h, slide) > 500, "both strokes are drawn");
    // The slide's own red lies between the two strokes: the band of the show's stroke is bare.
    let shown = Rect::from_min_max(on_show(0.0, 0.55), on_show(1.0, 0.65));
    assert!(red(&mut h, shown) > 100);
    run(&mut h, Command::Product(ViewerCommand::Eraser));
    down(&mut h, 0.4, 0.8);
    until(&mut h, |v| traces(v).is_empty());
    h.run();
    assert_eq!(
        red(&mut h, shown),
        0,
        "the show's stroke went with the saved one"
    );

    let (mut h, _) = saved_and_shown("rules-e-erase-part");
    let slide = show_slide();
    let band = Rect::from_min_max(on_show(0.397, 0.55), on_show(0.403, 0.65));
    let rest = Rect::from_min_max(on_show(0.2, 0.55), on_show(0.35, 0.65));
    assert!(red(&mut h, band) > 10, "the show's stroke crosses the band");
    run(&mut h, Command::Product(ViewerCommand::PartEraser));
    down(&mut h, 0.4, 0.8);
    until(&mut h, |v| traces(v) == [2]);
    h.run();
    assert_eq!(
        red(&mut h, band),
        0,
        "the part under the eraser went from the show's stroke"
    );
    assert!(
        red(&mut h, rest) > 100,
        "what the eraser did not cover is left"
    );
    let _ = slide;
}

/// A slide magnified about a point stays magnified until Esc, a right press, 「슬라이드 확대」
/// again or another slide releases it; a drag moves it with the pointer and an arrow by a tenth
/// of the screen's width.
#[test]
fn the_zoomed_slide_follows_a_drag_and_the_arrows_and_four_things_release_it() {
    let (mut h, _) = window("rules-e-zoom");
    to_show(&mut h);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    pen_line(&mut h, 0.3, 0.5, 0.1);
    run(&mut h, Command::Product(ViewerCommand::PenOff));
    // The band over the slide's top, which holds none of the slide's own red.
    let full = show_slide();
    let slide = Rect::from_min_max(full.min, pos2(full.max.x, full.min.y + 0.2 * full.height()));
    let plain = red_box(&mut h, slide).expect("the stroke is drawn");
    let zoom = |h: &mut Harness<'static, Framed>| {
        if !h
            .state()
            .viewer
            .checked(Command::Product(ViewerCommand::SlideZoom))
        {
            run(h, Command::Product(ViewerCommand::SlideZoom));
        }
        press(h, on_show(0.4, 0.1), PointerButton::Primary);
        red_box(h, slide).expect("the zoomed stroke is drawn")
    };
    let zoomed = zoom(&mut h);
    assert!(
        zoomed.width() > 1.8 * plain.width(),
        "magnified twice: {zoomed:?} against {plain:?}"
    );
    // A drag moves the slide with the pointer.
    let from = on_show(0.5, 0.5);
    drag(
        &mut h,
        &[from, from + vec2(-30.0, 0.0), from + vec2(-80.0, 0.0)],
    );
    let dragged = red_box(&mut h, slide).unwrap();
    assert!(
        dragged.left() < zoomed.left() - 40.0,
        "a drag to the left moved it left: {dragged:?} from {zoomed:?}"
    );
    // An arrow moves the view a tenth of the window's width toward it.
    h.key_press(Key::ArrowRight);
    h.run();
    let stepped = red_box(&mut h, slide).unwrap();
    let step = dragged.left() - stepped.left();
    assert!(
        (step - WINDOW.0 * 0.1).abs() < WINDOW.0 * 0.02,
        "one arrow moved the slide {step}, a tenth of the width is {}",
        WINDOW.0 * 0.1
    );
    // Esc releases it.
    h.key_press(Key::Escape);
    h.run();
    let released = red_box(&mut h, slide).unwrap();
    assert!(
        (released.width() - plain.width()).abs() < 3.0,
        "Esc: {released:?}"
    );
    // A right press.
    zoom(&mut h);
    press(&mut h, on_show(0.5, 0.5), PointerButton::Secondary);
    let released = red_box(&mut h, slide).unwrap();
    assert!(
        (released.width() - plain.width()).abs() < 3.0,
        "right press: {released:?}"
    );
    // 「슬라이드 확대」 again.
    zoom(&mut h);
    run(&mut h, Command::Product(ViewerCommand::SlideZoom));
    let released = red_box(&mut h, slide).unwrap();
    assert!(
        (released.width() - plain.width()).abs() < 3.0,
        "the command: {released:?}"
    );
    // Another slide.
    zoom(&mut h);
    run(&mut h, Command::Product(ViewerCommand::Next));
    run(&mut h, Command::Product(ViewerCommand::Previous));
    assert_eq!(h.state().viewer.showing(), Some(0));
    let released = red_box(&mut h, slide).unwrap();
    assert!(
        (released.width() - plain.width()).abs() < 3.0,
        "another slide: {released:?}"
    );
}

/// A press, Esc or a move key ends the replay with the ink whole, and none of them steps the
/// show.
#[test]
fn escape_and_the_move_keys_end_the_replay_with_all_the_ink_and_step_nothing() {
    for (n, key) in [Key::Escape, Key::ArrowRight, Key::Space, Key::PageDown]
        .into_iter()
        .enumerate()
    {
        let (mut h, _) = window(&format!("rules-e-replay-{n}"));
        to_show(&mut h);
        run(&mut h, Command::Product(ViewerCommand::Pen));
        pen_line(&mut h, 0.2, 0.5, 0.3);
        pen_line(&mut h, 0.2, 0.5, 0.6);
        keep(&mut h);
        until(&mut h, |v| traces(v) == [2]);
        to_show(&mut h);
        let slide = show_slide();
        let whole = red(&mut h, slide);
        assert!(whole > 500);
        let ctx = h.ctx.clone();
        assert!(
            h.state_mut()
                .viewer
                .run(&ctx, Command::Product(ViewerCommand::InkReplay))
        );
        h.step();
        let start = red(&mut h, slide);
        assert!(
            start < whole / 10,
            "{key:?}: the replay begins bare: {start} of {whole}"
        );
        h.key_press(key);
        h.run();
        let ended = red(&mut h, slide);
        assert!(
            ended >= whole / 2 && ended <= whole * 2,
            "{key:?} ended the replay with the ink whole: {ended} of {whole}"
        );
        assert_eq!(
            h.state().viewer.showing(),
            Some(0),
            "{key:?} stepped the show"
        );
        let position = format!("{:?}", h.state().viewer.show_position());
        assert!(
            position.contains("Step { slide: 0, step: 0"),
            "{key:?}: {position}"
        );
    }
}

/// One edit rewrites the content part that holds the stroke and takes the part out with its
/// last stroke, at once; the ink a show draws is kept when the show ends, and the saved ink a
/// show erases at once.
#[test]
fn an_edit_is_saved_at_once_and_the_show_s_new_ink_when_the_show_ends() {
    let (mut h, file, slide) = drawing("rules-e-save");
    stroke(&mut h, slide, 0.3, &[1]);
    until_file(&mut h, &file, 1);
    run(&mut h, Command::Product(ViewerCommand::PenOff));
    press(&mut h, on(slide, 0.4, 0.302), PointerButton::Primary);
    run(&mut h, Command::Product(ViewerCommand::DeleteInk));
    until(&mut h, |v| traces(v).is_empty());
    until_file(&mut h, &file, 0);

    // A show erases saved ink at once, and keeps its own new ink until it ends.
    let (mut h, file) = saved_and_shown("rules-e-save-show");
    assert_eq!(file_inks(&file), 1);
    let before = std::fs::read(&file).unwrap();
    h.run();
    assert_eq!(
        std::fs::read(&file).unwrap(),
        before,
        "the show's new ink waits"
    );
    run(&mut h, Command::Product(ViewerCommand::Eraser));
    down(&mut h, 0.4, 0.45);
    until(&mut h, |v| traces(v).is_empty());
    until_file(&mut h, &file, 0);
    assert_eq!(
        h.state().viewer.view(),
        View::Show,
        "the show is still running"
    );
    keep(&mut h);
    until(&mut h, |v| traces(v) == [1]);
    until_file(&mut h, &file, 1);
}

/// The slide's shape tree of the deck.
fn tree_ends_with_ink(v: &Viewer) -> bool {
    let tree = v.presentation().and_then(|d| {
        d.slides[0]
            .slide
            .c_sld
            .as_deref()
            .and_then(|c| c.sp_tree.as_deref())
    });
    tree.is_some_and(|t| {
        t.choice.len() > 1
            && matches!(
                t.choice.last(),
                Some(p::GroupShapeChoiceChoice::ContentPart(_))
            )
    })
}

/// A new stroke is stacked on top of the slide: its part ends the shape tree. It joins the last
/// part of its kind this window made and never one saved before the window was opened.
#[test]
fn a_new_stroke_goes_on_top_into_the_windows_own_part_of_its_kind() {
    let (mut h, file, slide) = drawing("rules-e-parts");
    stroke(&mut h, slide, 0.3, &[1]);
    assert!(
        tree_ends_with_ink(&h.state().viewer),
        "the part is the tree's last shape"
    );
    stroke(&mut h, slide, 0.4, &[2]);
    run(&mut h, Command::Product(ViewerCommand::Highlighter));
    stroke(&mut h, slide, 0.6, &[2, 1]);
    assert!(tree_ends_with_ink(&h.state().viewer));
    run(&mut h, Command::Product(ViewerCommand::Pen));
    stroke(&mut h, slide, 0.7, &[3, 1]);
    until_file(&mut h, &file, 2);

    // A window opened later does not add to what was saved before it.
    let dir = file.parent().unwrap().to_path_buf();
    let mut v = support::viewer_in(&dir.join("later"));
    v.draw_title_bar(typecore_look::tokens::window::WINDOW_BUTTONS_WIDTH);
    v.open_path(&file);
    support::opened(&mut v);
    let mut later = framed(v, Language::Korean, WINDOW);
    support::settle(&mut later, |s| &s.viewer);
    assert_eq!(
        traces(&later.state().viewer),
        [3, 1],
        "the saved parts are read"
    );
    let slide = support::draw::slide_rect(&later);
    run(&mut later, Command::Product(ViewerCommand::Draw));
    stroke(&mut later, slide, 0.8, &[3, 1, 1]);
}

/// One drag of the eraser or of the part eraser is one edit.
#[test]
fn a_drag_of_an_eraser_is_one_edit() {
    let (mut h, _, slide) = drawing("rules-e-eraser-one-edit");
    stroke(&mut h, slide, 0.3, &[1]);
    stroke(&mut h, slide, 0.65, &[2]);
    run(&mut h, Command::Product(ViewerCommand::Eraser));
    let across: Vec<Pos2> = (0..=100)
        .map(|i| on(slide, 0.4, 0.2 + 0.6 * i as f32 / 100.0))
        .collect();
    slow_drag(&mut h, &across);
    until(&mut h, |v| traces(v).is_empty());
    run(&mut h, Command::Product(ViewerCommand::UndoInk));
    until(&mut h, |v| traces(v) == [2]);

    // The part eraser over one stroke in two places, in one drag.
    let (mut h, _, slide) = drawing("rules-e-part-eraser-one-edit");
    stroke(&mut h, slide, 0.3, &[1]);
    run(&mut h, Command::Product(ViewerCommand::PartEraser));
    let mut path: Vec<Pos2> = (0..=20)
        .map(|i| on(slide, 0.3, 0.2 + 0.2 * i as f32 / 20.0))
        .collect();
    path.extend((0..=20).map(|i| on(slide, 0.5, 0.4 - 0.2 * i as f32 / 20.0)));
    slow_drag(&mut h, &path);
    until(&mut h, |v| traces(v) == [3]);
    run(&mut h, Command::Product(ViewerCommand::UndoInk));
    until(&mut h, |v| traces(v) == [1]);

    // One drag of the part eraser over a pen part and a highlighter part is one edit as well.
    let (mut h, _, slide) = drawing("rules-e-part-eraser-two-parts");
    stroke(&mut h, slide, 0.3, &[1]);
    run(&mut h, Command::Product(ViewerCommand::Highlighter));
    stroke(&mut h, slide, 0.65, &[1, 1]);
    run(&mut h, Command::Product(ViewerCommand::PartEraser));
    let across: Vec<Pos2> = (0..=100)
        .map(|i| on(slide, 0.4, 0.2 + 0.6 * i as f32 / 100.0))
        .collect();
    slow_drag(&mut h, &across);
    until(&mut h, |v| traces(v) == [2, 2]);
    run(&mut h, Command::Product(ViewerCommand::UndoInk));
    until(&mut h, |v| traces(v) == [1, 1]);
}

fn touch_event(phase: TouchPhase, id: u64, pos: Pos2) -> Event {
    Event::Touch {
        device_id: TouchDeviceId(0),
        id: TouchId(id),
        phase,
        pos,
        force: None,
    }
}

/// The inputs a stroke is drawn with: a second finger drops the stroke a finger was drawing
/// and ⌘ with a scroll zooms.
#[test]
fn a_second_finger_drops_the_stroke_and_command_scroll_zooms() {
    let (mut h, _, slide) = drawing("rules-e-inputs");
    // The band over the slide's top holds none of the slide's own red.
    let band = Rect::from_min_max(on(slide, 0.1, 0.05), on(slide, 0.7, 0.15));
    let points = line(slide, 0.2, 0.6, 0.1);
    h.event(Event::PointerMoved(points[0]));
    h.event(touch_event(TouchPhase::Start, 1, points[0]));
    h.event(button(points[0], true));
    h.step();
    for p in &points[1..4] {
        h.event(Event::PointerMoved(*p));
        h.event(touch_event(TouchPhase::Move, 1, *p));
        h.step();
    }
    h.event(touch_event(TouchPhase::Start, 2, on(slide, 0.7, 0.7)));
    h.step();
    for p in &points[4..] {
        h.event(Event::PointerMoved(*p));
        h.event(touch_event(TouchPhase::Move, 1, *p));
        h.step();
    }
    h.event(touch_event(TouchPhase::End, 2, on(slide, 0.7, 0.7)));
    h.event(touch_event(TouchPhase::End, 1, points[6]));
    h.event(button(points[6], false));
    h.event(Event::PointerGone);
    h.run();
    h.run();
    assert!(
        traces(&h.state().viewer).is_empty(),
        "the stroke was dropped, not saved"
    );
    assert_eq!(red(&mut h, band), 0, "and none is left on the slide");

    // ⌘ and a scroll zoom; a scroll alone does not.
    let zoom = |h: &mut Harness<'static, Framed>| h.state().viewer.settings().last_zoom;
    let start = zoom(&mut h);
    h.event(Event::PointerMoved(slide.center()));
    h.run();
    h.event(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        phase: TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        delta: vec2(0.0, 10.0),
        modifiers: Modifiers::NONE,
    });
    h.run();
    assert!(zoom(&mut h) == start, "a scroll alone does not zoom");
    h.event(Event::ModifiersChanged(Modifiers::COMMAND));
    h.event(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        phase: TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        delta: vec2(0.0, 100.0),
        modifiers: Modifiers::COMMAND,
    });
    h.run();
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.run();
    assert!(zoom(&mut h) != start, "⌘ with a scroll zooms");
    assert!(traces(&h.state().viewer).is_empty());
}

/// Space held keeps a drag from drawing; the same drag without it draws.
#[test]
fn space_held_keeps_a_drag_from_drawing() {
    let (mut h, _, slide) = drawing("rules-e-space");
    let key = |pressed| Event::Key {
        key: Key::Space,
        physical_key: Some(Key::Space),
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    h.event(key(true));
    h.run();
    drag(&mut h, &line(slide, 0.2, 0.6, 0.5));
    // Long enough for the session to answer a stroke that was drawn.
    for _ in 0..20 {
        let ctx = h.ctx.clone();
        h.state_mut().viewer.logic(&ctx);
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    assert!(
        traces(&h.state().viewer).is_empty(),
        "Space held keeps a drag from drawing"
    );
    h.event(key(false));
    h.run();
    drag(&mut h, &line(slide, 0.2, 0.6, 0.5));
    until(&mut h, |v| traces(v) == [1]);
}

/// A stroke drawn in the normal view and one drawn in the show and kept are the same stroke
/// model: the same brush for each tool.
#[test]
fn the_normal_view_and_the_show_keep_a_stroke_with_the_same_brush() {
    let (mut h, _, slide) = drawing("rules-e-same-brush");
    stroke(&mut h, slide, 0.3, &[1]);
    run(&mut h, Command::Product(ViewerCommand::Highlighter));
    stroke(&mut h, slide, 0.6, &[1, 1]);
    run(&mut h, Command::Product(ViewerCommand::PenOff));
    to_show(&mut h);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    pen_line(&mut h, 0.2, 0.6, 0.4);
    run(&mut h, Command::Product(ViewerCommand::Highlighter));
    pen_line(&mut h, 0.2, 0.6, 0.7);
    keep(&mut h);
    until(&mut h, |v| traces(v).len() == 4);
    let deck = h.state().viewer.presentation().unwrap();
    let parts = slideglance_render::slide_inks(deck, 0);
    let brush = |part: usize| parts[part].traces[0].brush.clone();
    // The normal view's pen part and highlighter part, then the show's highlighter and pen.
    assert_eq!(brush(0), brush(3), "the pen's brush");
    assert_eq!(brush(1), brush(2), "the highlighter's brush");
}
