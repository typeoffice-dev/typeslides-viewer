//! The call that draws a slide for the page's own list or strip, and the object it answers with.
//! The request waits in the viewer ([`slideglance_viewer::frameless`]'s thumbnail queue) and the
//! frame that finds it drawn settles the Promise (`app.rs`).

use js_sys::{Promise, Reflect};
use wasm_bindgen::prelude::{JsValue, wasm_bindgen};

use super::View;
use super::calls::SlidesCall;
use crate::protocol::calls::Call;
use crate::protocol::convert::error;

#[wasm_bindgen]
impl View {
    /// Draws the slide `index` (from 0) `width` device pixels wide, for the page's own list or
    /// strip; resolves to `{ index, key, width, height, pixels }`, `pixels` a `Uint8ClampedArray` of
    /// straight RGBA bytes that an `ImageData` takes. `options.priority` (default 0, the lower the
    /// sooner) and `options.signal` (an `AbortSignal` that drops a request not yet drawn, which
    /// rejects with `cancelled`) are optional. The slide is drawn the way the grid of all slides
    /// draws its previews, one a still frame. Rejects with `no-deck`, `no-slide`, `bad-arguments`
    /// (a width of 0 or past 4096), `busy` (1024 requests or 1 GiB of rasters wait), `cancelled`, `superseded` (another presentation was opened)
    /// or `cannot-draw`. A slide asked for again at the same width answers from what is kept
    /// until a build changes it; the `deck` event names the slides it changed.
    pub fn thumbnail(&self, index: u32, width: u32, options: JsValue) -> Promise {
        let get = |name: &str| {
            Reflect::get(&options, &JsValue::from_str(name))
                .ok()
                .filter(|v| !v.is_undefined() && !v.is_null())
        };
        let priority = get("priority")
            .and_then(|v| v.as_f64())
            .map_or(0, |p| p as i32);
        let signal = get("signal");
        let aborted = signal.as_ref().is_some_and(|s| {
            Reflect::get(s, &JsValue::from_str("aborted"))
                .ok()
                .and_then(|v| v.as_bool())
                == Some(true)
        });
        if aborted {
            return Promise::reject(&error("cancelled", "the request was cancelled"));
        }
        self.handle.call(move |settle| {
            Call::Product(SlidesCall::Thumbnail {
                index: index as usize,
                width: width as usize,
                priority,
                signal,
                settle,
            })
        })
    }
}

/// The page's object for a thumbnail: `{ index, key, width, height, pixels }`, `pixels` the
/// straight RGBA bytes as a `Uint8ClampedArray` (an `ImageData`'s data).
pub(super) fn object(thumbnail: &slideglance_viewer::frameless::Thumbnail) -> JsValue {
    let object = js_sys::Object::new();
    let pixels = &thumbnail.pixels;
    let bytes = js_sys::Uint8ClampedArray::from(pixels.rgba.as_slice());
    for (name, value) in [
        ("index", JsValue::from_f64(thumbnail.index as f64)),
        ("key", JsValue::from_str(&thumbnail.key)),
        ("width", JsValue::from_f64(pixels.width as f64)),
        ("height", JsValue::from_f64(pixels.height as f64)),
        ("pixels", bytes.into()),
    ] {
        // Setting a property of a plain object does not fail.
        let _ = js_sys::Reflect::set(&object, &JsValue::from_str(name), &value);
    }
    object.into()
}
