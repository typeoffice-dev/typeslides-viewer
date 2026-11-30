//! The frame of one canvas: the frameless viewer, its fonts, and the way the page's calls reach
//! it and its events reach the page.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Arc;

use eframe::{App, Frame};
use egui::{Context, Ui, vec2};
use slideglance_viewer::AppCore;
use slideglance_viewer::commands::{Command, ViewerCommands};
use slideglance_viewer::dispatch::DispatchCore;
use slideglance_viewer::frameless::{CallArgs, DrawnAt, FrameEvent, PromptKind, player_name};
use slideglance_viewer::media::MediaHost;
use slideglance_viewer::refusal::RefusalCore;
use slideglance_viewer::settings::SettingsCore;
use slideglance_viewer::web_media::{Layout, WebMedia};
use slideglance_viewer::web_page::fonts::Fonts;
use slideglance_viewer::web_page::input::{
    coarse_pointer, fine_pointer, fit_canvas, reduced_motion,
};
use slideglance_viewer::{AheadLimits, Viewer};
use typecore_app::online_video::OnlineVideo;
use wasm_bindgen::JsCast as _;
use wasm_bindgen::prelude::JsValue;

use super::calls::{Call, Delivery, Package, Settle, Shared};
use super::convert;

/// The most pixels a still frame of the show rasterises ahead on the page: the viewer web app's.
const AHEAD_PIXELS: usize = 65_536;

/// The open a Promise waits for: settled when the presentation is shown or the open ends.
struct PendingOpen {
    settle: Settle,
    /// The question the open was stopped by, until it is answered.
    asked: Option<PromptKind>,
    /// Whether the open shows a slide first.
    first: bool,
    /// What the open settles with once the slide shown first is drawn: set when the viewer shows
    /// the presentation.
    opened: Option<JsValue>,
}

/// A call that settles once the slide `slide` is drawn on the canvas.
struct DrawnWait {
    slide: usize,
    settle: Settle,
}

pub(super) struct FrameApp {
    pub(super) viewer: Viewer,
    pub(super) fonts: Fonts,
    pub(super) shared: Rc<RefCell<Shared>>,
    pub(super) canvas: web_sys::HtmlCanvasElement,
    media: Arc<WebMedia>,
    open: Option<PendingOpen>,
    /// The PDF export that waits for the answer to the question about the font groups.
    pdf: Option<PendingPdf>,
    thumbnails: Vec<PendingThumbnail>,
    /// The calls that wait for the presentation to be built whole, oldest first.
    held: VecDeque<Call>,
    /// The calls of `built` that wait for the same.
    built: Vec<Settle>,
    /// The `goTo` calls that settle once their slide is drawn.
    drawn_waits: Vec<DrawnWait>,
    /// The `prepare` calls whose slide is not drawn yet.
    prepares: Vec<DrawnWait>,
    delivery: Delivery,
}

/// A thumbnail the page asked for and the viewer has not answered.
struct PendingThumbnail {
    token: u64,
    signal: Option<JsValue>,
    settle: Settle,
}

/// A PDF export waiting for the font groups' question to be answered.
struct PendingPdf {
    hidden: bool,
    settle: Settle,
}

impl FrameApp {
    pub(super) fn new(
        viewer: Viewer,
        fonts: Fonts,
        shared: Rc<RefCell<Shared>>,
        canvas: web_sys::HtmlCanvasElement,
        media: Arc<WebMedia>,
    ) -> Self {
        FrameApp {
            viewer,
            fonts,
            shared,
            canvas,
            media,
            open: None,
            pdf: None,
            thumbnails: Vec::new(),
            held: VecDeque::new(),
            built: Vec::new(),
            drawn_waits: Vec::new(),
            prepares: Vec::new(),
            delivery: Delivery::default(),
        }
    }

