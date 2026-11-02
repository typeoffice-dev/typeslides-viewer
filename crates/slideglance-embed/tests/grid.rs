//! The grid layout of a slide area: previews of every slide, only the rows on screen drawn,
//! pressed or keyed to a pick, and an edit drawing again only the slide it changed.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::{
    Event, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, TouchDeviceId, TouchId, TouchPhase,
    vec2,
};
use egui_kittest::Harness;
use slideglance_embed::{Host, Layout, SlideView, ViewEvent};
use slideglance_font::{AppFonts, DirectorySource};
use slideglance_playback::Position;
use slideglance_session::{Session, SourcePatch};

const SLIDES: usize = 120;

struct App {
    host: Host,
    view: SlideView,
    events: Vec<ViewEvent>,
}

fn app_fonts() -> Arc<AppFonts> {
    let dir = std::env::var_os("SLIDEGLANCE_FONTS")
        .map(PathBuf::from)
        .expect("SLIDEGLANCE_FONTS names the app font set");
    Arc::new(AppFonts::new(DirectorySource::new(dir)).expect("the font lock reads"))
}

fn copy_folder(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        match entry.file_type().unwrap().is_dir() {
            true => copy_folder(&entry.path(), &target),
            false => {
                fs::copy(entry.path(), target).unwrap();
            }
        }
    }
}

/// A deck of `SLIDES` slides, each with its own number in a text box, as a TSX folder: the
/// canvas crate's test deck's theme, master and fonts around slides written here.
fn deck(name: &str) -> PathBuf {
    let canvas = Path::new(env!("CARGO_MANIFEST_DIR")).join("../slideglance-canvas/tests/deck");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("slides")).unwrap();
    for shared in ["theme.ts", "masters", "fonts"] {
        let from = canvas.join(shared);
        match from.is_dir() {
            true => copy_folder(&from, &dir.join(shared)),
            false => {
                fs::copy(&from, dir.join(shared)).unwrap();
            }
        }
    }
    let mut imports = String::new();
    let mut uses = String::new();
    for n in 0..SLIDES {
        imports.push_str(&format!("import S{n} from \"./slides/s{n}\";\n"));
        uses.push_str(&format!("    <S{n} />\n"));
        fs::write(
            dir.join(format!("slides/s{n}.tsx")),
            format!(
                "import {{ P, Slide, TextBox }} from \"@slideglance/components\";\n\n\
                 export default function S{n}() {{\n  return (\n    \
                 <Slide layout=\"title-content\" key=\"s{n}\">\n      \
                 <TextBox key=\"t\" frame={{{{ x: \"2cm\", y: \"5cm\", width: \"20cm\", height: \"6cm\" }}}}>\n        \
                 <P>Slide number {n}</P>\n      </TextBox>\n    </Slide>\n  );\n}}\n"
            ),
        )
        .unwrap();
    }
    fs::write(
        dir.join("deck.tsx"),
        format!(
            "import {{ Presentation }} from \"@slideglance/components\";\n\
             import {{ CorporateMaster }} from \"./masters/corporate\";\n{imports}\n\
             export default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    \
             <CorporateMaster />\n{uses}  </Presentation>\n);\n"
        ),
    )
    .unwrap();
    dir
}

/// A harness whose one view is in the grid layout, `size` large.
fn grid(name: &str, size: egui::Vec2) -> Harness<'static, App> {
    let files = slideglance_doc::read_folder(&deck(name)).unwrap();
    let mut host = Host::new(Some(app_fonts()));
    let slides = host.open(Session::from_files(
        files,
        slideglance_doc::ENTRY,
        host.app_fonts().cloned(),
    ));
    assert_eq!(slides, SLIDES);
    let mut view = host.view();
    view.set_layout(Layout::Grid);
    let state = App {
        host,
        view,
        events: Vec::new(),
    };
    let mut h = Harness::builder()
        .with_size(size)
        .with_max_steps(400)
        .build_ui_state(
            |ui, s: &mut App| {
                let events = s.view.ui(ui, &mut s.host);
                s.events.extend(events);
            },
            state,
        );
    h.input_mut().focused = true;
    h
}

