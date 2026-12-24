//! Cells of a table chosen together, through the widget: a drag from one cell into another, a press
//! beside the table, ⇧ with a press and the keys choose them, whole merged cells at a time; the
//! canvas draws them filled with the table's handles around them and tells its owner; a build that
//! keeps the table keeps them chosen.

use egui::{CursorIcon, Event, ImeEvent, Key, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::Harness;
use typecore_canvas::{Answers, Editing, Intent, Mode};
use typecore_draw::NodeKey;
use typecore_session::SourcePatch;
use typecore_text::editing::{TextPos, TextSpan};
use typeslides_canvas::DeckFonts;
use typeslides_doc::{DeckModel, ENTRY};
use typeslides_render::boxes::edit::CellRange;

use crate::harness::{State, edit_drawing, harness_of, state_of};

/// The table's rows and columns, its cells named by their words: 「Across」 stands over the first
/// two columns, 「Down」 over the second and third rows, 「Both」 over two of each.
const ACROSS: (usize, usize) = (0, 0);
const ONE: (usize, usize) = (0, 2);
const TWO: (usize, usize) = (0, 3);
const DOWN: (usize, usize) = (1, 0);
const THREE: (usize, usize) = (1, 1);
const BOTH: (usize, usize) = (1, 2);
const FOUR: (usize, usize) = (2, 1);
const FIVE: (usize, usize) = (3, 0);
const SIX: (usize, usize) = (3, 1);
const SEVEN: (usize, usize) = (3, 2);
const EIGHT: (usize, usize) = (3, 3);

fn table() -> NodeKey {
    NodeKey::new("cells/0").unwrap()
}

/// The deck of the table in edit mode, its table selected.
fn selected() -> Harness<'static, State> {
    let mut h = harness_of(state_of("tests/cells", Mode::Edit, 0, true));
    h.run();
    h.state_mut().canvas.edit.selected = vec![table()];
    h.run();
    h
}

/// The screen point at `across` and `down` of the cell over `at`, each from 0 to 1.
fn point_in(h: &Harness<'static, State>, at: (usize, usize), (across, down): (f64, f64)) -> Pos2 {
    let drawn = edit_drawing(h.state());
    let e = drawn.element(&table()).unwrap();
    let [from, _, to, _] = e.cell_corners(e.cell_over(at).unwrap());
    let along = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let (x, y) = (along(from.x, to.x, across), along(from.y, to.y, down));
    h.state().transform.unwrap().to_screen(x, y)
}

fn middle(h: &Harness<'static, State>, at: (usize, usize)) -> Pos2 {
    point_in(h, at, (0.5, 0.5))
}

fn button(h: &mut Harness<'static, State>, pos: Pos2, pressed: bool, modifiers: Modifiers) {
    h.hover_at(pos);
    h.event_modifiers(
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers,
        },
        modifiers,
    );
    h.run();
}

fn click_in(h: &mut Harness<'static, State>, at: (usize, usize), modifiers: Modifiers) {
    let pos = middle(h, at);
    button(h, pos, true, modifiers);
    button(h, pos, false, modifiers);
}

fn drag_to(h: &mut Harness<'static, State>, pos: Pos2) {
    h.hover_at(pos);
    h.run();
}

fn range(rows: (usize, usize), columns: (usize, usize)) -> CellRange {
    CellRange {
        rows: rows.0..rows.1,
        columns: columns.0..columns.1,
    }
}

fn chosen(h: &Harness<'static, State>) -> Option<CellRange> {
    let cells = h.state().canvas.edit.cells_chosen();
    cells.map(|cells| cells.range.clone())
}

/// The cell whose words are edited.
fn edited(h: &Harness<'static, State>) -> Option<(usize, usize)> {
    h.state().canvas.edit.editing.as_ref()?.cell
}

fn told(h: &mut Harness<'static, State>) -> Vec<Intent> {
    std::mem::take(&mut h.state_mut().intents)
}

fn words(cell: (usize, usize)) -> Intent {
    Intent::Text(Some(Editing {
        key: table(),
        cell: Some(cell),
    }))
}

