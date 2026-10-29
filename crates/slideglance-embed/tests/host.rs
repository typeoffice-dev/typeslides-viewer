//! Two views of one deck through the host: each draws its slide, an edit draws again only the
//! slide it changed in the view showing it, and a view steps through the show.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::vec2;
use egui_kittest::Harness;
use slideglance_embed::{Host, SlideView, ViewEvent};
use slideglance_font::{AppFonts, DirectorySource};
use slideglance_playback::Position;
use slideglance_session::{Session, SourcePatch};

struct Two {
    host: Host,
    views: [SlideView; 2],
    events: Vec<ViewEvent>,
}

fn app_fonts() -> Arc<AppFonts> {
    let dir = std::env::var_os("SLIDEGLANCE_FONTS")
        .map(PathBuf::from)
        .expect("SLIDEGLANCE_FONTS names the app font set");
    Arc::new(AppFonts::new(DirectorySource::new(dir)).expect("the font lock reads"))
}

/// The canvas crate's test deck.
fn deck() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../slideglance-canvas/tests/deck")
}

/// The canvas crate's test deck, writable, with one view on its first slide and one on its
/// third.
fn two() -> Harness<'static, Two> {
    let files = slideglance_doc::read_folder(&deck()).unwrap();
    let mut host = Host::new(Some(app_fonts()));
    let slides = host.open(Session::from_files(
        files,
        slideglance_doc::ENTRY,
        host.app_fonts().cloned(),
    ));
    assert_eq!(slides, 3);
    let first = host.view();
    let mut third = host.view();
    third.go_to(2);
    let state = Two {
        host,
        views: [first, third],
        events: Vec::new(),
    };
    Harness::builder()
        .with_size(vec2(1200.0, 400.0))
        .build_ui_state(
            |ui, s: &mut Two| {
                ui.columns(2, |columns| {
                    for (column, view) in columns.iter_mut().zip(s.views.iter_mut()) {
                        let events = view.ui(column, &mut s.host);
                        s.events.extend(events);
                    }
                });
            },
            state,
        )
}

#[test]
fn an_edit_draws_again_only_the_slide_it_changed() {
    let mut h = two();
    h.run();
    let drawn = |h: &Harness<'static, Two>| {
        h.state()
            .views
            .each_ref()
            .map(|v| v.canvas.cache().work().drawn)
    };
    let before = drawn(&h);
    assert!(before.iter().all(|&n| n > 0), "both views drew: {before:?}");
    let file = "slides/aside.tsx";
    let old = std::fs::read_to_string(deck().join(file)).unwrap();
    let new = old.replacen("width: \"6cm\"", "width: \"7cm\"", 1);
    let patch = SourcePatch::between(file, &old, &new).unwrap();
    h.state_mut().host.edit(&[patch]).unwrap();
    h.run();
    let after = drawn(&h);
    assert_eq!(
        after[0], before[0],
        "the first slide's view drew nothing again"
    );
    assert!(
        after[1] > before[1],
        "the edited slide's view drew it again"
    );
}

#[test]
fn a_view_steps_through_the_show() {
    let mut h = two();
    h.run();
    {
        let s = h.state_mut();
        let (host, view) = (&s.host, &mut s.views[0]);
        view.start_show(host);
    }
    h.run();
    let at = h.state().views[0].show_position().cloned();
    assert!(
        matches!(
            at,
            Some(Position::Step { slide: 0, .. } | Position::Transition { slide: 0, .. })
        ),
        "{at:?}"
    );
    {
        let s = h.state_mut();
        let (host, view) = (&s.host, &mut s.views[0]);
        view.step(host, true);
    }
    h.run();
    let moved = h.state().views[0].show_position().cloned();
    assert_ne!(moved, at, "a click moves the show");
    assert!(
        h.state()
            .events
            .iter()
            .any(|e| matches!(e, ViewEvent::Show(_))),
        "the view tells where the show went"
    );
}
