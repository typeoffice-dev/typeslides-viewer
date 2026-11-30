//! The values every product's embedding hands a host, as JavaScript objects, and the values a
//! host gives back.

use std::collections::BTreeMap;

use js_sys::{Array, Error, Object, Reflect};
use slideglance_font::HostedFace;
use typecore_app::online_video::OnlineVideo;
use wasm_bindgen::JsCast as _;
use wasm_bindgen::prelude::JsValue;

/// The error a call is rejected with: an `Error` carrying `code`, which a host tests.
pub fn error(code: &str, message: &str) -> JsValue {
    let error = Error::new(message);
    if let Err(e) = Reflect::set(&error, &JsValue::from_str("code"), &JsValue::from_str(code)) {
        web_sys::console::error_1(&e);
    }
    error.into()
}

/// Sets the property `name` of `object` to `value`.
pub fn set_property(object: &Object, name: &str, value: impl Into<JsValue>) {
    set(object, name, value);
}

fn set(object: &Object, name: &str, value: impl Into<JsValue>) {
    if let Err(e) = Reflect::set(object, &JsValue::from_str(name), &value.into()) {
        web_sys::console::error_1(&e);
    }
}

pub fn strings<'a>(items: impl IntoIterator<Item = &'a str>) -> Array {
    items.into_iter().map(JsValue::from_str).collect()
}

pub fn optional<T: Into<JsValue>>(value: Option<T>) -> JsValue {
    value.map_or(JsValue::NULL, Into::into)
}

/// The `queued` event: a call that needs the presentation built whole waits for it.
pub fn queued(call: &str, command: Option<&str>) -> JsValue {
    let o = Object::new();
    set(&o, "type", "queued");
    set(&o, "call", call);
    set(&o, "command", optional(command));
    o.into()
}

/// The names of the fonts fetched, as the array `fetchedFonts()` resolves to.
pub fn names(names: &[String]) -> JsValue {
    strings(names.iter().map(String::as_str)).into()
}

/// The egui events of a key the host hands over: `{ key, code?, shift?, ctrl?, alt?, meta? }`,
/// a press and a release, read as eframe reads a key of the browser (the key's name, else its
/// code; ⌘ or Ctrl as the command modifier).
pub fn key_events(init: &JsValue) -> Result<Vec<egui::Event>, JsValue> {
    let text = |name: &str| {
        Reflect::get(init, &JsValue::from_str(name))
            .ok()
            .and_then(|v| v.as_string())
    };
    let flag = |name: &str| {
        Reflect::get(init, &JsValue::from_str(name))
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    };
    let key = text("key")
        .and_then(|k| egui::Key::from_name(&k))
        .or_else(|| text("code").and_then(|c| egui::Key::from_name(&c)))
        .ok_or_else(|| error("bad-arguments", "a key has a known key name"))?;
    let modifiers = egui::Modifiers {
        alt: flag("alt"),
        ctrl: flag("ctrl"),
        shift: flag("shift"),
        mac_cmd: flag("meta"),
        command: flag("ctrl") || flag("meta"),
    };
    let event = |pressed| egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    };
    Ok(vec![event(true), event(false)])
}

/// The faces of the hosted index the array `index` describes (`createView`'s `options.hosted`,
/// `view.setHostedFonts`).
pub fn hosted_faces(index: &JsValue) -> Result<Vec<HostedFace>, JsValue> {
    if !Array::is_array(index) {
        return Err(error("bad-arguments", "the hosted index is an array"));
    }
    Array::from(index)
        .iter()
        .enumerate()
        .map(|(at, entry)| {
            hosted_face(&entry)
                .map_err(|why| error("bad-arguments", &format!("hosted[{at}]: {why}")))
        })
        .collect()
}

/// The face the object `entry` describes: `{ families, bold, italic, url, faceIndex?, weight? }`.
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

/// The files of a folder the object `files` describes: each property a path below the folder
/// and its value the bytes (`Uint8Array`).
pub fn folder(files: &JsValue) -> Result<BTreeMap<String, Vec<u8>>, JsValue> {
    let Some(object) = files.dyn_ref::<Object>() else {
        return Err(error(
            "bad-arguments",
            "the files are an object of paths and bytes",
        ));
    };
    let mut out = BTreeMap::new();
    for key in Object::keys(object).iter() {
        let Some(path) = key.as_string() else {
            continue;
        };
        let value = Reflect::get(object, &key)?;
        let bytes = value
            .dyn_into::<js_sys::Uint8Array>()
            .map_err(|_| error("bad-arguments", &format!("{path} is not a Uint8Array")))?;
        out.insert(path, bytes.to_vec());
    }
    Ok(out)
}

/// The policy for online videos from `createView`'s `options.onlineVideo`: absent or `false` for
/// none, `true` for the built-in providers, or `{ origins: [host or origin, ...] }` for those
/// hosts and their subdomains.
pub fn online_video(option: &JsValue) -> Result<OnlineVideo, JsValue> {
    if option.is_undefined() || option.is_null() || option.as_bool() == Some(false) {
        return Ok(OnlineVideo::Off);
    }
    if option.as_bool() == Some(true) {
        return Ok(OnlineVideo::providers());
    }
    let origins = Reflect::get(option, &JsValue::from_str("origins")).unwrap_or(JsValue::UNDEFINED);
    if !Array::is_array(&origins) {
        return Err(error(
            "bad-arguments",
            "onlineVideo is true or { origins: [hosts] }",
        ));
    }
    let hosts: Vec<String> = Array::from(&origins)
        .iter()
        .filter_map(|o| o.as_string())
        .collect();
    Ok(OnlineVideo::Origins(hosts))
}