    /// The viewer as the page's embedding runs it.
    pub(super) fn configure(
        viewer: &mut Viewer,
        fonts: &Fonts,
        canvas: &web_sys::HtmlCanvasElement,
        languages: Vec<String>,
        online_video: OnlineVideo,
    ) -> Arc<WebMedia> {
        if let Some(store) = fonts.store() {
            viewer.set_font_store(store);
        }
        // The page's frames and its drawing share one thread: a still frame of the show draws
        // ahead only slides already laid out, and no raster past a size it makes within a frame.
        viewer.set_ahead(AheadLimits {
            layers: 1,
            lay_out: false,
            pixels: Some(AHEAD_PIXELS),
        });
        viewer.set_system_languages(languages);
        // The media of a show play in elements over the canvas, in the element it stands in.
        let layout = Layout {
            canvas: Some(canvas.clone()),
            container: canvas
                .parent_element()
                .and_then(|parent| parent.dyn_into::<web_sys::HtmlElement>().ok()),
        };
        let media = Arc::new(WebMedia::over(layout).with_online_video(online_video));
        // The browser asks the person for the camera only when the host lets a cameo use it.
        media.set_camera(false);
        let host: Arc<dyn MediaHost> = media.clone();
        viewer.set_media_host(host);
        viewer.set_frameless(true);
        media
    }

    /// Runs the calls the page queued since the last frame.
    fn run_calls(&mut self, ctx: &Context) {
        loop {
            let Some(call) = self.shared.borrow_mut().calls.pop_front() else {
                return;
            };
            if self.viewer.is_building() && call.needs_whole() {
                let (what, command) = call.named();
                self.delivery.events.push(convert::queued(what, command));
                self.held.push_back(call);
                continue;
            }
            match call {
                Call::Built { settle } => {
                    if self.viewer.is_building() {
                        self.built.push(settle);
                    } else {
                        let slides = self.viewer.frame_state().slides;
                        self.delivery.settle(settle, Ok(convert::built(slides)));
                    }
                }
                Call::GoTo {
                    index,
                    drawn,
                    settle,
                } => self.go_to(index, drawn, settle),
                Call::Prepare { index, settle } => self.prepare(ctx, index, settle),
                Call::Run { id, args, settle } => self.run(ctx, &id, &args, settle),
                Call::Can { id, settle } => {
                    let can = Command::from_id(&id).is_some_and(|c| self.viewer.enabled(c));
                    self.delivery.settle(settle, Ok(JsValue::from_bool(can)));
                }
                Call::ExportPdf { hidden, settle } => self.begin_pdf(hidden, settle),
                Call::Apply { apply, settle } => {
                    let outcome = apply(&mut self.viewer);
                    self.delivery.settle(settle, outcome);
                }
                Call::SetHosted { faces, settle } => {
                    self.fonts.set_hosted(&mut self.viewer, faces);
                    self.delivery.settle(settle, Ok(JsValue::UNDEFINED));
                }
                Call::Thumbnail {
                    index,
                    width,
                    priority,
                    signal,
                    settle,
                } => self.ask_thumbnail(index, width, priority, signal, settle),
                Call::Fetched { settle } => {
                    let names = convert::names(&self.fonts.fetched());
                    self.delivery.settle(settle, Ok(names));
                }
                Call::FontHosts { settle } => {
                    let hosts = convert::names(&self.fonts.hosts());
                    self.delivery.settle(settle, Ok(hosts));
                }
                Call::FontOrigins { settle } => {
                    let bases = convert::names(&self.fonts.bases());
                    self.delivery.settle(settle, Ok(bases));
                }
                Call::Commands { settle } => {
                    let infos = self.viewer.command_infos();
                    self.delivery.settle(settle, Ok(convert::commands(&infos)));
                }
                Call::Open {
                    name,
                    package,
                    start,
                    settle,
                } => {
                    // The first face of the font set decides what the deck is built with.
                    if self.fonts.fetching() {
                        self.shared.borrow_mut().calls.push_front(Call::Open {
                            name,
                            package,
                            start,
                            settle,
                        });
                        return;
                    }
                    self.open(&name, package, start, settle);
                }
            }
        }
    }

