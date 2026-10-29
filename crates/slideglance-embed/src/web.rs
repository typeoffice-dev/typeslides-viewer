//! The web page's interface: a deck shown in any number of `<canvas>` elements of the page.
//!
//! ```js
//! import init, { Embed } from "./slideglance_embed.js";
//! await init();
//! const embed = await Embed.create("fonts/");        // fetches the first face of the font set
//! const slides = embed.open(new Uint8Array(pptx));   // the number of slides
//! const view = await embed.attach(canvasElement);    // one slide area
//! view.onEvent((e) => console.log(e.type, e));       // select, editing, intent, hover, show
//! view.goTo(2);
//! view.setHighlights([{ x: 40, y: 40, width: 200, height: 80, fill: [255, 193, 7, 96] },
//!                     { quad: [0, 0, 100, 20, 90, 70, -10, 50], radius: 6 }]);
//! view.setMode("read");                              // "view", "read" or "edit"
//! view.step(true);                                   // the show a click forward
//! ```
//!
//! Every canvas runs its own egui context on the page's one thread and draws its slide at the
//! element's CSS size times `devicePixelRatio`, drawn again when the element is resized. The
//! deck, its build, the app font set and the decoded pictures are the [`Host`]'s, shared by
//! every canvas: each file of the font set is fetched once, from the URL given to
//! `Embed.create`, as the deck's text first asks for it, and every canvas is drawn again
//! when it arrives. Each canvas keeps the textures of its own slide pictures.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::Arc;

use eframe::egui::{Color32, Context, Stroke, Ui};
use eframe::{App, AppCreator, Frame, WebOptions, WebRunner};
use js_sys::{Array, Function, Object, Promise, Reflect, Uint8Array};
use slideglance_canvas::{Highlight, Intent, Mode};
use slideglance_draw::{NodeKey, Point, Rect as SlideRect};
use slideglance_font::{AppFonts, AppStyle, ArrivingSource, LAST_RESORT_FAMILIES, app_font_files};
use slideglance_pptx::ReadLimits;
use wasm_bindgen::JsCast as _;
use wasm_bindgen::prelude::{Closure, JsValue, wasm_bindgen};
use wasm_bindgen_futures::{JsFuture, future_to_promise, spawn_local};
use web_sys::{HtmlCanvasElement, ResizeObserver};

use crate::{Host, SlideView, ViewEvent};

/// What every canvas of the page shares.
struct Shared {
    host: Host,
    /// Where fetched font files arrive; the host's set reads through a clone of it.
    source: ArrivingSource,
    /// The font files fetched or being fetched.
    requested: BTreeSet<String>,
    /// The URL the font files are fetched from, ending in `/`.
    fonts_url: String,
    /// The contexts of the canvases, drawn again when a face arrives.
    contexts: Vec<Context>,
}

/// A deck shown in canvases of the page.
#[wasm_bindgen]
pub struct Embed {
    shared: Rc<RefCell<Shared>>,
}

#[wasm_bindgen]
impl Embed {
    /// An embedding whose font files are fetched from `fonts_url` (a folder URL, with or
    /// without its trailing `/`), once the first face of the set has arrived: the regular face
    /// of the family a family nothing maps draws in. Resolves to the `Embed`.
    pub fn create(fonts_url: String) -> Promise {
        future_to_promise(async move {
            let fonts_url = match fonts_url.ends_with('/') {
                true => fonts_url,
                false => format!("{fonts_url}/"),
            };
            let first = app_font_files()
                .map_err(|e| JsValue::from_str(&e.to_string()))?
                .into_iter()
                .find(|f| {
                    f.family == LAST_RESORT_FAMILIES[0]
                        && matches!(f.style, AppStyle::Regular | AppStyle::Variable)
                })
                .map(|f| f.file)
                .ok_or_else(|| JsValue::from_str("the font lock pins no last-resort face"))?;
            let source = ArrivingSource::new();
            let bytes = fetch(&format!("{fonts_url}{first}")).await?;
            source.insert(first.clone(), Arc::new(bytes));
            let fonts =
                AppFonts::new(source.clone()).map_err(|e| JsValue::from_str(&e.to_string()))?;
            let shared = Shared {
                host: Host::new(Some(Arc::new(fonts))),
                source,
                requested: BTreeSet::from([first]),
                fonts_url,
                contexts: Vec::new(),
            };
            Ok(Embed {
                shared: Rc::new(RefCell::new(shared)),
            }
            .into())
        })
    }

