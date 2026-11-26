//! The calls a host makes and the way they are answered.
//!
//! A frame holds the app, so a call from JavaScript cannot run the viewer where it is made. It
//! is queued instead ([`Shared::calls`]) with the Promise it will settle, run at the start of
//! the next frame, and its Promise settles after that frame ended, together with the events the
//! frame made ([`Delivery`]): a host that awaits a call reads the state the call produced.

use std::collections::{BTreeMap, VecDeque};

use egui::{Context, Rect};
use js_sys::{Function, Promise};
use slideglance_font::HostedFace;
use slideglance_viewer::Viewer;
use slideglance_viewer::command_row::Chord;
use slideglance_viewer::frameless::CallArgs;
use slideglance_viewer::web_media::WebMedia;
use wasm_bindgen::JsCast as _;
use wasm_bindgen::prelude::JsValue;
use wasm_bindgen_futures::spawn_local;

/// The two ends of a Promise a call settles.
pub(super) struct Settle {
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

/// A change to the viewer that takes a value, with what it answers.
pub(super) type Apply = Box<dyn FnOnce(&mut Viewer) -> Result<JsValue, JsValue>>;

/// What an open reads, held in memory.
pub(super) enum Package {
    /// The bytes of a PPTX package.
    Pptx(Vec<u8>),
    /// The files of a presentation folder by their paths below it.
    Folder(BTreeMap<String, Vec<u8>>),
}

/// A call waiting for the next frame.
pub(super) enum Call {
    /// Runs a command or answers a question by identifier.
    Run {
        id: String,
        args: CallArgs,
        settle: Settle,
    },
    /// Shows the slide `index`, built first when the rest of the presentation is still being
    /// built; settles at once, or once the slide is drawn when `drawn`.
    GoTo {
        index: usize,
        drawn: bool,
        settle: Settle,
    },
    /// Draws the slide `index` ahead, at the size the canvas shows; settles once it is drawn.
    Prepare { index: usize, settle: Settle },
    /// Whether the command is enabled now.
    Can { id: String, settle: Settle },
    /// The command list.
    Commands { settle: Settle },
    /// Applies a call that takes a value and no command carries (`goTo`, `setZoom`, `find`) to
    /// the viewer, through the same method the viewer's own screens call.
    Apply { apply: Apply, settle: Settle },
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
    /// Makes the PDF of the presentation.
    ExportPdf { hidden: bool, settle: Settle },
    /// Draws a slide for the page's own list: the pixels of the slide at a width.
    Thumbnail {
        index: usize,
        width: usize,
        priority: i32,
        /// The page's `AbortSignal`, read each frame while the request waits.
        signal: Option<JsValue>,
        settle: Settle,
    },
    /// Opens a presentation: a PPTX package or the files of a folder, showing the slide at
    /// `start` first when one is given.
    Open {
        name: String,
        package: Package,
        start: Option<usize>,
        settle: Settle,
    },
    /// Settles once the presentation is built whole: at once when it is.
    Built { settle: Settle },
}

impl Call {
    /// Whether the call needs the presentation built whole: while the rest of it is being
    /// built after a slide shown first, such a call waits, in the order it was made.
    pub(super) fn needs_whole(&self) -> bool {
        matches!(
            self,
            Call::Run { .. } | Call::Apply { .. } | Call::ExportPdf { .. }
        )
    }

    /// The name the `queued` event gives the call, and the command it runs when it runs one.
    pub(super) fn named(&self) -> (&'static str, Option<&str>) {
        match self {
            Call::Run { id, .. } => ("run", Some(id)),
            Call::Apply { .. } => ("apply", None),
            Call::ExportPdf { .. } => ("export-pdf", None),
            Call::Thumbnail { .. } => ("thumbnail", None),
            _ => ("call", None),
        }
    }

