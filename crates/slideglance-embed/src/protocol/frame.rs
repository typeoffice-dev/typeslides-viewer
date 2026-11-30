//! The frame of one canvas: the product's app without its frame, its fonts, and the way the
//! page's calls reach it and its events reach the page. The rules every product's embedding
//! follows live here once: a call runs at the start of the next frame, a call that needs the
//! document built whole waits for it in the order it was made, at most
//! [`MAX_CALLS`](super::calls::MAX_CALLS) wait, and
//! the frame's events and settled Promises go to the page after the frame ended.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Arc;

use eframe::{App, CreationContext, Frame};
use egui::{Context, Ui, vec2};
use js_sys::{Promise, Reflect};
use slideglance_font::AppFonts;
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_app::hooks::AppHooks;
use typecore_app::settings::SettingsCore;
use typecore_app::web_page::fonts::Fonts;
use typecore_app::web_page::input::{
    Listener, claim_keys, coarse_pointer, count_clicks, fine_pointer, fit_canvas,
    give_keyboard_on_tap, reduced_motion, track_pen, watch_fullscreen, watch_visibility,
};
use wasm_bindgen::JsCast as _;
use wasm_bindgen::prelude::JsValue;
use wasm_bindgen_futures::future_to_promise;

use super::calls::{Call, Delivery, Package, ProductCall, Settle, Shared};
use super::{convert, fullscreen};

/// The product an embedding runs: its app without the frame and what only it answers.
pub trait EmbedProduct: Sized + 'static {
    /// The product's app.
    type App: AppHooks;
    /// The arguments of a command run by identifier.
    type Args;
    /// The product's own calls.
    type Call: ProductCall;
    /// What the product's own calls and callbacks share with its frames.
    type Shared: Default;

    /// The product's app.
    fn app(&self) -> &Self::App;

    /// The product's app.
    fn app_mut(&mut self) -> &mut Self::App;

    /// What `built()` resolves with.
    fn built(&self) -> JsValue;

    /// The error the calls that waited for the document left are rejected with when another
    /// is opened.
    fn superseded(&self) -> JsValue;

    /// Runs the command or answers the question `id` with `args`; the outcome settles the call.
    fn run(
        &mut self,
        ctx: &Context,
        id: &str,
        args: &Self::Args,
        core: &mut Core<Self>,
    ) -> Result<JsValue, JsValue>;

    /// Whether the command `id` is enabled now.
    fn can(&self, id: &str) -> bool;

    /// The command list a host reads.
    fn commands(&self) -> JsValue;

    /// Settles the open that waits with `error`: another document is opened.
    fn supersede_open(&mut self, error: &JsValue, core: &mut Core<Self>);

    /// Opens `package` named `name` with `fonts`, showing the page `start` first when one is
    /// given; `settle` waits for the open. Answers whether the build started.
    fn open(
        &mut self,
        name: &str,
        package: Package,
        start: Option<usize>,
        fonts: Arc<AppFonts>,
        settle: Settle,
    ) -> bool;

    /// Runs a call of the product's own.
    fn call(&mut self, ctx: &Context, call: Self::Call, core: &mut Core<Self>);

    /// The click counts of the presses on the canvas and the pen's pressure since the last frame.
    fn frame_input(&mut self, click_counts: Vec<u32>, pen: Option<f32>);

    /// The page went into full screen or left it (`refused`: the host's request was declined).
    /// Answers whether the product's own view ended because the page left full screen while
    /// `end_on_exit` asks for that.
    fn fullscreen_changed(&mut self, on: bool, refused: bool, end_on_exit: bool) -> bool;

    /// What the product does in a frame after the calls ran and before the app's own logic.
    fn before_logic(&mut self, ctx: &Context, core: &mut Core<Self>);

    /// Draws the frame and hands the host its events through `core`.
    fn ui(&mut self, ui: &mut Ui, core: &mut Core<Self>);
}

/// What a frame holds for the product besides the app: the calls that wait, and what goes to
/// the page after the frame.
pub struct Core<P: EmbedProduct> {
    shared: Rc<RefCell<Shared<P>>>,
    /// The calls that wait for the document to be built whole, oldest first.
    held: VecDeque<Call<P>>,
    /// The calls of `built` that wait for the same.
    built: Vec<Settle>,
    delivery: Delivery,
}

impl<P: EmbedProduct> Core<P> {
    /// Settles `settle` with `outcome` after the frame.
    pub fn settle(&mut self, settle: Settle, outcome: Result<JsValue, JsValue>) {
        self.delivery.settle(settle, outcome);
    }

