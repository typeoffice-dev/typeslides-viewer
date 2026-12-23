//! Window and show rules held by one test each (viewer.md 「창 구성」, 「보기」, 「상태와 문구」,
//! 「모양」, 「정보 쪽」): the slide list's modified presses, the find over hidden slides, the show's
//! way to and from a hidden slide, what a theme change leaves alone, the settings a deck's own
//! show settings stay out of, and the presenter's clock in English.

use crate::support;

use egui::{Key, Modifiers, Role, Theme};
use egui_kittest::kittest::{NodeT, Queryable};
use support::show::{key, run, show_in, viewer};
use support::{frame_deck, framed, scratch, settle, viewer_in};
use typecore_app::opening::OpeningCore;
use typecore_apphost::appearance::Appearance;
use typecore_l10n::{Language, Localizer};
use typeslides_panels::FindPage;
use typeslides_viewer::commands::Command;
use typeslides_viewer::commands::ViewerCommand;
use typeslides_viewer::settings::Settings;
use typeslides_viewer::{View, Viewer, resources};

/// A press on a slide of the list with ⌘ held adds the slide to the picked ones, and one with ⇧
/// held picks the slides from the one shown to it.
#[test]
fn the_list_picks_with_command_and_shift_presses() {
    let dir = scratch("rules-misc-list-pick");
    let mut v = viewer_in(&dir);
    v.open_path(&frame_deck(&dir, "분기 보고"));
    support::opened(&mut v);
    let mut h = framed(v, Language::Korean, (1280.0, 900.0));
    settle(&mut h, |s| &s.viewer);
    let tile = |h: &egui_kittest::Harness<'static, support::Framed>, n: usize| {
        h.query_all_by_role(Role::ListItem)
            .find(|t| {
                t.accesskit_node()
                    .label()
                    .is_some_and(|l| l.split(',').next() == Some(&n.to_string()))
            })
            .unwrap_or_else(|| panic!("the list has slide {n}"))
            .rect()
            .center()
    };
    // ⌘ adds slide 3 to the slide shown.
    let at = tile(&h, 3);
    h.event(egui::Event::PointerMoved(at));
    h.step();
    h.event(egui::Event::ModifiersChanged(Modifiers::COMMAND));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::COMMAND,
        });
        h.step();
    }
    h.event(egui::Event::ModifiersChanged(Modifiers::NONE));
    h.run();
    assert_eq!(
        viewer(&h).slide_targets().into_iter().collect::<Vec<_>>(),
        vec![0, 2],
        "⌘ added the third slide to the first"
    );
    // ⇧ on slide 5 picks the run from the slide shown to it.
    let at = tile(&h, 5);
    h.event(egui::Event::PointerMoved(at));
    h.step();
    h.event(egui::Event::ModifiersChanged(Modifiers::SHIFT));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::SHIFT,
        });
        h.step();
    }
    h.event(egui::Event::ModifiersChanged(Modifiers::NONE));
    h.run();
    assert_eq!(
        viewer(&h).slide_targets().into_iter().collect::<Vec<_>>(),
        vec![0, 1, 2, 3, 4],
        "⇧ picked the run from the slide shown"
    );
}

/// The find reads the text of a hidden slide and the notes.
#[test]
fn the_find_reads_the_hidden_slides() {
    let dir = scratch("rules-misc-find-hidden");
    let mut v = viewer_in(&dir);
    v.open_path(&frame_deck(&dir, "분기 보고"));
    support::opened(&mut v);
    // 「지역별 매출」 is the title of the hidden fourth slide and a word of the first slide's
    // notes.
    v.search("지역별 매출");
    let hits = v.hits().0.iter().map(|h| h.page).collect::<Vec<_>>();
    assert_eq!(
        hits,
        vec![FindPage::Slide(0), FindPage::Slide(3)],
        "the notes and the hidden slide's title are found"
    );
}

