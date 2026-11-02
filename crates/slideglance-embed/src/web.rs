//! The web page's interface: a deck shown in any number of `<canvas>` elements of the page.
//!
//! ```js
//! import init, { Embed } from "./slideglance_embed.js";
//! await init();
//! const embed = await Embed.create("fonts/");        // fetches the first face of the font set
//! // or, with the faces the page's host has installed, as an index of files it serves:
//! // Embed.create("fonts/", { hosted: [{ families: ["Malgun Gothic", "맑은 고딕"], bold: false,
//! //                                     italic: false, url: "/fonts/malgun.ttf" }] })
//! const slides = embed.open(new Uint8Array(pptx));   // the number of slides
//! const view = await embed.attach(canvasElement);    // one slide area
//! view.onEvent((e) => console.log(e.type, e));       // select, editing, intent, hover, show, pick, mark, gridhover, layout
//! view.goTo(2);
//! view.setHighlights([{ x: 40, y: 40, width: 200, height: 80, fill: [255, 193, 7, 96] },
//!                     { quad: [0, 0, 100, 20, 90, 70, -10, 50], radius: 6 }]);
//! view.setMode("read");                              // "view", "read" or "edit"
//! view.step(true);                                   // the show a click forward
//! view.setLayout("grid");                            // every slide as a grid of previews; "slide" returns
//! view.setGridSize("large");                         // "small", "medium", "large" or a width in CSS px
//! view.onEvent((e) => e.type === "pick" && console.log("picked", e.slide));
//! ```
//!
//! Every canvas runs its own egui context on the page's one thread and draws its slide at the
//! element's CSS size times `devicePixelRatio`, drawn again when the element is resized. The
//! deck, its build, the app font set and the decoded pictures are the [`Host`]'s, shared by
//! every canvas: each file of the font set is fetched once, from the URL given to
//! `Embed.create`, as the deck's text first asks for it, and every canvas is drawn again
//! when it arrives. A file of the hosted index is fetched the same way from the URL the page
//! gave for it, and no other URL is fetched. Each canvas keeps the textures of its own slide
//! pictures.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::Arc;

use eframe::egui::{Context, Ui};
use eframe::{App, AppCreator, Frame, WebOptions, WebRunner};
use js_sys::{Array, Function, Promise, Reflect, Uint8Array};
use slideglance_canvas::Mode;
use slideglance_font::{
    AppFonts, AppStyle, ArrivingSource, HostedFonts, LAST_RESORT_FAMILIES, app_font_files,
};
use slideglance_pptx::ReadLimits;
use wasm_bindgen::JsCast as _;
use wasm_bindgen::prelude::{Closure, JsValue, wasm_bindgen};
use wasm_bindgen_futures::{JsFuture, future_to_promise, spawn_local};
use web_sys::{HtmlCanvasElement, ResizeObserver};

use crate::{Host, PendingFace, SlideView};

mod convert;
mod layout;

use convert::{event_object, highlight, hosted_faces};

/// What every canvas of the page shares.
struct Shared {
    host: Host,
    /// Where fetched font files arrive; the host's set reads through a clone of it.
    source: ArrivingSource,
    /// The hosted faces the page gave, shared with the font set that reads them.
    hosted: Arc<HostedFonts>,
    /// The font files fetched or being fetched: the set's by file name, the hosted ones by the
    /// URL the page gave.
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
    ///
    /// `options.hosted` is an optional index of faces the page's host serves, read in the
    /// chain where the faces installed on a machine are: an array of `{ families, bold,
    /// italic, url, faceIndex?, weight? }`, one entry per face of a font file (`faceIndex`
    /// is its place in a `.ttc` or `.otc`, 0 by default; `weight` is `OS/2.usWeightClass`
    /// where it is not 400 or, with `bold`, 700). The deck's families are looked up by
    /// `families`, spelled in any case and spacing. Of the entries sharing a family, the
    /// regular face is the one whose weight is nearest 400, the bold face the nearest 700,
    /// and the one later in the array wins a tie. Without the option no hosted face is read.
    pub fn create(fonts_url: String, options: JsValue) -> Promise {
        future_to_promise(async move {
            let hosted = HostedFonts::new(match options.is_undefined() || options.is_null() {
                true => Vec::new(),
                false => match Reflect::get(&options, &JsValue::from_str("hosted"))? {
                    index if index.is_undefined() || index.is_null() => Vec::new(),
                    index => hosted_faces(&index)?,
                },
            });
            let hosted = Arc::new(hosted);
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
            let fonts = AppFonts::new(source.clone())
                .map_err(|e| JsValue::from_str(&e.to_string()))?
                .with_hosted(Arc::clone(&hosted));
            let shared = Shared {
                host: Host::new(Some(Arc::new(fonts))),
                source,
                hosted,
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

    /// Replaces the index of hosted faces (the same entries as `options.hosted` of `create`),
    /// when the host's installed fonts changed. The deck is built again, which lays out only
    /// the slides whose text names a family the new index answers otherwise, and every canvas
    /// draws again only the slides drawn in such a family. A file already fetched is not
    /// fetched again.
    ///
    /// # Errors
    ///
    /// An entry without its families or its url.
    #[wasm_bindgen(js_name = setHostedFonts)]
    pub fn set_hosted_fonts(&self, index: JsValue) -> Result<(), JsValue> {
        let faces = hosted_faces(&index)?;
        let mut shared = self.shared.borrow_mut();
        shared.host.set_hosted_fonts(faces);
        for ctx in &shared.contexts {
            ctx.request_repaint();
        }
        Ok(())
    }

    /// The font files fetched so far: the font set's by file name, the hosted ones by the url
    /// the page gave.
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
                key_guard: None,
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
            let key_guard = layout::guard_page_keys(&handle, &canvas)?;
            {
                let mut attached = handle.borrow_mut();
                attached.observer = Some(observer);
                attached.key_guard = Some(key_guard);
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
    key_guard: Option<layout::KeyGuard>,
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
        if let Some(guard) = attached.key_guard.take() {
            guard.remove();
        }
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

/// Fetches the font files the deck's builds asked for that no canvas fetched yet: the set's
/// from the fonts folder, the hosted ones from the URL the page gave and nowhere else; each
/// that arrives draws every canvas again. A hosted file that cannot be fetched is given up,
/// so the text that waited for it is drawn without it.
fn fetch_pending(handle: &Rc<RefCell<Shared>>, shared: &mut Shared) {
    for pending in shared.host.pending_faces() {
        let (file, url, hosted) = match pending {
            PendingFace::App { file } => {
                let url = format!("{}{file}", shared.fonts_url);
                (file, url, false)
            }
            PendingFace::Hosted { file } => (file.clone(), file, true),
        };
        if !shared.requested.insert(file.clone()) {
            continue;
        }
        let handle = Rc::clone(handle);
        spawn_local(async move {
            let fetched = fetch(&url).await;
            let shared = handle.borrow();
            match (fetched, hosted) {
                (Ok(bytes), false) => shared.source.insert(file, Arc::new(bytes)),
                (Ok(bytes), true) => shared.hosted.supply(file, Arc::new(bytes)),
                (Err(e), false) => web_sys::console::error_1(&e),
                (Err(e), true) => {
                    web_sys::console::error_1(&e);
                    shared.hosted.fail(file, format!("{e:?}"));
                }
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