fn work(h: &Harness<'static, App>) -> (u64, u64) {
    let w = h.state().view.canvas.cache().work();
    (w.drawn, w.rastered)
}

fn centre_of(h: &Harness<'static, App>, index: usize) -> Pos2 {
    h.state()
        .view
        .grid
        .cells()
        .iter()
        .find(|c| c.index == index)
        .unwrap_or_else(|| panic!("the preview of slide {index} is not on the screen"))
        .rect
        .center()
}

fn press_at(h: &mut Harness<'static, App>, at: Pos2) {
    for event in [
        Event::PointerMoved(at),
        Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        },
        Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        },
    ] {
        h.event(event);
        h.step();
    }
}

#[test]
fn the_grid_asks_for_the_rows_on_screen_and_a_screenful_past_them() {
    let mut h = grid("grid-visible", vec2(800.0, 500.0));
    h.run();
    let visible = h.state().view.grid.cells().len();
    let (drawn, rastered) = work(&h);
    assert!(
        visible > 0 && visible < SLIDES,
        "{visible} previews on screen"
    );
    assert!(
        rastered >= visible as u64,
        "every visible preview was pictured: {rastered} of {visible}"
    );
    // A screenful past each end at most: the first rows have only the one past the bottom.
    assert!(
        rastered <= 2 * visible as u64 + 8,
        "{rastered} pictures for {visible} previews on screen"
    );
    assert_eq!(drawn, rastered);
    assert!((rastered as usize) < SLIDES);
}

#[test]
fn scrolling_draws_only_the_rows_it_reaches() {
    let mut h = grid("grid-scroll", vec2(800.0, 500.0));
    h.run();
    let (_, before) = work(&h);
    h.event(Event::PointerMoved(Pos2::new(400.0, 250.0)));
    h.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, -600.0),
        modifiers: Modifiers::NONE,
        phase: TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    });
    h.run();
    let (_, after) = work(&h);
    let cells = h.state().view.grid.cells();
    assert!(
        cells.first().is_some_and(|c| c.index > 0),
        "the grid scrolled"
    );
    assert!(after > before, "the rows reached were drawn");
    assert!(
        (after as usize) < SLIDES / 2,
        "{after} of {SLIDES} slides drawn after one scroll"
    );
}

#[test]
fn a_press_picks_the_slide_and_returns_to_the_slide_layout() {
    let mut h = grid("grid-pick", vec2(800.0, 500.0));
    h.run();
    let at = centre_of(&h, 3);
    press_at(&mut h, at);
    h.run();
    let s = h.state();
    assert!(s.events.contains(&ViewEvent::Picked(3)), "{:?}", s.events);
    assert!(s.events.contains(&ViewEvent::Layout(Layout::Slide)));
    assert_eq!(s.view.layout(), Layout::Slide);
    assert_eq!(s.view.slide(), 3);
}

#[test]
fn a_show_stands_still_under_the_grid_and_goes_on_from_the_slide_picked() {
    let mut h = grid("grid-show", vec2(800.0, 500.0));
    {
        let s = h.state_mut();
        let (host, view) = (&s.host, &mut s.view);
        view.start_show(host);
        assert_eq!(view.layout(), Layout::Slide);
        view.set_layout(Layout::Grid);
    }
    h.run();
    assert!(
        h.state().view.show_position().is_some(),
        "opening the grid does not end the show"
    );
    let at = centre_of(&h, 4);
    press_at(&mut h, at);
    h.run();
    let s = h.state();
    assert!(s.events.contains(&ViewEvent::Picked(4)), "{:?}", s.events);
    assert_eq!(s.view.layout(), Layout::Slide);
    assert!(
        matches!(
            s.view.show_position(),
            Some(Position::Step { slide: 4, .. } | Position::Transition { slide: 4, .. })
        ),
        "{:?}",
        s.view.show_position()
    );
    assert_eq!(s.view.slide(), 4);
}