/// A typed number or the grid goes to a hidden slide, and from it 「다음」 goes to the slide
/// after it in the deck and 「이전」 to the one before it that plays.
#[test]
fn next_and_previous_leave_a_hidden_slide_in_the_decks_order() {
    let mut h = show_in("rules-misc-hidden-nav", (1296.0, 736.0), 0.25, 0);
    key(&mut h, Key::Num4);
    key(&mut h, Key::Enter);
    assert_eq!(viewer(&h).showing(), Some(3), "a number: the hidden slide");
    run(&mut h, Command::Product(ViewerCommand::Next));
    assert_eq!(viewer(&h).showing(), Some(4), "next: the slide after it");
    key(&mut h, Key::Num4);
    key(&mut h, Key::Enter);
    assert_eq!(viewer(&h).showing(), Some(3));
    run(&mut h, Command::Product(ViewerCommand::Previous));
    assert_eq!(viewer(&h).showing(), Some(2), "back: the slide before it");
    // The grid takes the same way.
    run(&mut h, Command::Product(ViewerCommand::AllSlides));
    settle(&mut h, |s| &s.viewer);
    h.get_by_label("4 · 숨긴 슬라이드").click();
    h.run();
    assert_eq!(viewer(&h).showing(), Some(3), "the grid: the hidden slide");
    run(&mut h, Command::Product(ViewerCommand::Next));
    assert_eq!(viewer(&h).showing(), Some(4));
}

/// A change of theme draws the chrome again and builds nothing: the presentation is the one the
/// session built and no slide is drawn again.
#[test]
fn a_theme_change_leaves_the_build_and_the_drawings_alone() {
    let dir = scratch("rules-misc-theme");
    let mut v = viewer_in(&dir);
    v.open_path(&frame_deck(&dir, "분기 보고"));
    support::opened(&mut v);
    let mut h = framed(v, Language::Korean, (1280.0, 800.0));
    settle(&mut h, |s| &s.viewer);
    let deck = std::ptr::from_ref(viewer(&h).presentation().expect("a deck"));
    let drawn = viewer(&h).canvas().cache().work().drawn;
    assert!(drawn > 0);
    h.input_mut().system_theme = Some(Theme::Dark);
    for appearance in [Appearance::System, Appearance::Light] {
        h.state_mut()
            .viewer
            .change_settings(|s| s.appearance = appearance);
        h.run_steps(4);
        settle(&mut h, |s| &s.viewer);
        let v = viewer(&h);
        assert!(
            std::ptr::eq(v.presentation().expect("a deck"), deck),
            "{appearance:?}: the build was taken again"
        );
        assert_eq!(
            v.canvas().cache().work().drawn,
            drawn,
            "{appearance:?}: a slide was drawn again"
        );
    }
}

/// The settings hold no show loop or auto-advance: a deck's own show settings are the deck's.
#[test]
fn the_settings_hold_no_loop_or_auto_advance_of_a_deck() {
    let text = serde_json::to_string(&Settings::default()).expect("the settings serialise");
    for word in ["loop", "kiosk", "advance", "timing", "auto_advance"] {
        assert!(!text.contains(word), "the settings name {word}: {text}");
    }
}

/// The presenter view's time of day follows the display language: 「2:40 PM」 in English.
#[test]
fn the_presenter_clock_reads_in_the_display_language() {
    let dir = scratch("rules-misc-clock");
    let mut v: Viewer = viewer_in(&dir);
    v.open_path(&frame_deck(&dir, "분기 보고"));
    support::opened(&mut v);
    v.set_time_of_day(|| Some(14 * 3600 + 40 * 60));
    v.set_view(View::Presenter);
    let mut h = framed(v, Language::English, (1600.0, 900.0));
    settle(&mut h, |s| &s.viewer);
    let said = Localizer::new(Language::English, &resources())
        .time_of_day(14, 40)
        .as_str()
        .to_owned();
    assert!(
        said.contains("PM"),
        "the English form is a 12-hour clock: {said:?}"
    );
    h.get_by_label(&said);
}
