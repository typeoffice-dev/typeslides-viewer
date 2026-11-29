//! Every widget entry of the workspace's clippy.toml names a real egui item. The entries carry
//! `allow-invalid = true` (some crates of the workspace do not depend on egui), so clippy skips a
//! misspelled one silently; here each entry is written once more as code the compiler checks,
//! and the test fails when the two lists differ. A renamed egui item fails to compile here.
#![cfg(not(target_arch = "wasm32"))]

use std::collections::BTreeSet;
use std::path::Path;

use egui::{Context, LayerId, Rect, Ui};

/// The widget entries of the workspace's clippy.toml, below its marker.
fn configured() -> BTreeSet<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../clippy.toml");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let at = text
        .find("# ---- widgets written once")
        .expect("the workspace's clippy.toml has its widget marker");
    text[at..]
        .lines()
        .filter_map(|line| {
            let rest = line.trim().strip_prefix("{ path = \"")?;
            Some(rest[..rest.find('"')?].to_string())
        })
        .collect()
}

/// Every path the probes name, each next to code that uses it. The code is compiled, never run.
#[allow(
    clippy::let_underscore_must_use,
    unused_must_use,
    reason = "the probes only have to compile"
)]
fn probed(ui: &mut Ui, ctx: &Context) -> BTreeSet<&'static str> {
    let mut names = BTreeSet::new();
    let run = false;
    // A method of `Ui`, called with arguments.
    macro_rules! ui_method {
        ($method:ident ( $($arg:expr),* )) => {{
            names.insert(concat!("egui::Ui::", stringify!($method)));
            if run {
                let _ = ui.$method($($arg),*);
            }
        }};
    }
    // An associated function of an egui type, called with arguments.
    macro_rules! function {
        ($ty:ident :: $f:ident ( $($arg:expr),* )) => {{
            names.insert(concat!("egui::", stringify!($ty), "::", stringify!($f)));
            if run {
                let _ = egui::$ty::$f($($arg),*);
            }
        }};
    }
    // An egui type.
    macro_rules! ty {
        ($ty:ident $(< $lt:lifetime >)?) => {{
            names.insert(concat!("egui::", stringify!($ty)));
            let _: Option<egui::$ty $(< $lt >)?> = None;
        }};
    }
    let rect = Rect::NOTHING;
    let (mut flag, mut text, mut angle) = (false, String::new(), 0.0_f32);
    let mut color = egui::Color32::BLACK;
    ui_method!(painter());
    ui_method!(painter_at(rect));
    ui_method!(allocate_painter(egui::Vec2::ZERO, egui::Sense::hover()));
    ui_method!(label(""));
    ui_method!(colored_label(egui::Color32::BLACK, ""));
    ui_method!(heading(""));
    ui_method!(monospace(""));
    ui_method!(code(""));
    ui_method!(small(""));
    ui_method!(strong(""));
    ui_method!(weak(""));
    ui_method!(link(""));
    ui_method!(hyperlink(""));
    ui_method!(hyperlink_to("", ""));
    ui_method!(text_edit_singleline(&mut text));
    ui_method!(text_edit_multiline(&mut text));
    ui_method!(code_editor(&mut text));
    ui_method!(button(""));
    ui_method!(small_button(""));
    ui_method!(checkbox(&mut flag, ""));
    ui_method!(toggle_value(&mut flag, ""));
    ui_method!(radio(false, ""));
    ui_method!(radio_value(&mut flag, true, ""));
    ui_method!(selectable_label(false, ""));
    ui_method!(selectable_value(&mut flag, true, ""));
    ui_method!(separator());
    ui_method!(spinner());
    ui_method!(drag_angle(&mut angle));
    ui_method!(image(""));
    ui_method!(color_edit_button_srgba(&mut color));
    ui_method!(collapsing("", |_| ()));
    ui_method!(menu_button("", |_| ()));
    names.insert("egui::Context::layer_painter");
    if run {
        let _ = ctx.layer_painter(LayerId::background());
    }
    function!(Painter::new(ctx.clone(), LayerId::background(), rect));
    function!(Color32::from_rgb(0, 0, 0));
    function!(Color32::from_rgb_additive(0, 0, 0));
    function!(Color32::from_rgba_premultiplied(0, 0, 0, 0));
    function!(Color32::from_rgba_unmultiplied(0, 0, 0, 0));
    function!(Color32::from_gray(0));
    function!(Color32::from_black_alpha(0));
    function!(Color32::from_white_alpha(0));
    function!(Color32::from_additive_luminance(0));
    function!(Color32::from_hex("#000000"));
    function!(FontId::new(1.0, egui::FontFamily::Proportional));
    function!(FontId::proportional(1.0));
    function!(FontId::monospace(1.0));
    ty!(Button<'static>);
    ty!(Checkbox<'static>);
    ty!(DragValue<'static>);
    ty!(Hyperlink);
    ty!(Link);
    ty!(Image<'static>);
    ty!(Label);
    ty!(ProgressBar);
    ty!(RadioButton<'static>);
    ty!(RangeSlider<'static>);
    ty!(Separator);
    ty!(Slider<'static>);
    ty!(Spinner);
    ty!(TextEdit<'static>);
    ty!(ComboBox<'static>);
    ty!(Painter);
    ty!(Frame);
    ty!(Panel);
    ty!(CentralPanel);
    ty!(Window<'static>);
    ty!(Modal);
    ty!(ScrollArea);
    ty!(Stroke);
    ty!(Shape);
    ty!(Color32);
    ty!(RichText);
    ty!(FontId);
    let _ = (flag, text, angle, color);
    names
}

#[test]
fn every_widget_entry_names_a_real_egui_item() {
    let ctx = Context::default();
    let mut probes = BTreeSet::new();
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| probes = probed(ui, &ctx));
    out.textures_delta.clear();
    let probes: BTreeSet<String> = probes.into_iter().map(String::from).collect();
    let configured = configured();
    let unprobed: Vec<&String> = configured.difference(&probes).collect();
    let unconfigured: Vec<&String> = probes.difference(&configured).collect();
    assert!(
        unprobed.is_empty() && unconfigured.is_empty(),
        "clippy.toml entries no compiled probe names: {unprobed:?}; probes clippy.toml lacks: {unconfigured:?}"
    );
}