#[test]
fn a_drag_into_another_cell_chooses_the_cells_up_to_it_and_back_selects_words_again() {
    let mut h = selected();
    let from = middle(&h, THREE);
    button(&mut h, from, true, Modifiers::NONE);
    assert_eq!((edited(&h), chosen(&h)), (Some(THREE), None));
    assert_eq!(told(&mut h), [words(THREE)]);

    let to = middle(&h, SIX);
    drag_to(&mut h, to);
    let down = range((1, 4), (1, 2));
    assert_eq!((edited(&h), chosen(&h)), (None, Some(down.clone())));
    assert_eq!(
        told(&mut h),
        [Intent::Text(None), Intent::Cells(Some(down))],
        "the words are left for the cells"
    );
    // Three cells filled, the table's eight handles around them, no caret and no cell framed.
    let overlay = &h.state().overlay;
    assert_eq!((overlay.chosen.len(), overlay.handles.len()), (3, 8));
    assert_eq!((overlay.caret, overlay.editing), (None, None));

    // Over the cell of two rows and two columns its whole block is taken.
    let to = middle(&h, BOTH);
    drag_to(&mut h, to);
    assert_eq!(chosen(&h), Some(range((1, 3), (1, 4))));
    // Past the table's corner the cell nearest to the pointer is the one reached.
    let to = point_in(&h, EIGHT, (1.5, 1.5));
    drag_to(&mut h, to);
    assert_eq!(chosen(&h), Some(range((1, 4), (1, 4))));

    // Back in the cell pressed, its words are selected from the press again.
    let back = point_in(&h, THREE, (0.02, 0.5));
    drag_to(&mut h, back);
    assert_eq!((edited(&h), chosen(&h)), (Some(THREE), None));
    let words_now = h.state().canvas.edit.editing.clone().unwrap();
    assert_eq!(words_now.cursor.pos, TextPos::new(0, 0));

    // The cells stay chosen once the button is let go.
    let to = middle(&h, DOWN);
    drag_to(&mut h, to);
    button(&mut h, to, false, Modifiers::NONE);
    let elsewhere = middle(&h, EIGHT);
    drag_to(&mut h, elsewhere);
    assert_eq!(chosen(&h), Some(range((1, 3), (0, 2))));
}

#[test]
fn a_press_with_shift_in_another_cell_chooses_the_cells_up_to_it() {
    let mut h = selected();
    click_in(&mut h, ONE, Modifiers::NONE);
    assert_eq!(edited(&h), Some(ONE));
    click_in(&mut h, EIGHT, Modifiers::SHIFT);
    assert_eq!(chosen(&h), Some(range((0, 4), (2, 4))));
    // Another ⇧ press goes on from the first cell.
    click_in(&mut h, TWO, Modifiers::SHIFT);
    assert_eq!(chosen(&h), Some(range((0, 1), (2, 4))));
    // Up to a merged cell whole merged cells are taken: the row of 「Three」 brings 「Both」 and
    // 「Down」, which bring the row under it.
    click_in(&mut h, THREE, Modifiers::NONE);
    assert_eq!((edited(&h), chosen(&h)), (Some(THREE), None));
    click_in(&mut h, ACROSS, Modifiers::SHIFT);
    assert_eq!(chosen(&h), Some(range((0, 3), (0, 2))));
}

/// The deck of `h` with `was` in its source written as `is`, built and given to the canvas.
fn rewrite(h: &mut Harness<'static, State>, was: &str, is: &str) {
    let s = h.state_mut();
    let source = String::from_utf8(s.session.files().read(ENTRY).unwrap().to_vec()).unwrap();
    let at = source.find(was).unwrap();
    s.session
        .edit(&[SourcePatch {
            file: ENTRY.into(),
            range: at..at + was.len(),
            text: is.into(),
        }])
        .unwrap();
    let changes = s.session.take_drawn_changes();
    s.canvas.invalidate(&changes);
    let deck = DeckModel::of(s.session.built().unwrap());
    s.fonts = DeckFonts::new(&deck.deck, s.session.files(), s.session.fonts()).unwrap();
    h.run();
}

