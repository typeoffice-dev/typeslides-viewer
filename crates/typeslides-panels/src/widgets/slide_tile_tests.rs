//! A hidden slide's tile as viewer.md 「창 구성」 draws it: the preview at 45 % opacity, the
//! number struck through and, with the look, the eye mark at the preview's lower right; and the
//! colour dots an app marks a slide with. Each is read from the pixels of a tile beside a
//! visible one drawn from the same picture.

use std::sync::Arc;

use egui::{
    Color32, ColorImage, Frame, Rect, TextureHandle, TextureOptions, Theme, Ui, pos2, vec2,
};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use typecore_font::AppFonts;
use typecore_l10n::{Language, Localizer};
use typecore_look::Look;
use typecore_look::palette::colors;
use typecore_look::tokens::find::BADGE_INSET;
use typecore_look::widgets::Surface;

use super::{NumberPlace, SlideTile, TileDot};
use crate::tokens::slides;
use crate::widgets::{test_app_fonts, test_resources};

const SIZE: egui::Vec2 = vec2(160.0, 90.0);
/// The test picture: the palette's accent, a colour that no surface of the tile shares.
fn picture() -> Color32 {
    typecore_look::palette::LIGHT.accent
}

struct State {
    look: Look,
    app: Arc<AppFonts>,
    picture: Option<TextureHandle>,
    /// Where each tile's preview stands, left to right: visible, hidden, hidden with the look,
    /// a visible and a hidden one marked with [`DOTS`], and a faint one.
    previews: Vec<Rect>,
}

/// The colours the marked tiles are given.
const DOTS: [Color32; 2] = [
    Color32::from_rgb(0x16, 0xA3, 0x4A),
    Color32::from_rgb(0xC4, 0x2B, 0x1C),
];

/// Six tiles of one picture, the number below: a visible one, a hidden one, a hidden one drawn
/// with the look (which draws the eye mark), a visible and a hidden one marked with [`DOTS`],
/// and a faint one; the harness's picture and where the previews stand.
fn drawn() -> (egui::ColorImage, Vec<Rect>, Color32) {
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(1160.0, 200.0))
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
                        let image = ColorImage::new([160, 90], vec![picture(); 160 * 90]);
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
                            let l10n = Localizer::new(Language::Korean, &test_resources());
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
                            for (hidden, words) in [(false, 4.0), (true, 5.0)] {
                                let dot = |(i, color): (usize, Color32)| TileDot {
                                    color,
                                    means: l10n.number(words * 10.0 + i as f64, Some(0)),
                                };
                                let tile = SlideTile::new(Some(texture), SIZE, number())
                                    .number_place(NumberPlace::Below)
                                    .hidden(hidden)
                                    .look(&s.look)
                                    .dots(DOTS.into_iter().enumerate().map(dot).collect());
                                let at = ui.add(tile).rect.min;
                                s.previews.push(Rect::from_min_size(at, SIZE));
                            }
                            let tile = SlideTile::new(Some(texture), SIZE, number())
                                .number_place(NumberPlace::Below)
                                .faint(true);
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
    assert!(
        h.query_by_label("10, 40, 41").is_some(),
        "what the dots mean"
    );
    let image = h.render().expect("the tiles render");
    let panel = Surface::Panel.fill(&typecore_look::palette::LIGHT);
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
        channel_gap(centre(previews[0]), picture()) <= 1,
        "the visible preview"
    );
    let k = slides::HIDDEN_OPACITY;
    // 45 % of the picture over the panel, in the channel values the tile blends them in.
    let expected = panel.lerp_to_gamma(picture(), k);
    assert_eq!(k, 0.45);
    let got = centre(previews[1]);
    assert!(
        channel_gap(got, expected) <= 3,
        "the hidden preview is {got:?}, 45 % of the picture over the panel is {expected:?}"
    );
}

