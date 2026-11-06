//! A hidden slide's tile as viewer.md 「창 구성」 draws it: the preview at 45 % opacity, the
//! number struck through and, with the look, the eye mark at the preview's lower right. Each is
//! read from the pixels of a tile beside a visible one drawn from the same picture.

use std::sync::Arc;

use egui::{
    Color32, ColorImage, Frame, Rect, TextureHandle, TextureOptions, Theme, Ui, pos2, vec2,
};
use egui_kittest::Harness;
use slideglance_font::AppFonts;
use slideglance_l10n::{Language, Localizer};
use slideglance_look::palette::colors;
use slideglance_look::widgets::Surface;
use slideglance_look::{Look, tokens};

use super::{NumberPlace, SlideTile};
use crate::components::test_app_fonts;
use crate::resources;

const SIZE: egui::Vec2 = vec2(160.0, 90.0);
const PICTURE: Color32 = Color32::from_rgb(0x20, 0x60, 0xC0);

struct State {
    look: Look,
    app: Arc<AppFonts>,
    picture: Option<TextureHandle>,
    /// Where each tile's preview stands, left to right: visible, hidden, hidden with the look.
    previews: Vec<Rect>,
}

/// Three tiles of one picture, the number below: a visible one, a hidden one and a hidden one
/// drawn with the look (which draws the eye mark); the harness's picture and where the previews
/// stand.
fn drawn() -> (egui::ColorImage, Vec<Rect>, Color32) {
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(640.0, 200.0))
        .build_ui_state(
            |ui: &mut Ui, s: &mut State| {
                if s.look.fonts().is_none() {
                    let app = Arc::clone(&s.app);
                    s.look.set_fonts(ui.ctx(), &app, Language::Korean);
                }
                s.look.apply_once(ui.ctx());
                let texture = s
                    .picture
                    .get_or_insert_with(|| {
                        let image = ColorImage::new([160, 90], vec![PICTURE; 160 * 90]);
                        ui.ctx()
                            .load_texture("tile test", image, TextureOptions::LINEAR)
                    })
                    .id();
                s.previews.clear();
                Frame::new()
                    .fill(Surface::Panel.fill(colors(ui)))
                    .show(ui, |ui| {
                        ui.set_min_size(ui.available_size());
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 24.0;
                            let l10n = Localizer::new(Language::Korean, &resources());
                            let number = || l10n.number(10.0, Some(0));
                            let tile = SlideTile::new(Some(texture), SIZE, number())
                                .number_place(NumberPlace::Below);
                            let at = ui.add(tile).rect.min;
                            s.previews.push(Rect::from_min_size(at, SIZE));
                            let tile = SlideTile::new(Some(texture), SIZE, number())
                                .number_place(NumberPlace::Below)
                                .hidden(true);
                            let at = ui.add(tile).rect.min;
                            s.previews.push(Rect::from_min_size(at, SIZE));
                            let tile = SlideTile::new(Some(texture), SIZE, number())
                                .number_place(NumberPlace::Below)
                                .hidden(true)
                                .look(&s.look);
                            let at = ui.add(tile).rect.min;
                            s.previews.push(Rect::from_min_size(at, SIZE));
                        });
                    });
            },
            State {
                look: Look::new(),
                app: test_app_fonts(),
                picture: None,
                previews: Vec::new(),
            },
        );
    h.run();
    let image = h.render().expect("the tiles render");
    let panel = Surface::Panel.fill(&slideglance_look::palette::LIGHT);
    let image = ColorImage::from_rgba_unmultiplied(
        [image.width() as usize, image.height() as usize],
        image.as_raw(),
    );
    (image, h.state().previews.clone(), panel)
}

fn channel_gap(a: Color32, b: Color32) -> u8 {
    [
        a.r().abs_diff(b.r()),
        a.g().abs_diff(b.g()),
        a.b().abs_diff(b.b()),
    ]
    .into_iter()
    .max()
    .unwrap_or(0)
}

/// The longest run of pixels unlike the panel along one pixel row of `band`.
fn longest_run(image: &ColorImage, band: Rect, panel: Color32) -> usize {
    let mut best = 0;
    for y in band.top() as usize..band.bottom() as usize {
        let mut run = 0;
        for x in band.left() as usize..band.right() as usize {
            if channel_gap(image[(x, y)], panel) > 60 {
                run += 1;
                best = best.max(run);
            } else {
                run = 0;
            }
        }
    }
    best
}

/// A hidden slide's preview is the picture at 45 % over the panel, the visible one's is the
/// picture.
#[test]
fn a_hidden_preview_is_drawn_at_45_percent() {
    let (image, previews, panel) = drawn();
    let centre = |r: Rect| {
        let c = r.center();
        image[(c.x as usize, c.y as usize - 12)]
    };
    assert!(
        channel_gap(centre(previews[0]), PICTURE) <= 1,
        "the visible preview"
    );
    let k = tokens::slides::HIDDEN_OPACITY;
    let blend = |p: u8, q: u8| (f32::from(q) + (f32::from(p) - f32::from(q)) * k).round() as u8;
    let expected = Color32::from_rgb(
        blend(PICTURE.r(), panel.r()),
        blend(PICTURE.g(), panel.g()),
        blend(PICTURE.b(), panel.b()),
    );
    assert_eq!(k, 0.45);
    let got = centre(previews[1]);
    assert!(
        channel_gap(got, expected) <= 3,
        "the hidden preview is {got:?}, 45 % of the picture over the panel is {expected:?}"
    );
}

/// The number of a hidden slide has a line through it, the number of a visible one has none.
#[test]
fn a_hidden_slides_number_is_struck_through() {
    let (image, previews, panel) = drawn();
    let band = |r: Rect| {
        Rect::from_min_max(
            pos2(r.left(), r.bottom() + 2.0),
            pos2(r.left() + 40.0, r.bottom() + 24.0),
        )
    };
    let visible = longest_run(&image, band(previews[0]), panel);
    let hidden = longest_run(&image, band(previews[1]), panel);
    assert!(
        visible < 8,
        "a visible number has a run of {visible} dark pixels in one row"
    );
    assert!(
        hidden >= 12,
        "the struck number has a run of {hidden} dark pixels in one row"
    );
}

/// With the look the hidden tile draws the eye mark in a plate at its preview's lower right;
/// without it, or on a visible slide, nothing stands there.
#[test]
fn a_hidden_slide_in_the_list_has_the_eye_mark_at_its_lower_right() {
    let (image, previews, _) = drawn();
    let plate = |r: Rect| image[(r.right() as usize - 13, r.bottom() as usize - 13)];
    let plain = plate(previews[1]);
    let marked = plate(previews[2]);
    assert!(
        channel_gap(plain, marked) > 20,
        "the plate stands where the plain hidden preview shows {plain:?}, the marked one {marked:?}"
    );
}
