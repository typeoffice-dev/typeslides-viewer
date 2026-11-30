//! The presentation's frame of one canvas: the frameless viewer, and what only it answers of
//! the page's calls and hands the page of its events.

use std::sync::Arc;

use egui::{Context, Ui};
use slideglance_font::AppFonts;
use slideglance_viewer::commands::{Command, ViewerCommands};
use slideglance_viewer::frameless::{CallArgs, DrawnAt, FrameEvent, PromptKind, player_name};
use slideglance_viewer::media::MediaHost;
use slideglance_viewer::web_media::{Layout, WebMedia};
use slideglance_viewer::{AheadLimits, Viewer};
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_app::online_video::OnlineVideo;
use typecore_app::refusal::RefusalCore;
use typecore_app::settings::SettingsCore;
use typecore_app::web_page::fonts::Fonts;
use wasm_bindgen::JsCast as _;
use wasm_bindgen::prelude::JsValue;

use super::calls::{SlidesCall, SlidesShared};
use super::convert;
use crate::protocol::calls::{Package, Settle};
use crate::protocol::convert::{error, set_property};
use crate::protocol::frame::{Core, EmbedProduct};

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

pub(super) struct SlidesFrame {
    pub(super) viewer: Viewer,
    media: Arc<WebMedia>,
    open: Option<PendingOpen>,
    /// The PDF export that waits for the answer to the question about the font groups.
    pdf: Option<PendingPdf>,
    thumbnails: Vec<PendingThumbnail>,
    /// The `goTo` calls that settle once their slide is drawn.
    drawn_waits: Vec<DrawnWait>,
    /// The `prepare` calls whose slide is not drawn yet.
    prepares: Vec<DrawnWait>,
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

impl SlidesFrame {
    pub(super) fn new(viewer: Viewer, media: Arc<WebMedia>) -> Self {
        SlidesFrame {
            viewer,
            media,
            open: None,
            pdf: None,
            thumbnails: Vec::new(),
            drawn_waits: Vec::new(),
            prepares: Vec::new(),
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

    /// Asks the viewer for a thumbnail; its answer settles the Promise in a later frame.
    fn ask_thumbnail(
        &mut self,
        index: usize,
        width: usize,
        priority: i32,
        signal: Option<JsValue>,
        settle: Settle,
        core: &mut Core<Self>,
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
                let error = error(e.code(), &e.to_string());
                core.settle(settle, Err(error));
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
    fn answer_thumbnails(&mut self, core: &mut Core<Self>) {
        for (token, answer) in self.viewer.take_thumbnails() {
            let Some(at) = self.thumbnails.iter().position(|p| p.token == token) else {
                continue;
            };
            let pending = self.thumbnails.swap_remove(at);
            let outcome = match answer {
                Ok(thumbnail) => Ok(super::thumbnail::object(&thumbnail)),
                Err(e) => Err(error(e.code(), &e.to_string())),
            };
            core.settle(pending.settle, outcome);
        }
    }

    /// Makes the PDF now, or after the question about the font groups the viewer asks first.
    fn begin_pdf(&mut self, hidden: bool, settle: Settle, core: &mut Core<Self>) {
        if self.pdf.is_some() {
            let error = error("busy", "another export waits for the font groups' answer");
            core.settle(settle, Err(error));
        } else if self.viewer.begin_pdf() {
            self.export_pdf(hidden, settle, core);
        } else {
            self.pdf = Some(PendingPdf { hidden, settle });
        }
    }

    fn export_pdf(&mut self, hidden: bool, settle: Settle, core: &mut Core<Self>) {
        let outcome = match self.viewer.export_pdf(hidden) {
            Ok(out) => Ok(js_sys::Uint8Array::from(out.pdf.as_slice()).into()),
            Err(e) => Err(error("export-failed", &e.to_string())),
        };
        core.settle(settle, outcome);
    }

    /// Ends the open that waits for an answer when the call refused it.
    fn cancelled_open(&mut self, id: &str, args: &CallArgs, core: &mut Core<Self>) {
        let refused = match id {
            "cancel" => true,
            "answer-integrity" => args.flag(id, "open") == Ok(false),
            "answer-repair" => args.flag(id, "repair") == Ok(false),
            _ => false,
        };
        if id == "cancel"
            && let Some(pdf) = self.pdf.take()
        {
            let error = error("cancelled", "the export was cancelled");
            core.settle(pdf.settle, Err(error));
        }
        let asked = self.open.as_ref().and_then(|o| o.asked);
        if refused
            && matches!(
                asked,
                Some(PromptKind::Password | PromptKind::Integrity | PromptKind::Repair)
            )
        {
            self.end_open(Err(error("cancelled", "the open was cancelled")), core);
        }
    }

    /// Shows the slide `index`, built first when the rest of the presentation is still being
    /// built. Settles at once; with `drawn`, once the slide is drawn on the canvas.
    fn go_to(&mut self, index: usize, drawn: bool, settle: Settle, core: &mut Core<Self>) {
        self.viewer.want_slide(index);
        self.viewer.go_to(index);
        let slide = self.viewer.slide();
        if !drawn {
            core.settle(settle, Ok(JsValue::UNDEFINED));
            return;
        }
        let here = DrawnAt {
            show: false,
            slide,
            step: None,
        };
        if self.viewer.drawn_at() == Some(here) {
            core.settle(settle, Ok(convert::drawn_slide(slide)));
        } else {
            self.drawn_waits.push(DrawnWait { slide, settle });
        }
    }

    /// Draws the slide `index` ahead; settles once it is drawn.
    fn prepare(&mut self, ctx: &Context, index: usize, settle: Settle, core: &mut Core<Self>) {
        match self.viewer.prepare_slide(ctx, index) {
            Ok(true) => core.settle(settle, Ok(convert::drawn_slide(index))),
            Ok(false) => self.prepares.push(DrawnWait {
                slide: index,
                settle,
            }),
            Err(e) => {
                let error = error(e.code(), &format!("{e:?}"));
                core.settle(settle, Err(error));
            }
        }
    }

    /// Asks again for the slides `prepare` waits for, and settles those drawn.
    fn pump_prepares(&mut self, ctx: &Context, core: &mut Core<Self>) {
        for wait in std::mem::take(&mut self.prepares) {
            match self.viewer.prepare_slide(ctx, wait.slide) {
                Ok(true) => core.settle(wait.settle, Ok(convert::drawn_slide(wait.slide))),
                Ok(false) => self.prepares.push(wait),
                Err(e) => {
                    let error = error(e.code(), &format!("{e:?}"));
                    core.settle(wait.settle, Err(error));
                }
            }
        }
    }

    /// Settles what waits for a slide to be drawn: the `goTo` calls of the slides the canvas
    /// drew whole, those whose slide failed to draw or that another slide took the place of, and
    /// the open that showed its first slide.
    fn settle_drawn(&mut self, drawn: &[DrawnAt], core: &mut Core<Self>) {
        for at in drawn.iter().filter(|at| !at.show) {
            let (done, waits): (Vec<_>, Vec<_>) = std::mem::take(&mut self.drawn_waits)
                .into_iter()
                .partition(|wait| wait.slide == at.slide);
            self.drawn_waits = waits;
            for wait in done {
                core.settle(wait.settle, Ok(convert::drawn_slide(wait.slide)));
            }
        }
        let (slide, drawing) = (self.viewer.slide(), self.viewer.frame_state().drawing);
        let (here, other): (Vec<_>, Vec<_>) = std::mem::take(&mut self.drawn_waits)
            .into_iter()
            .partition(|wait| wait.slide == slide);
        self.drawn_waits = Vec::new();
        for wait in other {
            let error = error("superseded", "another slide was shown");
            core.settle(wait.settle, Err(error));
        }
        for wait in here {
            // The slide is shown and nothing draws it any more: it failed.
            if drawing {
                self.drawn_waits.push(wait);
            } else {
                let error = error("cannot-draw", "the slide could not be drawn");
                core.settle(wait.settle, Err(error));
            }
        }
        // The open that showed its first slide ends once the slide is drawn, failed or waits for
        // fonts the user is asked about.
        if (!drawing || self.viewer.fonts_waiting())
            && let Some(open) = self.open.as_mut()
            && let Some(opened) = open.opened.take()
        {
            self.end_open(Ok(opened), core);
        }
    }

    fn end_open(&mut self, outcome: Result<JsValue, JsValue>, core: &mut Core<Self>) {
        if let Some(open) = self.open.take() {
            core.settle(open.settle, outcome);
        }
    }

    /// Turns the events of the frame into what the page gets, and ends the open they end.
    fn deliver(&mut self, events: Vec<FrameEvent>, core: &mut Core<Self>) {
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
                        set_property(&opened, "start", state.slide as f64);
                        set_property(&opened, "building", state.building);
                        // Settles once the slide is drawn ([`SlidesFrame::settle_drawn`]).
                        if let Some(open) = &mut self.open {
                            open.opened = Some(opened.into());
                        }
                    } else {
                        self.end_open(Ok(opened.into()), core);
                    }
                }
                FrameEvent::Refused(refused) => {
                    let error = error(refused.code, refused.code);
                    self.end_open(Err(error), core);
                }
                FrameEvent::Prompt(prompt) => {
                    if let Some(open) = &mut self.open {
                        open.asked = Some(prompt.kind);
                    }
                }
                FrameEvent::State { state, .. } => {
                    let _ = state;
                }
                FrameEvent::DeckReady { slides } => core.release_held(&convert::built(*slides)),
                FrameEvent::ShowEnded(_) => core.own_view_ended(),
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
                core.set_state(convert::state(state));
            }
            core.event(object);
        }
        self.settle_drawn(&drawn, core);
    }
}

