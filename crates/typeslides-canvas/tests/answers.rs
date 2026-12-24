//! The edit answers edit mode keeps over the hit deck's locks slide: an element's locks and
//! its kept content take away the handles of what they forbid, a press passes over an element
//! locked against selection, a locked element is not moved, an adjust drag previews the
//! outline its new values draw, and a press in a table picks a cell whose words are then the
//! ones edited, through the widget, one typed letter redrawing one slide.

use crate::common;
use crate::harness;

use std::path::Path;
use std::slice;
use std::sync::Arc;

use common::app_fonts;
use egui::{Event, Key, Modifiers, Pos2, pos2};
use harness::{State, click, harness_of, state_of};
use typecore_canvas::{Answers, Target};
use typecore_canvas::{Dragged, EditState, Editing, Intent, Mode, Overlay, Settled};
use typecore_canvas::{End, Handle, PageTransform, Side};
use typecore_draw::{NodeKey, Point};
use typecore_model::element::ElementKind;
use typecore_session::Session;
use typecore_session::SourcePatch;
use typecore_text::editing::{Placed, TextPos, TextSpan};
use typeslides_canvas::{DeckFonts, DrawnSlide, SlideCache};
use typeslides_doc::{DeckModel, ENTRY};
use typeslides_render::RenderOptions;
use typeslides_render::boxes::ElementBox;
use typeslides_render::boxes::edit::{ElementGeometry, PlacedSite};
use typeslides_render::boxes::text::SlideText;
use typeslides_session::SlidesSession;

/// Screen points a slide px: the hit deck's reading zoom, 83 screen points an inch.
const SCALE: f64 = 83.0 / 96.0;

const LOCKS: usize = 2;
const NESTED: usize = 3;
const FILE: &str = "slides/locks.tsx";

fn key(k: &str) -> NodeKey {
    NodeKey::new(k).unwrap()
}

fn transform() -> PageTransform {
    PageTransform {
        origin: pos2(0.0, 0.0),
        scale: SCALE as f32,
    }
}

/// The hit deck's slide `index` drawn for edit mode.
fn drawn(index: usize) -> Arc<DrawnSlide> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/hits");
    let files = typeslides_doc::read_folder(&root).unwrap();
    let s = Session::view_files(files, ENTRY, Some(app_fonts()));
    assert!(s.problem().is_none(), "{:?}", s.problem());
    let deck = &DeckModel::of(s.built().unwrap()).deck;
    let fonts = DeckFonts::new(deck, s.files(), s.fonts()).unwrap();
    let options = RenderOptions {
        edit_geometry: true,
        ..fonts.options()
    };
    SlideCache::default().drawn(deck, index, &options).unwrap()
}

/// The locks slide's elements drawn on the slide itself: the fixed, aspect, pinned, under and
/// glass shapes, the table and the sealed group.
fn locks_slide() -> (Arc<DrawnSlide>, [NodeKey; 7]) {
    let d = drawn(LOCKS);
    let keys: Vec<NodeKey> = d
        .elements()
        .iter()
        .filter(|e| e.key == e.top && e.own_part)
        .map(|e| key(&e.key))
        .collect();
    (d, keys.try_into().unwrap())
}

/// The handles drawn for `key` alone selected.
fn handles_of(slide: &dyn Answers, key: &NodeKey) -> Vec<Handle> {
    let s = EditState {
        selected: vec![key.clone()],
        ..EditState::default()
    };
    Overlay::of(&s, slide, &transform(), (1280.0, 720.0), None)
        .handles
        .into_iter()
        .map(|(h, _)| h)
        .collect()
}

/// `e` holding content kept as written.
fn kept_content(e: &ElementGeometry) -> ElementGeometry {
    let mut kept = e.clone();
    kept.preserved = true;
    kept
}

/// A slide read through `drawn` with the element `edited` answering as `with` in its place.
struct Altered<'d> {
    drawn: &'d DrawnSlide,
    with: ElementGeometry,
}

