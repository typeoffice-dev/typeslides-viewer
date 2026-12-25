//! Edit mode's drops in a laid-out slide, driven headless through egui_kittest over the layout
//! deck (`tests/layout`): a row, a grid whose items state their cells, a column holding a row,
//! and a shape placed free, and a second slide (a row where the first one stands, and a shape
//! locked against rotation). Each drag hands back the intent the layout answers (a place among
//! a container's children, a grid cell, out to a free place), draws its mark while it is held
//! and builds and draws nothing until it is released; the edit it stands for then rebuilds and
//! redraws one slide.

use std::cell::RefCell;
use std::path::Path;

use crate::common;

#[path = "layout_crossing/mod.rs"]
mod layout_crossing;
#[path = "layout_more/mod.rs"]
mod layout_more;
#[path = "layout_order/mod.rs"]
mod layout_order;
#[path = "layout_preview/mod.rs"]
mod layout_preview;
#[path = "layout_room/mod.rs"]
mod layout_room;
#[path = "layout_select/mod.rs"]
mod layout_select;
#[path = "layout_size/mod.rs"]
mod layout_size;
#[path = "layout_span/mod.rs"]
mod layout_span;
#[path = "layout_told/mod.rs"]
mod layout_told;
#[path = "layout_tracks/mod.rs"]
mod layout_tracks;

use common::app_fonts;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, vec2};
use egui_kittest::Harness;
use typecore_canvas::{Answers, CellsHeld};
use typecore_canvas::{DragWords, Dragging, EditState, Flip, Intent, Joining, LayoutPreview};
use typecore_canvas::{Leaving, Mode, NewSize, TrackPressed, TrackSaid};
use typecore_canvas::{Overlay, PageLayout, PageTransform, Place, RoomPressed, TipWords};
use typecore_draw::{NodeKey, Rect as PageRect};
use typecore_session::Session;
use typecore_session::SourcePatch;
use typeslides_canvas::{
    Canvas, CanvasState, DeckFonts, PlanKey, SlideCache, SlideDrawer, slide_layout,
};
use typeslides_doc::{DeckModel, ENTRY};
use typeslides_registry::kinds::SLIDE as SLIDE_UNIT;
use typeslides_render::RenderOptions;
use typeslides_session::SlidesSession;

/// A slide px a centimetre.
const CM: f64 = 96.0 / 2.54;

/// The deck's one slide source.
const SLIDE: &str = "slides/boxes.tsx";

struct State {
    index: usize,
    session: Session,
    fonts: DeckFonts,
    layout: PageLayout,
    /// The number of the build the canvas is told it draws, when named.
    drawn_build: Option<u64>,
    canvas: CanvasState,
    intents: Vec<Intent>,
    /// How many frames gave an item another place by an arrow key.
    stepped: usize,
    transform: Option<PageTransform>,
    overlay: Overlay,
    words: Words,
    /// What the canvas shows a command would do.
    preview: Option<LayoutPreview>,
    /// The marks of layouts short of room pressed.
    rooms: Vec<RoomPressed>,
    /// The heads of columns and rows whose offers were asked for.
    heads: Vec<TrackPressed>,
    /// The layouts one more item was asked for.
    more: Vec<NodeKey>,
}

/// The words of a drag's tip: the place a drop takes, or that it stays, and the length anything
/// else takes; what each asked, the sizes asked for, and what goes into a layout and out of one.
#[derive(Default)]
struct Words {
    asked: RefCell<Vec<(Vec<NodeKey>, String)>>,
    sizes: RefCell<Vec<NewSize>>,
    joins: RefCell<Vec<Joining>>,
    leaves: RefCell<Vec<Leaving>>,
}