#[test]
fn cells_stay_chosen_across_the_builds_that_keep_them() {
    let mut h = selected();
    click_in(&mut h, SIX, Modifiers::NONE);
    click_in(&mut h, EIGHT, Modifiers::SHIFT);
    let last = range((3, 4), (1, 4));
    assert_eq!(chosen(&h), Some(last.clone()));
    rewrite(&mut h, "<P>One</P>", "<P>First</P>");
    assert_eq!(chosen(&h), Some(last));
    assert_eq!(h.state().overlay.chosen.len(), 3);

    // Without the row they stood in, none is chosen; the table stays selected.
    rewrite(
        &mut h,
        r#"          <TableRow h="2cm">
            <TableCell><P>Five</P></TableCell>
            <TableCell><P>Six words here</P></TableCell>
            <TableCell><P>Seven</P></TableCell>
            <TableCell><P>Eight</P></TableCell>
          </TableRow>
"#,
        "",
    );
    assert_eq!(chosen(&h), None);
    assert!(h.state().canvas.edit.cells.is_none());
    assert_eq!(h.state().canvas.edit.selected, [table()]);
}

fn press_key(h: &mut Harness<'static, State>, key: Key, modifiers: Modifiers) {
    h.key_press_modifiers(modifiers, key);
    h.run();
}

#[test]
fn tab_goes_from_cell_to_cell_selecting_its_words() {
    let mut h = selected();
    click_in(&mut h, ONE, Modifiers::NONE);
    press_key(&mut h, Key::Tab, Modifiers::NONE);
    assert_eq!(edited(&h), Some(TWO));
    let words = h.state().canvas.edit.editing.clone().unwrap().selection();
    assert_eq!(
        (words.start, words.end),
        (TextPos::new(0, 0), TextPos::new(0, 3))
    );
    // The rows' cells one after the other, a merged one where it starts.
    let mut gone = Vec::new();
    for _ in 0..4 {
        press_key(&mut h, Key::Tab, Modifiers::NONE);
        gone.extend(edited(&h));
    }
    assert_eq!(gone, [DOWN, THREE, BOTH, FOUR]);
    press_key(&mut h, Key::Tab, Modifiers::SHIFT);
    assert_eq!(edited(&h), Some(BOTH));
}

/// The characters of a cell's one paragraph from `start` to `end`.
fn span(start: usize, end: usize) -> TextSpan {
    TextSpan {
        start: TextPos::new(0, start),
        end: TextPos::new(0, end),
    }
}

/// The cell whose words are edited and what of them is selected.
fn edited_at(h: &Harness<'static, State>) -> Option<((usize, usize), TextSpan)> {
    let words = h.state().canvas.edit.editing.as_ref()?;
    Some((words.cell?, words.selection()))
}

/// Puts the caret at the end of the one line of words of the cell over `at`, by a press beside
/// it that no other shape covers.
fn caret_after(h: &mut Harness<'static, State>, at: (usize, usize)) {
    let across = if at == EIGHT { 0.6 } else { 0.9 };
    let pos = point_in(h, at, (across, 0.5));
    button(h, pos, true, Modifiers::NONE);
    button(h, pos, false, Modifiers::NONE);
    assert_eq!(edited(h), Some(at));
}

/// Chooses the cells from the one over `from` to the one over `to` by a drag.
fn choose(h: &mut Harness<'static, State>, from: (usize, usize), to: (usize, usize)) {
    let pos = middle(h, from);
    button(h, pos, true, Modifiers::NONE);
    let pos = middle(h, to);
    drag_to(h, pos);
    button(h, pos, false, Modifiers::NONE);
    assert!(chosen(h).is_some());
    h.state_mut().intents.clear();
}

/// ← and → past a cell's words go through the cells row by row, ↑ and ↓ up and down a column and
/// on at the end of the one before and the top of the next; the caret stays at the table's ends.
#[test]
fn an_arrow_key_past_the_words_of_a_cell_goes_into_another() {
    let mut h = selected();
    let mut goes = |from, key, to: ((usize, usize), usize)| {
        caret_after(&mut h, from);
        press_key(&mut h, key, Modifiers::NONE);
        let (cell, at) = to;
        assert_eq!(
            edited_at(&h),
            Some((cell, span(at, at))),
            "{key:?} {from:?}"
        );
    };
    goes(ONE, Key::ArrowRight, (TWO, 0));
    goes(TWO, Key::ArrowRight, (DOWN, 0));
    goes(EIGHT, Key::ArrowRight, (EIGHT, 5));
    goes(THREE, Key::ArrowDown, (FOUR, 4));
    goes(FIVE, Key::ArrowDown, (ACROSS, 4));
    goes(EIGHT, Key::ArrowDown, (EIGHT, 5));
    // Six's words take two lines: the caret goes into the last one, 「here」, as wide as 「One」.
    goes(ONE, Key::ArrowUp, (SIX, 14));
    goes(TWO, Key::ArrowUp, (SEVEN, 3));
    goes(ACROSS, Key::ArrowUp, (ACROSS, 6));

    caret_after(&mut h, DOWN);
    press_key(&mut h, Key::Home, Modifiers::NONE);
    press_key(&mut h, Key::ArrowLeft, Modifiers::NONE);
    assert_eq!(edited_at(&h), Some((TWO, span(3, 3))));
}

