//! The bars the normal view's drawing opens (viewer.md 「보기」 그리기 도구 막대): the bar
//! menu has a 「터치로 그리기」 check item that reads and writes the setting.

use crate::support;

use egui_kittest::kittest::Queryable;
use support::draw::drawing;

/// The bar menu's 「터치로 그리기」 item flips the setting.
#[test]
fn the_bar_menu_has_a_touch_drawing_item_that_flips_the_setting() {
    let (mut h, _, _) = drawing("rules-bar-touch-draw");
    let start = h.state().viewer.settings().touch_draw;
    h.query_all_by_label("막대 메뉴")
        .next()
        .expect("the bar menu button")
        .click();
    h.run();
    // The item belongs to a touch screen's ink bar: the menu a pointer opened takes it in.
    h.state_mut().viewer.set_touch_input(true);
    h.run();
    h.get_by_label("터치로 그리기").click();
    h.run();
    assert_ne!(
        h.state().viewer.settings().touch_draw,
        start,
        "one press flips it"
    );
}

/// With no touch input the bar menu has no 「터치로 그리기」.
#[test]
fn the_bar_menu_has_no_touch_drawing_item_without_touch_input() {
    let (mut h, _, _) = drawing("rules-bar-no-touch-draw");
    h.query_all_by_label("막대 메뉴")
        .next()
        .expect("the bar menu button")
        .click();
    h.run();
    assert!(h.query_by_label("터치로 그리기").is_none());
}