impl DragWords for Words {
    fn tip(&self, dragging: Dragging<'_>) -> Option<TipWords> {
        let cm = |px: f64| format!("{:.2}", px / CM);
        let (keys, text) = match dragging {
            Dragging::Drop { keys, drop, joins } => {
                self.joins.borrow_mut().extend(joins.cloned());
                let text = match &drop.place {
                    _ if drop.stays => "stays".to_string(),
                    Place::Among { index, .. } => format!("place {}", index + 1),
                    Place::Cell { column, row, .. } => format!("cell {column} {row}"),
                };
                (keys.to_vec(), text)
            }
            Dragging::Over => (Vec::new(), "over".to_string()),
            Dragging::Size(size) => {
                self.sizes.borrow_mut().push(size.clone());
                let (width, height) = (size.frame.width, size.frame.height);
                let text = format!("size {} {}", cm(width), cm(height));
                (vec![size.key.clone()], text)
            }
            Dragging::Span(span) => {
                let text = format!("over {} {}", span.columns, span.rows);
                (vec![span.key.clone()], text)
            }
            Dragging::Gap(gap) => (vec![gap.layout.clone()], format!("gap {}", cm(gap.gap))),
            Dragging::Padding(new) => {
                let text = format!("padding {}", cm(new.padding));
                (vec![new.layout.clone()], text)
            }
            Dragging::Tracks(_) => return None,
        };
        self.asked.borrow_mut().push((keys, text.clone()));
        Some(TipWords {
            text,
            ..TipWords::default()
        })
    }

    fn leaving(&self, leaving: &Leaving) -> Option<TipWords> {
        self.leaves.borrow_mut().push(*leaving);
        Some(TipWords {
            text: format!("{} left", leaving.left),
            ..TipWords::default()
        })
    }

    fn one_more(&self, component: &str) -> String {
        format!("one more {component}")
    }

    fn track(&self, said: TrackSaid<'_>) -> String {
        match said {
            TrackSaid::Head { axis, track, size } => format!("{axis:?} {} · {size}", track + 1),
            TrackSaid::Border { axis, border } => format!("{axis:?} after {}", border + 1),
            TrackSaid::Add { axis, size } => format!("add {axis:?} {size}"),
        }
    }
}

fn session() -> Session {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/layout");
    let files = typeslides_doc::read_folder(&root).unwrap();
    let s = Session::from_files(files, ENTRY, Some(app_fonts()));
    assert!(s.problem().is_none(), "{:?}", s.problem());
    s
}

fn harness() -> Harness<'static, State> {
    harness_on(0, 0)
}

/// The canvas showing the slide at `index` with the layout of the slide at `laid`.
fn harness_on(index: usize, laid: usize) -> Harness<'static, State> {
    let session = session();
    let built = session.built().unwrap();
    let deck_model = DeckModel::of(built);
    let fonts = DeckFonts::new(&deck_model.deck, session.files(), session.fonts()).unwrap();
    let layout = slide_layout(built, laid).unwrap();
    let state = State {
        index,
        session,
        fonts,
        layout,
        drawn_build: None,
        canvas: CanvasState::default(),
        intents: Vec::new(),
        stepped: 0,
        transform: None,
        overlay: Overlay::default(),
        words: Words::default(),
        preview: None,
        rooms: Vec::new(),
        heads: Vec::new(),
        more: Vec::new(),
    };
    let mut h = Harness::builder()
        .with_size(vec2(1280.0, 720.0))
        .build_ui_state(
            |ui, s: &mut State| {
                let deck = &DeckModel::of(s.session.built().unwrap()).deck;
                let options = s.fonts.options();
                let mut canvas = Canvas::new(SlideDrawer::new(deck, &options), s.index)
                    .mode(Mode::Edit)
                    .layout(&s.layout)
                    .drag_words(&s.words);
                if let Some(build) = s.drawn_build {
                    canvas = canvas.build(build);
                }
                if let Some(preview) = &s.preview {
                    canvas = canvas.preview(preview);
                }
                let out = canvas.show(ui, &mut s.canvas);
                assert!(out.error.is_none(), "{:?}", out.error);
                s.intents.extend(out.intents);
                s.stepped += usize::from(out.stepped);
                s.rooms.extend(out.room);
                s.heads.extend(out.track);
                s.more.extend(out.more);
                s.transform = out.transform;
                s.overlay = out.overlay;
            },
            state,
        );
    h.run();
    h
}