/// ⇧ with an arrow key past the words chooses the two cells, and goes on cell by cell; past the
/// last column it takes a row more, past the first one a row before.
#[test]
fn shift_and_an_arrow_key_past_the_words_of_a_cell_choose_cells() {
    let mut h = selected();
    caret_after(&mut h, SIX);
    let mut chooses = |key, cells| {
        press_key(&mut h, key, Modifiers::SHIFT);
        assert_eq!(chosen(&h), Some(cells), "{key:?}");
    };
    chooses(Key::ArrowRight, range((3, 4), (1, 3)));
    chooses(Key::ArrowRight, range((3, 4), (1, 4)));
    chooses(Key::ArrowRight, range((3, 4), (1, 4)));
    chooses(Key::ArrowLeft, range((3, 4), (1, 3)));
    // The cell of two rows and two columns over 「Seven」 comes whole.
    chooses(Key::ArrowUp, range((1, 4), (1, 4)));

    caret_after(&mut h, TWO);
    press_key(&mut h, Key::ArrowRight, Modifiers::SHIFT);
    assert_eq!(chosen(&h), Some(range((0, 3), (2, 4))));
    caret_after(&mut h, FIVE);
    press_key(&mut h, Key::Home, Modifiers::NONE);
    press_key(&mut h, Key::ArrowLeft, Modifiers::SHIFT);
    assert_eq!(chosen(&h), Some(range((1, 4), (0, 1))));
}

/// ⌘A in a cell chooses every cell at once; Escape then selects the table alone, and another one
/// nothing.
#[test]
fn select_all_in_a_cell_chooses_every_cell() {
    let mut h = selected();
    click_in(&mut h, SIX, Modifiers::NONE);
    press_key(&mut h, Key::A, Modifiers::COMMAND);
    assert_eq!(chosen(&h), Some(range((0, 4), (0, 4))));
    press_key(&mut h, Key::Escape, Modifiers::NONE);
    assert_eq!((edited(&h), chosen(&h)), (None, None));
    assert_eq!(h.state().canvas.edit.selected, [table()]);
    press_key(&mut h, Key::Escape, Modifiers::NONE);
    assert!(h.state().canvas.edit.selected.is_empty());
}

/// Tab goes into the first of the cells chosen, whichever they were chosen from, its words
/// selected; Enter empties it and puts the caret in it.
#[test]
fn tab_and_enter_go_into_the_first_of_the_cells_chosen() {
    let mut h = selected();
    choose(&mut h, SEVEN, SIX);
    press_key(&mut h, Key::Tab, Modifiers::NONE);
    assert_eq!(edited_at(&h), Some((SIX, span(0, 14))));
    assert_eq!(chosen(&h), None);

    choose(&mut h, SEVEN, SIX);
    press_key(&mut h, Key::Enter, Modifiers::NONE);
    assert_eq!(told(&mut h), [words(SIX), replaced(SIX, span(0, 14), "")]);
    assert_eq!(edited(&h), Some(SIX));
}

/// An arrow key goes from the cells chosen, whichever they were chosen from, into the cell beside
/// their first row or column, its words selected: ← into the first of them, and ↓ and → into the
/// last where the table ends.
#[test]
fn an_arrow_key_with_cells_chosen_goes_to_the_cell_beside_them() {
    for (from, to) in [(SIX, SEVEN), (SEVEN, SIX)] {
        let mut h = selected();
        let mut goes = |key, cell, characters| {
            choose(&mut h, from, to);
            press_key(&mut h, key, Modifiers::NONE);
            assert_eq!(edited_at(&h), Some((cell, span(0, characters))), "{key:?}");
            assert_eq!(chosen(&h), None);
        };
        goes(Key::ArrowLeft, SIX, 14);
        goes(Key::ArrowRight, EIGHT, 5);
        goes(Key::ArrowUp, FOUR, 4);
        goes(Key::ArrowDown, SEVEN, 5);
    }
}

