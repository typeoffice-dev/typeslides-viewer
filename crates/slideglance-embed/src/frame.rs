//! The embedding in a browser page: the viewer run without its frame on a `<canvas>` of the page,
//! driven by calls (`docs/design/embedding.md` in slideglance-builder, 「프레임 없는 뷰어」).
//!
//! ```js
//! import init, { createView } from "./slideglance_embed.js";
//! await init();
//! const view = await createView(canvas, { fontsUrl: "fonts/", language: "en" });
//! view.onEvent((e) => console.log(e.type, e));      // state, prompt, refused, opened, ...
//! await view.open(bytes, { name: "deck.pptx" });    // resolves with { slides }
//! await view.run("next-slide");                      // a command of the viewer's table
//! console.log(view.state().slide);
//! ```
//!
//! One canvas is one instance of the module: the page keeps one compiled module and makes a
//! view for each canvas (`slideglance.js`).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use js_sys::{Promise, Reflect};
use slideglance_viewer::Viewer;
use slideglance_viewer::WEB_FONT_CACHE;
use typecore_app::dispatch::DispatchCore;
use typecore_app::online_video::OnlineVideo;
use typecore_app::web_page::fonts::Fonts;
use typecore_app::web_page::input::{
    Listener, browser_languages, claim_keys, count_clicks, give_keyboard_on_tap, track_pen,
    watch_fullscreen, watch_visibility,
};
use wasm_bindgen::JsCast as _;
use wasm_bindgen::prelude::{JsValue, wasm_bindgen};
use wasm_bindgen_futures::future_to_promise;

mod animations;
mod app;
mod calls;
mod convert;
mod deck;
mod export;
mod fullscreen;
mod thumbnail;

use app::FrameApp;
use calls::{Call, Package, Shared, function};

/// One canvas of the page and the viewer in it.
#[wasm_bindgen]
pub struct View {
    shared: Rc<RefCell<Shared>>,
    runner: eframe::WebRunner,
    canvas: web_sys::HtmlCanvasElement,
    _listeners: Vec<Listener>,
}