/// The layout node written with the JSX key `key`.
fn plan(s: &State, key: &str) -> PlanKey {
    let built = s.session.built().unwrap();
    let deck_model = DeckModel::of(built);
    deck_model
        .layout
        .parts
        .iter()
        .flat_map(|p| p.laid.nodes.keys())
        .find(|p| p.key.as_deref() == Some(key))
        .cloned()
        .unwrap()
}

/// The drawn element written with the JSX key `key`; `free`, the one shape no layout places,
/// is the slide's element the layout holds no node for.
fn element(s: &State, key: &str) -> NodeKey {
    if key != "free" {
        return s.layout.element(&plan(s, key)).cloned().unwrap();
    }
    let built = s.session.built().unwrap();
    let mut free = built
        .sites
        .unit_run(0)
        .iter()
        .filter(|site| site.location.len() == 1)
        .map(|site| NodeKey::new(format!("boxes/{}", site.location[0]).as_str()).unwrap())
        .filter(|k| s.layout.plan(k).is_none());
    let found = free.next().unwrap();
    assert!(free.next().is_none());
    found
}

/// The screen point of the slide point `(x, y)` cm.
fn at(h: &Harness<'static, State>, x: f64, y: f64) -> Pos2 {
    h.state().transform.unwrap().to_screen(x * CM, y * CM)
}

/// [`drag_points`] from and to slide points given in cm.
fn drag(
    h: &mut Harness<'static, State>,
    from: (f64, f64),
    to: (f64, f64),
    modifiers: Modifiers,
) -> Overlay {
    let (from, to) = (at(h, from.0, from.1), at(h, to.0, to.1));
    drag_points(h, from, to, modifiers)
}

/// A press at `from`, the pointer carried to `to` in steps, the overlay and the work held
/// there read, and the release at `to` with `modifiers` held.
fn drag_points(
    h: &mut Harness<'static, State>,
    from: Pos2,
    to: Pos2,
    modifiers: Modifiers,
) -> Overlay {
    h.hover_at(from);
    h.run();
    h.drag_at(from);
    h.run();
    let cache = h.state().canvas.cache().work();
    let built = h.state().session.work();
    for step in 1..=4 {
        h.hover_at(from + (to - from) * (step as f32 / 4.0));
        h.run();
    }
    assert_eq!(
        h.state().canvas.cache().work(),
        cache,
        "a drag draws nothing"
    );
    assert_eq!(h.state().session.work(), built, "a drag builds nothing");
    let overlay = h.state().overlay.clone();
    h.event_modifiers(
        Event::PointerButton {
            pos: to,
            button: PointerButton::Primary,
            pressed: false,
            modifiers,
        },
        modifiers,
    );
    h.run();
    overlay
}

fn last(h: &Harness<'static, State>) -> Intent {
    h.state().intents.last().cloned().unwrap()
}

#[test]
fn a_row_item_dropped_between_two_siblings_takes_the_place_between_them() {
    let mut h = harness();
    // a, b, c are 4 cm wide from 1, 6 and 11 cm; between b and c is past b's centre at 8 cm.
    let overlay = drag(&mut h, (3.0, 2.5), (10.5, 2.5), Modifiers::NONE);
    let s = h.state();
    let row = s.layout.frame(&plan(s, "row")).unwrap();
    let t = s.transform.unwrap();
    assert_eq!(
        overlay.container,
        Some(t.rect_to_screen(row)),
        "the row is drawn"
    );
    let [p, q] = overlay.insertion.expect("an insertion line");
    // The line stands across the row at the middle of the gap between b and c.
    assert!(
        (p.x - q.x).abs() < 1e-3 && (p.x - at(&h, 10.5, 0.0).x).abs() < 0.5,
        "{p:?} {q:?}"
    );
    assert_eq!(overlay.ghosts.len(), 1, "a's picture follows the pointer");
    assert_eq!(
        last(&h),
        Intent::Place {
            keys: vec![element(s, "a")],
            to: Place::Among {
                container: plan(s, "row"),
                index: 1,
                before: Some(plan(s, "c")),
            },
        }
    );
}

