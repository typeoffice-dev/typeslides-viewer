//! An input method's composition in the text field, the one input widget of both apps: the
//! composing text is shown and is no value until it is committed, so the owner sees one change a
//! commit whatever the number of composing keys (the find field searches once a syllable, not
//! once a jamo); Escape, Enter, a press in the field and keyboard focus moving to another field
//! end it with its text kept, as `slideglance_compose::Trigger::ending` says, and ask the platform
//! to drop its own copy; the input method's commit of a text the field already kept is not
//! written twice. The frames are the shapes macOS (winit) and Chrome (eframe's text agent) send,
//! as recorded for the canvas (`slideglance-editor` crates/slideglance-ui/tests/ime).
#![cfg(not(target_arch = "wasm32"))]

mod common;

use std::sync::Arc;

use egui::{Event, ImeEvent, Key, Modifiers, PointerButton, Pos2, Rect, Theme, vec2};
use egui_kittest::Harness;
use slideglance_font::AppFonts;
use slideglance_l10n::{Language, Localizer};
use slideglance_look::Look;
use slideglance_look::widgets::TextField;

struct State {
    look: Look,
    l10n: Localizer,
    app: Arc<AppFonts>,
    ready: bool,
    first: String,
    second: String,
    /// The frames the first field answered changed in.
    changes: usize,
    /// The first field's and the second's rectangles as last drawn.
    rects: [Rect; 2],
    focus_first: bool,
    /// Whether the first field is drawn this frame.
    show_first: bool,
    /// Whether a row of another field stands above the first one this frame.
    row_above: bool,
    above: String,
    /// The lines of the first field: one for a one-line field.
    rows: usize,
}

fn harness(first: &str) -> Harness<'static, State> {
    harness_of(first, 1)
}

/// The fields with the first one `rows` lines high.
fn harness_of(first: &str, rows: usize) -> Harness<'static, State> {
    let state = State {
        look: Look::new(),
        l10n: common::localizer(Language::Korean),
        app: common::app_fonts(),
        ready: false,
        first: first.to_owned(),
        second: String::new(),
        changes: 0,
        rects: [Rect::NOTHING; 2],
        focus_first: true,
        show_first: true,
        row_above: false,
        above: String::new(),
        rows,
    };
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(600.0, 120.0))
        .build_ui_state(
            |ui, s: &mut State| {
                if !s.ready {
                    let app = Arc::clone(&s.app);
                    s.look.set_fonts(ui.ctx(), &app, Language::Korean);
                    s.look.apply(ui.ctx());
                    s.ready = true;
                }
                // The fields share one parent, as the fields of a pane or a dialog do; each is
                // told apart by its name.
                let name = common::copy(&s.l10n, "w-find");
                if s.row_above {
                    let other = common::copy(&s.l10n, "w-password");
                    ui.add(TextField::new(&s.look, &mut s.above, other, 240.0));
                }
                if s.show_first {
                    let first = ui
                        .add(TextField::new(&s.look, &mut s.first, name, 240.0).multiline(s.rows));
                    if std::mem::take(&mut s.focus_first) {
                        first.request_focus();
                    }
                    if first.changed() {
                        s.changes += 1;
                    }
                    s.rects[0] = first.rect;
                }
                let file = common::copy(&s.l10n, "w-pdf-file-name");
                let second = ui.add(TextField::new(&s.look, &mut s.second, file, 240.0));
                s.rects[1] = second.rect;
            },
            state,
        );
    h.run();
    h
}

/// Delivers `events` as the events of one frame.
fn frame(h: &mut Harness<'static, State>, events: impl IntoIterator<Item = Event>) {
    h.input_mut().events.extend(events);
    h.run();
}

fn preedit(text: &str) -> Event {
    Event::Ime(ImeEvent::Preedit {
        text: text.into(),
        active_range_chars: None,
    })
}

fn commit(text: &str) -> Event {
    Event::Ime(ImeEvent::Commit(text.into()))
}

fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

fn press(h: &mut Harness<'static, State>, at: Pos2) {
    h.hover_at(at);
    h.run();
    for pressed in [true, false] {
        frame(
            h,
            [Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }],
        );
    }
}

fn interrupted(h: &Harness<'static, State>) -> bool {
    h.output()
        .platform_output
        .ime
        .is_some_and(|ime| ime.should_interrupt_composition)
}

/// 한글 typed in two-set Korean as macOS sends it: a syllable's commit comes in the frame of the
/// key that starts the next one.
#[test]
fn a_composition_is_no_value_until_it_is_committed() {
    let mut h = harness("분기 ");
    for text in ["ㅎ", "하", "한"] {
        frame(&mut h, [preedit(text)]);
        assert_eq!(h.state().first, "분기 ", "{text}: no value yet");
    }
    frame(
        &mut h,
        [preedit(""), commit("한"), preedit(""), preedit("ㄱ")],
    );
    assert_eq!(h.state().first, "분기 한");
    for text in ["그", "글"] {
        frame(&mut h, [preedit(text)]);
        assert_eq!(h.state().first, "분기 한", "{text}");
    }
    frame(
        &mut h,
        [preedit("글 "), preedit(""), commit("글 "), preedit("")],
    );
    assert_eq!(h.state().first, "분기 한글 ");
    // Seven composing keys, two commits: the owner saw two changes.
    assert_eq!(h.state().changes, 2);
}