/// The preview of a slide drawn faint is the picture at 35 % over the panel.
#[test]
fn a_faint_preview_is_drawn_at_35_percent() {
    let (image, previews, panel) = drawn();
    assert_eq!(slides::FAINT_OPACITY, 0.35);
    let centre = previews[5].center();
    let got = image[(centre.x as usize, centre.y as usize - 12)];
    let expected = panel.lerp_to_gamma(picture(), slides::FAINT_OPACITY);
    assert!(
        channel_gap(got, expected) <= 3,
        "the preview is {got:?}, 35 % of the picture over the panel is {expected:?}"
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

/// The colours an app marks a slide with stand at the preview's lower right in their order, each
/// in a white ring; left of the eye mark on a hidden slide.
#[test]
fn an_apps_colours_are_dots_at_the_previews_lower_right() {
    let (image, previews, _) = drawn();
    let at = |x: f32, y: f32| image[(x as usize, y as usize)];
    let step = slides::DOT_SIDE + slides::DOT_GAP;
    let half = slides::DOT_SIDE / 2.0;
    let dots = |end: f32, preview: Rect| {
        let y = preview.bottom() - slides::DOT_INSET - half;
        for (i, color) in DOTS.into_iter().rev().enumerate() {
            let x = end - half - step * i as f32;
            let (dot, ring) = (at(x, y), at(x, y - half + slides::DOT_RING / 2.0));
            assert!(channel_gap(dot, color) <= 2, "{dot:?} is not {color:?}");
            assert!(
                channel_gap(ring, Color32::WHITE) < 60,
                "the ring is {ring:?}"
            );
        }
    };
    dots(previews[3].right() - slides::DOT_INSET, previews[3]);
    let plate = previews[4].right() - BADGE_INSET - super::HIDDEN_PLATE;
    dots(plate - slides::DOT_GAP, previews[4]);
}

/// A row that is not a slide: a tile is called by the name it is given in place of its number,
/// stands with its number in the column asked for, or with no number takes its preview's
/// space alone.
#[test]
fn a_tile_takes_a_name_a_column_of_its_own_and_no_number() {
    let place = NumberPlace::BesideIn {
        column: 20.0,
        gap: 11.0,
    };
    assert_eq!(SlideTile::outer_size(SIZE, place), vec2(180.0, 90.0));
    assert_eq!(SlideTile::outer_size(SIZE, NumberPlace::Unnumbered), SIZE);
    let at = Rect::from_min_size(pos2(40.0, 30.0), SIZE);
    assert_eq!(
        SlideTile::picture_in(at, SIZE, place).min,
        pos2(60.0, 30.0),
        "the preview stands right of its column"
    );
    assert_eq!(SlideTile::picture_in(at, SIZE, NumberPlace::Unnumbered), at);
    let mut h = Harness::builder()
        .with_size(vec2(480.0, 240.0))
        .build_ui(|ui: &mut Ui| {
            let l10n = Localizer::new(Language::Korean, &test_resources());
            ui.add(
                SlideTile::new(None, SIZE, l10n.number(1.0, Some(0)))
                    .number_place(place)
                    .named(l10n.number(7.0, Some(0)))
                    .chosen(true),
            );
            ui.add(
                SlideTile::new(None, SIZE, l10n.number(2.0, Some(0)))
                    .number_place(NumberPlace::Unnumbered),
            );
        });
    h.run();
    let named = h.get_by_label("7");
    assert_eq!(named.rect().width(), 180.0);
    assert!(
        h.query_by_label("1").is_none(),
        "the name stands for the number"
    );
    let plain = h.get_by_label("2");
    assert_eq!(plain.rect().size(), SIZE);
}

/// A tile with its title is a line higher and no wider, however long the title is, and is read as
/// its number and its title; one without a title is the plain tile.
#[test]
fn a_tile_writes_its_title_under_the_preview() {
    let mut h = Harness::builder()
        .with_size(vec2(480.0, 280.0))
        .build_ui(|ui: &mut Ui| {
            let l10n = Localizer::new(Language::Korean, &test_resources());
            let tile = |number, title: Option<&str>| {
                SlideTile::new(None, SIZE, l10n.number(number, Some(0)))
                    .title(title.map(str::to_owned))
            };
            ui.add(tile(3.0, Some(&"wide ".repeat(40))));
            ui.add(tile(4.0, None));
        });
    h.run();
    let titled = SlideTile::titled_size(SIZE, NumberPlace::Beside);
    assert!(titled.y > SIZE.y + slides::NUMBER_TEXT);
    assert_eq!(h.get_by_label_contains("3, wide").rect().size(), titled);
    let plain = SlideTile::outer_size(SIZE, NumberPlace::Beside);
    assert_eq!(h.get_by_label("4").rect().size(), plain);
}
