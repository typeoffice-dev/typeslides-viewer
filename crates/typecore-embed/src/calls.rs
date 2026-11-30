//! The calls a host makes and the way they are answered.
//!
//! A frame holds the app, so a call from JavaScript cannot run the app where it is made. It is
//! queued instead ([`Shared::calls`]) with the Promise it will settle, run at the start of the
//! next frame, and its Promise settles after that frame ended, together with the events the frame
//! made ([`Delivery`]): a host that awaits a call reads the state the call produced.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;

use egui::{Context, Rect};
use js_sys::{Function, Promise};
use slideglance_font::HostedFace;
use typecore_commands::Chord;
use wasm_bindgen::JsCast as _;
use wasm_bindgen::prelude::JsValue;
use wasm_bindgen_futures::spawn_local;

use super::convert;
use super::frame::EmbedProduct;

/// The two ends of a Promise a call settles.
pub struct Settle {
    resolve: Function,
    reject: Function,
}

impl Settle {
    fn settle(self, outcome: Result<JsValue, JsValue>) {
        let (function, value) = match outcome {
            Ok(value) => (self.resolve, value),
            Err(value) => (self.reject, value),
        };
        if let Err(e) = function.call1(&JsValue::UNDEFINED, &value) {
            web_sys::console::error_1(&e);
        }
    }
}

/// A change to the product's app that takes a value, with what it answers.
pub type Apply<A> = Box<dyn FnOnce(&mut A) -> Result<JsValue, JsValue>>;

/// What an open reads, held in memory.
pub enum Package {
    /// The bytes of a document file.
    File(Vec<u8>),
    /// The files of a document folder by their paths below it.
    Folder(BTreeMap<String, Vec<u8>>),
}

/// A call of the product's own, beside the ones every product answers.
pub trait ProductCall: Sized + 'static {
    /// Whether the call needs the document built whole.
    fn needs_whole(&self) -> bool;

    /// The name the `queued` event gives the call, and the command it runs when it runs one.
    fn named(&self) -> (&'static str, Option<&str>);

    /// The Promise the call waits to settle.
    fn into_settle(self) -> Settle;
}

/// A call waiting for the next frame.
pub enum Call<P: EmbedProduct> {
    /// Runs a command or answers a question by identifier.
    Run {
        id: String,
        args: P::Args,
        settle: Settle,
    },
    /// Whether the command is enabled now.
    Can { id: String, settle: Settle },
    /// The command list.
    Commands { settle: Settle },
    /// Applies a call that takes a value and no command carries to the product's app, through
    /// the same method the app's own screens call.
    Apply {
        apply: Apply<P::App>,
        settle: Settle,
    },
    /// Replaces the index of the faces the page's host serves.
    SetHosted {
        faces: Vec<HostedFace>,
        settle: Settle,
    },
    /// The font files fetched.
    Fetched { settle: Settle },
    /// The domains the fonts are fetched from.
    FontHosts { settle: Settle },
    /// The base addresses the fonts are fetched from.
    FontOrigins { settle: Settle },
    /// Opens a document: a file or the files of a folder, showing the page at `start` first
    /// when one is given.
    Open {
        name: String,
        package: Package,
        start: Option<usize>,
        settle: Settle,
    },
    /// Settles once the document is built whole: at once when it is.
    Built { settle: Settle },
    /// A call of the product's own.
    Product(P::Call),
}

impl<P: EmbedProduct> Call<P> {
    /// Whether the call needs the document built whole: while the rest of it is being built
    /// after a page shown first, such a call waits, in the order it was made.
    pub fn needs_whole(&self) -> bool {
        match self {
            Call::Run { .. } | Call::Apply { .. } => true,
            Call::Product(call) => call.needs_whole(),
            _ => false,
        }
    }

    /// The name the `queued` event gives the call, and the command it runs when it runs one.
    pub fn named(&self) -> (&'static str, Option<&str>) {
        match self {
            Call::Run { id, .. } => ("run", Some(id)),
            Call::Apply { .. } => ("apply", None),
            Call::Product(call) => call.named(),
            _ => ("call", None),
        }
    }

    /// Rejects the Promise the call waits to settle.
    pub fn reject(self, error: &JsValue) {
        let settle = match self {
            Call::Run { settle, .. }
            | Call::Can { settle, .. }
            | Call::Commands { settle }
            | Call::Apply { settle, .. }
            | Call::SetHosted { settle, .. }
            | Call::Fetched { settle }
            | Call::FontHosts { settle }
            | Call::FontOrigins { settle }
            | Call::Built { settle }
            | Call::Open { settle, .. } => settle,
            Call::Product(call) => call.into_settle(),
        };
        settle.settle(Err(error.clone()));
    }
}

/// The calls that wait for the next frame at most; a call past it is rejected with `busy`, and
/// the host asks again once the calls before it settled.
pub const MAX_CALLS: usize = 4096;