    /// Rejects the Promise the call waits to settle.
    pub(super) fn reject(self, error: &JsValue) {
        let (Call::Run { settle, .. }
        | Call::GoTo { settle, .. }
        | Call::Prepare { settle, .. }
        | Call::Can { settle, .. }
        | Call::Commands { settle }
        | Call::Apply { settle, .. }
        | Call::ExportPdf { settle, .. }
        | Call::SetHosted { settle, .. }
        | Call::Fetched { settle }
        | Call::FontHosts { settle }
        | Call::FontOrigins { settle }
        | Call::Thumbnail { settle, .. }
        | Call::Built { settle }
        | Call::Open { settle, .. }) = self;
        settle.settle(Err(error.clone()));
    }
}

/// The calls that wait for the next frame at most; a call past it is rejected with `busy`, and
/// the host asks again once the calls before it settled.
pub(super) const MAX_CALLS: usize = 4096;

/// What the calls, the page's callbacks and the frames hand each other.
#[derive(Default)]
pub(super) struct Shared {
    /// The calls waiting for the next frame, oldest first.
    pub(super) calls: VecDeque<Call>,
    /// The pressure of the pen touching the canvas, as the page's pointer events last said.
    pub(super) pen: Option<f32>,
    /// The click count of each primary press on the canvas since the last frame.
    pub(super) click_counts: Vec<u32>,
    /// The keys the viewer claims from the browser as of the last frame.
    pub(super) claimed: Vec<Chord>,
    /// Where the last frame drew a field that takes text, in CSS pixels of the canvas.
    pub(super) text_field: Option<Rect>,
    /// The host's callback for events.
    pub(super) listener: Option<Function>,
    /// The state the last `state` event gave.
    pub(super) state: Option<JsValue>,
    /// The app's context, which a call asks for the frame that runs it.
    pub(super) repaint: Option<Context>,
    /// Whether the view was destroyed.
    pub(super) destroyed: bool,
    /// The media host of the view, which the page primes and resumes inside its own gestures.
    pub(super) media: Option<std::sync::Arc<WebMedia>>,
    /// Whether the canvas ignores the keyboard (the host takes the keys): a flag the page's
    /// listeners read without borrowing the rest.
    pub(super) keyboard_off: std::rc::Rc<std::cell::Cell<bool>>,
    /// Keys the host handed over to be read as if the canvas had got them.
    pub(super) keys: Vec<egui::Event>,
    /// Whether the page was in full screen at each change since the last frame, and whether
    /// the host asked for it: `(on, refused)`.
    pub(super) fullscreen: Vec<(bool, bool)>,
    /// Whether leaving full screen ends the show.
    pub(super) end_on_exit: bool,
    /// Whether this view put the page into full screen.
    pub(super) in_fullscreen: bool,
    /// The screen wake lock held, a `WakeLockSentinel`.
    pub(super) wake_lock: Option<JsValue>,
    /// Whether the host wants the screen kept on: the lock is asked for again when the page is
    /// shown after being hidden, which drops it.
    pub(super) wake_wanted: bool,
}

impl Shared {
    /// Queues the call `make` builds and answers the Promise it settles.
    pub(super) fn promise(
        shared: &std::rc::Rc<std::cell::RefCell<Shared>>,
        make: impl FnOnce(Settle) -> Call,
    ) -> Promise {
        let mut make = Some(make);
        let queue = std::rc::Rc::clone(shared);
        Promise::new(&mut |resolve: Function, reject: Function| {
            let Some(make) = make.take() else {
                return;
            };
            let mut shared = queue.borrow_mut();
            if shared.destroyed {
                let error = super::convert::error("destroyed", "the view was destroyed");
                if let Err(e) = reject.call1(&JsValue::UNDEFINED, &error) {
                    web_sys::console::error_1(&e);
                }
                return;
            }
            if shared.calls.len() >= MAX_CALLS {
                let error = super::convert::error("busy", "too many calls wait for the next frame");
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
pub(super) struct Delivery {
    pub(super) events: Vec<JsValue>,
    pub(super) settled: Vec<(Settle, Result<JsValue, JsValue>)>,
}

impl Delivery {
    pub(super) fn is_empty(&self) -> bool {
        self.events.is_empty() && self.settled.is_empty()
    }

    pub(super) fn settle(&mut self, settle: Settle, outcome: Result<JsValue, JsValue>) {
        self.settled.push((settle, outcome));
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
pub(super) fn function(value: &JsValue) -> Option<Function> {
    value.dyn_ref::<Function>().cloned()
}
