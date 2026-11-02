//! The calls that read the deck's content: its facts, the outline, the notes with their
//! formatting. Each answers from the model the last build left, as the viewer's own screens read
//! it, and keeps nothing.

use js_sys::{Array, Object, Promise, Reflect};
use slideglance_viewer::frameless::{
    DeckInfo, NoteParagraph, NoteRun, OutlineEntry, SlideInfo,
};
use wasm_bindgen::prelude::{JsValue, wasm_bindgen};

use super::View;

fn set(object: &Object, name: &str, value: impl Into<JsValue>) {
    if let Err(e) = Reflect::set(object, &JsValue::from_str(name), &value.into()) {
        web_sys::console::error_1(&e);
    }
}

fn optional<T: Into<JsValue>>(value: Option<T>) -> JsValue {
    value.map_or(JsValue::NULL, Into::into)
}

fn strings(items: &[String]) -> Array {
    items.iter().map(|s| JsValue::from_str(s)).collect()
}

fn slide(info: &SlideInfo, into: &Object) {
    set(into, "slide", info.slide as f64);
    set(into, "key", info.key.as_str());
    set(into, "title", optional(info.title.as_deref()));
    set(into, "section", optional(info.section.as_deref()));
    set(into, "layout", optional(info.layout.as_deref()));
    set(into, "hidden", info.hidden);
    set(into, "hasNotes", info.has_notes);
    set(into, "hasMedia", info.has_media);
    let transition = match &info.transition {
        Some(t) => {
            let o = Object::new();
            set(&o, "kind", t.kind.as_str());
            set(&o, "duration", f64::from(t.duration));
            o.into()
        }
        None => JsValue::NULL,
    };
    set(into, "transition", transition);
}

fn deck_info(info: Option<DeckInfo>) -> JsValue {
    let Some(info) = info else {
        return JsValue::NULL;
    };
    let o = Object::new();
    set(&o, "slides", info.slides as f64);
    let size = Object::new();
    set(&size, "width", info.size.0);
    set(&size, "height", info.size.1);
    set(&o, "size", size);
    let sections: Array = info
        .sections
        .iter()
        .map(|s| {
            let section = Object::new();
            set(&section, "name", s.name.as_str());
            set(&section, "first", s.first as f64);
            set(&section, "count", s.count as f64);
            JsValue::from(section)
        })
        .collect();
    set(&o, "sections", sections);
    o.into()
}

fn slide_info(info: Option<SlideInfo>) -> JsValue {
    let Some(info) = info else {
        return JsValue::NULL;
    };
    let o = Object::new();
    slide(&info, &o);
    o.into()
}

fn outline(entries: &[OutlineEntry]) -> JsValue {
    entries
        .iter()
        .map(|entry| {
            let o = Object::new();
            slide(&entry.info, &o);
            set(&o, "texts", strings(&entry.texts));
            set(&o, "notes", strings(&entry.notes));
            JsValue::from(o)
        })
        .collect::<Array>()
        .into()
}

fn run(run: &NoteRun) -> JsValue {
    let o = Object::new();
    set(&o, "text", run.text.as_str());
    set(&o, "bold", run.bold);
    set(&o, "italic", run.italic);
    set(&o, "underline", run.underline);
    set(&o, "strike", run.strike);
    set(&o, "size", optional(run.size));
    set(&o, "color", optional(run.color.as_deref()));
    set(&o, "baseline", optional(run.baseline));
    set(&o, "link", run.link);
    o.into()
}

fn notes(paragraphs: Option<Vec<NoteParagraph>>) -> JsValue {
    let Some(paragraphs) = paragraphs else {
        return JsValue::NULL;
    };
    paragraphs
        .iter()
        .map(|p| {
            let o = Object::new();
            set(&o, "level", p.level as f64);
            set(&o, "runs", p.runs.iter().map(run).collect::<Array>());
            JsValue::from(o)
        })
        .collect::<Array>()
        .into()
}

#[wasm_bindgen]
impl View {
    /// The deck as a whole: `{ slides, size: { width, height }, sections: [{ name, first, count }] }`
    /// (the size in slide px, `first` and the slide numbers from 0), or `null` while no deck is
    /// built.
    #[wasm_bindgen(js_name = deckInfo)]
    pub fn deck_info(&self) -> Promise {
        self.apply(|viewer| Ok(deck_info(viewer.deck_info())))
    }

    /// What the slide `index` is: `{ slide, key, title, section, layout, hidden, hasNotes,
    /// hasMedia, transition: { kind, duration } | null }`, or `null` for a slide the deck lacks.
    #[wasm_bindgen(js_name = slideInfo)]
    pub fn slide_info(&self, index: u32) -> Promise {
        self.apply(move |viewer| Ok(slide_info(viewer.slide_info(index as usize))))
    }

    /// Every slide as the outline lists it: the slide's facts as `slideInfo` gives them, `texts`
    /// (its words in reading order, a line each) and `notes` (its notes, a line each).
    pub fn outline(&self) -> Promise {
        self.apply(|viewer| Ok(outline(&viewer.outline())))
    }

    /// The notes of the slide `index` with their formatting: `[{ level, runs: [{ text, bold,
    /// italic, underline, strike, size, color, baseline, link }] }]`, a paragraph each. `size` is
    /// in points, `color` an `RRGGBB` the run states (a theme colour is `null`), `baseline` the
    /// percent a run is raised or lowered, `link` whether it is a hyperlink. Empty for a slide
    /// without notes, `null` for a slide the deck lacks.
    pub fn notes(&self, index: u32) -> Promise {
        self.apply(move |viewer| Ok(notes(viewer.slide_notes(index as usize))))
    }
}