/// What the calls, the page's callbacks and the frames hand each other.
pub struct Shared<P: EmbedProduct> {
    /// The calls waiting for the next frame, oldest first.
    pub calls: VecDeque<Call<P>>,
    /// The pressure of the pen touching the canvas, as the page's pointer events last said.
    pub pen: Option<f32>,
    /// The click count of each primary press on the canvas since the last frame.
    pub click_counts: Vec<u32>,
    /// The keys the app claims from the browser as of the last frame.
    pub claimed: Vec<Chord>,
    /// Where the last frame drew a field that takes text, in CSS pixels of the canvas.
    pub text_field: Option<Rect>,
    /// The host's callback for events.
    pub listener: Option<Function>,
    /// The state the last `state` event gave.
    pub state: Option<JsValue>,
    /// The app's context, which a call asks for the frame that runs it.
    pub repaint: Option<Context>,
    /// Whether the view was destroyed.
    pub destroyed: bool,
    /// Whether the canvas ignores the keyboard (the host takes the keys): a flag the page's
    /// listeners read without borrowing the rest.
    pub keyboard_off: Rc<Cell<bool>>,
    /// Keys the host handed over to be read as if the canvas had got them.
    pub keys: Vec<egui::Event>,
    /// Whether the page was in full screen at each change since the last frame, and whether
    /// the host asked for it: `(on, refused)`.
    pub fullscreen: Vec<(bool, bool)>,
    /// Whether leaving full screen ends the product's own view.
    pub end_on_exit: bool,
    /// Whether this view put the page into full screen.
    pub in_fullscreen: bool,
    /// The screen wake lock held, a `WakeLockSentinel`.
    pub wake_lock: Option<JsValue>,
    /// Whether the host wants the screen kept on: the lock is asked for again when the page is
    /// shown after being hidden, which drops it.
    pub wake_wanted: bool,
    /// What the product's own calls and callbacks share.
    pub product: P::Shared,
}

impl<P: EmbedProduct> Default for Shared<P> {
    fn default() -> Self {
        Shared {
            calls: VecDeque::new(),
            pen: None,
            click_counts: Vec::new(),
            claimed: Vec::new(),
            text_field: None,
            listener: None,
            state: None,
            repaint: None,
            destroyed: false,
            keyboard_off: Rc::default(),
            keys: Vec::new(),
            fullscreen: Vec::new(),
            end_on_exit: false,
            in_fullscreen: false,
            wake_lock: None,
            wake_wanted: false,
            product: P::Shared::default(),
        }
    }
}

impl<P: EmbedProduct> Shared<P> {
    /// Queues the call `make` builds and answers the Promise it settles.
    pub fn promise(
        shared: &Rc<RefCell<Shared<P>>>,
        make: impl FnOnce(Settle) -> Call<P>,
    ) -> Promise {
        let mut make = Some(make);
        let queue = Rc::clone(shared);
        Promise::new(&mut |resolve: Function, reject: Function| {
            let Some(make) = make.take() else {
                return;
            };
            let mut shared = queue.borrow_mut();
            if shared.destroyed {
                let error = convert::error("destroyed", "the view was destroyed");
                if let Err(e) = reject.call1(&JsValue::UNDEFINED, &error) {
                    web_sys::console::error_1(&e);
                }
                return;
            }
            if shared.calls.len() >= MAX_CALLS {
                let error = convert::error("busy", "too many calls wait for the next frame");
                if let Err(e) = reject.call1(&JsValue::UNDEFINED, &error) {
                    web_sys::console::error_1(&e);
                }
                return;
            }
            shared.calls.push_back(make(Settle { resolve, reject }));
            if let Some(ctx) = &shared.repaint {
                ctx.request_repaint();
            }
        })
    }
}

/// What one frame hands the page after it ended: the events for the host's callback, then the
/// Promises the frame settled.
#[derive(Default)]
pub struct Delivery {
    events: Vec<JsValue>,
    settled: Vec<(Settle, Result<JsValue, JsValue>)>,
}

impl Delivery {
    fn is_empty(&self) -> bool {
        self.events.is_empty() && self.settled.is_empty()
    }

    /// Settles `settle` with `outcome` after the frame.
    pub fn settle(&mut self, settle: Settle, outcome: Result<JsValue, JsValue>) {
        self.settled.push((settle, outcome));
    }

    /// Hands the host the event `event` after the frame.
    pub fn event(&mut self, event: JsValue) {
        self.events.push(event);
    }

    /// Hands the page the events and settles the Promises, outside the frame: the app is held
    /// while a frame runs, and a host's callback may call the view.
    pub(super) fn send(self, listener: Option<Function>) {
        if self.is_empty() {
            return;
        }
        spawn_local(async move {
            if let Some(listener) = listener {
                for event in &self.events {
                    if let Err(e) = listener.call1(&JsValue::UNDEFINED, event) {
                        web_sys::console::error_1(&e);
                    }
                }
            }
            for (settle, outcome) in self.settled {
                settle.settle(outcome);
            }
        });
    }
}

/// The `dyn_ref` of a callback a host gave, or none for something that is not a function.
pub fn function(value: &JsValue) -> Option<Function> {
    value.dyn_ref::<Function>().cloned()
}