    /// Asks the viewer for a thumbnail; its answer settles the Promise in a later frame.
    fn ask_thumbnail(
        &mut self,
        index: usize,
        width: usize,
        priority: i32,
        signal: Option<JsValue>,
        settle: Settle,
    ) {
        // A slide asked for while the rest of the presentation is built is built first.
        if index < self.viewer.frame_state().slides {
            self.viewer.want_slide(index);
        }
        match self.viewer.request_thumbnail(index, width, priority) {
            Ok(token) => self.thumbnails.push(PendingThumbnail {
                token,
                signal,
                settle,
            }),
            Err(e) => {
                let error = convert::error(e.code(), &e.to_string());
                self.delivery.settle(settle, Err(error));
            }
        }
    }

    /// Drops the thumbnails whose `AbortSignal` the page aborted.
    fn cancel_aborted_thumbnails(&mut self) {
        for pending in &self.thumbnails {
            let aborted = pending.signal.as_ref().is_some_and(|signal| {
                js_sys::Reflect::get(signal, &JsValue::from_str("aborted"))
                    .ok()
                    .and_then(|v| v.as_bool())
                    == Some(true)
            });
            if aborted {
                self.viewer.cancel_thumbnail(pending.token);
            }
        }
    }

    /// Settles the Promises of the thumbnails the viewer answered since the last frame.
    fn answer_thumbnails(&mut self) {
        for (token, answer) in self.viewer.take_thumbnails() {
            let Some(at) = self.thumbnails.iter().position(|p| p.token == token) else {
                continue;
            };
            let pending = self.thumbnails.swap_remove(at);
            let outcome = match answer {
                Ok(thumbnail) => Ok(super::thumbnail::object(&thumbnail)),
                Err(e) => Err(convert::error(e.code(), &e.to_string())),
            };
            self.delivery.settle(pending.settle, outcome);
        }
    }

    /// Makes the PDF now, or after the question about the font groups the viewer asks first.
    fn begin_pdf(&mut self, hidden: bool, settle: Settle) {
        if self.pdf.is_some() {
            let error = convert::error("busy", "another export waits for the font groups' answer");
            self.delivery.settle(settle, Err(error));
        } else if self.viewer.begin_pdf() {
            self.export_pdf(hidden, settle);
        } else {
            self.pdf = Some(PendingPdf { hidden, settle });
        }
    }

    fn export_pdf(&mut self, hidden: bool, settle: Settle) {
        let outcome = match self.viewer.export_pdf(hidden) {
            Ok(out) => Ok(js_sys::Uint8Array::from(out.pdf.as_slice()).into()),
            Err(e) => Err(convert::error("export-failed", &e.to_string())),
        };
        self.delivery.settle(settle, outcome);
    }

    fn run(&mut self, ctx: &Context, id: &str, args: &CallArgs, settle: Settle) {
        let outcome = match self.viewer.run_by_id(ctx, id, args) {
            Ok(()) => {
                self.cancelled_open(id, args);
                // A show starts here a frame after the host's click: the media elements are
                // primed again (the host's own `primeMedia` ran inside the click).
                if matches!(id, "from-start" | "from-current") {
                    self.media.prime();
                }
                Ok(JsValue::UNDEFINED)
            }
            Err(e) => Err(convert::call_error(&e)),
        };
        self.delivery.settle(settle, outcome);
    }