#[test]
fn a_grid_item_dropped_on_a_cell_takes_it_and_trades_with_an_item_there() {
    let mut h = harness();
    // Columns of 5 cm from 1 cm, rows of 3 cm from 7 cm: g1 in (0, 0), g2 in (1, 1).
    let overlay = drag(&mut h, (3.5, 8.5), (13.5, 8.5), Modifiers::NONE);
    let s = h.state();
    let [area] = overlay.cells[..] else {
        panic!("one cell is marked: {:?}", overlay.cells);
    };
    assert_eq!(overlay.cells_held, None);
    let t = s.transform.unwrap();
    let covers = |area: Rect, column: f64, row: f64| {
        let (x, y) = (1.0 + column * 5.0, 7.0 + row * 3.0);
        let cell = PageRect::new(x * CM, y * CM, 5.0 * CM, 3.0 * CM);
        let want = t.rect_to_screen(cell);
        (area.min - want.min).length() < 0.5 && (area.max - want.max).length() < 0.5
    };
    assert!(covers(area, 2.0, 0.0), "{area:?}");
    let grid = plan(s, "grid");
    assert_eq!(
        last(&h),
        Intent::Place {
            keys: vec![element(s, "g1")],
            to: Place::Cell {
                container: grid.clone(),
                column: 2,
                row: 0,
                occupant: None
            },
        }
    );
    let overlay = drag(&mut h, (3.5, 8.5), (8.5, 11.5), Modifiers::NONE);
    let s = h.state();
    assert!(covers(overlay.cells[0], 1.0, 1.0), "{:?}", overlay.cells);
    let Some(CellsHeld::Trades(back)) = overlay.cells_held else {
        panic!("g2 stands there: {:?}", overlay.cells_held);
    };
    assert!(covers(back, 0.0, 0.0), "g2 gets the cell of g1: {back:?}");
    assert_eq!(
        last(&h),
        Intent::Place {
            keys: vec![element(s, "g1")],
            to: Place::Cell {
                container: grid,
                column: 1,
                row: 1,
                occupant: Some(plan(s, "g2"))
            },
        }
    );
}

#[test]
fn a_free_shape_dropped_on_a_row_goes_into_it_and_with_command_stays_free_over_it() {
    let mut h = harness();
    // The ellipse's centre is at (22, 13.5) cm; between a and b is (5.5, 2.5) cm.
    let into = drag(&mut h, (22.0, 13.5), (5.5, 2.5), Modifiers::NONE);
    assert!(into.insertion.is_some());
    let s = h.state();
    assert_eq!(
        last(&h),
        Intent::Place {
            keys: vec![element(s, "free")],
            to: Place::Among {
                container: plan(s, "row"),
                index: 1,
                before: Some(plan(s, "b"))
            },
        }
    );
    drag(&mut h, (22.0, 13.5), (5.5, 2.5), Modifiers::COMMAND);
    assert!(matches!(last(&h), Intent::Move { .. }), "{:?}", last(&h));
}

