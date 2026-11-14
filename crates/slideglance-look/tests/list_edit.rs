//! The sectioned list's editing parts (viewer.md 「공용 패널」 슬라이드 목록 편집 선택): the
//! place a drag over the list answers at each side of a section header, of an empty section
//! and of a folded one, the section places of a dragged section, a section header's menu, the
//! name field a section is renamed in, and a disabled menu row's reason under the pointer.
#![cfg(not(target_arch = "wasm32"))]

mod common;

use std::sync::Arc;

use egui::{Event, Modifiers, PointerButton, Pos2, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use slideglance_font::AppFonts;
use slideglance_l10n::{Language, ScreenText};
use slideglance_look::Look;
use slideglance_look::widgets::{
    ContextRow, HeaderMenu, ListDrag, ListPlace, ListResponse, ListSection, Renamed, SectionName,
    SectionedList,
};

const ROW: f32 = 40.0;

struct State {
    look: Look,
    app: Arc<AppFonts>,
    ready: bool,
    sections: Vec<ListSection>,
    dragging: Option<ListDrag>,
    renaming: Option<usize>,
    name: String,
    rows: Vec<ContextRow>,
    last: ListResponse,
    seen: Vec<ListResponse>,
}

/// The tests' copy `id` in Korean.
fn text(id: &'static str) -> ScreenText {
    common::copy(&common::localizer(Language::Korean), id)
}

/// A list of an unnamed run of 2 rows, 「가」 of 3, 「나」 of none and 「다」 of 2, folded.
fn harness() -> Harness<'static, State> {
    let named = |n: &str, rows| ListSection::named(SectionName::Written(n.into()), rows);
    let state = State {
        look: Look::new(),
        app: common::app_fonts(),
        ready: false,
        sections: vec![
            ListSection::rows(2),
            named("가", 3),
            named("나", 0),
            named("다", 2).collapsed(true),
        ],
        dragging: None,
        renaming: None,
        name: String::new(),
        rows: vec![
            ContextRow {
                text: text("w-section-rename"),
                shortcut: None,
                enabled: true,
                reason: None,
            },
            ContextRow {
                text: text("w-section-up"),
                shortcut: None,
                enabled: false,
                reason: Some(text("w-section-first")),
            },
        ],
        last: ListResponse::default(),
        seen: Vec::new(),
    };
    Harness::builder()
        .with_size(vec2(300.0, 400.0))
        .build_ui_state(
            |ui, s: &mut State| {
                if !s.ready {
                    let app = Arc::clone(&s.app);
                    s.look.set_fonts(ui.ctx(), &app, Language::Korean);
                    s.look.apply(ui.ctx());
                    s.ready = true;
                }
                let rows = s.rows.clone();
                let menu = move |_: usize| rows.clone();
                let mut list = SectionedList::new(&s.look, "edit list", &s.sections, ROW)
                    .dragging(s.dragging)
                    .header_menu(&menu)
                    .headers_drag(true);
                if let Some(section) = s.renaming {
                    list = list.renaming(section, &mut s.name, text("w-section-name"));
                }
                // The list takes the window's top 360 points; below it is outside the list.
                let response = ui
                    .allocate_ui(vec2(300.0, 360.0), |ui| {
                        list.show(ui, |ui, _| {
                            ui.allocate_space(ui.available_size());
                        })
                    })
                    .inner;
                s.seen.push(response.clone());
                s.last = response;
            },
            state,
        )
}

/// Where the header named `name` stands on the screen.
fn header(h: &Harness<'_, State>, name: &str) -> Rect {
    h.get_by_label(name).rect()
}

fn move_to(h: &mut Harness<'_, State>, pos: Pos2) {
    h.input_mut().events.push(Event::PointerMoved(pos));
    h.run_steps(2);
}