    /// Hands the host the event `event` after the frame.
    pub fn event(&mut self, event: JsValue) {
        self.delivery.event(event);
    }

    /// Keeps `state` as the state the host reads.
    pub fn set_state(&mut self, state: JsValue) {
        self.shared.borrow_mut().state = Some(state);
    }

    /// What the frames share with the page.
    #[must_use]
    pub fn shared(&self) -> &Rc<RefCell<Shared<P>>> {
        &self.shared
    }

    /// The document is built whole: the calls that waited for it run in the next frame, in the
    /// order they were made, and the calls of `built` are answered with `built`.
    pub fn release_held(&mut self, built: &JsValue) {
        {
            let mut shared = self.shared.borrow_mut();
            for call in std::mem::take(&mut self.held).into_iter().rev() {
                shared.calls.push_front(call);
            }
            if let Some(ctx) = &shared.repaint {
                ctx.request_repaint();
            }
        }
        for settle in std::mem::take(&mut self.built) {
            self.delivery.settle(settle, Ok(built.clone()));
        }
    }

    /// What the page held for the product's own view goes when the view ends: full screen, if
    /// this view took the page into it, and the wake lock.
    pub fn own_view_ended(&mut self) {
        let left = std::mem::take(&mut self.shared.borrow_mut().in_fullscreen);
        if left {
            fullscreen::exit();
        }
        let shared = Rc::clone(&self.shared);
        wasm_bindgen_futures::spawn_local(async move {
            fullscreen::wake(&shared, false).await;
        });
    }
}

/// The frame of one canvas.
struct FrameApp<P: EmbedProduct> {
    product: P,
    fonts: Fonts,
    canvas: web_sys::HtmlCanvasElement,
    core: Core<P>,
}

impl<P: EmbedProduct> FrameApp<P> {
    /// Runs the calls the page queued since the last frame.
    fn run_calls(&mut self, ctx: &Context) {
        loop {
            let Some(call) = self.core.shared.borrow_mut().calls.pop_front() else {
                return;
            };
            let building = self.product.app().app().is_building();
            if building && call.needs_whole() {
                let (what, command) = call.named();
                self.core.delivery.event(convert::queued(what, command));
                self.core.held.push_back(call);
                continue;
            }
            match call {
                Call::Built { settle } => {
                    if building {
                        self.core.built.push(settle);
                    } else {
                        let built = self.product.built();
                        self.core.settle(settle, Ok(built));
                    }
                }
                Call::Run { id, args, settle } => {
                    let outcome = self.product.run(ctx, &id, &args, &mut self.core);
                    self.core.settle(settle, outcome);
                }
                Call::Can { id, settle } => {
                    let can = self.product.can(&id);
                    self.core.settle(settle, Ok(JsValue::from_bool(can)));
                }
                Call::Apply { apply, settle } => {
                    let outcome = apply(self.product.app_mut());
                    self.core.settle(settle, outcome);
                }
                Call::SetHosted { faces, settle } => {
                    self.fonts.set_hosted(self.product.app_mut(), faces);
                    self.core.settle(settle, Ok(JsValue::UNDEFINED));
                }
                Call::Fetched { settle } => {
                    let names = convert::names(&self.fonts.fetched());
                    self.core.settle(settle, Ok(names));
                }
                Call::FontHosts { settle } => {
                    let hosts = convert::names(&self.fonts.hosts());
                    self.core.settle(settle, Ok(hosts));
                }
                Call::FontOrigins { settle } => {
                    let bases = convert::names(&self.fonts.bases());
                    self.core.settle(settle, Ok(bases));
                }
                Call::Commands { settle } => {
                    let commands = self.product.commands();
                    self.core.settle(settle, Ok(commands));
                }
                Call::Open {
                    name,
                    package,
                    start,
                    settle,
                } => {
                    // The first face of the font set decides what the document is built with.
                    if self.fonts.fetching() {
                        self.core.shared.borrow_mut().calls.push_front(Call::Open {
                            name,
                            package,
                            start,
                            settle,
                        });
                        return;
                    }
                    self.open(&name, package, start, settle);
                }
                Call::Product(call) => self.product.call(ctx, call, &mut self.core),
            }
        }
    }

