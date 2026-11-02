//! The page's objects for highlights and events, read and made with `js_sys`.

use eframe::egui::{Color32, Stroke};
use js_sys::{Array, Object, Reflect};
use slideglance_canvas::{Highlight, Intent};
use slideglance_draw::{NodeKey, Point, Rect as SlideRect};
use slideglance_font::HostedFace;
use wasm_bindgen::prelude::JsValue;

use crate::ViewEvent;

/// The colour the page's array of three (`[r, g, b]`) or four (`[r, g, b, a]`) numbers from 0 to
/// 255 stands for.
pub(super) fn colour(value: JsValue) -> Option<Color32> {
    let parts: Vec<u8> = Array::from(&value)
        .iter()
        .map(|v| v.as_f64().map(|c| c.clamp(0.0, 255.0) as u8))
        .collect::<Option<_>>()?;
    match parts[..] {
        [r, g, b, a] => Some(Color32::from_rgba_unmultiplied(r, g, b, a)),
        [r, g, b] => Some(Color32::from_rgb(r, g, b)),
        _ => None,
    }
}

/// The highlight the page's object `m` describes (`EmbedView::set_highlights`).
pub(super) fn highlight(m: &JsValue) -> Result<Highlight, JsValue> {
    let number = |name: &str| Reflect::get(m, &JsValue::from_str(name)).ok()?.as_f64();
    let field = |name: &str| {
        Reflect::get(m, &JsValue::from_str(name))
            .ok()
            .filter(|v| !v.is_undefined())
    };
    let fill = field("fill")
        .and_then(colour)
        .unwrap_or(Color32::from_rgba_unmultiplied(0xff, 0xc1, 0x07, 0x60));
    let mut mark = match field("quad") {
        Some(quad) => {
            let n: Vec<f64> = Array::from(&quad)
                .iter()
                .filter_map(|v| v.as_f64())
                .collect();
            let [x0, y0, x1, y1, x2, y2, x3, y3] = n[..] else {
                return Err(JsValue::from_str("a quad is eight numbers"));
            };
            Highlight::quad(
                [
                    Point::new(x0, y0),
                    Point::new(x1, y1),
                    Point::new(x2, y2),
                    Point::new(x3, y3),
                ],
                fill,
            )
        }
        None => {
            let (Some(x), Some(y), Some(w), Some(h)) =
                (number("x"), number("y"), number("width"), number("height"))
            else {
                return Err(JsValue::from_str("a box has x, y, width and height"));
            };
            Highlight::boxed(SlideRect::new(x, y, w, h), fill)
        }
    };
    if let Some(r) = number("radius") {
        mark = mark.radius(r);
    }
    if let Some(stroke) = field("stroke") {
        let width = Reflect::get(&stroke, &JsValue::from_str("width"))?
            .as_f64()
            .unwrap_or(1.0);
        let color = Reflect::get(&stroke, &JsValue::from_str("color"))
            .ok()
            .and_then(colour)
            .unwrap_or(Color32::BLACK);
        mark = mark.stroke(Stroke::new(width as f32, color));
    }
    Ok(mark)
}