    /// Ends the open that waits for an answer when the call refused it.
    fn cancelled_open(&mut self, id: &str, args: &CallArgs) {
        let refused = match id {
            "cancel" => true,
            "answer-integrity" => args.flag(id, "open") == Ok(false),
            "answer-repair" => args.flag(id, "repair") == Ok(false),
            _ => false,
        };
        if id == "cancel"
            && let Some(pdf) = self.pdf.take()
        {
            let error = convert::error("cancelled", "the export was cancelled");
            self.delivery.settle(pdf.settle, Err(error));
        }
        let asked = self.open.as_ref().and_then(|o| o.asked);
        if refused
            && matches!(
                asked,
                Some(PromptKind::Password | PromptKind::Integrity | PromptKind::Repair)
            )
        {
            self.end_open(Err(convert::error("cancelled", "the open was cancelled")));
        }
    }

    fn open(&mut self, name: &str, package: Package, start: Option<usize>, settle: Settle) {
        let error = convert::error("superseded", "another presentation was opened");
        if let Some(superseded) = self.open.take() {
            self.delivery.settle(superseded.settle, Err(error.clone()));
        }
        // What waited for the presentation that is left is not asked of the one opened now.
        for call in std::mem::take(&mut self.held) {
            call.reject(&error);
        }
        for settle in std::mem::take(&mut self.built) {
            self.delivery.settle(settle, Err(error.clone()));
        }
        let Some(fonts) = self.fonts.set() else {
            let error = convert::error("fonts-unavailable", "the app font set did not arrive");
            self.delivery.settle(settle, Err(error));
            return;
        };
        let generation = fonts.generation();
        self.open = Some(PendingOpen {
            settle,
            asked: None,
            first: start.is_some(),
            opened: None,
        });
        let fonts = Some(Arc::clone(&fonts));
        let started = match package {
            Package::Pptx(bytes) => {
                let name = if name.is_empty() {
                    "presentation.pptx"
                } else {
                    name
                };
                self.viewer.open_bytes_from(name, bytes, fonts, start)
            }
            Package::Folder(files) => {
                let name = if name.is_empty() {
                    "presentation"
                } else {
                    name
                };
                self.viewer.open_files_from(name, files, fonts, start)
            }
        };
        if started {
            self.fonts.built_at(generation);
        }
    }

    /// Shows the slide `index`, built first when the rest of the presentation is still being
    /// built. Settles at once; with `drawn`, once the slide is drawn on the canvas.
    fn go_to(&mut self, index: usize, drawn: bool, settle: Settle) {
        self.viewer.want_slide(index);
        self.viewer.go_to(index);
        let slide = self.viewer.slide();
        if !drawn {
            self.delivery.settle(settle, Ok(JsValue::UNDEFINED));
            return;
        }
        let here = DrawnAt {
            show: false,
            slide,
            step: None,
        };
        if self.viewer.drawn_at() == Some(here) {
            self.delivery
                .settle(settle, Ok(convert::drawn_slide(slide)));
        } else {
            self.drawn_waits.push(DrawnWait { slide, settle });
        }
    }

    /// Draws the slide `index` ahead; settles once it is drawn.
    fn prepare(&mut self, ctx: &Context, index: usize, settle: Settle) {
        match self.viewer.prepare_slide(ctx, index) {
            Ok(true) => self
                .delivery
                .settle(settle, Ok(convert::drawn_slide(index))),
            Ok(false) => self.prepares.push(DrawnWait {
                slide: index,
                settle,
            }),
            Err(e) => {
                let error = convert::error(e.code(), &format!("{e:?}"));
                self.delivery.settle(settle, Err(error));
            }
        }
    }

    /// Asks again for the slides `prepare` waits for, and settles those drawn.
    fn pump_prepares(&mut self, ctx: &Context) {
        for wait in std::mem::take(&mut self.prepares) {
            match self.viewer.prepare_slide(ctx, wait.slide) {
                Ok(true) => self
                    .delivery
                    .settle(wait.settle, Ok(convert::drawn_slide(wait.slide))),
                Ok(false) => self.prepares.push(wait),
                Err(e) => {
                    let error = convert::error(e.code(), &format!("{e:?}"));
                    self.delivery.settle(wait.settle, Err(error));
                }
            }
        }
    }