impl Answers for Altered<'_> {
    fn boxes(&self) -> &[ElementBox] {
        Answers::boxes(self.drawn)
    }
    fn element(&self, key: &NodeKey) -> Option<&ElementGeometry> {
        match self.with.key == key.as_str() {
            true => Some(&self.with),
            false => Answers::element(self.drawn, key),
        }
    }
    fn elements(&self) -> &[ElementGeometry] {
        self.drawn.elements()
    }
    fn body(&self, key: &NodeKey, cell: Option<(usize, usize)>) -> Option<Placed<'_>> {
        Answers::body(self.drawn, key, cell)
    }
    fn on_glyph(&self, key: &NodeKey, cell: Option<(usize, usize)>, x: f64, y: f64) -> bool {
        self.drawn.on_glyph(key, cell, x, y)
    }
    fn holds_text(&self, key: &NodeKey) -> bool {
        self.drawn.holds_text(key)
    }
    fn text(&self) -> SlideText<'_> {
        self.drawn.text()
    }
    fn target(&self, x: f64, y: f64, scale: f64) -> Option<Target> {
        self.drawn.target(x, y, scale)
    }
    fn sites_at(
        &self,
        x: f64,
        y: f64,
        scale: f64,
        except: Option<&NodeKey>,
    ) -> Option<(NodeKey, Vec<PlacedSite>)> {
        self.drawn.sites_at(x, y, scale, except)
    }
}

#[test]
fn locks_and_kept_content_take_away_the_handles_of_what_they_forbid() {
    let (d, [fixed, aspect, ..]) = locks_slide();
    // noRot and noAdjustHandles: the eight sides, neither the rotation nor the adjust handle.
    let h = handles_of(&*d, &fixed);
    assert_eq!(h.len(), 8, "{h:?}");
    assert!(h.iter().all(|h| matches!(h, Handle::Resize(_))), "{h:?}");
    // noChangeAspect: the four corners and the rotation handle.
    let h = handles_of(&*d, &aspect);
    assert_eq!(
        h,
        [
            Handle::Resize(Side::TopLeft),
            Handle::Resize(Side::TopRight),
            Handle::Resize(Side::BottomRight),
            Handle::Resize(Side::BottomLeft),
            Handle::Rotate,
        ]
    );

    // The handles slide's turned rounded rectangle, unlocked, has all ten; holding content
    // kept as written it keeps only its sides; locked against resizing, its rotation and its
    // adjust handles.
    let handles = drawn(1);
    let round = handles
        .elements()
        .iter()
        .find(|e| e.key == e.top && e.definition.as_ref().is_some_and(|d| d.name == "roundRect"))
        .unwrap();
    let k = key(&round.key);
    let all = handles_of(&*handles, &k);
    assert_eq!(all.len(), 10, "{all:?}");
    let kept = Altered {
        drawn: &handles,
        with: kept_content(round),
    };
    let h = handles_of(&kept, &k);
    assert_eq!(h.len(), 8, "{h:?}");
    assert!(h.iter().all(|h| matches!(h, Handle::Resize(_))), "{h:?}");
    let mut fixed_size = round.clone();
    fixed_size.locks.no_resize = true;
    let h = handles_of(
        &Altered {
            drawn: &handles,
            with: fixed_size,
        },
        &k,
    );
    assert_eq!(h, [Handle::Rotate, Handle::Adjust(0)]);
}

/// A selected connector shows its two ends and its adjust handles and no rotation handle, as
/// PowerPoint 16.114 draws a selected straight, elbow or curved connector, turned or not,
/// though its rotate commands turn one without `noRot`.
#[test]
fn a_connector_has_its_ends_and_no_rotation_handle() {
    let handles = drawn(1);
    let connectors: Vec<NodeKey> = handles
        .elements()
        .iter()
        .filter(|e| e.key == e.top && e.kind == ElementKind::Connector)
        .map(|e| key(&e.key))
        .collect();
    assert!(!connectors.is_empty(), "the handles slide holds connectors");
    for k in &connectors {
        let h = handles_of(&*handles, k);
        assert!(
            h.contains(&Handle::End(End::Start)) && h.contains(&Handle::End(End::End)),
            "{k:?}: {h:?}"
        );
        assert!(!h.contains(&Handle::Rotate), "{k:?}: {h:?}");
    }
}

