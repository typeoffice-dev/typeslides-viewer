//! The one message bar host and the one dialog host: each holds one thing whatever is posted
//! or opened, hands back the app's own value for what the user pressed, and lets go of it then.
#![cfg(not(target_arch = "wasm32"))]

mod common;

use std::sync::Arc;

use egui::{Key as EguiKey, Role, Theme, Ui, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use slideglance_font::AppFonts;
use slideglance_l10n::{Key, Language, Localizer};
use slideglance_look::Look;
use slideglance_look::widgets::{
    Bar, BarOutcome, Checkbox, DialogButton, DialogHost, DialogKind, DialogOutcome, DialogSpec,
    Label, MessageHost, MessageKind,
};

use common::copy;

/// What the bars' buttons mean to the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Fetch,
    Later,
}

/// The dialog the app opens: what it edits.
#[derive(Clone, Debug, PartialEq)]
struct Export {
    hidden: bool,
    asked: u32,
}

struct State {
    look: Look,
    app: Arc<AppFonts>,
    l10n: Localizer,
    bars: MessageHost<Action>,
    dialogs: DialogHost<Export>,
    bar_outcomes: Vec<BarOutcome<Action>>,
    dialog_outcomes: Vec<DialogOutcome<Export>>,
}

fn fetch_bar() -> Bar<Action> {
    Bar::new(MessageKind::Info, Key::message("w-fetch-fonts"))
        .primary_action(Key::message("w-fetch"), Action::Fetch)
        .action(Key::message("w-later"), Action::Later)
        .closable()
}

fn draw(ui: &mut Ui, s: &mut State) {
    if s.look.fonts().is_none() {
        let app = Arc::clone(&s.app);
        s.look.set_fonts(ui.ctx(), &app, Language::Korean);
    }
    s.look.apply_once(ui.ctx());
    if let Some(outcome) = s.bars.show(ui, &s.look, &s.l10n) {
        s.bar_outcomes.push(outcome);
    }
    let (look, l10n) = (&s.look, &s.l10n);
    let outcome = s.dialogs.show(
        ui.ctx(),
        look,
        |_| DialogSpec {
            title: copy(l10n, "w-export"),
            kind: DialogKind::Standard,
            buttons: vec![
                DialogButton::secondary(copy(l10n, "w-cancel")),
                DialogButton::primary(copy(l10n, "w-export-button")),
            ],
        },
        |dialog, ui| {
            dialog.asked += 1;
            ui.add(Checkbox::new(
                look,
                &mut dialog.hidden,
                copy(l10n, "w-pdf-hidden"),
            ));
        },
    );
    if let Some(outcome) = outcome {
        s.dialog_outcomes.push(outcome);
    }
}

fn harness() -> Harness<'static, State> {
    let state = State {
        look: Look::new(),
        app: common::app_fonts(),
        l10n: common::localizer(Language::Korean),
        bars: MessageHost::default(),
        dialogs: DialogHost::default(),
        bar_outcomes: Vec::new(),
        dialog_outcomes: Vec::new(),
    };
    Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(1000.0, 500.0))
        .build_ui_state(draw, state)
}

/// Posting a bar any number of times shows one, the last; opening a dialog any number of
/// times holds one, the last.
#[test]
fn the_hosts_hold_one_bar_and_one_dialog_however_many_come() {
    let mut bars: MessageHost<Action> = MessageHost::default();
    let mut dialogs: DialogHost<Export> = DialogHost::default();
    for asked in 0..1000 {
        bars.post(fetch_bar());
        dialogs.open(Export {
            hidden: false,
            asked,
        });
    }
    assert_eq!(bars.shown(), Some(&fetch_bar()));
    assert_eq!(dialogs.current().map(|d| d.asked), Some(999));
    bars.clear();
    dialogs.close();
    assert!(bars.shown().is_none() && dialogs.current().is_none());
}

/// A press on a bar's button answers the action it means and takes the bar away; the close
/// button answers that it was closed.
#[test]
fn a_bar_answers_the_action_pressed_and_goes() {
    let mut h = harness();
    h.state_mut().bars.post(fetch_bar());
    h.run();
    h.get_by_label("받기").click();
    h.run();
    assert_eq!(h.state().bar_outcomes, [BarOutcome::Action(Action::Fetch)]);
    assert!(h.state().bars.shown().is_none());
    assert!(h.query_by_label("받기").is_none(), "the bar is gone");

    h.state_mut().bars.post(fetch_bar());
    h.run();
    h.get_by_label("닫기").click();
    h.run();
    assert_eq!(
        h.state().bar_outcomes,
        [BarOutcome::Action(Action::Fetch), BarOutcome::Closed]
    );
}