#[test]
fn a_row_item_dragged_well_outside_its_row_is_taken_out_to_a_free_place() {
    let mut h = harness();
    let from = at(&h, 13.0, 2.5);
    // 16.5 cm down is over no container, far past the row's frame.
    let to = at(&h, 13.0, 16.5);
    let overlay = drag_points(&mut h, from, to, Modifiers::NONE);
    assert_eq!(overlay.insertion, None, "no insertion line out of the row");
    let s = h.state();
    let scale = f64::from(s.transform.unwrap().scale);
    match last(&h) {
        Intent::Free { keys, dx, dy } => {
            assert_eq!(keys, vec![element(s, "c")]);
            assert!(dx.abs() < 1e-3, "{dx}");
            assert!((dy - f64::from(to.y - from.y) / scale).abs() < 1e-3, "{dy}");
        }
        other => panic!("{other:?}"),
    }
    // Just outside the row, within the reach, it goes back among the row's children.
    let row = s.layout.frame(&plan(s, "row")).unwrap();
    let near = s
        .transform
        .unwrap()
        .to_screen(row.right() - 1.0, row.bottom())
        + vec2(0.0, 8.0);
    let from = at(&h, 3.0, 2.5);
    drag_points(&mut h, from, near, Modifiers::NONE);
    let s = h.state();
    assert!(
        matches!(last(&h), Intent::Place { to: Place::Among { ref container, index: 2, before: None }, .. } if *container == plan(s, "row")),
        "{:?}",
        last(&h)
    );
}

#[test]
fn a_drop_inside_a_nested_row_goes_to_the_innermost_container() {
    let mut h = harness();
    // left and right are 5 cm wide from 20 and 25.5 cm, at 3.5 to 6.5 cm down.
    drag(&mut h, (22.5, 5.0), (30.0, 5.0), Modifiers::NONE);
    let s = h.state();
    assert_eq!(
        last(&h),
        Intent::Place {
            keys: vec![element(s, "left")],
            to: Place::Among {
                container: plan(s, "inner"),
                index: 1,
                before: None
            },
        }
    );
    // top, an item of the column, dropped in the inner row moves into it.
    drag(&mut h, (26.0, 2.0), (24.0, 5.0), Modifiers::NONE);
    let s = h.state();
    assert_eq!(
        last(&h),
        Intent::Place {
            keys: vec![element(s, "top")],
            to: Place::Among {
                container: plan(s, "inner"),
                index: 1,
                before: Some(plan(s, "right"))
            },
        }
    );
}

fn key(h: &mut Harness<'static, State>, key: Key) {
    h.key_press(key);
    h.run();
}

fn click(h: &mut Harness<'static, State>, (x, y): (f64, f64)) {
    let p = at(h, x, y);
    h.hover_at(p);
    h.run();
    h.drag_at(p);
    h.run();
    h.drop_at(p);
    h.run();
}

#[test]
fn an_arrow_along_the_flow_trades_a_row_item_with_its_neighbour_and_across_it_does_nothing() {
    let mut h = harness();
    click(&mut h, (8.0, 2.5));
    let n = h.state().intents.len();
    key(&mut h, Key::ArrowRight);
    let s = h.state();
    assert_eq!(
        last(&h),
        Intent::Place {
            keys: vec![element(s, "b")],
            to: Place::Among {
                container: plan(s, "row"),
                index: 2,
                before: None
            },
        }
    );
    key(&mut h, Key::ArrowLeft);
    let s = h.state();
    assert_eq!(
        last(&h),
        Intent::Place {
            keys: vec![element(s, "b")],
            to: Place::Among {
                container: plan(s, "row"),
                index: 0,
                before: Some(plan(s, "a"))
            },
        }
    );
    let n2 = h.state().intents.len();
    key(&mut h, Key::ArrowUp);
    assert_eq!(
        h.state().intents.len(),
        n2,
        "an arrow across the row does nothing"
    );
    assert_eq!(n2, n + 2);
    // The free shape is nudged.
    click(&mut h, (22.0, 13.5));
    key(&mut h, Key::ArrowRight);
    // One screen point at the scale the slide is drawn at.
    let scale = f64::from(h.state().transform.unwrap().scale);
    assert!(
        matches!(last(&h), Intent::Move { dx, .. } if (dx * scale - 1.0).abs() < 1e-9),
        "{:?}",
        last(&h)
    );
}