    /// Opens the PPTX package `bytes` in place of the deck shown, in every canvas; answers how
    /// many slides it has.
    ///
    /// # Errors
    ///
    /// Why the package could not be read.
    pub fn open(&self, bytes: &[u8]) -> Result<u32, JsValue> {
        let mut shared = self.shared.borrow_mut();
        let slides = shared
            .host
            .open_pptx(bytes.to_vec(), &ReadLimits::default())
            .map_err(|e| JsValue::from_str(&e))?;
        for ctx in &shared.contexts {
            ctx.request_repaint();
        }
        Ok(slides as u32)
    }

    /// The number of slides of the deck shown.
    pub fn slides(&self) -> u32 {
        self.shared.borrow().host.slides() as u32
    }

    /// The font files fetched so far, by file name.
    #[wasm_bindgen(js_name = fetchedFonts)]
    pub fn fetched_fonts(&self) -> Array {
        self.shared
            .borrow()
            .requested
            .iter()
            .map(|f| JsValue::from_str(f))
            .collect()
    }

    /// Shows the deck in `canvas`, its first slide in view mode. Resolves to the canvas's
    /// [`EmbedView`] once it runs.
    pub fn attach(&self, canvas: HtmlCanvasElement) -> Promise {
        let shared = Rc::clone(&self.shared);
        future_to_promise(async move {
            let view = shared.borrow_mut().host.view();
            let handle = Rc::new(RefCell::new(Attached {
                view,
                listener: None,
                ctx: None,
                observer: None,
                runner: None,
            }));
            let app_handle = Rc::clone(&handle);
            let app_shared = Rc::clone(&shared);
            let drawn_in = canvas.clone();
            let creator: AppCreator<'static> = Box::new(move |creation| {
                let ctx = creation.egui_ctx.clone();
                app_shared.borrow_mut().contexts.push(ctx.clone());
                app_handle.borrow_mut().ctx = Some(ctx);
                Ok(Box::new(CanvasApp {
                    shared: app_shared,
                    attached: app_handle,
                    canvas: drawn_in,
                }))
            });
            let runner = WebRunner::new();
            runner
                .start(canvas.clone(), WebOptions::default(), creator)
                .await?;
            let observer = observe_resizes(&handle, &canvas)?;
            {
                let mut attached = handle.borrow_mut();
                attached.observer = Some(observer);
                attached.runner = Some(runner);
            }
            Ok(EmbedView {
                shared,
                attached: handle,
            }
            .into())
        })
    }
}

/// One canvas of the page showing the deck.
#[wasm_bindgen]
pub struct EmbedView {
    shared: Rc<RefCell<Shared>>,
    attached: Rc<RefCell<Attached>>,
}

/// A resize observer of a canvas with the callback it calls.
type Observer = (ResizeObserver, Closure<dyn FnMut()>);

/// What a canvas keeps: its view of the deck and the page's listener.
struct Attached {
    view: SlideView,
    listener: Option<Function>,
    ctx: Option<Context>,
    observer: Option<Observer>,
    runner: Option<WebRunner>,
}

#[wasm_bindgen]
impl EmbedView {
    /// Shows the slide at `index` (from 0) at rest.
    #[wasm_bindgen(js_name = goTo)]
    pub fn go_to(&self, index: u32) {
        self.change(|v, _| v.go_to(index as usize));
    }

    /// The slide shown, from 0.
    pub fn slide(&self) -> u32 {
        self.attached.borrow().view.slide() as u32
    }