/// The bar's text follows the UI language from the next frame: the host keeps its key.
#[test]
fn a_bar_is_written_again_in_the_language_switched_to() {
    let mut h = harness();
    h.state_mut().bars.post(fetch_bar());
    h.run();
    assert!(h.query_by_label("받기").is_some());
    h.state_mut().l10n.set_language(Language::English);
    h.run();
    assert!(h.query_by_label("받기").is_none());
    assert!(h.query_by_label("Download").is_some());
}

/// A press on a dialog's button answers its index with the dialog as the body left it, and
/// closes it; Esc dismisses it.
#[test]
fn a_dialog_answers_the_button_pressed_with_what_it_edited() {
    let mut h = harness();
    h.state_mut().dialogs.open(Export {
        hidden: false,
        asked: 0,
    });
    h.run();
    h.get_by_label("숨긴 슬라이드 포함 (슬라이드 1개)").click();
    h.run();
    h.get_by_label("내보내기").click();
    h.run();
    let outcomes = &h.state().dialog_outcomes;
    assert_eq!(outcomes.len(), 1);
    match &outcomes[0] {
        DialogOutcome::Pressed(dialog, index) => {
            assert_eq!(*index, 1);
            assert!(dialog.hidden, "the body's change reaches the answer");
        }
        other => panic!("{other:?}"),
    }
    assert!(h.state().dialogs.current().is_none());

    h.state_mut().dialogs.open(Export {
        hidden: false,
        asked: 0,
    });
    h.run();
    h.key_press(EguiKey::Escape);
    h.run();
    assert!(matches!(
        h.state().dialog_outcomes.last(),
        Some(DialogOutcome::Dismissed(_))
    ));
    assert!(h.state().dialogs.current().is_none());
}

/// What the dialog that replaces another draws: a tall one, then a short question.
struct Replaced {
    look: Look,
    app: Arc<AppFonts>,
    l10n: Localizer,
    dialogs: DialogHost<bool>,
}

fn draw_replaced(ui: &mut Ui, s: &mut Replaced) {
    if s.look.fonts().is_none() {
        let app = Arc::clone(&s.app);
        s.look.set_fonts(ui.ctx(), &app, Language::Korean);
    }
    s.look.apply_once(ui.ctx());
    let (look, l10n) = (&s.look, &s.l10n);
    s.dialogs.show(
        ui.ctx(),
        look,
        |tall| DialogSpec {
            title: copy(l10n, if *tall { "w-export" } else { "w-fetch" }),
            kind: DialogKind::Question,
            buttons: vec![DialogButton::primary(copy(l10n, "w-later"))],
        },
        |tall, ui| {
            let lines = if *tall { 8 } else { 1 };
            for _ in 0..lines {
                ui.add(Label::new(copy(l10n, "w-pdf-note")).wrap());
            }
        },
    );
}

/// The distance from the dialog's title to its button, with `first` open before the short
/// question.
fn question_height(first: Option<bool>) -> f32 {
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(1000.0, 700.0))
        .build_ui_state(
            draw_replaced,
            Replaced {
                look: Look::new(),
                app: common::app_fonts(),
                l10n: common::localizer(Language::Korean),
                dialogs: DialogHost::default(),
            },
        );
    if let Some(tall) = first {
        h.state_mut().dialogs.open(tall);
        h.run();
    }
    h.state_mut().dialogs.open(false);
    h.run();
    let title = h
        .get_by_role_and_label(Role::Label, copy(&h.state().l10n, "w-fetch").as_str())
        .rect();
    let button = h
        .get_by_label(copy(&h.state().l10n, "w-later").as_str())
        .rect();
    button.center().y - title.center().y
}

/// A short question opened in place of a taller dialog is as tall as when it opens alone: it
/// keeps none of the taller one's height.
#[test]
fn a_dialog_opened_in_place_of_a_taller_one_takes_its_own_height() {
    let alone = question_height(None);
    let replacing = question_height(Some(true));
    assert!(
        (replacing - alone).abs() < 0.5,
        "alone {alone}, in place of a taller dialog {replacing}"
    );
}