    /// Settles what waits for a slide to be drawn: the `goTo` calls of the slides the canvas
    /// drew whole, those whose slide failed to draw or that another slide took the place of, and
    /// the open that showed its first slide.
    fn settle_drawn(&mut self, drawn: &[DrawnAt]) {
        for at in drawn.iter().filter(|at| !at.show) {
            let (done, waits): (Vec<_>, Vec<_>) = std::mem::take(&mut self.drawn_waits)
                .into_iter()
                .partition(|wait| wait.slide == at.slide);
            self.drawn_waits = waits;
            for wait in done {
                self.delivery
                    .settle(wait.settle, Ok(convert::drawn_slide(wait.slide)));
            }
        }
        let (slide, drawing) = (self.viewer.slide(), self.viewer.frame_state().drawing);
        let (here, other): (Vec<_>, Vec<_>) = std::mem::take(&mut self.drawn_waits)
            .into_iter()
            .partition(|wait| wait.slide == slide);
        self.drawn_waits = Vec::new();
        for wait in other {
            let error = convert::error("superseded", "another slide was shown");
            self.delivery.settle(wait.settle, Err(error));
        }
        for wait in here {
            // The slide is shown and nothing draws it any more: it failed.
            if drawing {
                self.drawn_waits.push(wait);
            } else {
                let error = convert::error("cannot-draw", "the slide could not be drawn");
                self.delivery.settle(wait.settle, Err(error));
            }
        }
        // The open that showed its first slide ends once the slide is drawn, failed or waits for
        // fonts the user is asked about.
        if (!drawing || self.viewer.fonts_waiting())
            && let Some(open) = self.open.as_mut()
            && let Some(opened) = open.opened.take()
        {
            self.end_open(Ok(opened));
        }
    }

    fn end_open(&mut self, outcome: Result<JsValue, JsValue>) {
        if let Some(open) = self.open.take() {
            self.delivery.settle(open.settle, outcome);
        }
    }

    /// The presentation is built whole: the calls that waited for it run in the next frame, in
    /// the order they were made, and the calls of `built` are answered.
    fn release_held(&mut self, slides: usize) {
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
            self.delivery.settle(settle, Ok(convert::built(slides)));
        }
    }

    /// What the page held for a show goes when the show ends: full screen, if this view took the
    /// page into it, and the wake lock.
    fn after_show(&mut self) {
        let left = std::mem::take(&mut self.shared.borrow_mut().in_fullscreen);
        if left {
            super::fullscreen::exit();
        }
        let shared = Rc::clone(&self.shared);
        wasm_bindgen_futures::spawn_local(async move {
            super::fullscreen::wake(&shared, false).await;
        });
    }

    /// Turns the events of the frame into what the page gets, and ends the open they end.
    fn deliver(&mut self, events: Vec<FrameEvent>) {
        let drawn: Vec<DrawnAt> = events
            .iter()
            .filter_map(|event| match event {
                FrameEvent::SlideDrawn(at) => Some(*at),
                _ => None,
            })
            .collect();
        for event in events {
            match &event {
                FrameEvent::Opened { slides } => {
                    let opened = js_sys::Object::new();
                    let set = js_sys::Reflect::set(
                        &opened,
                        &JsValue::from_str("slides"),
                        &JsValue::from_f64(*slides as f64),
                    );
                    if let Err(e) = set {
                        web_sys::console::error_1(&e);
                    }
                    if self.open.as_ref().is_some_and(|open| open.first) {
                        let state = self.viewer.frame_state();
                        convert::set_property(&opened, "start", state.slide as f64);
                        convert::set_property(&opened, "building", state.building);
                        // Settles once the slide is drawn ([`FrameApp::settle_drawn`]).
                        if let Some(open) = &mut self.open {
                            open.opened = Some(opened.into());
                        }
                    } else {
                        self.end_open(Ok(opened.into()));
                    }
                }
                FrameEvent::Refused(refused) => {
                    let error = convert::error(refused.code, refused.code);
                    self.end_open(Err(error));
                }
                FrameEvent::Prompt(prompt) => {
                    if let Some(open) = &mut self.open {
                        open.asked = Some(prompt.kind);
                    }
                }
                FrameEvent::State { state, .. } => {
                    let _ = state;
                }
                FrameEvent::DeckReady { slides } => self.release_held(*slides),
                FrameEvent::ShowEnded(_) => self.after_show(),
                FrameEvent::SlideDrawn(_) => {}
                FrameEvent::Deck(_)
                | FrameEvent::OpenRequest
                | FrameEvent::Ink(_)
                | FrameEvent::InkSaved { .. }
                | FrameEvent::InkUnsaved { .. }
                | FrameEvent::Show { .. }
                | FrameEvent::ShowClicked(_)
                | FrameEvent::ShowMenu { .. }
                | FrameEvent::Link(_)
                | FrameEvent::Media(_)
                | FrameEvent::EffectSelected { .. }
                | FrameEvent::EffectsEnded(_)
                | FrameEvent::Fullscreen { .. } => {}
            }
            let object = convert::event(&event);
            if let FrameEvent::State { state, .. } = &event {
                self.shared.borrow_mut().state = Some(convert::state(state));
            }
            self.delivery.events.push(object);
        }
        self.settle_drawn(&drawn);
        let delivery = std::mem::take(&mut self.delivery);
        let listener = self.shared.borrow().listener.clone();
        delivery.send(listener);
    }
}