    fn open(&mut self, name: &str, package: Package, start: Option<usize>, settle: Settle) {
        let error = self.product.superseded();
        self.product.supersede_open(&error, &mut self.core);
        // What waited for the document that is left is not asked of the one opened now.
        for call in std::mem::take(&mut self.core.held) {
            call.reject(&error);
        }
        for settle in std::mem::take(&mut self.core.built) {
            self.core.settle(settle, Err(error.clone()));
        }
        let Some(fonts) = self.fonts.set() else {
            let error = convert::error("fonts-unavailable", "the app font set did not arrive");
            self.core.settle(settle, Err(error));
            return;
        };
        let generation = fonts.generation();
        if self
            .product
            .open(name, package, start, Arc::clone(&fonts), settle)
        {
            self.fonts.built_at(generation);
        }
    }

    /// The keys the host took or handed over, and the full screen the browser went into or left,
    /// before the frame's calls run.
    fn hand_over_input(&mut self, ctx: &Context) {
        let (off, keys, changes, end_on_exit) = {
            let mut shared = self.core.shared.borrow_mut();
            (
                shared.keyboard_off.get(),
                std::mem::take(&mut shared.keys),
                std::mem::take(&mut shared.fullscreen),
                shared.end_on_exit,
            )
        };
        if off {
            ctx.input_mut(|i| {
                i.events.retain(|e| {
                    !matches!(
                        e,
                        egui::Event::Key { .. }
                            | egui::Event::Text(_)
                            | egui::Event::Copy
                            | egui::Event::Cut
                            | egui::Event::Paste(_)
                    )
                });
            });
        }
        if !keys.is_empty() {
            ctx.input_mut(|i| i.events.extend(keys));
        }
        for (on, refused) in changes {
            if self.product.fullscreen_changed(on, refused, end_on_exit) {
                self.core.shared.borrow_mut().in_fullscreen = false;
            }
        }
    }
}

impl<P: EmbedProduct> App for FrameApp<P> {
    fn logic(&mut self, ctx: &Context, _frame: &mut Frame) {
        fit_canvas(&self.canvas, ctx);
        let app = self.product.app_mut();
        if let Some(reduce) = reduced_motion() {
            app.set_system_motion(reduce);
        }
        if let Some(touch) = coarse_pointer() {
            app.app_mut().set_touch_input(touch);
        }
        if let Some(pointer) = fine_pointer() {
            app.app_mut().set_pointer_device(pointer);
        }
        // The canvas is the window the app lays out in.
        let bounds = self.canvas.get_bounding_client_rect();
        app.app_mut()
            .set_layout_size(Some(vec2(bounds.width() as f32, bounds.height() as f32)));
        let (counts, pen) = {
            let mut shared = self.core.shared.borrow_mut();
            (std::mem::take(&mut shared.click_counts), shared.pen)
        };
        self.product.frame_input(counts, pen);
        self.fonts.pump(ctx, self.product.app_mut());
        self.hand_over_input(ctx);
        self.run_calls(ctx);
        self.product.before_logic(ctx, &mut self.core);
        self.product.app_mut().logic(ctx);
        self.core.shared.borrow_mut().claimed = self.product.app().claimed_chords();
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut Frame) {
        self.product.ui(ui, &mut self.core);
        let delivery = std::mem::take(&mut self.core.delivery);
        let listener = self.core.shared.borrow().listener.clone();
        delivery.send(listener);
    }
}

/// One canvas of the page and the product's app in it, as the product's view holds it.
pub struct Handle<P: EmbedProduct> {
    shared: Rc<RefCell<Shared<P>>>,
    runner: eframe::WebRunner,
    canvas: web_sys::HtmlCanvasElement,
    _listeners: Vec<Listener>,
}

/// Runs the product's app without its frame in `canvas`, its fonts `fonts`; `make` makes the
/// product in the app's creation, given the fonts, the canvas and what the frames share.
///
/// # Errors
///
/// What the browser answered when the canvas could not run the app.
pub async fn start<P: EmbedProduct>(
    canvas: web_sys::HtmlCanvasElement,
    fonts: Fonts,
    make: impl FnOnce(
        &CreationContext<'_>,
        &Fonts,
        &web_sys::HtmlCanvasElement,
        &Rc<RefCell<Shared<P>>>,
    ) -> P
    + 'static,
) -> Result<Handle<P>, JsValue> {
    let shared: Rc<RefCell<Shared<P>>> = Rc::new(RefCell::new(Shared::default()));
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
        let product = make(creation, &fonts, &drawn_in, &app_shared);
        fonts.set_repaint(&creation.egui_ctx);
        app_shared.borrow_mut().repaint = Some(creation.egui_ctx.clone());
        Ok(Box::new(FrameApp {
            product,
            fonts,
            canvas: drawn_in,
            core: Core {
                shared: app_shared,
                held: VecDeque::new(),
                built: Vec::new(),
                delivery: Delivery::default(),
            },
        }))
    });
    let runner = eframe::WebRunner::new();
    // While the host takes the keyboard the canvas neither keeps the browser from acting on a
    // key nor keeps the page's own listeners from getting it.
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
    Ok(Handle {
        shared,
        runner,
        canvas: view_canvas,
        _listeners: listeners,
    })
}