#[test]
fn a_pick_stays_in_the_grid_when_asked_to() {
    let mut h = grid("grid-stay", vec2(800.0, 500.0));
    let mut options = h.state().view.grid.options();
    options.pick_returns_to_slide = false;
    h.state_mut().view.grid.set_options(options);
    h.run();
    let at = centre_of(&h, 4);
    press_at(&mut h, at);
    h.run();
    let s = h.state();
    assert!(s.events.contains(&ViewEvent::Picked(4)));
    assert!(
        !s.events
            .iter()
            .any(|e| matches!(e, ViewEvent::Layout(Layout::Slide)))
    );
    assert_eq!(s.view.layout(), Layout::Grid);
    assert_eq!(s.view.slide(), 4);
}

#[test]
fn keys_move_the_mark_and_return_picks_it() {
    let mut h = grid("grid-keys", vec2(800.0, 500.0));
    h.run();
    let columns = h.state().view.grid.columns();
    assert!(columns > 1);
    h.key_press(Key::ArrowRight);
    h.run();
    assert_eq!(h.state().view.slide(), 1);
    h.key_press(Key::ArrowDown);
    h.run();
    assert_eq!(h.state().view.slide(), 1 + columns);
    h.key_press(Key::End);
    h.run();
    assert_eq!(h.state().view.slide(), SLIDES - 1);
    let first = h.state().view.grid.cells().first().map(|c| c.index);
    assert!(
        first.is_some_and(|i| i > 0),
        "the grid followed the mark to the end"
    );
    h.key_press(Key::Home);
    h.run();
    assert_eq!(h.state().view.slide(), 0);
    h.key_press(Key::ArrowRight);
    h.key_press(Key::Enter);
    h.run();
    let s = h.state();
    assert!(s.events.contains(&ViewEvent::Marked(1)));
    assert!(s.events.contains(&ViewEvent::Picked(1)), "{:?}", s.events);
    assert_eq!(s.view.layout(), Layout::Slide);
}

/// A finger at `at`: the touch event and the pointer events a window system gives with it.
fn finger(h: &mut Harness<'static, App>, phase: TouchPhase, at: Pos2) {
    h.event(Event::Touch {
        device_id: TouchDeviceId(0),
        id: TouchId(0),
        phase,
        pos: at,
        force: None,
    });
    match phase {
        TouchPhase::Start => {
            h.event(Event::PointerMoved(at));
            h.event(Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            });
        }
        TouchPhase::Move => h.event(Event::PointerMoved(at)),
        TouchPhase::End | TouchPhase::Cancel => {
            h.event(Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            });
            h.event(Event::PointerGone);
        }
    }
    h.step();
}

#[test]
fn a_finger_drag_scrolls_the_grid_and_picks_nothing() {
    let mut h = grid("grid-drag", vec2(800.0, 500.0));
    h.run();
    let start = centre_of(&h, 2);
    let first = h.state().view.grid.cells()[0].index;
    finger(&mut h, TouchPhase::Start, start);
    for dy in [-40.0, -120.0, -240.0, -360.0] {
        finger(&mut h, TouchPhase::Move, start + vec2(0.0, dy));
    }
    finger(&mut h, TouchPhase::End, start + vec2(0.0, -360.0));
    h.run();
    let s = h.state();
    assert!(
        !s.events.iter().any(|e| matches!(e, ViewEvent::Picked(_))),
        "a drag is not a press: {:?}",
        s.events
    );
    assert_eq!(s.view.layout(), Layout::Grid);
    let now = s.view.grid.cells()[0].index;
    assert!(
        now > first,
        "the grid scrolled: first preview {first} then {now}"
    );
}

#[test]
fn a_tap_picks_the_slide() {
    let mut h = grid("grid-tap", vec2(800.0, 500.0));
    h.run();
    let at = centre_of(&h, 1);
    finger(&mut h, TouchPhase::Start, at);
    finger(&mut h, TouchPhase::End, at);
    h.run();
    assert!(
        h.state().events.contains(&ViewEvent::Picked(1)),
        "{:?}",
        h.state().events
    );
}