    /// `"view"` (draws, reports the element under the pointer), `"read"` (also selects an
    /// element and its words to copy them) or `"edit"` (also hands back edit intents).
    ///
    /// # Errors
    ///
    /// Another name.
    #[wasm_bindgen(js_name = setMode)]
    pub fn set_mode(&self, mode: &str) -> Result<(), JsValue> {
        let mode = match mode {
            "view" => Mode::View,
            "read" => Mode::Read,
            "edit" => Mode::Edit,
            other => return Err(JsValue::from_str(&format!("no mode {other:?}"))),
        };
        self.change(|v, _| v.set_mode(mode));
        Ok(())
    }

    /// Marks `marks` on the slide shown, in place of the ones marked: each an object with
    /// `x`, `y`, `width`, `height` (a box) or `quad` (eight numbers, four corners around the
    /// area), in slide px, and optional `radius` (slide px), `fill` and `stroke` (`{ width,
    /// color }`), colours as `[r, g, b, a]` in 0 to 255.
    ///
    /// # Errors
    ///
    /// A mark of neither form.
    #[wasm_bindgen(js_name = setHighlights)]
    pub fn set_highlights(&self, marks: Array) -> Result<(), JsValue> {
        let marks = marks
            .iter()
            .map(|m| highlight(&m))
            .collect::<Result<Vec<_>, _>>()?;
        self.change(|v, _| v.set_highlights(marks));
        Ok(())
    }

    /// The name assistive technology reads for the slide, in the page's words.
    #[wasm_bindgen(js_name = setLabel)]
    pub fn set_label(&self, label: Option<String>) {
        self.change(|v, _| v.set_label(label));
    }

    /// Plays the show from the slide shown.
    #[wasm_bindgen(js_name = startShow)]
    pub fn start_show(&self) {
        self.change(|v, host| v.start_show(host));
    }

    /// Moves the show a click forward, or back when `forward` is false.
    pub fn step(&self, forward: bool) {
        self.change(|v, host| v.step(host, forward));
    }

    /// Shows the slide the show stands on at rest.
    #[wasm_bindgen(js_name = stopShow)]
    pub fn stop_show(&self) {
        self.change(|v, _| v.stop_show());
    }

    /// Calls `listener` with each event of the canvas: `{ type: "select", keys }`,
    /// `{ type: "editing", key, cell }`, `{ type: "intent", kind, keys, detail }`,
    /// `{ type: "hover", key }`, `{ type: "show", slide, step }` (`slide` null at its end).
    #[wasm_bindgen(js_name = onEvent)]
    pub fn on_event(&self, listener: Option<Function>) {
        self.attached.borrow_mut().listener = listener;
    }

    /// Stops drawing in the canvas and forgets it.
    pub fn destroy(&self) {
        let mut attached = self.attached.borrow_mut();
        if let Some((observer, _)) = &attached.observer {
            observer.disconnect();
        }
        attached.observer = None;
        if let Some(runner) = attached.runner.take() {
            runner.destroy();
        }
        let mut shared = self.shared.borrow_mut();
        shared.host.drop_view(&attached.view);
        if let Some(ctx) = attached.ctx.take() {
            shared.contexts.retain(|c| *c != ctx);
        }
    }

    /// Changes the view and draws it again.
    fn change(&self, change: impl FnOnce(&mut SlideView, &Host)) {
        let shared = self.shared.borrow();
        let mut attached = self.attached.borrow_mut();
        change(&mut attached.view, &shared.host);
        if let Some(ctx) = &attached.ctx {
            ctx.request_repaint();
        }
    }
}

/// The app eframe runs in one canvas.
struct CanvasApp {
    shared: Rc<RefCell<Shared>>,
    attached: Rc<RefCell<Attached>>,
    canvas: HtmlCanvasElement,
}