/// Runs the viewer without its frame in `canvas`. `options` may carry `fontsUrl` (the folder the
/// font files are fetched from, `fonts/` by default), `language` (`"ko"` or `"en"`, else the
/// browser's) and `onlineVideo` (`true` for the built-in providers, `{ origins: [...] }` for the
/// hosts a deck's online videos may play from; none by default) and `links` (`"host"`, the
/// default: the embed opens no link itself and a `link` event tells the host; `"open"`: it opens
/// a web address as the viewer does; a link to a slide stays inside either way). Resolves to the
/// view once it draws.
#[wasm_bindgen(js_name = createView)]
pub fn create_view(canvas: web_sys::HtmlCanvasElement, options: JsValue) -> Promise {
    future_to_promise(async move {
        let fonts_url = option_text(&options, "fontsUrl").unwrap_or_else(|| "fonts/".to_owned());
        let language = option_text(&options, "language");
        let hosted = match Reflect::get(&options, &JsValue::from_str("hosted")) {
            Ok(index) if !index.is_undefined() && !index.is_null() => {
                convert::hosted_faces(&index)?
            }
            _ => Vec::new(),
        };
        let links_open = match option_text(&options, "links").as_deref() {
            None | Some("host") => false,
            Some("open") => true,
            Some(_) => {
                return Err(convert::error(
                    "bad-arguments",
                    "links is \"host\" or \"open\"",
                ));
            }
        };
        let online_video = match Reflect::get(&options, &JsValue::from_str("onlineVideo")) {
            Ok(option) => convert::online_video(&option)?,
            Err(_) => OnlineVideo::Off,
        };
        let shared = Rc::new(RefCell::new(Shared::default()));
        let fonts = Fonts::start(&fonts_url, hosted, WEB_FONT_CACHE);
        let mut listeners = Vec::new();
        let clicks = Rc::clone(&shared);
        listeners.extend(count_clicks(&canvas, move |count| {
            clicks.borrow_mut().click_counts.push(count);
        }));
        let pen = Rc::clone(&shared);
        listeners.extend(track_pen(&canvas, move |pressure| {
            pen.borrow_mut().pen = pressure;
        }));
        let field = Rc::clone(&shared);
        listeners.extend(give_keyboard_on_tap(&canvas, move || {
            field.borrow().text_field
        }));
        let claimed = Rc::clone(&shared);
        listeners.extend(claim_keys(canvas.as_ref(), move |key, modifiers| {
            let shared = claimed.borrow();
            !shared.keyboard_off.get() && shared.claimed.iter().any(|c| c.matches(key, modifiers))
        }));
        let shown = Rc::clone(&shared);
        listeners.extend(watch_visibility(move |visible| {
            if visible && shown.borrow().wake_wanted {
                let again = Rc::clone(&shown);
                wasm_bindgen_futures::spawn_local(async move {
                    fullscreen::wake(&again, true).await;
                });
            }
        }));
        let screen = Rc::clone(&shared);
        listeners.extend(watch_fullscreen(move |on| {
            let mut shared = screen.borrow_mut();
            shared.fullscreen.push((on, false));
            if let Some(ctx) = &shared.repaint {
                ctx.request_repaint();
            }
        }));
        let view_canvas = canvas.clone();
        let drawn_in = canvas.clone();
        let app_shared = Rc::clone(&shared);
        let creator: eframe::AppCreator<'static> = Box::new(move |creation| {
            let mut viewer = Viewer::default();
            let mut languages = browser_languages();
            if let Some(language) = language {
                languages.insert(0, language);
            }
            let media =
                FrameApp::configure(&mut viewer, &fonts, &drawn_in, languages, online_video);
            viewer.set_links_open(links_open);
            viewer.look().apply(&creation.egui_ctx);
            fonts.set_repaint(&creation.egui_ctx);
            {
                let mut shared = app_shared.borrow_mut();
                shared.repaint = Some(creation.egui_ctx.clone());
                shared.media = Some(Arc::clone(&media));
            }
            Ok(Box::new(FrameApp::new(
                viewer, fonts, app_shared, drawn_in, media,
            )))
        });
        let runner = eframe::WebRunner::new();
        // While the host takes the keyboard the canvas neither keeps the browser from acting on
        // a key nor keeps the page's own listeners from getting it.
        let mut web_options = eframe::WebOptions::default();
        let off = Rc::clone(&shared.borrow().keyboard_off);
        let (prevent, stop) = (Rc::clone(&off), off);
        web_options.should_prevent_default = Box::new(move |event| {
            !(prevent.get() && matches!(event, egui::Event::Key { .. } | egui::Event::Text(_)))
        });
        web_options.should_stop_propagation = Box::new(move |event| {
            !(stop.get() && matches!(event, egui::Event::Key { .. } | egui::Event::Text(_)))
        });
        runner.start(canvas, web_options, creator).await?;
        Ok(View {
            shared,
            runner,
            canvas: view_canvas,
            _listeners: listeners,
        }
        .into())
    })
}

/// `options.start`: a slide number from 0, or none.
fn option_start(options: &JsValue) -> Result<Option<usize>, JsValue> {
    let Ok(value) = Reflect::get(options, &JsValue::from_str("start")) else {
        return Ok(None);
    };
    if value.is_undefined() || value.is_null() {
        return Ok(None);
    }
    match value.as_f64() {
        Some(n) if n >= 0.0 && n.fract() == 0.0 && n <= f64::from(u32::MAX) => Ok(Some(n as usize)),
        _ => Err(convert::error(
            "bad-arguments",
            "start is a slide number from 0",
        )),
    }
}

fn option_text(options: &JsValue, name: &str) -> Option<String> {
    Reflect::get(options, &JsValue::from_str(name))
        .ok()?
        .as_string()
        .filter(|text| !text.is_empty())
}