impl EmbedProduct for SlidesFrame {
    type App = Viewer;
    type Args = CallArgs;
    type Call = SlidesCall;
    type Shared = SlidesShared;

    fn app(&self) -> &Viewer {
        &self.viewer
    }

    fn app_mut(&mut self) -> &mut Viewer {
        &mut self.viewer
    }

    fn built(&self) -> JsValue {
        convert::built(self.viewer.frame_state().slides)
    }

    fn superseded(&self) -> JsValue {
        error("superseded", "another presentation was opened")
    }

    fn run(
        &mut self,
        ctx: &Context,
        id: &str,
        args: &CallArgs,
        core: &mut Core<Self>,
    ) -> Result<JsValue, JsValue> {
        match self.viewer.run_by_id(ctx, id, args) {
            Ok(()) => {
                self.cancelled_open(id, args, core);
                // A show starts here a frame after the host's click: the media elements are
                // primed again (the host's own `primeMedia` ran inside the click).
                if matches!(id, "from-start" | "from-current") {
                    self.media.prime();
                }
                Ok(JsValue::UNDEFINED)
            }
            Err(e) => Err(convert::call_error(&e)),
        }
    }

    fn can(&self, id: &str) -> bool {
        Command::from_id(id).is_some_and(|c| self.viewer.enabled(c))
    }

