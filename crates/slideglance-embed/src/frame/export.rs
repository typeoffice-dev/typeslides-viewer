//! The export of the presentation as a PPTX package: the bytes go to the host, which saves them
//! where it saves files; the embed starts no download.

use js_sys::{Array, Object, Promise, Reflect, Uint8Array};
use wasm_bindgen::prelude::{JsValue, wasm_bindgen};

use super::View;
use crate::protocol::convert::error;

#[wasm_bindgen]
impl View {
    /// Writes the changes the presentation holds in memory only (ink drawn, slides hidden since
    /// it was opened or last exported) into the package it was opened from. Resolves to
    /// `{ bytes: Uint8Array, name, warnings: [text] }`: `name` is the file name to save it under
    /// and `warnings` names what the write lost (a digital signature over a part it changed).
    /// Rejects with `no-package` when the presentation was not opened from a PPTX package, with
    /// `random` when a protected package could not be protected again, with `unverified` for a
    /// protected package opened though its integrity check failed that holds changes, else
    /// `export-failed`.
    #[wasm_bindgen(js_name = exportPptx)]
    pub fn export_pptx(&self) -> Promise {
        self.apply(|viewer| {
            let written = viewer
                .export_pptx()
                .map_err(|e| error(e.code(), &e.to_string()))?;
            let out = Object::new();
            let name = JsValue::from_str(&viewer.pptx_name());
            let warnings: Array = written
                .warnings
                .iter()
                .map(|w| JsValue::from_str(w))
                .collect();
            for (key, value) in [
                (
                    "bytes",
                    JsValue::from(Uint8Array::from(written.bytes.as_slice())),
                ),
                ("name", name),
                ("warnings", warnings.into()),
            ] {
                Reflect::set(&out, &JsValue::from_str(key), &value)?;
            }
            Ok(out.into())
        })
    }
}
