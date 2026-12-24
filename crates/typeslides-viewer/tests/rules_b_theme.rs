//! What the theme does not touch (viewer.md 「모양」): the slide, the slide's preview, the slide
//! show and the presenter view's slide are drawn alike in both themes.

use crate::support;

use egui::{Rect, Theme};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use support::{Framed, deck_in, framed, scratch, viewer_in};
use typecore_app::opening::OpeningCore;
use typecore_l10n::Language;
use typeslides_viewer::settings::ToolsBar;
use typeslides_viewer::{View, Viewer};

const WINDOW: (f32, f32) = (1280.0, 800.0);

/// The test deck in the window, in the theme `appearance`, shown in `view`.
fn themed(name: &str, system: Theme, view: View) -> Harness<'static, Framed> {
    let dir = scratch(name);
    let mut v: Viewer = viewer_in(&dir);
    v.open_path(&deck_in(&dir, "분기 보고"));
    support::opened(&mut v);
    // The show tools stand for the first seconds of a show and are not the slide.
    v.change_settings(|s| s.show_tools = ToolsBar::Never);
    v.go_to(0);
    v.set_view(view);
    let mut h = framed(v, Language::Korean, WINDOW);
    h.input_mut().system_theme = Some(system);
    support::settle(&mut h, |s| &s.viewer);
    h
}

/// The pixels of `label`'s rectangle in the frame the window draws.
fn picture(h: &mut Harness<'static, Framed>, label: &str) -> image::RgbaImage {
    // The slide shown is the largest of the nodes named so (the list holds its preview too).
    let rect: Rect = h
        .query_all_by_label(label)
        .map(|n| n.rect())
        .max_by(|a, b| (a.width() * a.height()).total_cmp(&(b.width() * b.height())))
        .expect("the slide");
    let frame = h.render().expect("the frame renders");
    let (x, y) = (rect.min.x.round() as u32, rect.min.y.round() as u32);
    let (w, hh) = (rect.width().round() as u32, rect.height().round() as u32);
    image::imageops::crop_imm(&frame, x, y, w, hh).to_image()
}

/// The slide of the normal view and of the show is the same picture in the light and the dark
/// theme, while the window around the normal view is not.
#[test]
fn a_slide_is_drawn_alike_in_both_themes() {
    for (view, label) in [(View::Normal, "슬라이드 1"), (View::Show, "슬라이드 1")] {
        let mut light = themed("rules-b-theme-light", Theme::Light, view);
        assert_eq!(light.ctx.theme(), Theme::Light);
        let mut dark = themed("rules-b-theme-dark", Theme::Dark, view);
        assert_eq!(dark.ctx.theme(), Theme::Dark);
        let (a, b) = (picture(&mut light, label), picture(&mut dark, label));
        assert_eq!(
            support::differing_within_a_pixel(&a, &b),
            0,
            "{view:?}: the slide differs between the themes"
        );
        if view == View::Normal {
            let whole_light = light.render().unwrap();
            let whole_dark = dark.render().unwrap();
            assert_ne!(
                whole_light, whole_dark,
                "the window itself follows the theme"
            );
        }
    }
}