#[test]
fn flip_mirrors_the_selection_unless_every_element_is_locked_against_rotation() {
    let h = harness_on(1, 1);
    let s = h.state();
    let deck = &DeckModel::of(s.session.built().unwrap()).deck;
    let options = RenderOptions {
        edit_geometry: true,
        ..s.fonts.options()
    };
    let drawn = SlideCache::default().drawn(deck, 1, &options).unwrap();
    // The second slide writes p and q in the row, then the shape locked against rotation, then
    // the plain one.
    let (turnless, plain) = (
        NodeKey::new("second/2").unwrap(),
        NodeKey::new("second/3").unwrap(),
    );
    assert!(drawn.element(&turnless).unwrap().locks.no_rot);
    assert!(!drawn.element(&plain).unwrap().locks.no_rot);
    let mut edit = EditState::default();
    assert_eq!(
        edit.flip(&*drawn, Flip::Horizontal),
        None,
        "nothing selected"
    );
    edit.selected = vec![turnless.clone(), plain.clone()];
    assert_eq!(
        edit.flip(&*drawn, Flip::Vertical),
        Some(Intent::Flip {
            keys: vec![turnless.clone(), plain],
            flip: Flip::Vertical
        }),
        "with a shape free to turn selected, PowerPoint flips the locked one too"
    );
    edit.selected = vec![turnless];
    assert_eq!(
        edit.flip(&*drawn, Flip::Horizontal),
        None,
        "PowerPoint offers no flip"
    );
}

#[test]
fn a_layout_of_another_slide_is_not_read_and_a_drag_is_a_free_move() {
    // The second slide's row stands where the first slide's row does: read with the first
    // slide's layout, the drag would land among that row's children.
    let mut h = harness_on(1, 0);
    drag(&mut h, (3.0, 2.5), (10.5, 2.5), Modifiers::NONE);
    assert!(matches!(last(&h), Intent::Move { .. }), "{:?}", last(&h));
    let mut h = harness_on(1, 1);
    drag(&mut h, (3.0, 2.5), (10.5, 2.5), Modifiers::NONE);
    assert!(matches!(last(&h), Intent::Place { .. }), "{:?}", last(&h));
}