impl FrameApp {
    /// The keys the host took or handed over, and the full screen the browser went into or left,
    /// before the frame's calls run.
    fn hand_over_input(&mut self, ctx: &Context) {
        let (off, keys, changes, end_on_exit) = {
            let mut shared = self.shared.borrow_mut();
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
            self.viewer.report_fullscreen(on, refused);
            if !on && !refused && end_on_exit && self.viewer.view().is_show() {
                self.shared.borrow_mut().in_fullscreen = false;
                self.viewer.end_show_for_fullscreen();
            }
        }
    }
}

impl App for FrameApp {
    fn logic(&mut self, ctx: &Context, _frame: &mut Frame) {
        fit_canvas(&self.canvas, ctx);
        if let Some(reduce) = reduced_motion() {
            self.viewer.set_system_motion(reduce);
        }
        if let Some(touch) = coarse_pointer() {
            self.viewer.set_touch_input(touch);
        }
        if let Some(pointer) = fine_pointer() {
            self.viewer.set_pointer_device(pointer);
        }
        // The canvas is the window the viewer lays out in.
        let bounds = self.canvas.get_bounding_client_rect();
        self.viewer
            .set_layout_size(Some(vec2(bounds.width() as f32, bounds.height() as f32)));
        let counts = std::mem::take(&mut self.shared.borrow_mut().click_counts);
        self.viewer.press_counts(counts);
        let pen = self.shared.borrow().pen;
        self.viewer.set_pen(pen);
        self.fonts.pump(ctx, &mut self.viewer);
        self.hand_over_input(ctx);
        self.run_calls(ctx);
        self.pump_prepares(ctx);
        if self.pdf.is_some()
            && self.viewer.take_pdf_ready()
            && let Some(pdf) = self.pdf.take()
        {
            self.export_pdf(pdf.hidden, pdf.settle);
        }
        self.viewer.logic(ctx);
        self.shared.borrow_mut().claimed = self.viewer.claimed_chords();
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut Frame) {
        self.cancel_aborted_thumbnails();
        self.viewer.show(ui);
        self.answer_thumbnails();
        self.shared.borrow_mut().text_field = self.viewer.text_field();
        for id in self.media.take_blocked() {
            self.viewer.report_media("blocked", player_name(&id));
        }
        for id in self.media.take_failed() {
            self.viewer.report_media("error", player_name(&id));
        }
        let events = self.viewer.take_events();
        self.deliver(events);
    }
}