/// The words `range` of the cell over `cell` written as `text`.
fn replaced(cell: (usize, usize), range: TextSpan, text: &str) -> Intent {
    Intent::Replace {
        key: table(),
        cell: Some(cell),
        range,
        text: text.into(),
        steps: None,
    }
}

/// What is typed or composed over cells chosen stands in place of the words of the first of them
/// and leaves the others as they are; over the table alone it goes after its first cell's words.
#[test]
fn what_is_typed_over_cells_stands_in_place_of_the_words_of_the_first() {
    let mut h = selected();
    choose(&mut h, SEVEN, SIX);
    press_key(&mut h, Key::Escape, Modifiers::NONE);
    assert_eq!(told(&mut h), [Intent::Cells(None)]);
    h.event(Event::Text("x".into()));
    h.run();
    assert_eq!(told(&mut h), [replaced(ACROSS, span(6, 6), "x")]);

    let mut h = selected();
    choose(&mut h, SEVEN, SIX);
    h.event(Event::Text("x".into()));
    h.run();
    assert_eq!(told(&mut h), [replaced(SIX, span(0, 14), "x")]);
    assert_eq!((edited(&h), chosen(&h)), (Some(SIX), None));

    let mut h = selected();
    choose(&mut h, SEVEN, SIX);
    h.event(Event::Ime(ImeEvent::Preedit {
        text: "하".into(),
        active_range_chars: None,
    }));
    h.run();
    assert_eq!((edited(&h), chosen(&h)), (Some(SIX), None));
    assert_eq!(told(&mut h), [], "nothing is asked for before the commit");
    h.event(Event::Ime(ImeEvent::Commit("하".into())));
    h.run();
    let asked = told(&mut h);
    let [
        Intent::Replace {
            cell, range, text, ..
        },
    ] = asked.as_slice()
    else {
        panic!("one edit of the words: {asked:?}");
    };
    assert_eq!(
        (*cell, *range, text.as_str()),
        (Some(SIX), span(0, 14), "하")
    );
}

/// The deck of the table in edit mode, nothing on it selected.
fn unselected() -> Harness<'static, State> {
    let mut h = harness_of(state_of("tests/cells", Mode::Edit, 0, true));
    h.run();
    h
}

/// The screen point just left of the table, right of it with `past`, level with the cell over
/// `at`.
fn beside(h: &Harness<'static, State>, at: (usize, usize), past: bool) -> Pos2 {
    let x = match past {
        true => point_in(h, EIGHT, (1.0, 0.5)).x + 6.0,
        false => point_in(h, FIVE, (0.0, 0.5)).x - 6.0,
    };
    pos2(x, middle(h, at).y)
}

/// The screen point just above the table, under it with `past`, in line with the cell over `at`.
fn over(h: &Harness<'static, State>, at: (usize, usize), past: bool) -> Pos2 {
    let y = match past {
        true => point_in(h, EIGHT, (0.5, 1.0)).y + 6.0,
        false => point_in(h, TWO, (0.5, 0.0)).y - 6.0,
    };
    pos2(middle(h, at).x, y)
}

/// A press beside the table chooses the row there, one above or under it the column, with the
/// merged cells they cut whole, and a drag goes on over the lines it passes. The table need not be
/// selected before.
#[test]
fn a_press_beside_the_table_chooses_a_row_or_a_column_and_a_drag_more_of_them() {
    let mut h = unselected();
    let from = beside(&h, FIVE, false);
    button(&mut h, from, true, Modifiers::NONE);
    let row = range((3, 4), (0, 4));
    assert_eq!(chosen(&h), Some(row.clone()));
    assert_eq!(
        told(&mut h),
        [Intent::Select(vec![table()]), Intent::Cells(Some(row))]
    );
    // Up to the row of 「Four」, which 「Down」 and 「Both」 stand over with the one before it.
    let to = beside(&h, FOUR, false);
    drag_to(&mut h, to);
    assert_eq!(chosen(&h), Some(range((1, 4), (0, 4))));
    let back = beside(&h, FIVE, false);
    drag_to(&mut h, back);
    assert_eq!(chosen(&h), Some(range((3, 4), (0, 4))));
    button(&mut h, back, false, Modifiers::NONE);
    let away = middle(&h, THREE);
    drag_to(&mut h, away);
    assert_eq!(chosen(&h), Some(range((3, 4), (0, 4))));

    let from = beside(&h, TWO, true);
    button(&mut h, from, true, Modifiers::NONE);
    button(&mut h, from, false, Modifiers::NONE);
    assert_eq!(chosen(&h), Some(range((0, 1), (0, 4))));

    let from = over(&h, SIX, true);
    button(&mut h, from, true, Modifiers::NONE);
    assert_eq!(
        chosen(&h),
        Some(range((0, 4), (0, 2))),
        "「Across」 stands over the first column too"
    );
    let to = over(&h, SEVEN, true);
    drag_to(&mut h, to);
    assert_eq!(chosen(&h), Some(range((0, 4), (0, 4))));
    button(&mut h, to, false, Modifiers::NONE);

    let from = over(&h, TWO, false);
    button(&mut h, from, true, Modifiers::NONE);
    button(&mut h, from, false, Modifiers::NONE);
    assert_eq!(chosen(&h), Some(range((0, 4), (2, 4))));
}