/// ⌥E, then X, a letter the accent does not go on, then a space, as macOS sends them (recorded:
/// `slideglance-editor` crates/slideglance-ui/tests/ime/macos/abc-dead-key-x.jsonl): the accent
/// is committed and the X key then comes with the text ´x, the accent in front of the letter.
/// The field writes the accent once.
#[test]
fn a_dead_key_before_a_letter_it_does_not_take_writes_the_accent_once() {
    let mut h = harness("분기 ");
    frame(&mut h, [preedit("´")]);
    assert_eq!(h.state().first, "분기 ", "no value yet");
    frame(
        &mut h,
        [
            preedit(""),
            commit("´"),
            key(Key::X),
            Event::Text("´x".into()),
        ],
    );
    frame(&mut h, [key(Key::Space), Event::Text(" ".into())]);
    assert_eq!(h.state().first, "분기 ´x ");
}

/// Chrome sends the commit alone, after the last preedit; Safari's page empties a composition
/// with an empty commit.
#[test]
fn a_web_commit_is_one_change_and_an_empty_commit_drops_the_composition() {
    let mut h = harness("");
    frame(&mut h, [preedit("ㅎ")]);
    frame(&mut h, [preedit("한")]);
    frame(&mut h, [commit("한")]);
    assert_eq!(h.state().first, "한");
    frame(&mut h, [preedit("ㄱ")]);
    frame(&mut h, [commit("")]);
    assert_eq!(h.state().first, "한");
    frame(&mut h, [Event::Text("a".into())]);
    assert_eq!(
        h.state().first,
        "한a",
        "the composition left nothing behind"
    );
    assert_eq!(h.state().changes, 2);
}

#[test]
fn escape_ends_the_composition_with_its_text_kept_and_a_later_commit_is_not_written_twice() {
    let mut h = harness("");
    frame(&mut h, [preedit("한")]);
    frame(&mut h, [key(Key::Escape)]);
    assert_eq!(h.state().first, "한", "Escape keeps it");
    // The input method commits what it held once it hears of it: written once.
    h.state_mut().focus_first = true;
    h.run();
    frame(&mut h, [commit("한")]);
    assert_eq!(h.state().first, "한");
}

#[test]
fn a_commit_with_enter_in_one_frame_is_the_value_the_enter_reads() {
    let mut h = harness("");
    frame(&mut h, [preedit("한")]);
    frame(
        &mut h,
        [preedit(""), commit("한"), preedit(""), key(Key::Enter)],
    );
    assert_eq!(h.state().first, "한");
}

#[test]
fn a_press_in_the_field_ends_the_composition_where_it_stands() {
    let mut h = harness("분기");
    frame(&mut h, [preedit("한")]);
    let rect = h.state().rects[0];
    press(&mut h, Pos2::new(rect.left() + 8.0, rect.center().y));
    assert_eq!(h.state().first, "분기한", "kept where it stood");
    // An input method that still held the syllable commits it at its next event, as winit
    // without the discard and the web's text agent do: it is not written a second time.
    frame(&mut h, [preedit(""), commit("한")]);
    assert_eq!(
        h.state().first,
        "분기한",
        "the input method's commit dropped"
    );
    // What is composed next goes where the press put the cursor, the kept syllable once.
    frame(&mut h, [preedit("ㄱ")]);
    frame(&mut h, [preedit(""), commit("ㄱ")]);
    assert_eq!(
        h.state().first.matches('한').count(),
        1,
        "{}",
        h.state().first
    );
    assert_eq!(h.state().first.chars().count(), 4, "{}", h.state().first);
}