    fn commands(&self) -> JsValue {
        convert::commands(&self.viewer.command_infos())
    }

    fn supersede_open(&mut self, error: &JsValue, core: &mut Core<Self>) {
        if let Some(superseded) = self.open.take() {
            core.settle(superseded.settle, Err(error.clone()));
        }
    }

    fn open(
        &mut self,
        name: &str,
        package: Package,
        start: Option<usize>,
        fonts: Arc<AppFonts>,
        settle: Settle,
    ) -> bool {
        self.open = Some(PendingOpen {
            settle,
            asked: None,
            first: start.is_some(),
            opened: None,
        });
        let fonts = Some(fonts);
        match package {
            Package::File(bytes) => {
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
        }
    }

    fn call(&mut self, ctx: &Context, call: SlidesCall, core: &mut Core<Self>) {
        match call {
            SlidesCall::GoTo {
                index,
                drawn,
                settle,
            } => self.go_to(index, drawn, settle, core),
            SlidesCall::Prepare { index, settle } => self.prepare(ctx, index, settle, core),
            SlidesCall::ExportPdf { hidden, settle } => self.begin_pdf(hidden, settle, core),
            SlidesCall::Thumbnail {
                index,
                width,
                priority,
                signal,
                settle,
            } => self.ask_thumbnail(index, width, priority, signal, settle, core),
        }
    }

    fn frame_input(&mut self, click_counts: Vec<u32>, pen: Option<f32>) {
        self.viewer.press_counts(click_counts);
        self.viewer.set_pen(pen);
    }

    fn fullscreen_changed(&mut self, on: bool, refused: bool, end_on_exit: bool) -> bool {
        self.viewer.report_fullscreen(on, refused);
        let ends = !on && !refused && end_on_exit && self.viewer.view().is_show();
        if ends {
            self.viewer.end_show_for_fullscreen();
        }
        ends
    }

    fn before_logic(&mut self, ctx: &Context, core: &mut Core<Self>) {
        self.pump_prepares(ctx, core);
        if self.pdf.is_some()
            && self.viewer.take_pdf_ready()
            && let Some(pdf) = self.pdf.take()
        {
            self.export_pdf(pdf.hidden, pdf.settle, core);
        }
    }

    fn ui(&mut self, ui: &mut Ui, core: &mut Core<Self>) {
        self.cancel_aborted_thumbnails();
        self.viewer.show(ui);
        self.answer_thumbnails(core);
        core.shared().borrow_mut().text_field = self.viewer.text_field();
        for id in self.media.take_blocked() {
            self.viewer.report_media("blocked", player_name(&id));
        }
        for id in self.media.take_failed() {
            self.viewer.report_media("error", player_name(&id));
        }
        let events = self.viewer.take_events();
        self.deliver(events, core);
    }
}
