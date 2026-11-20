//! The colour picker's answers: a drag over the square answers each changed colour and writes
//! no texture, a drag along the strip writes the square's once a frame, the fields take a
//! pasted `#RGB`, `#RRGGBB` and `RRGGBB`, 「현재」 returns to the colour it opened at, a recent
//! colour is taken, and 「확인」 or Return commit while 「취소」, Escape and a press outside drop.
#![cfg(not(target_arch = "wasm32"))]

mod common;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use egui::accesskit::Role;
use egui::epaint::textures::TexturesDelta;
use egui::{
    Color32, Context, Event, FullOutput, Key, Modifiers, PointerButton, Pos2, Rect, TextureId, vec2,
};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, TestRenderer};
use image::RgbaImage;
use slideglance_font::AppFonts;
use slideglance_l10n::{Key as MessageKey, Language, Localizer};
use slideglance_look::widgets::{ColorPicker, PickerAnswer, PickerState};
use slideglance_look::{Look, keys};

const START: Color32 = Color32::from_rgb(0x4F, 0x81, 0xBD);
const RECENT: [Color32; 2] = [
    Color32::from_rgb(0xFF, 0x26, 0x00),
    Color32::from_rgb(0x00, 0x80, 0x00),
];

struct State {
    look: Look,
    l10n: Localizer,
    app: Arc<AppFonts>,
    ready: bool,
    picker: PickerState,
    answers: Vec<PickerAnswer>,
}

/// A renderer that draws nothing and counts the textures each frame writes (made or written
/// again) besides the font atlas, one entry a frame.
struct Counting(Rc<RefCell<Vec<usize>>>);

impl TestRenderer for Counting {
    fn handle_delta(&mut self, delta: &mut TexturesDelta) {
        let written = delta
            .set
            .iter()
            .filter(|(id, _)| **id != TextureId::default())
            .count();
        self.0.borrow_mut().push(written);
        delta.set.clear();
        delta.free.clear();
    }

    fn render(&mut self, _: &Context, _: &FullOutput) -> Result<RgbaImage, String> {
        Err("the counting renderer draws nothing".to_owned())
    }
}

fn harness() -> Harness<'static, State> {
    harness_counting(Rc::default())
}

fn harness_counting(writes: Rc<RefCell<Vec<usize>>>) -> Harness<'static, State> {
    let state = State {
        look: Look::new(),
        l10n: common::localizer(Language::Korean),
        app: common::app_fonts(),
        ready: false,
        picker: PickerState::new(START),
        answers: Vec::new(),
    };
    let mut h = Harness::builder()
        .with_size(vec2(400.0, 520.0))
        .renderer(Counting(writes))
        .build_ui_state(
            |ui, s: &mut State| {
                if !s.ready {
                    let app = Arc::clone(&s.app);
                    s.look.set_fonts(ui.ctx(), &app, Language::Korean);
                    s.look.apply(ui.ctx());
                    s.ready = true;
                }
                let recent: Vec<_> = RECENT
                    .iter()
                    .map(|c| (*c, common::copy(&s.l10n, "w-notes-pane")))
                    .collect();
                let title = common::copy(&s.l10n, "w-notes-pane");
                if let Some(answer) = ColorPicker::new(&s.look, &s.l10n, &mut s.picker, title)
                    .recent(&recent)
                    .show(ui.ctx(), Pos2::new(10.0, 10.0))
                {
                    s.answers.push(answer);
                }
            },
            state,
        );
    h.run();
    h
}

/// The place of the node named `id`'s text in the role `role`.
fn place(h: &Harness<'_, State>, id: &'static str, role: Role) -> Rect {
    let name = h.state().l10n.text(look_key(id));
    h.get_all_by_label(name.as_str())
        .find(|n| n.accesskit_node().role() == role)
        .unwrap_or_else(|| panic!("no {role:?} named {}", name.as_str()))
        .rect()
}

/// The look's key `id`.
fn look_key(id: &'static str) -> MessageKey {
    match id {
        "square" => keys::LOOK_PICKER_SQUARE,
        "hue" => keys::LOOK_PICKER_HUE,
        "hex" => keys::LOOK_PICKER_HEX,
        "current" => keys::LOOK_PICKER_CURRENT,
        "ok" => keys::LOOK_PICKER_OK,
        _ => keys::LOOK_PICKER_CANCEL,
    }
}