/// The page's object for `event` (`EmbedView::on_event`).
pub(super) fn event_object(event: &ViewEvent) -> JsValue {
    let object = Object::new();
    let set = |name: &str, value: JsValue| {
        // Setting a property of a plain object does not fail.
        let _ = Reflect::set(&object, &JsValue::from_str(name), &value);
    };
    let key = |k: &NodeKey| JsValue::from_str(k.as_str());
    let keys = |ks: &[NodeKey]| JsValue::from(ks.iter().map(key).collect::<Array>());
    match event {
        ViewEvent::Selected(selected) => {
            set("type", "select".into());
            set("keys", keys(selected));
        }
        ViewEvent::Editing(words) => {
            set("type", "editing".into());
            set("key", words.as_ref().map_or(JsValue::NULL, |w| key(&w.key)));
            let cell = words
                .as_ref()
                .and_then(|w| w.cell)
                .map_or(JsValue::NULL, |(r, c)| {
                    JsValue::from(Array::of2(&(r as u32).into(), &(c as u32).into()))
                });
            set("cell", cell);
        }
        ViewEvent::Intent(intent) => {
            set("type", "intent".into());
            let (kind, touched): (&str, Vec<NodeKey>) = match intent {
                Intent::Move { keys, .. } => ("move", keys.clone()),
                Intent::Resize { key, .. } => ("resize", vec![key.clone()]),
                Intent::Rotate { key, .. } => ("rotate", vec![key.clone()]),
                Intent::Adjust { key, .. } => ("adjust", vec![key.clone()]),
                Intent::Connect { key, .. } => ("connect", vec![key.clone()]),
                Intent::Replace { key, .. } => ("replace", vec![key.clone()]),
                Intent::Flip { keys, .. } => ("flip", keys.clone()),
                Intent::Place { keys, .. } => ("place", keys.clone()),
                Intent::Free { keys, .. } => ("free", keys.clone()),
                Intent::Insert { .. } => ("insert", Vec::new()),
                Intent::Select(keys) => ("select", keys.clone()),
                Intent::Text(_) => ("text", Vec::new()),
            };
            set("kind", kind.into());
            set("keys", keys(&touched));
            if let Intent::Replace { text, .. } = intent {
                set("text", JsValue::from_str(text));
            }
            set("detail", JsValue::from_str(&format!("{intent:?}")));
        }
        ViewEvent::Hovered(k) => {
            set("type", "hover".into());
            set("key", k.as_ref().map_or(JsValue::NULL, key));
        }
        ViewEvent::Show(at) => {
            set("type", "show".into());
            set(
                "slide",
                at.map_or(JsValue::NULL, |(s, _)| (s as u32).into()),
            );
            set("step", at.map_or(JsValue::NULL, |(_, s)| (s as u32).into()));
        }
        ViewEvent::Picked(slide) => {
            set("type", "pick".into());
            set("slide", (*slide as u32).into());
        }
        ViewEvent::Marked(slide) => {
            set("type", "mark".into());
            set("slide", (*slide as u32).into());
        }
        ViewEvent::GridHovered(slide) => {
            set("type", "gridhover".into());
            set("slide", slide.map_or(JsValue::NULL, |s| (s as u32).into()));
        }
        ViewEvent::Layout(layout) => {
            set("type", "layout".into());
            set("layout", layout.name().into());
        }
    }
    object.into()
}

/// The faces of the hosted index the page's array `index` describes (`Embed.create`'s
/// `options.hosted`, `Embed::set_hosted_fonts`).
pub(super) fn hosted_faces(index: &JsValue) -> Result<Vec<HostedFace>, JsValue> {
    if !Array::is_array(index) {
        return Err(JsValue::from_str("the hosted index is an array"));
    }
    Array::from(index)
        .iter()
        .enumerate()
        .map(|(at, entry)| {
            hosted_face(&entry).map_err(|why| JsValue::from_str(&format!("hosted[{at}]: {why}")))
        })
        .collect()
}

/// The face the page's object `entry` describes.
fn hosted_face(entry: &JsValue) -> Result<HostedFace, String> {
    let field = |name: &str| {
        Reflect::get(entry, &JsValue::from_str(name))
            .ok()
            .filter(|v| !v.is_undefined() && !v.is_null())
    };
    let url = field("url")
        .and_then(|v| v.as_string())
        .filter(|u| !u.is_empty())
        .ok_or("an entry has a url")?;
    let families: Vec<String> = field("families")
        .filter(Array::is_array)
        .map(|v| {
            Array::from(&v)
                .iter()
                .filter_map(|n| n.as_string())
                .collect()
        })
        .filter(|names: &Vec<String>| !names.is_empty())
        .ok_or("an entry has families")?;
    let flag = |name: &str| field(name).and_then(|v| v.as_bool()).unwrap_or(false);
    let number = |name: &str| field(name).and_then(|v| v.as_f64());
    let face_index = number("faceIndex").map_or(0, |n| n.clamp(0.0, f64::from(u32::MAX)) as u32);
    let face = HostedFace::new(families, flag("bold"), flag("italic"), url, face_index);
    Ok(match number("weight") {
        Some(weight) => face.with_weight(weight.clamp(1.0, 1000.0) as u16),
        None => face,
    })
}
