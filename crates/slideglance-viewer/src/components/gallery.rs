//! The gallery of the viewer's own widgets: every widget of [`CATALOGUE`] drawn in its variants
//! and states with the look's UI fonts, a snapshot of each written to `tests/snapshots/`
//! (`UPDATE_SNAPSHOTS=1` writes them anew), and a widget this module defines but the catalogue
//! or the gallery lacks fails a test.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::{Color32, ColorImage, Frame, TextureHandle, TextureOptions, Ui, vec2};
use egui_kittest::Harness;
use slideglance_font::{AppFonts, DirectorySource};
use slideglance_l10n::{Key, Language, Localizer};
use slideglance_look::Look;
use slideglance_look::widgets::Surface;

use super::{CATALOGUE, EndScreen, NumberPlace, PresenterText, SlideTile};
use crate::{clock, resources};

/// Which snapshot draws which widget of the catalogue.
const GALLERY: &[(&str, &[&str])] = &[
    ("viewer_slide_tiles", &["SlideTile"]),
    ("viewer_end_screen", &["EndScreen"]),
    ("viewer_presenter_text", &["PresenterText"]),
];

struct State {
    look: Look,
    l10n: Localizer,
    app: Arc<AppFonts>,
    picture: Option<TextureHandle>,
}

fn app_fonts() -> Arc<AppFonts> {
    let dir = std::env::var_os("SLIDEGLANCE_FONTS")
        .map(PathBuf::from)
        .expect("SLIDEGLANCE_FONTS names the app font set");
    Arc::new(AppFonts::new(DirectorySource::new(dir)).expect("the app font set's lock reads"))
}

fn harness(
    width: f32,
    height: f32,
    mut draw: impl FnMut(&mut Ui, &mut State) + 'static,
) -> Harness<'static, State> {
    let state = State {
        look: Look::new(),
        l10n: Localizer::new(Language::Korean, &resources()),
        app: app_fonts(),
        picture: None,
    };
    let mut h = Harness::builder()
        .with_size(vec2(width, height))
        .build_ui_state(
            move |ui, s: &mut State| {
                if s.look.fonts().is_none() {
                    let app = Arc::clone(&s.app);
                    s.look.set_fonts(ui.ctx(), &app, Language::Korean);
                }
                s.look.apply_once(ui.ctx());
                draw(ui, s);
            },
            state,
        );
    h.run();
    h
}

/// A slide picture standing in for the canvas's: a plain 16:9 image.
fn picture(ui: &Ui, s: &mut State) -> TextureHandle {
    s.picture
        .get_or_insert_with(|| {
            let image = ColorImage::new(
                [160, 90],
                vec![Color32::from_rgb(0xDD, 0xE6, 0xF3); 160 * 90],
            );
            ui.ctx()
                .load_texture("gallery slide", image, TextureOptions::LINEAR)
        })
        .clone()
}

#[test]
fn slide_tiles_snapshot() {
    let mut h = harness(760.0, 200.0, |ui, s| {
        let texture = picture(ui, s).id();
        let number = |n: f64| s.l10n.number(n, Some(0));
        Frame::new().fill(Surface::Panel.fill()).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 24.0;
                let size = vec2(160.0, 90.0);
                ui.add(SlideTile::new(Some(texture), size, number(1.0)));
                ui.add(SlideTile::new(Some(texture), size, number(2.0)).chosen(true));
                ui.add(SlideTile::new(Some(texture), size, number(3.0)).hidden(true));
                ui.add(SlideTile::new(None, size, number(4.0)).number_place(NumberPlace::Below));
            });
        });
    });
    h.snapshot("viewer_slide_tiles");
}

#[test]
fn end_screen_snapshot() {
    let mut h = harness(760.0, 240.0, |ui, s| {
        let text = s.l10n.text(Key::message("viewer-show-ended"));
        ui.add(EndScreen::new(text));
    });
    h.snapshot("viewer_end_screen");
}

#[test]
fn presenter_text_snapshot() {
    let mut h = harness(760.0, 240.0, |ui, s| {
        let next = s.l10n.text(Key::message("viewer-show-next"));
        Surface::Presenter.frame().show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.add(PresenterText::Clock(clock(754.0)));
            ui.add(PresenterText::Heading(next));
            ui.add(PresenterText::Notes(
                "매출은 신규 계약 34건이 이끌었다고 설명한다. 4분기 막대는 예상치이므로 회색으로 \
                 표시했다는 점을 말한다."
                    .to_string(),
            ));
        });
    });
    h.snapshot("viewer_presenter_text");
}

/// Every widget of the catalogue is drawn by a snapshot of the gallery that was written, and
/// every widget the module defines is in the catalogue.
#[test]
fn every_viewer_widget_is_catalogued_and_in_the_gallery() {
    let snapshots = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots");
    let drawn: Vec<&str> = GALLERY
        .iter()
        .flat_map(|(_, w)| w.iter().copied())
        .collect();
    for entry in CATALOGUE {
        assert!(
            drawn.contains(&entry.widget),
            "{} is in no gallery snapshot",
            entry.widget
        );
    }
    for (name, _) in GALLERY {
        assert!(
            snapshots.join(format!("{name}.png")).is_file(),
            "the gallery names {name}, which no snapshot wrote"
        );
    }
    let source = include_str!("mod.rs");
    let defined: Vec<&str> = source
        .lines()
        .filter_map(|l| {
            let rest = l
                .strip_prefix("pub struct ")
                .or_else(|| l.strip_prefix("pub enum "))?;
            rest.split(|c: char| !c.is_alphanumeric() && c != '_')
                .next()
        })
        .filter(|name| *name != "ViewerWidget")
        .collect();
    for name in defined {
        assert!(
            CATALOGUE
                .iter()
                .any(|e| e.widget == name || e.parts.contains(&name)),
            "{name} is defined in the components module but not in its CATALOGUE"
        );
    }
}