fn pointer(h: &mut Harness<'_, State>, pos: Pos2, pressed: Option<bool>) {
    h.input_mut().events.push(Event::PointerMoved(pos));
    if let Some(pressed) = pressed {
        h.input_mut().events.push(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    h.step();
}

fn key(h: &mut Harness<'_, State>, key: Key, modifiers: Modifiers) {
    h.input_mut().events.push(Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    });
    h.step();
    h.input_mut().events.push(Event::Key {
        key,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers,
    });
    h.step();
}

fn press(h: &mut Harness<'_, State>, at: Pos2) {
    pointer(h, at, Some(true));
    pointer(h, at, Some(false));
}

/// The textures the frame just drawn wrote.
fn written(writes: &Rc<RefCell<Vec<usize>>>) -> usize {
    writes.borrow().last().copied().unwrap_or_default()
}

#[test]
fn a_drag_over_the_square_answers_each_colour_and_writes_no_texture() {
    let writes = Rc::default();
    let mut h = harness_counting(Rc::clone(&writes));
    let square = place(&h, "square", Role::Slider);
    let y = square.center().y;
    pointer(&mut h, Pos2::new(square.left() + 10.0, y), Some(true));
    h.state_mut().answers.clear();
    let mut seen = Vec::new();
    for step in 1..=8 {
        let x = square.left() + 10.0 + step as f32 * 20.0;
        pointer(&mut h, Pos2::new(x, y), None);
        seen.push(written(&writes));
    }
    pointer(&mut h, Pos2::new(square.right() - 10.0, y), Some(false));
    assert!(
        seen.iter().all(|n| *n == 0),
        "a drag over the square wrote textures: {seen:?}"
    );
    let changed: Vec<_> = h
        .state()
        .answers
        .iter()
        .filter(|a| matches!(a, PickerAnswer::Changed(_)))
        .collect();
    assert_eq!(changed.len(), 8, "{:?}", h.state().answers);
    // Saturation rises to the right at one hue: the last colour is the most saturated.
    let PickerAnswer::Changed(last) = changed[7] else {
        unreachable!()
    };
    assert!(last.b() > last.r(), "{last:?}");
    assert_ne!(h.state().picker.color(), START);
}

#[test]
fn a_drag_along_the_strip_writes_the_squares_texture_once_a_frame() {
    let writes = Rc::default();
    let mut h = harness_counting(Rc::clone(&writes));
    let strip = place(&h, "hue", Role::Slider);
    let x = strip.center().x;
    pointer(&mut h, Pos2::new(x, strip.top() + 5.0), Some(true));
    let mut seen = Vec::new();
    for step in 1..=5 {
        pointer(
            &mut h,
            Pos2::new(x, strip.top() + 5.0 + step as f32 * 20.0),
            None,
        );
        seen.push(written(&writes));
    }
    pointer(&mut h, Pos2::new(x, strip.top() + 110.0), Some(false));
    assert_eq!(seen, vec![1; 5], "one texture written a frame");
}

#[test]
fn the_hex_field_takes_the_three_pasted_forms() {
    for (pasted, expected) in [
        ("#ABC", Color32::from_rgb(0xAA, 0xBB, 0xCC)),
        ("#12ab34", Color32::from_rgb(0x12, 0xAB, 0x34)),
        ("12AB34", Color32::from_rgb(0x12, 0xAB, 0x34)),
    ] {
        let mut h = harness();
        let field = place(&h, "hex", Role::TextInput);
        press(&mut h, field.center());
        key(&mut h, Key::A, Modifiers::COMMAND);
        h.input_mut().events.push(Event::Paste(pasted.into()));
        h.step();
        h.step();
        assert_eq!(h.state().picker.color(), expected, "{pasted}");
        assert_eq!(
            h.state().answers.last(),
            Some(&PickerAnswer::Changed(expected)),
            "{pasted}"
        );
    }
}

#[test]
fn current_returns_to_the_opening_colour_and_a_recent_colour_is_taken() {
    let mut h = harness();
    let square = place(&h, "square", Role::Slider);
    press(&mut h, square.left_top() + vec2(5.0, 5.0));
    assert_ne!(h.state().picker.color(), START);
    let current = place(&h, "current", Role::Button);
    press(&mut h, current.center());
    assert_eq!(h.state().picker.color(), START);
    assert_eq!(
        h.state().answers.last(),
        Some(&PickerAnswer::Changed(START))
    );
    let recent = h
        .get_all_by_role(Role::RadioButton)
        .next()
        .expect("the recent colours are drawn")
        .rect();
    press(&mut h, recent.center());
    assert_eq!(h.state().picker.color(), RECENT[0]);
    assert_eq!(
        h.state().answers.last(),
        Some(&PickerAnswer::Changed(RECENT[0]))
    );
}

#[test]
fn ok_and_return_commit_while_cancel_escape_and_a_press_outside_drop() {
    let mut h = harness();
    let ok = place(&h, "ok", Role::Button);
    press(&mut h, ok.center());
    assert_eq!(
        h.state().answers.last(),
        Some(&PickerAnswer::Commit(START)),
        "an unchanged 확인 commits the opening colour"
    );
    let mut h = harness();
    key(&mut h, Key::Enter, Modifiers::NONE);
    assert_eq!(h.state().answers.last(), Some(&PickerAnswer::Commit(START)));
    let mut h = harness();
    let cancel = place(&h, "cancel", Role::Button);
    press(&mut h, cancel.center());
    assert_eq!(h.state().answers.last(), Some(&PickerAnswer::Cancel));
    let mut h = harness();
    key(&mut h, Key::Escape, Modifiers::NONE);
    assert_eq!(h.state().answers.last(), Some(&PickerAnswer::Cancel));
    let mut h = harness();
    press(&mut h, Pos2::new(395.0, 515.0));
    assert_eq!(h.state().answers.first(), Some(&PickerAnswer::Cancel));
}