#[wasm_bindgen]
impl View {
    /// Runs the command `id` of the viewer's command table with `args`, or answers a question
    /// the viewer asked (`answer-password`, `answer-integrity`, `answer-repair`,
    /// `answer-keep-ink`, `answer-fonts`, `cancel`). Rejects with an error whose `code` is
    /// `unknown-command`, `disabled`, `bad-arguments`, `declined` or `no-prompt`.
    pub fn run(&self, id: String, args: JsValue) -> Promise {
        let args = convert::call_args(&args);
        Shared::promise(&self.shared, move |settle| Call::Run { id, args, settle })
    }

    /// Whether the command `id` is enabled now.
    pub fn can(&self, id: String) -> Promise {
        Shared::promise(&self.shared, move |settle| Call::Can { id, settle })
    }

    /// The commands a host can run: `[{ id, group, enabled, keys }]`.
    pub fn commands(&self) -> Promise {
        Shared::promise(&self.shared, |settle| Call::Commands { settle })
    }

    /// Shows the slide `index` (from 0), kept within the deck, and resolves at once. While the rest
    /// of a presentation opened with a first slide is built, the slide is built first. With
    /// `options.drawn` it resolves to `{ slide }` once the slide is drawn on the canvas, or
    /// rejects with `cannot-draw` (the slide failed) or `superseded` (another slide was shown
    /// first).
    #[wasm_bindgen(js_name = goTo)]
    pub fn go_to(&self, index: u32, options: JsValue) -> Promise {
        let drawn = Reflect::get(&options, &JsValue::from_str("drawn"))
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        Shared::promise(&self.shared, move |settle| Call::GoTo {
            index: index as usize,
            drawn,
            settle,
        })
    }

    /// Draws the slide `index` ahead, at the size the canvas shows the slide now, so showing it
    /// takes its picture from the cache; resolves to `{ slide }` once it is drawn. Asked while the
    /// rest of the presentation is built, it builds that slide first. Rejects with `no-deck`,
    /// `no-slide`, `not-ready` (no slide was drawn yet, so the size is not known) or
    /// `cannot-draw`.
    pub fn prepare(&self, index: u32) -> Promise {
        Shared::promise(&self.shared, move |settle| Call::Prepare {
            index: index as usize,
            settle,
        })
    }

    /// Zooms the normal view's slide to `scale` (screen points per slide pixel, within the
    /// zoom steps' ends), or fits it to the area for `"fit"`.
    #[wasm_bindgen(js_name = setZoom)]
    pub fn set_zoom(&self, scale: JsValue) -> Promise {
        let scale = match (scale.as_f64(), scale.as_string().as_deref()) {
            (Some(scale), _) => Some(scale as f32),
            (None, Some("fit")) => None,
            _ => return Promise::reject(&convert::error("bad-arguments", "a scale or \"fit\"")),
        };
        self.apply(move |viewer| {
            viewer.set_zoom(scale);
            Ok(JsValue::UNDEFINED)
        })
    }

    /// Searches the slides and notes for `query`; resolves to `{ count, index }`, `index` the
    /// result shown (`null` for none). An empty query closes the find. The results are in the
    /// `find` of the state.
    pub fn find(&self, query: String) -> Promise {
        self.apply(move |viewer| {
            match query.is_empty() {
                true => viewer.close_find(),
                false => viewer.search(&query),
            }
            Ok(convert::find(viewer.frame_state().find.as_ref()))
        })
    }

    /// The diagnostics of the deck's build: `[{ slide, code, text }]`, `slide` from 0 where the
    /// diagnostic stands on one, `code` the identifier of the sentence and `text` the sentence in
    /// the view's language. Empty while the deck builds clean.
    pub fn problems(&self) -> Promise {
        self.apply(|viewer| Ok(convert::problems(&viewer.problems())))
    }

