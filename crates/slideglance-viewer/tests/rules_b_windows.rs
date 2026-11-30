//! Rules of the desktop viewer's windows (viewer.md 「여러 창」), as far as the viewer of one
//! window decides them: what a new window shows, and what windows read from each other.

mod support;

use egui::Context;
use egui_kittest::kittest::Queryable;
use slideglance_viewer::View;
use slideglance_viewer::commands::Command;
use slideglance_viewer::dispatch::DispatchCore;
use slideglance_viewer::opening::OpeningCore;
use slideglance_viewer::settings::OpenView;
use slideglance_viewer::settings::SettingsCore;
use slideglance_viewer::windows::WindowRequest;
use support::{deck_in, framed, scratch, viewer_in};
use typecore_commands::CoreCommand;
use typecore_l10n::Language;

/// 「새 창」 opens the presentation shown on the slide shown, in the normal view, whatever view
/// the window it was asked in is in and whatever view the setting opens a presentation in.
#[test]
fn a_new_window_shows_the_slide_of_the_window_in_front_in_the_normal_view() {
    let dir = scratch("rules-b-new-window");
    let deck = deck_in(&dir, "listed");
    let ctx = Context::default();
    let mut v = viewer_in(&dir);
    v.change_settings(|s| s.open_view = OpenView::Sorter);
    v.open_path(&deck);
    support::opened(&mut v);
    assert_eq!(v.view(), View::Sorter, "the setting opens the sorter");
    v.answer_windows();
    v.set_window_count(1);
    v.go_to(2);
    assert!(v.run(&ctx, Command::Core(CoreCommand::NewWindow)));
    let requests = v.take_window_requests();
    let [WindowRequest::NewWindow { path, slide }] = requests.as_slice() else {
        panic!("one request for a new window");
    };
    assert_eq!(*slide, 2, "the slide the window in front shows");
    // The window the host opens takes the request's slide.
    let mut second = viewer_in(&dir);
    second.change_settings(|s| s.open_view = OpenView::Sorter);
    second.start_at_slide(*slide);
    second.open_path(path);
    support::opened(&mut second);
    assert_eq!(second.slide(), 2);
    assert_eq!(second.view(), View::Normal, "the normal view");
    assert_eq!(
        second.presentation_path(),
        v.presentation_path(),
        "the same presentation"
    );
    // A window opened any other way shows the first slide in the view the setting names.
    let mut other = viewer_in(&dir);
    other.open_path(path);
    support::opened(&mut other);
    assert_eq!((other.slide(), other.view()), (0, View::Sorter));
}

/// A setting and the display language changed in one window are what another window reads
/// again, and a presentation one window opened is in the other's start page.
#[test]
fn a_setting_the_language_and_the_recent_list_changed_in_one_window_are_read_by_the_others() {
    let dir = scratch("rules-b-shared-data");
    let deck = deck_in(&dir, "listed");
    let mut a = viewer_in(&dir);
    let b = viewer_in(&dir);
    assert_eq!(a.settings(), b.settings());
    assert!(b.recent().entries().is_empty());
    let notes = !a.settings().show_notes;
    a.change_settings(|s| s.show_notes = notes);
    a.choose_language(Some(Language::English));
    a.open_path(&deck);
    support::opened(&mut a);
    assert_eq!(a.recent().entries().len(), 1);
    assert_ne!(b.settings().show_notes, notes, "not read yet");
    assert_eq!(b.chosen_language(), None);
    let mut h = framed(b, Language::Korean, (1280.0, 800.0));
    assert_eq!(h.state().viewer.language(), Language::Korean);
    // What the desktop app does when it finds that a window changed them.
    h.state_mut().viewer.reread_app_data();
    h.run();
    assert_eq!(h.state().viewer.settings().show_notes, notes);
    assert_eq!(h.state().viewer.chosen_language(), Some(Language::English));
    assert_eq!(h.state().viewer.language(), Language::English);
    assert_eq!(h.state().viewer.recent().entries().len(), 1);
    assert!(
        h.query_by_label_contains("listed").is_some(),
        "the start page lists the presentation the other window opened"
    );
}

/// Windows share one picture cache: the same picture drawn in a second window is the one the
/// first decoded, held once, and the cache stays within its budget.
#[test]
fn two_windows_draw_the_same_picture_from_one_shared_cache() {
    use std::sync::Arc;

    use slideglance_viewer::ImageCache;
    use support::media;

    const BUDGET: usize = 1 << 20;
    let dir = scratch("rules-b-shared-images");
    let deck = media::write(&dir, "clips");
    let images = Arc::new(ImageCache::new(BUDGET));
    let open = |name: &str| {
        let mut v = viewer_in(&scratch(name));
        v.share_images(Arc::clone(&images));
        v.open_path(&deck);
        support::opened(&mut v);
        let mut h = framed(v, Language::Korean, (1280.0, 800.0));
        support::settle(&mut h, |s| &s.viewer);
        h
    };
    let _first = open("rules-b-shared-images-a");
    let held = images.bytes();
    assert!(held > 0, "the picture was decoded into the shared cache");
    let _second = open("rules-b-shared-images-b");
    assert_eq!(images.bytes(), held, "the same picture is held once");
    assert!(images.bytes() <= BUDGET);
}
