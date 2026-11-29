//! The icons: every listed icon draws at every size and scale, from the design the rule picks,
//! with the pixels the record holds (the same record the wasm32 run compares with, in
//! `tests/wasm.rs`), and a disabled icon is the same texture at 35 %.

mod common;
#[path = "common/viewer_md.rs"]
mod viewer_md;

use egui::epaint::{ClippedShape, Shape};
use egui::{Color32, pos2};
use slideglance_look::{Icon, IconSize, Look, Scale, rasterize};

#[test]
fn every_icon_draws_at_every_size_and_scale() {
    for icon in Icon::ALL {
        for size in IconSize::ALL {
            for scale in Scale::ALL {
                let mask =
                    rasterize(icon, size, scale).unwrap_or_else(|e| panic!("{}: {e}", icon.name()));
                assert_eq!(mask.side, size.points() * scale.factor());
                assert_eq!(mask.coverage.len(), usize::from(mask.side).pow(2));
                assert!(
                    mask.coverage.iter().any(|a| *a > 0),
                    "{} {}@{}x draws nothing",
                    icon.name(),
                    size.points(),
                    scale.factor()
                );
            }
        }
    }
}

/// Every icon is found by its name, and no other name finds one.
#[test]
fn every_icon_is_named_back_by_its_name() {
    for icon in Icon::ALL {
        assert_eq!(Icon::named(icon.name()), Some(icon), "{}", icon.name());
    }
    assert_eq!(Icon::named(""), None);
    assert_eq!(Icon::named("folder_opened"), None);
}

#[test]
fn the_icons_are_the_ones_viewer_md_lists() {
    let doc = viewer_md::viewer_md();
    // The viewer's icons and the ones the editor uses besides them, each listed in a sentence.
    let listed_after = |opening: &str| -> Vec<String> {
        let start = doc.find(opening).expect("viewer.md lists the icons");
        let sentence = &doc[start..start + doc[start..].find("이다.").expect("the list ends")];
        sentence
            .split('`')
            .skip(1)
            .step_by(2)
            .map(str::to_owned)
            .collect()
    };
    let mut listed = listed_after("뷰어가 쓰는 아이콘은");
    listed.extend(listed_after("편집기가 더 쓰는 아이콘은"));
    let mut names: Vec<&str> = Icon::ALL.iter().map(|i| i.name()).collect();
    let mut listed: Vec<&str> = listed.iter().map(String::as_str).collect();
    names.sort_unstable();
    listed.sort_unstable();
    assert_eq!(names, listed, "the icons of the document and of the look");
}

#[test]
fn a_size_draws_from_the_smallest_design_at_least_as_large() {
    // folder_open has 16, 20, 24 and 28; slide_play has 20 and 24 only.
    assert_eq!(Icon::FolderOpen.design(IconSize::S12).0, 16);
    assert_eq!(Icon::FolderOpen.design(IconSize::S15).0, 16);
    assert_eq!(Icon::FolderOpen.design(IconSize::S20).0, 20);
    assert_eq!(Icon::FolderOpen.design(IconSize::S28).0, 28);
    assert_eq!(Icon::SlidePlay.design(IconSize::S15).0, 20);
    assert_eq!(Icon::SlidePlay.design(IconSize::S28).0, 24);
}

#[test]
fn the_pixels_are_the_recorded_ones() {
    let lines = common::icon_pixel_lines();
    if std::env::var_os("SLIDEGLANCE_LOOK_RECORD").is_some() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/icon-pixels.txt");
        std::fs::write(path, lines.join("\n") + "\n").expect("the record is written");
        return;
    }
    let recorded: Vec<&str> = common::ICON_PIXELS.lines().collect();
    let differ: Vec<String> = lines
        .iter()
        .zip(&recorded)
        .filter(|(now, then)| now != *then)
        .map(|(now, then)| format!("{then} -> {now}"))
        .collect();
    assert_eq!(lines.len(), recorded.len(), "the record has another set");
    assert!(differ.is_empty(), "{}", differ.join("\n"));
}

/// The mesh one frame of `ctx` paints for the search icon in `color`: its texture and its
/// vertices' colour.
fn icon_mesh(
    ctx: &egui::Context,
    look: &Look,
    color: Color32,
    enabled: bool,
) -> Vec<(egui::TextureId, Color32)> {
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        look.paint_icon(
            ui,
            Icon::Search,
            IconSize::S20,
            pos2(10.0, 10.0),
            color,
            enabled,
        );
    });
    // No renderer takes the new textures here.
    out.textures_delta.clear();
    out.shapes
        .into_iter()
        .filter_map(|ClippedShape { shape, .. }| match shape {
            Shape::Mesh(mesh) => Some((mesh.texture_id, mesh.vertices[0].color)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_disabled_icon_is_the_same_texture_at_35_percent() {
    let ctx = egui::Context::default();
    let look = Look::new();
    let ink = Color32::from_rgb(0x24, 0x24, 0x24);
    let enabled = icon_mesh(&ctx, &look, ink, true);
    let disabled = icon_mesh(&ctx, &look, ink, false);
    assert_eq!(enabled.len(), 1);
    assert_eq!(disabled.len(), 1);
    assert_eq!(enabled[0].1, ink);
    assert_eq!(disabled[0].1, ink.gamma_multiply(0.35));
    assert_eq!(enabled[0].0, disabled[0].0, "one texture serves both");
    assert_eq!(look.made().icons, 1);
}