impl<P: EmbedProduct> Handle<P> {
    /// What the frames share with the page.
    #[must_use]
    pub fn shared(&self) -> &Rc<RefCell<Shared<P>>> {
        &self.shared
    }

    /// The canvas.
    #[must_use]
    pub fn canvas(&self) -> &web_sys::HtmlCanvasElement {
        &self.canvas
    }

    /// Queues the call `make` builds and answers the Promise it settles.
    pub fn call(&self, make: impl FnOnce(Settle) -> Call<P>) -> Promise {
        Shared::promise(&self.shared, make)
    }

    /// Queues a change to the product's app that takes a value.
    pub fn apply(
        &self,
        apply: impl FnOnce(&mut P::App) -> Result<JsValue, JsValue> + 'static,
    ) -> Promise {
        self.call(move |settle| Call::Apply {
            apply: Box::new(apply),
            settle,
        })
    }

    /// The values a host reads, as of the last frame; `null` before the first.
    #[must_use]
    pub fn state(&self) -> JsValue {
        self.shared.borrow().state.clone().unwrap_or(JsValue::NULL)
    }

    /// Sets the callback that gets each event, in order, after the frame that made it.
    pub fn on_event(&self, callback: &JsValue) {
        self.shared.borrow_mut().listener = super::calls::function(callback);
    }

    /// Gives the canvas the keyboard focus.
    pub fn focus(&self) {
        let options = web_sys::FocusOptions::new();
        options.set_prevent_scroll(true);
        if let Err(e) = self.canvas.focus_with_options(&options) {
            web_sys::console::error_1(&e);
        }
    }

    /// Whether the canvas reads the keyboard; off, it gives up the focus.
    pub fn set_keyboard(&self, on: bool) {
        self.shared.borrow().keyboard_off.set(!on);
        if !on && let Err(e) = self.canvas.blur() {
            web_sys::console::error_1(&e);
        }
    }

    /// Hands the canvas a key as if it had got it.
    ///
    /// # Errors
    ///
    /// `bad-arguments` for a key without a known name.
    pub fn send_key(&self, key: &JsValue) -> Result<(), JsValue> {
        let events = convert::key_events(key)?;
        let mut shared = self.shared.borrow_mut();
        shared.keys.extend(events);
        if let Some(ctx) = &shared.repaint {
            ctx.request_repaint();
        }
        Ok(())
    }

    /// Takes `options.element` (the canvas's parent by default) into full screen, asked at once
    /// inside the person's action; resolves to `{ on, refused }`. `entered` tells the product
    /// the element the page went into full screen with.
    pub fn request_fullscreen(
        &self,
        options: &JsValue,
        entered: impl FnOnce(&mut Shared<P>, Option<web_sys::HtmlElement>) + 'static,
    ) -> Promise {
        let element = Reflect::get(options, &JsValue::from_str("element"))
            .ok()
            .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
            .or_else(|| {
                self.canvas
                    .parent_element()
                    .and_then(|p| p.dyn_into::<web_sys::HtmlElement>().ok())
            });
        let end_on_exit = Reflect::get(options, &JsValue::from_str("endOnExit"))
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
                } else {
                    entered(&mut shared, element.clone());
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
    pub fn exit_fullscreen(&self) {
        if std::mem::take(&mut self.shared.borrow_mut().in_fullscreen) {
            fullscreen::exit();
        }
    }

    /// Keeps the screen from turning off (`true`) or lets it (`false`); resolves to whether the
    /// lock is held.
    pub fn set_wake_lock(&self, on: bool) -> Promise {
        let shared = Rc::clone(&self.shared);
        future_to_promise(
            async move { Ok(JsValue::from_bool(fullscreen::wake(&shared, on).await)) },
        )
    }

    /// Stops the app. Calls still waiting, and those made after it, reject with `destroyed`;
    /// what the product shares is dropped with the app.
    pub fn destroy(&self) {
        let waiting: Vec<Call<P>> = {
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
        self.shared.borrow_mut().product = P::Shared::default();
        self.runner.destroy();
    }
}
