//! The settings only a pointer uses (viewer.md 「터치 치수」): 「쇼 도구 표시」 shows only on a
//! device that has a pointer.

use crate::support;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use support::{Framed, framed_stepping, scratch, settle, viewer_in};
use typecore_app::dispatch::Page;
use typecore_l10n::Language;
use typeslides_viewer::Viewer;
use typeslides_viewer::settings::SHOW_SECTION;

const SHOW_TOOLS: &str = "쇼 도구 표시";

/// The 「슬라이드 쇼」 section of the settings on a device with or without a pointer.
fn show_settings(name: &str, configure: impl FnOnce(&mut Viewer)) -> Harness<'static, Framed> {
    let dir = scratch(name);
    let mut v = viewer_in(&dir);
    configure(&mut v);
    v.open_page(Page::Settings(SHOW_SECTION));
    let mut h = framed_stepping(v, Language::Korean, (1280.0, 800.0), 0.25);
    settle(&mut h, |s| &s.viewer);
    h
}

/// A device that has a pointer, which is every desktop window and a browser whose
/// `any-pointer` is fine, shows the row; a touch screen with none leaves it out.
#[test]
fn the_show_tools_row_is_shown_only_where_a_pointer_exists() {
    let with = show_settings("settings-pointer-with", |v| v.set_pointer_device(true));
    with.get_by_label(SHOW_TOOLS);
    let default = show_settings("settings-pointer-default", |_| {});
    default.get_by_label(SHOW_TOOLS);
    let without = show_settings("settings-pointer-without", |v| {
        v.set_touch_input(true);
        v.set_pointer_device(false);
    });
    assert!(
        without.query_by_label(SHOW_TOOLS).is_none(),
        "no pointer, no row"
    );
    // The rows around it stay.
    without.get_by_label("검은 화면으로 끝내기");
}