    /// The document properties the package states (`title`, `subject`, `author`, `keywords`,
    /// `description`, `lastModifiedBy`, `created`, `modified`; a field it leaves out is `null`),
    /// or `null` for a deck that carries none.
    pub fn properties(&self) -> Promise {
        self.apply(|viewer| Ok(convert::properties(viewer.properties())))
    }

    /// The strokes the view holds for the host on the slide `slide` (`inkTarget: "host"`), in the
    /// order they were drawn: `[{ slide, tool, color, width, points, pressure, at }]`.
    #[wasm_bindgen(js_name = inkStrokes)]
    pub fn ink_strokes(&self, slide: u32) -> Promise {
        self.apply(move |viewer| Ok(convert::strokes(&viewer.held_strokes(slide as usize))))
    }

    /// Shows the strokes the host kept on the slide `slide`, in place of the ones the view holds
    /// there (`inkTarget: "host"`); the strokes are those `inkStrokes` gave. Rejects with
    /// `bad-arguments` for a stroke that cannot be drawn and `no-slide` for a slide the
    /// presentation lacks.
    #[wasm_bindgen(js_name = setInkStrokes)]
    pub fn set_ink_strokes(&self, slide: u32, strokes: JsValue) -> Promise {
        let strokes = match convert::parse_strokes(slide as usize, &strokes) {
            Ok(strokes) => strokes,
            Err(error) => return Promise::reject(&error),
        };
        self.apply(
            move |viewer| match viewer.set_held_strokes(slide as usize, &strokes) {
                true => Ok(JsValue::UNDEFINED),
                false => Err(convert::error(
                    "no-slide",
                    "the presentation has no such slide",
                )),
            },
        )
    }

    /// Turns an ink tool on with its options, or the ink off for `null`: sugar over `run` of the
    /// tool's command (`pen`, `highlighter`, `pencil`, `eraser`, `part-eraser`, `segment-eraser`,
    /// `ink-select`, `pen-off`). `options.tool` is `"pen"` (the default), `"highlighter"`,
    /// `"pencil"`, `"eraser"` (with `options.eraser` `"stroke"`, `"partial"` or `"segment"`) or
    /// `"lasso"`; the other options are `color` (`"#rrggbb"` or `[r, g, b]`), `width` (`"thin"`,
    /// `"medium"`, `"thick"`), `eraserSize` (`"small"`, `"medium"`, `"large"`), `straightLine`,
    /// `shapes`, `holdToStraighten`, `snapToText`, `touch` and `inkTarget` (`"deck"` or `"host"`).
    /// Rejects as `run` does.
    #[wasm_bindgen(js_name = setInk)]
    pub fn set_ink(&self, options: JsValue) -> Promise {
        match convert::ink_call(&options) {
            Ok((id, args)) => {
                Shared::promise(&self.shared, move |settle| Call::Run { id, args, settle })
            }
            Err(error) => Promise::reject(&error),
        }
    }

    /// Moves to the next or the previous result of the find (`next-result` and `previous-result`
    /// of the command table do the same).
    #[wasm_bindgen(js_name = findNext)]
    pub fn find_next(&self, forward: bool) -> Promise {
        self.apply(move |viewer| {
            viewer.next_hit(forward);
            Ok(convert::find(viewer.frame_state().find.as_ref()))
        })
    }

    fn apply(
        &self,
        apply: impl FnOnce(&mut Viewer) -> Result<JsValue, JsValue> + 'static,
    ) -> Promise {
        Shared::promise(&self.shared, move |settle| Call::Apply {
            apply: Box::new(apply),
            settle,
        })
    }

    /// Makes the PDF of the presentation; resolves to its bytes (`Uint8Array`). `options.includeHidden`
    /// (default false) puts the slides the deck hides in. When the presentation needs font groups
    /// that were not fetched, the viewer asks first, as a `fonts` prompt, and the export waits for
    /// `answer-fonts` (`cancel` rejects it with `cancelled`). Rejects with `export-failed` when
    /// the deck cannot be exported.
    #[wasm_bindgen(js_name = exportPdf)]
    pub fn export_pdf(&self, options: JsValue) -> Promise {
        let hidden = Reflect::get(&options, &JsValue::from_str("includeHidden"))
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        Shared::promise(&self.shared, move |settle| Call::ExportPdf {
            hidden,
            settle,
        })
    }