#[test]
fn something_inserted_shows_where_it_would_go_and_is_dropped_there_or_free() {
    let mut h = harness();
    h.state_mut().canvas.edit.start_insert();
    let p = at(&h, 10.5, 2.5);
    h.hover_at(p);
    h.run();
    assert!(
        h.state().overlay.insertion.is_some(),
        "the insertion line is drawn"
    );
    assert!(
        h.state().overlay.ghosts.is_empty(),
        "nothing of the slide is carried"
    );
    h.event_modifiers(
        Event::PointerButton {
            pos: p,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        },
        Modifiers::NONE,
    );
    h.run();
    let s = h.state();
    match last(&h) {
        Intent::Insert { to, .. } => assert_eq!(
            to,
            Some(Place::Among {
                container: plan(s, "row"),
                index: 2,
                before: Some(plan(s, "c"))
            })
        ),
        other => panic!("{other:?}"),
    }
    h.state_mut().canvas.edit.start_insert();
    let p = at(&h, 10.0, 16.0);
    h.hover_at(p);
    h.run();
    assert_eq!(h.state().overlay.insertion, None);
    h.event_modifiers(
        Event::PointerButton {
            pos: p,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        },
        Modifiers::NONE,
    );
    h.run();
    match last(&h) {
        Intent::Insert {
            at: (x, y),
            to: None,
        } => {
            assert!(
                (x - 10.0 * CM).abs() < 0.1 && (y - 16.0 * CM).abs() < 0.1,
                "{x} {y}"
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_drop_in_a_layout_is_one_edit_that_rebuilds_and_redraws_one_slide() {
    let mut h = harness();
    drag(&mut h, (3.0, 2.5), (15.5, 2.5), Modifiers::NONE);
    let s = h.state();
    assert_eq!(
        last(&h),
        Intent::Place {
            keys: vec![element(s, "a")],
            to: Place::Among {
                container: plan(s, "row"),
                index: 2,
                before: None
            },
        }
    );
    // The edit the intent stands for: a's JSX element moved after c's.
    let old = String::from_utf8(s.session.files().read(SLIDE).unwrap().to_vec()).unwrap();
    let line = |k: &str| {
        let start = old.find(&format!("<Shape key=\"{k}\"")).unwrap();
        let start = old[..start].rfind('\n').unwrap() + 1;
        let end = start + old[start..].find("/>\n").unwrap() + 3;
        start..end
    };
    let (a, c) = (line("a"), line("c"));
    let mut new = old.clone();
    new.insert_str(c.end, &old[a.clone()]);
    new.replace_range(a, "");
    let patch = SourcePatch::between(SLIDE, &old, &new).unwrap();
    let state = h.state_mut();
    state.session.take_drawn_changes();
    let before = state.session.work();
    state.session.edit(&[patch]).unwrap();
    let work = state.session.work();
    assert_eq!(
        work.parts.parts_built - before.parts.parts_built,
        1,
        "one slide built: {work:?}"
    );
    let changes = state.session.take_drawn_changes();
    assert_eq!(changes.keys(SLIDE_UNIT).count(), 1);
    state.canvas.invalidate(&changes);
    state.layout = slide_layout(state.session.built().unwrap(), 0).unwrap();
    let drawn = state.canvas.cache().work();
    h.run();
    let s = h.state();
    assert_eq!(
        s.canvas.cache().work().drawn - drawn.drawn,
        1,
        "one slide drawn"
    );
    // The layout of the new build puts a last.
    let a = s.layout.frame(&plan(s, "a")).unwrap();
    let c = s.layout.frame(&plan(s, "c")).unwrap();
    assert!(a.x > c.x, "{a:?} {c:?}");
}

/// The layout names the elements whose text the build fits, which a composing overlay fits
/// again as the build will: a layout item, and a free shape that asks to shrink its text or
/// to resize to it. A shape that states its fitted values without asking, and one with no
/// autofit, are drawn as written.
#[test]
fn the_layout_names_the_elements_whose_text_the_build_fits() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/layout");
    let mut files = typeslides_doc::read_folder(&root).unwrap();
    let slide = r#"import { Box, P, Shape, Slide, TextBox } from "@typeslides/components";

export default function Second() {
  return (
    <Slide layout="blank" key="second">
      <Box key="row2" position="absolute" inset="1cm auto auto 1cm" width="16cm" height="4cm"
           flexDirection="row" gap="1cm">
        <TextBox key="item" width="6cm" height="3cm"><P>Item words</P></TextBox>
      </Box>
      <TextBox key="shrink" autofit="shrink"
               frame={{ x: "1cm", y: "8cm", width: "6cm", height: "1.5cm" }}>
        <P>Words that ask the build to shrink them</P>
      </TextBox>
      <TextBox key="grow" autofit="shape" frame={{ x: "8cm", y: "8cm", width: "6cm" }}>
        <P>Words that ask the box to fit them</P>
      </TextBox>
      <TextBox key="stated" shape={{ txBody: { bodyPr: { normAutofit: { fontScale: "62.5%" } } } }}
               frame={{ x: "15cm", y: "8cm", width: "6cm", height: "1.5cm" }}>
        <P>Words drawn at the scale they state</P>
      </TextBox>
      <Shape key="plain" geometry="rect" frame={{ x: "22cm", y: "8cm", width: "4cm", height: "3cm" }} />
    </Slide>
  );
}
"#;
    files.insert("slides/second.tsx".into(), slide.as_bytes().to_vec());
    let session = Session::from_files(files, ENTRY, Some(app_fonts()));
    assert!(session.problem().is_none(), "{:?}", session.problem());
    let layout = slide_layout(session.built().unwrap(), 1).unwrap();
    let refits = |key: &str| layout.refits(&NodeKey::new(key).unwrap());
    // A box with one item draws the item in its place.
    assert!(refits("second/0"), "the layout item");
    assert!(refits("second/1"), "the shape asking to shrink");
    assert!(refits("second/2"), "the shape asking to resize");
    assert!(!refits("second/3"), "the shape stating its scale");
    assert!(!refits("second/4"), "the shape with no autofit");
}

/// A row written with no position or size is laid out over the slide's height, but a person sees
/// only its items: an item dragged well away from them is taken out to a free place, a drop
/// among them still goes into the row, and a free drag over the empty slide is not a drop
/// into it.
#[test]
fn an_item_of_a_row_over_the_whole_slide_is_taken_out_away_from_its_items() {
    let mut h = harness_on(2, 2);
    let s = h.state();
    let row = s.layout.frame(&plan(s, "wide")).unwrap();
    assert!(
        row.height > 18.0 * CM,
        "the row spreads over the slide's height: {row:?}"
    );
    // s1 stands at (0, 0) to (4, 3) cm, s2 at (5, 0) to (9, 3) cm. Far below them: taken out.
    drag(&mut h, (2.0, 1.5), (2.0, 12.0), Modifiers::NONE);
    let s = h.state();
    assert!(
        matches!(last(&h), Intent::Free { ref keys, .. } if *keys == vec![element(s, "s1")]),
        "{:?}",
        last(&h)
    );
    // Past s2, among the items' row: still a place in the row.
    drag(&mut h, (2.0, 1.5), (8.5, 1.5), Modifiers::NONE);
    let s = h.state();
    assert!(
        matches!(last(&h), Intent::Place { to: Place::Among { ref container, .. }, .. } if *container == plan(s, "wide")),
        "{:?}",
        last(&h)
    );
}

/// A drop released while the layout given is of another build than the page drawn (a build
/// made after it, a structural edit) is held, the drag kept: it is placed once the layout of
/// the build drawn is given, never by the older layout's places.
#[test]
fn a_drop_waits_for_the_layout_of_the_build_drawn() {
    let mut h = harness();
    {
        let s = h.state_mut();
        s.layout = s.layout.clone().with_build(1);
        s.drawn_build = Some(2);
    }
    drag(&mut h, (3.0, 2.5), (10.5, 2.5), Modifiers::NONE);
    assert!(
        !h.state().intents.iter().any(|i| matches!(
            i,
            Intent::Place { .. } | Intent::Move { .. } | Intent::Free { .. }
        )),
        "{:?}",
        h.state().intents
    );
    assert!(h.state().canvas.edit.drag.is_some(), "the drag is kept");
    // The pointer moved on after the release leaves what is drawn where the drop was let go.
    let held = h.state().overlay.clone();
    h.hover_at(at(&h, 20.0, 9.0));
    h.run();
    assert_eq!(
        h.state().overlay.ghosts,
        held.ghosts,
        "the drop stays where it was let go"
    );
    {
        let s = h.state_mut();
        s.layout = s.layout.clone().with_build(2);
    }
    h.run();
    let s = h.state();
    assert_eq!(
        last(&h),
        Intent::Place {
            keys: vec![element(s, "a")],
            to: Place::Among {
                container: plan(s, "row"),
                index: 1,
                before: Some(plan(s, "c")),
            },
        }
    );
    assert!(h.state().canvas.edit.drag.is_none());
}

/// Escape while a drop is held lets it go: nothing is placed once the layout of the build
/// drawn is given.
#[test]
fn escape_lets_a_held_drop_go() {
    let mut h = harness();
    {
        let s = h.state_mut();
        s.layout = s.layout.clone().with_build(1);
        s.drawn_build = Some(2);
    }
    drag(&mut h, (3.0, 2.5), (10.5, 2.5), Modifiers::NONE);
    key(&mut h, Key::Escape);
    {
        let s = h.state_mut();
        s.layout = s.layout.clone().with_build(2);
    }
    h.run();
    assert!(
        !h.state().intents.iter().any(|i| matches!(
            i,
            Intent::Place { .. } | Intent::Move { .. } | Intent::Free { .. }
        )),
        "{:?}",
        h.state().intents
    );
}
