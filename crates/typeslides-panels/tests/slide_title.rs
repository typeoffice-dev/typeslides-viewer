//! A tile of the slide chooser writes a slide's title cut to the preview's width; the pointer
//! on the tile shows the whole of a title that was cut, and nothing for one that fits.
#![cfg(not(target_arch = "wasm32"))]

use egui::accesskit::Role;
use egui::{Ui, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use typecore_l10n::{Language, Localizer};
use typecore_look::RESOURCES;
use typeslides_panels::widgets::{NumberPlace, SlideTile};

/// The tile of slide 1 titled `title`, with the pointer resting on it.
fn hovered(title: &'static str) -> Harness<'static> {
    let number = Localizer::new(Language::English, &[&RESOURCES]).number(1.0, Some(0));
    let mut harness =
        Harness::builder()
            .with_size(vec2(400.0, 300.0))
            .build_ui(move |ui: &mut Ui| {
                ui.ctx()
                    .global_style_mut(|s| s.interaction.tooltip_delay = 0.0);
                let tile = SlideTile::new(None, vec2(96.0, 54.0), number.clone())
                    .number_place(NumberPlace::Beside)
                    .title(Some(title.to_owned()));
                ui.add(tile);
            });
    harness
        .get_by_role_and_label(Role::ListItem, &format!("1, {title}"))
        .hover();
    harness.run_steps(8);
    harness
}

#[test]
fn a_cut_title_is_shown_whole_under_the_pointer() {
    let long = "A title far longer than the preview of its slide is wide";
    assert!(hovered(long).query_by_label(long).is_some());
}

#[test]
fn a_title_that_fits_has_no_tooltip() {
    assert!(hovered("Plan").query_by_label("Plan").is_none());
}