    /// Opens the PPTX package `bytes`, named `options.name`. Resolves with `{ slides }` when the
    /// presentation is shown; rejects with `refused` codes, or `cancelled` when a question the
    /// open asked was dismissed. A question (password, integrity, repair) is a `prompt` event
    /// and the open waits for its answer.
    ///
    /// With `options.start`, a slide number from 0, the open resolves once that slide is built
    /// and drawn, with `{ slides, start, building: true }`, and the rest of the presentation is
    /// built after it: calls that need the whole presentation wait for it (a `queued` event
    /// says so), a `deck-ready` event and `built()` tell when it is. A `start` past the last
    /// slide opens the last.
    pub fn open(&self, bytes: Vec<u8>, options: JsValue) -> Promise {
        let name = option_text(&options, "name").unwrap_or_default();
        let start = match option_start(&options) {
            Ok(start) => start,
            Err(error) => return Promise::reject(&error),
        };
        Shared::promise(&self.shared, move |settle| Call::Open {
            name,
            package: Package::Pptx(bytes),
            start,
            settle,
        })
    }

    /// Resolves with `{ slides }` once the presentation is built whole: at once when it is, and
    /// after the `deck-ready` event of an open with a first slide when it is not.
    pub fn built(&self) -> Promise {
        Shared::promise(&self.shared, |settle| Call::Built { settle })
    }

    /// Opens the presentation folder whose files are the properties of the object `files`
    /// (each path below the folder, its bytes a `Uint8Array`), named `options.name`; otherwise as
    /// `open`. The folder holds the deck module (`deck.tsx`).
    #[wasm_bindgen(js_name = openFiles)]
    pub fn open_files(&self, files: JsValue, options: JsValue) -> Promise {
        let name = option_text(&options, "name").unwrap_or_default();
        let start = match option_start(&options) {
            Ok(start) => start,
            Err(error) => return Promise::reject(&error),
        };
        let files = match convert::folder(&files) {
            Ok(files) => files,
            Err(error) => return Promise::reject(&error),
        };
        Shared::promise(&self.shared, move |settle| Call::Open {
            name,
            package: Package::Folder(files),
            start,
            settle,
        })
    }

    /// Replaces the index of the faces the page's host serves (`createView`'s `options.hosted`
    /// with the same entries). The deck is laid out again only for the slides that waited for
    /// such a family, the slides drawn in one are drawn again, and files already fetched are not
    /// fetched again.
    #[wasm_bindgen(js_name = setHostedFonts)]
    pub fn set_hosted_fonts(&self, index: JsValue) -> Promise {
        match convert::hosted_faces(&index) {
            Ok(faces) => Shared::promise(&self.shared, move |settle| Call::SetHosted {
                faces,
                settle,
            }),
            Err(error) => Promise::reject(&error),
        }
    }

    /// The font files fetched so far: the app font set's file names, then the urls the host's
    /// index gave. Resolves to an array of strings.
    #[wasm_bindgen(js_name = fetchedFonts)]
    pub fn fetched_fonts(&self) -> Promise {
        Shared::promise(&self.shared, |settle| Call::Fetched { settle })
    }

    /// The domains the view contacts to fetch fonts: the folder of the app font set (`fontsUrl`,
    /// the page's own server when it is relative) and those of the host's index, each once, in
    /// lower case and without scheme, port or path. Read-only. Resolves to an array of strings.
    #[wasm_bindgen(js_name = fontHosts)]
    pub fn font_hosts(&self) -> Promise {
        Shared::promise(&self.shared, |settle| Call::FontHosts { settle })
    }