#[test]
fn an_edit_draws_again_only_the_preview_of_the_slide_it_changed() {
    let mut h = grid("grid-edit", vec2(800.0, 500.0));
    h.run();
    let visible: Vec<usize> = h
        .state()
        .view
        .grid
        .cells()
        .iter()
        .map(|c| c.index)
        .collect();
    let (_, before) = work(&h);
    let file = "slides/s2.tsx";
    let old = fs::read_to_string(deck_path("grid-edit").join(file)).unwrap();
    let new = old.replacen("Slide number 2", "Slide edited 2", 1);
    assert!(visible.contains(&2));
    let patch = SourcePatch::between(file, &old, &new).unwrap();
    h.state_mut().host.edit(&[patch]).unwrap();
    h.run();
    let (_, after) = work(&h);
    assert_eq!(after, before + 1, "one preview was pictured again");
    // A slide past the rows on screen is not drawn by an edit.
    let far = "slides/s100.tsx";
    let old = fs::read_to_string(deck_path("grid-edit").join(far)).unwrap();
    let new = old.replacen("Slide number 100", "Slide edited 100", 1);
    let patch = SourcePatch::between(far, &old, &new).unwrap();
    h.state_mut().host.edit(&[patch]).unwrap();
    h.run();
    assert_eq!(work(&h).1, after, "a slide off the screen drew nothing");
}

fn deck_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(name)
}

#[test]
fn a_preview_is_the_slide_pictured_at_the_previews_size() {
    // A canvas 240 wide holds one preview of 200 with 20 either side, and the first row stands
    // 40 down: the preview lands on whole pixels. The same slide in the slide layout in a
    // canvas of the preview's size is the same raster.
    let size = vec2(240.0, 300.0);
    let mut grid_h = grid("grid-pixels", size);
    grid_h.run();
    let grid_image = grid_h.render().unwrap();
    let cell = grid_h.state().view.grid.cells()[0].rect;
    // The slide is 33.867 by 19.05 cm, a hair under 16:9.
    assert_eq!(cell.width(), 200.0);
    assert!((cell.height() - 112.5).abs() < 0.01, "{cell:?}");
    assert_eq!(
        (cell.min.x.fract(), cell.min.y.fract()),
        (0.0, 0.0),
        "{cell:?}"
    );

    let files = slideglance_doc::read_folder(&deck_path("grid-pixels")).unwrap();
    let mut host = Host::new(Some(app_fonts()));
    host.open(Session::from_files(
        files,
        slideglance_doc::ENTRY,
        host.app_fonts().cloned(),
    ));
    let view = host.view();
    // The harness leaves a margin of 8 points round its ui: the slide fitted to 200 by 112.5
    // stands at (8, 8).
    let margin = 8.0;
    let mut slide_h = Harness::builder()
        .with_size(vec2(200.0 + 2.0 * margin, cell.height() + 2.0 * margin))
        .build_ui_state(
            |ui, s: &mut App| {
                let events = s.view.ui(ui, &mut s.host);
                s.events.extend(events);
            },
            App {
                host,
                view,
                events: Vec::new(),
            },
        );
    slide_h.run();
    let slide_image = slide_h.render().unwrap();

    // Inside the border and the rounding of the last row of pixels.
    let (mut worst, mut compared) = (0_u8, 0_u32);
    for y in 3..109_u32 {
        for x in 3..197_u32 {
            let g = grid_image.get_pixel(cell.min.x as u32 + x, cell.min.y as u32 + y);
            let s = slide_image.get_pixel(margin as u32 + x, margin as u32 + y);
            for c in 0..3 {
                worst = worst.max(g[c].abs_diff(s[c]));
            }
            compared += 1;
        }
    }
    assert!(compared > 20_000);
    assert!(
        worst <= 2,
        "the largest difference of a colour channel is {worst}"
    );
}