#[test]
fn a_corner_of_a_box_keeping_its_proportions_resizes_it_by_the_larger_change() {
    let (d, [_, aspect, ..]) = locks_slide();
    let e = d.element(&aspect).unwrap();
    let mut s = EditState {
        selected: vec![aspect.clone()],
        ..EditState::default()
    };
    // The bottom right corner (6 in, 2 in) dragged 1 in right and 0.1 in down: twice as wide
    // stays twice as wide, by the larger change, from the top left left in place.
    let from = (6.0 * 96.0, 2.0 * 96.0);
    let to = (7.0 * 96.0, 2.1 * 96.0);
    s.press(
        &*d,
        None,
        from,
        Some(Handle::Resize(Side::BottomRight)),
        Modifiers::NONE,
    );
    let Some(Intent::Resize { frame, .. }) = s.release(&*d, to, SCALE, false) else {
        panic!()
    };
    assert!((frame.width - 3.0 * 96.0).abs() < 1e-6, "{frame:?}");
    assert!((frame.height - 1.5 * 96.0).abs() < 1e-6, "{frame:?}");
    assert!((frame.x - e.frame.x).abs() < 1e-6 && (frame.y - e.frame.y).abs() < 1e-6);
}

#[test]
fn a_press_passes_over_an_element_locked_against_selection_and_a_locked_one_stays_put() {
    let (d, [fixed, aspect, pinned, under, glass, table, sealed]) = locks_slide();
    // The glass shape lies over the free one; a press on it selects what is under it.
    let at = (11.0 * 96.0, 1.5 * 96.0);
    let target = d.target(at.0, at.1, SCALE).unwrap();
    assert_eq!(target.key, under);
    // So does the member of the sealed group, whose group states the lock: the press on it
    // selects the free shape under it, not the group.
    let at = (10.25 * 96.0, 1.5 * 96.0);
    let target = d.target(at.0, at.1, SCALE).unwrap();
    assert_eq!(
        (target.key.clone(), target.top.clone()),
        (under.clone(), under.clone())
    );
    let mut s = EditState::default();
    s.press(&*d, Some(target), at, None, Modifiers::NONE);
    assert_eq!(s.selected, slice::from_ref(&under));
    assert!(d.element(&sealed).is_some_and(|g| g.locks.no_select));
    // The master's mark is drawn on the slide and is not the slide's own.
    assert!(
        d.elements()
            .iter()
            .any(|e| e.key == e.top && !e.own_part && d.element_box(&key(&e.key)).is_some())
    );
    // Tab and ⌘A pass over it too, and over the master's mark.
    let mut s = EditState::default();
    let mut order = Vec::new();
    for _ in 0..5 {
        s.event(&tab(), &*d, |_| false).into_iter().next();
        order.push(s.selected[0].clone());
    }
    assert_eq!(
        order,
        [
            fixed.clone(),
            aspect.clone(),
            pinned.clone(),
            under.clone(),
            table.clone()
        ]
    );
    let all = Event::Key {
        key: Key::A,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    };
    s.event(&all, &*d, |_| false).into_iter().next();
    assert!(
        !s.selected.contains(&glass) && s.selected.len() == 5,
        "{:?}",
        s.selected
    );

    // Dragged with a free element, the pinned one stays where it is; alone, nothing moves.
    let mut s = EditState {
        selected: vec![pinned.clone(), aspect.clone()],
        ..EditState::default()
    };
    let at = (8.0 * 96.0, 1.5 * 96.0);
    let target = d.target(at.0, at.1, SCALE);
    s.press(&*d, target, at, None, Modifiers::NONE);
    match s.release(&*d, (at.0 + 10.0, at.1), SCALE, false) {
        Some(Intent::Move { keys, .. }) => assert_eq!(keys, slice::from_ref(&aspect)),
        other => panic!("{other:?}"),
    }
    let mut s = EditState {
        selected: vec![pinned.clone()],
        ..EditState::default()
    };
    let target = d.target(at.0, at.1, SCALE);
    s.press(&*d, target, at, None, Modifiers::NONE);
    assert_eq!(s.release(&*d, (at.0 + 10.0, at.1), SCALE, false), None);
    let right = Event::Key {
        key: Key::ArrowRight,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    assert_eq!(s.event(&right, &*d, |_| false).into_iter().next(), None);
}

fn tab() -> Event {
    Event::Key {
        key: Key::Tab,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

/// The keys the walk of `from` takes, one press of Tab each, or of ⇧Tab for `back`.
fn walked(d: &DrawnSlide, from: &[&NodeKey], back: bool, presses: usize) -> Vec<NodeKey> {
    let mut s = EditState {
        selected: from.iter().map(|k| (*k).clone()).collect(),
        ..EditState::default()
    };
    let press = Event::Key {
        key: Key::Tab,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: match back {
            true => Modifiers::SHIFT,
            false => Modifiers::NONE,
        },
    };
    (0..presses)
        .map(|_| {
            s.event(&press, d, |_| false);
            let [key] = s.selected.as_slice() else {
                panic!("{:?}", s.selected)
            };
            key.clone()
        })
        .collect()
}

/// Tab and ⇧Tab as PowerPoint 16.114 takes them: a group, then its members in drawing order,
/// the group inside it passed over for its own; ⇧Tab the same way back, and from the first
/// element to the last one drawn on the slide itself, a group as a whole.
#[test]
fn tab_goes_from_a_group_to_its_members_and_shift_tab_back() {
    let d = drawn(NESTED);
    let own: Vec<NodeKey> = d
        .boxes()
        .iter()
        .filter(|b| d.element(&b.key).is_some_and(|e| e.own_part))
        .map(|b| b.key.clone())
        .collect();
    let [
        alpha,
        outer,
        outer1,
        inner,
        inner1,
        inner2,
        outer2,
        last,
        last1,
        last2,
    ] = &own[..]
    else {
        panic!("{own:?}")
    };
    let forth = [
        alpha, outer, outer1, inner1, inner2, outer2, last, last1, last2,
    ];
    let named = |keys: &[&NodeKey]| keys.iter().map(|k| (*k).clone()).collect::<Vec<_>>();
    assert_eq!(walked(&d, &[], false, 9), named(&forth));
    let mut back = forth;
    back.reverse();
    assert_eq!(walked(&d, &[], true, 9), named(&back));
    assert_eq!(walked(&d, &[last2], false, 1), named(&[alpha]));
    assert_eq!(walked(&d, &[alpha], true, 2), named(&[last, outer2]));
    // From the group inside a group, which only a list of the elements selects, and from the
    // last of several.
    assert_eq!(walked(&d, &[inner], false, 1), named(&[inner1]));
    assert_eq!(walked(&d, &[inner], true, 1), named(&[outer1]));
    assert_eq!(walked(&d, &[last, outer1], false, 1), named(&[inner1]));
}

#[test]
fn an_adjust_drag_previews_the_outline_its_new_values_draw() {
    let handles = drawn(1);
    let round = handles
        .elements()
        .iter()
        .find(|e| e.key == e.top && e.definition.as_ref().is_some_and(|d| d.name == "roundRect"))
        .unwrap();
    let k = key(&round.key);
    let mut s = EditState {
        selected: vec![k.clone()],
        ..EditState::default()
    };
    let from = round.adjust_handles()[0].at;
    // Back to the top left corner along the turned top edge: no rounding at all.
    let [tl, ..] = round.corners();
    s.press(
        &*handles,
        None,
        (from.x, from.y),
        Some(Handle::Adjust(0)),
        Modifiers::NONE,
    );
    let dragged = s.dragged(&*handles, (tl.x, tl.y), SCALE, false);
    let Some(Dragged::Adjust { outline, .. }) = &dragged else {
        panic!("{dragged:?}")
    };
    let values = round.adjust_to(0, Point::new(tl.x, tl.y)).unwrap();
    assert_eq!(values.get("adj"), Some(&0.0));
    assert_eq!(outline, &round.outline_with(&values));
    assert_ne!(outline.as_slice(), round.outline());
    // The square corner is on the preview.
    assert!(
        outline
            .iter()
            .flat_map(|p| &p.points)
            .any(|p| (p.x - tl.x).abs() < 1e-6 && (p.y - tl.y).abs() < 1e-6)
    );
    let overlay = Overlay::of(
        &s,
        &*handles,
        &transform(),
        (1280.0, 720.0),
        dragged.as_ref(),
    );
    assert_eq!(overlay.adjusted.len(), outline.len());
}

/// The slide point at the middle of the first character of the table cell `cell`'s words.
fn on_cell(d: &DrawnSlide, table: &NodeKey, cell: (usize, usize)) -> (f64, f64) {
    let c = d
        .text()
        .char_boxes()
        .into_iter()
        .find(|c| c.key == table.as_str() && c.cell == Some(cell))
        .unwrap_or_else(|| panic!("a character in cell {cell:?}"));
    (
        c.rect.x + c.rect.width / 2.0,
        c.rect.y + c.rect.height / 2.0,
    )
}

#[test]
fn a_press_in_a_table_picks_its_cell_and_the_cells_words_are_edited() {
    let (d, [.., table, _]) = locks_slide();
    // The merged first row answers as its first cell on its right half too.
    let target = d.target(6.0 * 96.0, 4.0 * 96.0, SCALE).unwrap();
    assert_eq!(
        (target.key.clone(), target.cell),
        (table.clone(), Some((0, 0)))
    );

    // A press on the left cell's characters enters that cell.
    let mut s = EditState::default();
    let at = on_cell(&d, &table, (1, 0));
    let target = d.target(at.0, at.1, SCALE);
    let out = s.press(&*d, target, at, None, Modifiers::NONE);
    s.release(&*d, at, SCALE, false);
    assert_eq!(
        out,
        [
            Intent::Select(vec![table.clone()]),
            Intent::Text(Some(Editing {
                key: table.clone(),
                cell: Some((1, 0))
            }))
        ]
    );
    assert_eq!(s.editing.as_ref().map(|w| w.cell), Some(Some((1, 0))));

    // A press in the right cell, off its characters, moves the caret there.
    let at = (6.5 * 96.0, 5.4 * 96.0);
    let target = d.target(at.0, at.1, SCALE);
    let out = s.press(&*d, target, at, None, Modifiers::NONE);
    s.release(&*d, at, SCALE, false);
    let w = s.editing.clone().unwrap();
    assert_eq!(w.cell, Some((1, 1)));
    // The owner of the deck is told the cell now edited.
    assert_eq!(
        out,
        [Intent::Text(Some(Editing {
            key: table.clone(),
            cell: Some((1, 1))
        }))]
    );
    // A typed letter replaces in that cell's words, at the caret the cell's body answered.
    let intent = s
        .event(&Event::Text("x".into()), &*d, |_| true)
        .into_iter()
        .next();
    assert_eq!(
        intent,
        Some(Intent::Replace {
            key: table.clone(),
            cell: Some((1, 1)),
            range: TextSpan::between(w.cursor.pos, w.cursor.pos),
            text: "x".into(),
            steps: None,
        })
    );
    // The editing frame is the cell's.
    let overlay = Overlay::of(&s, &*d, &transform(), (1280.0, 720.0), None);
    let e = d.element(&table).unwrap();
    let t = transform();
    let corners = e.cell_corners(&e.cells[2]).map(|p| t.to_screen(p.x, p.y));
    assert_eq!(overlay.editing, Some(corners));

    // Enter on the table selected enters its first cell, its words selected.
    let mut s = EditState {
        selected: vec![table.clone()],
        ..EditState::default()
    };
    let enter = Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    assert_eq!(
        s.event(&enter, &*d, |_| true).into_iter().next(),
        Some(Intent::Text(Some(Editing {
            key: table.clone(),
            cell: Some((0, 0))
        })))
    );
    let w = s.editing.unwrap();
    assert_eq!(
        (w.cell, w.anchor, w.cursor.pos),
        (Some((0, 0)), TextPos::new(0, 0), TextPos::new(0, 6))
    );
}

/// The screen point at the middle of the character `offset` of the cell `cell`'s words.
fn cell_char(
    s: &State,
    table: &NodeKey,
    cell: (usize, usize),
    offset: usize,
    fraction: f64,
) -> Pos2 {
    let deck = &DeckModel::of(s.session.built().unwrap()).deck;
    let options = RenderOptions {
        edit_geometry: true,
        ..s.fonts.options()
    };
    let d = SlideCache::default()
        .drawn(deck, s.index, &options)
        .unwrap();
    let c = d
        .text()
        .char_boxes()
        .into_iter()
        .find(|c| c.key == table.as_str() && c.cell == Some(cell) && c.char.offset == offset)
        .unwrap();
    s.transform.unwrap().to_screen(
        c.rect.x + c.rect.width * fraction,
        c.rect.y + c.rect.height / 2.0,
    )
}

#[test]
fn a_letter_typed_in_a_cell_through_the_widget_redraws_one_slide_with_the_caret_after_it() {
    let mut h = harness_of(state_of("tests/hits", Mode::Edit, LOCKS, true));
    h.state_mut().session.take_drawn_changes();
    h.run();
    let table = locks_slide().1[5].clone();
    // The right half of "Left"'s last letter: the caret at the end of the cell's words.
    let at = cell_char(h.state(), &table, (1, 0), 3, 0.75);
    click(&mut h, at, Modifiers::NONE);
    let w = h.state().canvas.edit.editing.clone().unwrap();
    assert_eq!((w.cell, w.cursor.pos), (Some((1, 0)), TextPos::new(0, 4)));

    let held = h.state().canvas.cache().work();
    h.event(Event::Text("s".into()));
    h.run();
    let Some(Intent::Replace {
        cell, range, text, ..
    }) = h.state().intents.last().cloned()
    else {
        panic!("{:?}", h.state().intents.last())
    };
    assert_eq!(
        (cell, range.start, text.as_str()),
        (Some((1, 0)), TextPos::new(0, 4), "s")
    );
    assert_eq!(
        h.state().canvas.cache().work(),
        held,
        "asking draws nothing"
    );

    // The replace as the source patch it stands for: after "Left" in the slide's file.
    let s = h.state_mut();
    let source = String::from_utf8(s.session.files().read(FILE).unwrap().to_vec()).unwrap();
    let byte = source.find("<P>Left</P>").unwrap() + "<P>Left".len();
    s.session
        .edit(&[SourcePatch {
            file: FILE.into(),
            range: byte..byte,
            text,
        }])
        .unwrap();
    let changes = s.session.take_drawn_changes();
    s.canvas.invalidate(&changes);
    assert_eq!(s.canvas.edit.settle(Settled::Built), None);
    let built = s.session.built().unwrap();
    let deck_model = DeckModel::of(built);
    s.fonts = DeckFonts::new(&deck_model.deck, s.session.files(), s.session.fonts()).unwrap();
    h.run();
    let work = h.state().canvas.cache().work();
    assert_eq!(
        (work.drawn - held.drawn, work.rastered - held.rastered),
        (1, 1),
        "the one slide drawn and rasterised once"
    );
    let w = h.state().canvas.edit.editing.clone().unwrap();
    assert_eq!((w.cell, w.cursor.pos), (Some((1, 0)), TextPos::new(0, 5)));
    // The caret drawn is the edited cell's body's, after the letter, on the slide built.
    let s = h.state();
    let deck = &DeckModel::of(s.session.built().unwrap()).deck;
    let options = RenderOptions {
        edit_geometry: true,
        ..s.fonts.options()
    };
    let d = SlideCache::default()
        .drawn(deck, s.index, &options)
        .unwrap();
    let c = d
        .body(&table, Some((1, 0)))
        .unwrap()
        .caret(TextPos::new(0, 5))
        .unwrap();
    let t = s.transform.unwrap();
    assert_eq!(
        s.overlay.caret,
        Some([t.to_screen(c.from.x, c.from.y), t.to_screen(c.to.x, c.to.y)])
    );
}

#[test]
fn the_words_of_an_element_locked_against_text_editing_or_holding_kept_content_are_not_entered() {
    let overlap = drawn(0);
    let text = overlap
        .elements()
        .iter()
        .rev()
        .find(|e| e.key == e.top && e.text.is_some())
        .unwrap();
    let k = key(&text.key);
    let c = overlap
        .text()
        .char_boxes()
        .into_iter()
        .find(|c| c.key == text.key)
        .unwrap();
    let at = (
        c.rect.x + c.rect.width / 2.0,
        c.rect.y + c.rect.height / 2.0,
    );
    let enters = |slide: &dyn Answers| {
        let mut s = EditState::default();
        let target = slide.target(at.0, at.1, SCALE);
        s.press(slide, target, at, None, Modifiers::NONE);
        let enter = Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let pressed = s.editing.is_some();
        s.editing = None;
        s.selected = vec![k.clone()];
        s.event(&enter, slide, |_| true).into_iter().next();
        (s.selected.clone(), pressed, s.editing.is_some())
    };
    assert_eq!(enters(&*overlap), (vec![k.clone()], true, true));
    let mut locked = text.clone();
    locked.locks.no_text_edit = true;
    let locked = Altered {
        drawn: &overlap,
        with: locked,
    };
    // The press selects the element and enters nothing; Enter enters nothing.
    assert_eq!(enters(&locked), (vec![k.clone()], false, false));
    let kept = Altered {
        drawn: &overlap,
        with: kept_content(text),
    };
    assert_eq!(enters(&kept), (vec![k.clone()], false, false));
}