    /// The base addresses the view fetches fonts from, each once: the folder of the app font
    /// set (`fontsUrl` resolved against the page) and the folders of the host's index, as
    /// `scheme://host[:port]/path/` with no file name, query, fragment or credentials. Read-only.
    /// Resolves to an array of strings.
    #[wasm_bindgen(js_name = fontOrigins)]
    pub fn font_origins(&self) -> Promise {
        Shared::promise(&self.shared, |settle| Call::FontOrigins { settle })
    }

    /// The values a host reads, as of the last frame; `null` before the first.
    pub fn state(&self) -> JsValue {
        self.shared.borrow().state.clone().unwrap_or(JsValue::NULL)
    }

    /// Sets the callback that gets each event, in order, after the frame that made it.
    #[wasm_bindgen(js_name = onEvent)]
    pub fn on_event(&self, callback: JsValue) {
        self.shared.borrow_mut().listener = function(&callback);
    }

    /// Lets the browser play sound in the media elements a show will use. Call it inside the
    /// click (or key) that starts the show: the browser counts a person's action per element,
    /// and the call made by `run("from-start")` a frame later may come too late for Safari.
    #[wasm_bindgen(js_name = primeMedia)]
    pub fn prime_media(&self) {
        if let Some(media) = &self.shared.borrow().media {
            media.prime();
        }
    }

    /// Tries again the media the browser refused to play (the `media` events with phase
    /// `"blocked"`). Call it inside a click or key.
    #[wasm_bindgen(js_name = resumeMedia)]
    pub fn resume_media(&self) {
        if let Some(media) = &self.shared.borrow().media {
            media.resume();
        }
    }

    /// Lets a cameo of a show show the camera (the browser then asks the person). Off until
    /// the host says so.
    #[wasm_bindgen(js_name = setCamera)]
    pub fn set_camera(&self, allowed: bool) {
        if let Some(media) = &self.shared.borrow().media {
            media.set_camera(allowed);
        }
    }

    /// Gives the canvas the keyboard focus, so that the keys a show reads reach it.
    pub fn focus(&self) {
        let options = web_sys::FocusOptions::new();
        options.set_prevent_scroll(true);
        if let Err(e) = self.canvas.focus_with_options(&options) {
            web_sys::console::error_1(&e);
        }
    }

    /// Whether the canvas reads the keyboard. Off, the canvas gives up the focus, reads no key
    /// and lets the keys reach the page's own listeners, and the browser keeps its own action
    /// for them (the canvas keeps the browser from scrolling for Space and the arrows only
    /// while it has the focus, and a press on it takes the focus back). The host calls `run`
    /// or `sendKey` for its own shortcuts.
    #[wasm_bindgen(js_name = setKeyboard)]
    pub fn set_keyboard(&self, on: bool) {
        self.shared.borrow().keyboard_off.set(!on);
        if !on && let Err(e) = self.canvas.blur() {
            web_sys::console::error_1(&e);
        }
    }

    /// Hands the canvas a key as if it had got it: `{ key, code?, shift?, ctrl?, alt?, meta? }`,
    /// `key` the DOM `KeyboardEvent.key` name. Read even while `setKeyboard(false)`.
    #[wasm_bindgen(js_name = sendKey)]
    pub fn send_key(&self, key: JsValue) -> Result<(), JsValue> {
        let events = convert::key_events(&key)?;
        let mut shared = self.shared.borrow_mut();
        shared.keys.extend(events);
        if let Some(ctx) = &shared.repaint {
            ctx.request_repaint();
        }
        Ok(())
    }

    /// Whether the pointer stays visible over a show while it rests (it hides after three
    /// seconds, as the viewer's own show hides its bars and pointer).
    #[wasm_bindgen(js_name = setPointerKept)]
    pub fn set_pointer_kept(&self, kept: bool) -> Promise {
        self.apply(move |viewer| {
            viewer.set_pointer_kept(kept);
            Ok(JsValue::UNDEFINED)
        })
    }