impl App for CanvasApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut Frame) {
        fit_canvas(&self.canvas, ui.ctx());
        let events = {
            let mut shared = self.shared.borrow_mut();
            shared.host.follow_fonts();
            fetch_pending(&self.shared, &mut shared);
            let mut attached = self.attached.borrow_mut();
            attached.view.ui(ui, &mut shared.host)
        };
        let listener = self.attached.borrow().listener.clone();
        if let Some(listener) = listener {
            for event in events {
                if let Err(e) = listener.call1(&JsValue::NULL, &event_object(&event)) {
                    web_sys::console::error_1(&e);
                }
            }
        }
    }
}

/// Fetches the font files the deck's builds asked for that no canvas fetched yet; each that
/// arrives draws every canvas again.
fn fetch_pending(handle: &Rc<RefCell<Shared>>, shared: &mut Shared) {
    for file in shared.host.pending_faces() {
        if !shared.requested.insert(file.clone()) {
            continue;
        }
        let url = format!("{}{file}", shared.fonts_url);
        let handle = Rc::clone(handle);
        spawn_local(async move {
            let fetched = fetch(&url).await;
            let shared = handle.borrow();
            match fetched {
                Ok(bytes) => shared.source.insert(file, Arc::new(bytes)),
                Err(e) => web_sys::console::error_1(&e),
            }
            for ctx in &shared.contexts {
                ctx.request_repaint();
            }
        });
    }
}

/// Keeps the backing store of `canvas` at its CSS size times the device pixel ratio, so a
/// point is a CSS pixel and the slide fills the element at every ratio.
fn fit_canvas(canvas: &HtmlCanvasElement, ctx: &Context) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let ratio = window.device_pixel_ratio();
    if !(ratio.is_finite() && ratio > 0.0) {
        return;
    }
    let rect = canvas.get_bounding_client_rect();
    let side = |css: f64| (css * ratio).round().max(1.0) as u32;
    let (width, height) = (side(rect.width()), side(rect.height()));
    if canvas.width() != width || canvas.height() != height {
        canvas.set_width(width);
        canvas.set_height(height);
        ctx.request_repaint();
    }
}

/// Draws the canvas again whenever the page resizes its element.
fn observe_resizes(
    attached: &Rc<RefCell<Attached>>,
    canvas: &HtmlCanvasElement,
) -> Result<Observer, JsValue> {
    let handle = Rc::clone(attached);
    let resized = Closure::<dyn FnMut()>::new(move || {
        if let Some(ctx) = &handle.borrow().ctx {
            ctx.request_repaint();
        }
    });
    let observer = ResizeObserver::new(resized.as_ref().unchecked_ref())?;
    observer.observe(canvas);
    Ok((observer, resized))
}

/// The highlight the page's object `m` describes ([`EmbedView::set_highlights`]).
fn highlight(m: &JsValue) -> Result<Highlight, JsValue> {
    let number = |name: &str| Reflect::get(m, &JsValue::from_str(name)).ok()?.as_f64();
    let colour = |value: JsValue| -> Option<Color32> {
        let parts: Vec<u8> = Array::from(&value)
            .iter()
            .map(|v| v.as_f64().map(|c| c.clamp(0.0, 255.0) as u8))
            .collect::<Option<_>>()?;
        match parts[..] {
            [r, g, b, a] => Some(Color32::from_rgba_unmultiplied(r, g, b, a)),
            [r, g, b] => Some(Color32::from_rgb(r, g, b)),
            _ => None,
        }
    };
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

/// The page's object for `event` ([`EmbedView::on_event`]).
fn event_object(event: &ViewEvent) -> JsValue {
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
    }
    object.into()
}

async fn fetch(url: &str) -> Result<Vec<u8>, JsValue> {
    let window = web_sys::window().ok_or_else(|| JsValue::from_str("no window"))?;
    let response: web_sys::Response = JsFuture::from(window.fetch_with_str(url))
        .await?
        .dyn_into()?;
    if !response.ok() {
        return Err(JsValue::from_str(&format!("{url}: {}", response.status())));
    }
    let buffer = JsFuture::from(response.array_buffer()?).await?;
    Ok(Uint8Array::new(&buffer).to_vec())
}