/// A press at the start of a cell selects all of its words, whatever was selected before; the
/// words stay selected while the pointer is moved within the cell, and a drag into another one
/// chooses the cells.
#[test]
fn a_press_at_the_start_of_a_cell_selects_all_of_its_words() {
    let mut h = unselected();
    let start = |h: &Harness<'static, State>, at| point_in(h, at, (0.0, 0.5)) + vec2(4.0, 0.0);
    let from = start(&h, SIX);
    button(&mut h, from, true, Modifiers::NONE);
    assert_eq!(edited_at(&h), Some((SIX, span(0, 14))));
    assert_eq!(told(&mut h), [Intent::Select(vec![table()]), words(SIX)]);
    let within = middle(&h, SIX);
    drag_to(&mut h, within);
    assert_eq!(edited_at(&h), Some((SIX, span(0, 14))));
    let to = middle(&h, SEVEN);
    drag_to(&mut h, to);
    assert_eq!(
        (edited(&h), chosen(&h)),
        (None, Some(range((3, 4), (1, 3))))
    );
    button(&mut h, to, false, Modifiers::NONE);

    // From words edited in another cell, and with nothing dragged.
    click_in(&mut h, ONE, Modifiers::NONE);
    let from = start(&h, EIGHT);
    button(&mut h, from, true, Modifiers::NONE);
    button(&mut h, from, false, Modifiers::NONE);
    assert_eq!(edited_at(&h), Some((EIGHT, span(0, 5))));
}

/// The pointer shows what a press takes: the row or the column beside it, or the words of the
/// cell it stands at the start of. Over an element drawn on the table, and away from the table, it
/// keeps its own shape, and a press takes that element.
#[test]
fn the_pointer_shows_what_a_press_beside_the_words_takes() {
    let mut h = unselected();
    let shape = |h: &mut Harness<'static, State>, at: Pos2| {
        h.hover_at(at);
        h.run();
        h.output().platform_output.cursor_icon
    };
    let places = [
        (beside(&h, FIVE, false), CursorIcon::ResizeEast),
        (beside(&h, TWO, true), CursorIcon::ResizeWest),
        (over(&h, TWO, false), CursorIcon::ResizeSouth),
        (over(&h, SIX, true), CursorIcon::ResizeNorth),
        (
            point_in(&h, SIX, (0.0, 0.5)) + vec2(4.0, 0.0),
            CursorIcon::ResizeNorthEast,
        ),
        (
            beside(&h, FIVE, false) - vec2(12.0, 0.0),
            CursorIcon::Default,
        ),
        (beside(&h, EIGHT, true), CursorIcon::Default),
    ];
    for (at, expected) in places {
        assert_eq!(shape(&mut h, at), expected, "{at:?}");
    }
    let covered = beside(&h, EIGHT, true);
    button(&mut h, covered, true, Modifiers::NONE);
    button(&mut h, covered, false, Modifiers::NONE);
    assert_eq!(
        h.state().canvas.edit.selected,
        [NodeKey::new("cells/1").unwrap()]
    );
    assert_eq!(chosen(&h), None);

    // The shape a drag began with stays while it goes on.
    let from = beside(&h, FIVE, false);
    button(&mut h, from, true, Modifiers::NONE);
    let to = middle(&h, THREE);
    assert_eq!(shape(&mut h, to), CursorIcon::ResizeEast);
}