    /// What a presenter's pane reads of the show now: `{ slide, step, steps, next, notes,
    /// elapsedMs, slideMs }`, or `null` with no show. The host calls it when it draws, not on
    /// every state event: the clocks change every frame and are not part of the state.
    #[wasm_bindgen(js_name = presenterState)]
    pub fn presenter_state(&self) -> Promise {
        self.apply(|viewer| Ok(convert::presenter(viewer.presenter_data().as_ref())))
    }

    /// Takes `options.element` (the canvas's parent by default) into full screen. Call it
    /// inside the click that starts the show: the browser lets a page go into full screen only
    /// from a person's action, and the call asks at once. Resolves to `{ on, refused }`;
    /// `refused` is true when the browser declined (no full screen for an element on iPhone,
    /// a policy, no action), and the show then runs in the element at its size. With
    /// `options.endOnExit` (true by default) the show ends when the browser leaves full
    /// screen. The media elements stand in the same element so that a video stays visible.
    #[wasm_bindgen(js_name = requestFullscreen)]
    pub fn request_fullscreen(&self, options: JsValue) -> Promise {
        let element = Reflect::get(&options, &JsValue::from_str("element"))
            .ok()
            .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
            .or_else(|| {
                self.canvas
                    .parent_element()
                    .and_then(|p| p.dyn_into::<web_sys::HtmlElement>().ok())
            });
        let end_on_exit = Reflect::get(&options, &JsValue::from_str("endOnExit"))
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        let shared = Rc::clone(&self.shared);
        let canvas = self.canvas.clone();
        // Asked now, inside the person's action; the answer is waited for after.
        let asked = fullscreen::request(element.as_ref());
        future_to_promise(async move {
            let outcome = match asked {
                Ok(asked) => fullscreen::answer(asked).await,
                Err(e) => Err(e),
            };
            let refused = outcome.is_err();
            {
                let mut shared = shared.borrow_mut();
                shared.end_on_exit = end_on_exit;
                shared.in_fullscreen = !refused;
                if refused {
                    shared.fullscreen.push((false, true));
                } else if let Some(media) = &shared.media {
                    media.set_container(element.clone());
                }
                if let Some(ctx) = &shared.repaint {
                    ctx.request_repaint();
                }
            }
            if !refused {
                let _ = canvas.focus();
            }
            let result = js_sys::Object::new();
            let _ = Reflect::set(&result, &"on".into(), &JsValue::from_bool(!refused));
            let _ = Reflect::set(&result, &"refused".into(), &JsValue::from_bool(refused));
            Ok(result.into())
        })
    }

    /// Leaves full screen if this view took the page into it.
    #[wasm_bindgen(js_name = exitFullscreen)]
    pub fn exit_fullscreen(&self) {
        if std::mem::take(&mut self.shared.borrow_mut().in_fullscreen) {
            fullscreen::exit();
        }
    }

    /// Keeps the screen from turning off (`true`) or lets it (`false`): the browser's screen
    /// wake lock, which the browser drops when the page is hidden and this view asks for again
    /// when it is shown. Resolves to whether the lock is held.
    #[wasm_bindgen(js_name = setWakeLock)]
    pub fn set_wake_lock(&self, on: bool) -> Promise {
        let shared = Rc::clone(&self.shared);
        future_to_promise(
            async move { Ok(JsValue::from_bool(fullscreen::wake(&shared, on).await)) },
        )
    }

    /// Stops the viewer. Calls still waiting, and those made after it, reject with `destroyed`;
    /// the listeners come off the page when the view is freed.
    pub fn destroy(&self) {
        let waiting: Vec<Call> = {
            let mut shared = self.shared.borrow_mut();
            shared.destroyed = true;
            shared.listener = None;
            shared.calls.drain(..).collect()
        };
        let error = convert::error("destroyed", "the view was destroyed");
        for call in waiting {
            call.reject(&error);
        }
        self.exit_fullscreen();
        // The camera goes off and the layer goes away with the last reference to the host.
        self.shared.borrow_mut().media = None;
        self.runner.destroy();
    }
}