#[test]
fn the_platform_is_asked_to_drop_its_composition_when_the_field_ends_it() {
    let mut h = harness("");
    frame(&mut h, [preedit("한")]);
    assert!(!interrupted(&h));
    let rect = h.state().rects[0];
    let at = Pos2::new(rect.right() - 8.0, rect.center().y);
    h.hover_at(at);
    h.run();
    // One frame only: the frame of the press.
    h.input_mut().events.push(Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    h.step();
    assert!(interrupted(&h), "interrupted in the frame that ended it");
    assert_eq!(h.state().first, "한");
}

#[test]
fn focus_moving_to_another_field_commits_the_composition() {
    let mut h = harness("");
    frame(&mut h, [preedit("한")]);
    let rect = h.state().rects[1];
    press(&mut h, rect.center());
    assert_eq!(h.state().first, "한", "kept in the field it was typed in");
    frame(&mut h, [preedit("가")]);
    frame(&mut h, [preedit(""), commit("가")]);
    assert_eq!(h.state().second, "가");
    assert_eq!(h.state().first, "한");
}

fn select_all() -> Event {
    Event::Key {
        key: Key::A,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    }
}

/// A composition over selected text stands in its place on screen, and the selected text stays
/// the value until the composition is committed; one the input method takes back gives the
/// selection back.
#[test]
fn a_composition_over_a_selection_replaces_it_only_when_committed() {
    let mut h = harness("분기 보고");
    frame(&mut h, [select_all()]);
    for text in ["ㄱ", "가"] {
        frame(&mut h, [preedit(text)]);
        assert_eq!(
            h.state().first,
            "분기 보고",
            "{text}: the selection is still the value"
        );
    }
    assert_eq!(h.state().changes, 0);
    frame(&mut h, [preedit(""), commit("가")]);
    assert_eq!(h.state().first, "가");
    assert_eq!(h.state().changes, 1);
    // Taken back by the input method: the selection again, selected, so a letter replaces it.
    let mut h = harness("분기 보고");
    frame(&mut h, [select_all()]);
    frame(&mut h, [preedit("ㄱ")]);
    frame(&mut h, [preedit("")]);
    assert_eq!(h.state().first, "분기 보고");
    frame(&mut h, [Event::Text("x".into())]);
    assert_eq!(
        h.state().first,
        "x",
        "the selection was given back selected"
    );
}

/// A field that is not drawn while a composition stands (its pane or dialog closed) keeps
/// nothing of it: shown again, it holds the owner's value and nothing of the old composition.
#[test]
fn a_field_drawn_again_after_a_frame_away_holds_no_old_composition() {
    let mut h = harness("");
    frame(&mut h, [preedit("한")]);
    h.state_mut().show_first = false;
    h.run();
    h.state_mut().show_first = true;
    h.state_mut().focus_first = true;
    h.run();
    assert_eq!(h.state().first, "");
    frame(&mut h, [Event::Text("a".into())]);
    assert_eq!(h.state().first, "a");
}

/// A row that appears above a field while it composes (a bar or another field shown above it)
/// leaves the composition in its field: the field is known by its parent and its name, not by
/// where it stands among its siblings.
#[test]
fn a_row_appearing_above_a_composing_field_leaves_the_composition_in_it() {
    let mut h = harness("분기 ");
    frame(&mut h, [preedit("ㅎ")]);
    frame(&mut h, [preedit("한")]);
    h.state_mut().row_above = true;
    h.run();
    assert_eq!(h.state().first, "분기 ", "still composing, no value yet");
    assert_eq!(h.state().above, "", "the row above took nothing");
    frame(&mut h, [preedit(""), commit("한")]);
    assert_eq!(h.state().first, "분기 한");
    assert_eq!(h.state().above, "");
    assert_eq!(h.state().second, "");
}

/// The find field of 「리본과 창 · 찾기 칸의 입력기 조합」: 「매출 」 typed and 「증」 composing,
/// underlined in the field, the value still 「매출 」.
#[test]
fn composing_field_snapshot() {
    let mut h = harness("매출 ");
    for text in ["ㅈ", "즈", "증"] {
        frame(&mut h, [preedit(text)]);
    }
    assert_eq!(h.state().first, "매출 ");
    h.snapshot("text_field_composing");
}

/// A field of several lines (the description of 「대체 텍스트」) reads a 2-Set Korean
/// composition as the one-line field does: no value until a syllable is committed, one change a
/// commit; Return ends the composition with its syllable kept and starts a new line.
#[test]
fn a_field_of_several_lines_composes_as_a_one_line_field_and_return_starts_a_line() {
    let mut h = harness_of("분기 ", 3);
    for text in ["ㅎ", "하", "한"] {
        frame(&mut h, [preedit(text)]);
        assert_eq!(h.state().first, "분기 ", "{text}: no value yet");
    }
    frame(
        &mut h,
        [preedit(""), commit("한"), preedit(""), preedit("ㄱ")],
    );
    assert_eq!(h.state().first, "분기 한");
    for text in ["그", "글"] {
        frame(&mut h, [preedit(text)]);
        assert_eq!(h.state().first, "분기 한", "{text}");
    }
    frame(&mut h, [key(Key::Enter)]);
    assert_eq!(h.state().first, "분기 한글\n");
    assert_eq!(h.state().changes, 2);
}

/// The recorded dead key before a letter it does not take, in a field of several lines: the
/// accent is written once.
#[test]
fn a_field_of_several_lines_writes_a_dead_keys_accent_once() {
    let mut h = harness_of("분기 ", 3);
    frame(&mut h, [preedit("´")]);
    frame(
        &mut h,
        [
            preedit(""),
            commit("´"),
            key(Key::X),
            Event::Text("´x".into()),
        ],
    );
    frame(&mut h, [key(Key::Space), Event::Text(" ".into())]);
    assert_eq!(h.state().first, "분기 ´x ");
}