fn press(h: &mut Harness<'_, State>, pos: Pos2, button: PointerButton, pressed: bool) {
    h.input_mut().events.push(Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(2);
}

#[test]
fn rows_dragged_over_the_list_drop_at_the_side_of_each_header_they_stand_on() {
    let mut h = harness();
    h.run();
    let a = header(&h, "가");
    let b = header(&h, "나");
    let c = header(&h, "다");
    h.state_mut().dragging = Some(ListDrag::Rows);
    let x = a.center().x;
    let at = |y: f32| Pos2::new(x, y);
    let cases = [
        // Over the first row of the unnamed run, and past its middle.
        (
            at(a.top() - 2.0 * ROW + 5.0),
            ListPlace::Row { section: 0, row: 0 },
        ),
        (
            at(a.top() - ROW - 15.0),
            ListPlace::Row { section: 0, row: 1 },
        ),
        // The first half of a header is after the run before it; the second before its rows.
        (at(a.top() + 2.0), ListPlace::Row { section: 0, row: 2 }),
        (at(a.bottom() - 2.0), ListPlace::Row { section: 1, row: 0 }),
        (
            at(a.bottom() + ROW * 1.4),
            ListPlace::Row { section: 1, row: 1 },
        ),
        // An empty section takes rows on its header's second half.
        (at(b.top() + 2.0), ListPlace::Row { section: 1, row: 3 }),
        (at(b.bottom() - 2.0), ListPlace::Row { section: 2, row: 0 }),
        // A folded section takes them after its last row, wherever its header is met.
        (at(c.top() + 2.0), ListPlace::Row { section: 3, row: 2 }),
        (at(c.bottom() - 2.0), ListPlace::Row { section: 3, row: 2 }),
    ];
    for (pos, place) in cases {
        move_to(&mut h, pos);
        assert_eq!(h.state().last.drop, Some(place), "{pos:?}");
    }
    // A dragged section drops between sections only.
    h.state_mut().dragging = Some(ListDrag::Section(1));
    move_to(&mut h, at(b.top() + 2.0));
    assert_eq!(h.state().last.drop, Some(ListPlace::Section(2)));
    move_to(&mut h, at(a.top() - 2.0 * ROW + 5.0));
    assert_eq!(h.state().last.drop, Some(ListPlace::Section(0)));
    move_to(&mut h, at(c.bottom() - 2.0));
    assert_eq!(h.state().last.drop, Some(ListPlace::Section(4)));
    // Let go outside the list, nothing is dropped.
    h.state_mut().dragging = Some(ListDrag::Rows);
    move_to(&mut h, at(390.0));
    assert_eq!(h.state().last.drop, None, "outside the list");
    // Nothing dragged, nothing dropped; the release of the pointer is told.
    h.state_mut().dragging = None;
    move_to(&mut h, at(a.center().y));
    assert_eq!(h.state().last.drop, None);
    press(&mut h, at(a.center().y), PointerButton::Primary, true);
    h.state_mut().seen.clear();
    press(&mut h, at(a.center().y), PointerButton::Primary, false);
    assert!(h.state().seen.iter().any(|r| r.released));
}

#[test]
fn a_section_header_answers_its_menu_and_starts_a_drag() {
    let mut h = harness();
    h.run();
    let a = header(&h, "가");
    h.state_mut().seen.clear();
    press(&mut h, a.center(), PointerButton::Secondary, true);
    press(&mut h, a.center(), PointerButton::Secondary, false);
    let opened = h.state().seen.iter().find_map(|r| r.header_menu);
    assert_eq!(
        opened,
        Some(HeaderMenu {
            section: 1,
            row: None
        })
    );
    // The disabled row tells why under the pointer and is not answered when pressed.
    let row = h.get_by_label("위로 섹션 이동").rect();
    move_to(&mut h, row.center());
    h.run_steps(30);
    assert!(
        h.query_by_label("첫 섹션입니다").is_some(),
        "no reason shown"
    );
    // The enabled row is answered with the section.
    let rename = h.get_by_label("섹션 이름 바꾸기").rect();
    h.state_mut().seen.clear();
    press(&mut h, rename.center(), PointerButton::Primary, true);
    press(&mut h, rename.center(), PointerButton::Primary, false);
    let chosen = h.state().seen.iter().find_map(|r| r.header_menu);
    assert_eq!(
        chosen,
        Some(HeaderMenu {
            section: 1,
            row: Some(0)
        })
    );
    // A drag started on the header is answered.
    h.state_mut().seen.clear();
    press(&mut h, a.center(), PointerButton::Primary, true);
    for dy in [4.0, 12.0, 30.0] {
        move_to(&mut h, a.center() + vec2(0.0, dy));
    }
    assert!(
        h.state().seen.iter().any(|r| r.header_drag == Some(1)),
        "no drag started"
    );
    press(
        &mut h,
        a.center() + vec2(0.0, 30.0),
        PointerButton::Primary,
        false,
    );
}

#[test]
fn a_section_s_name_field_takes_the_keyboard_and_ends_with_return_or_escape() {
    for (key, ends) in [
        (egui::Key::Enter, Renamed::Done),
        (egui::Key::Escape, Renamed::Cancelled),
    ] {
        let mut h = harness();
        h.state_mut().renaming = Some(1);
        h.state_mut().name = "가".into();
        h.run();
        let field = h.get_by_label("섹션 이름");
        assert!(field.is_focused(), "the field takes the keyboard");
        h.input_mut().events.push(Event::Text("나다".into()));
        h.run_steps(2);
        assert_eq!(h.state().name, "가나다");
        h.state_mut().seen.clear();
        h.input_mut().events.push(Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        });
        h.run_steps(2);
        let ended = h.state().seen.iter().find_map(|r| r.renamed);
        assert_eq!(ended, Some(ends), "{key:?}");
    }
}
