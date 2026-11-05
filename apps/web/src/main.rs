//! The SlideGlance viewer in the browser: a canvas filling the page, with the viewer in it.
//!
//! 「Open」 (the page bar's button, ⌘O and the viewer's own 「열기」, all through the command
//! table) opens a menu of the browser's two pickers, one for a presentation folder and one for a
//! PPTX file, since a browser offers no picker that takes both; the button of a refusal's bar
//! opens the picker it names. A folder or a file dropped on the page opens too, the first of
//! several. What was chosen is read into memory and opened by the viewer as the desktop opens
//! it: a folder's files as a view session when they hold the deck module, a PPTX file imported
//! within the browser's read limits; what cannot be opened is answered with the desktop's error
//! bar. The browser reads it once and watches nothing. The app font set is fetched from `fonts/` beside the page as a
//! deck's text asks for its faces: only Liberation Sans, the face a family nothing maps draws
//! in, is fetched before the first deck opens. A face asked for and not arrived answers absent,
//! so the deck is measured and drawn with the faces that stand in for it, the file is fetched,
//! and when it arrives the deck is built and drawn again with it; once every face asked for has
//! arrived the slides are the ones the whole set draws. A file that cannot be fetched stays
//! absent and the status line names it. 「Export PDF」 hands the document to the browser as a
//! download named after the presentation, as the desktop names its file.
//!
//! The page marks two moments on the browser's performance timeline for a timing harness:
//! `slideglance-deck-drawn` when a deck's first slide is first drawn, and
//! `slideglance-faces-settled` when every face its builds asked for has arrived and been drawn.
//! It also marks, once, each domain it fetches fonts from as `slideglance-fonts-from:<domain>` and its base address as `slideglance-fonts-at:<address>`
//! (the page's own server, or the other domain its font folder names).
//!
//! The UI language is the one the settings chose, else the first of the browser's languages
//! (`navigator.languages`) the viewer supports; the settings are kept in the page's local
//! storage.

#[cfg(target_arch = "wasm32")]
fn main() {
    web::start();
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    eprintln!("slideglance-viewer-web runs in a browser: build it for wasm32-unknown-unknown.");
    std::process::exit(2);
}

#[cfg(target_arch = "wasm32")]
mod web {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::Duration;

    use eframe::egui::epaint::MarginF32;
    use eframe::egui::{
        Context, Popup, PopupCloseBehavior, RawInput, Rect, Response, SafeAreaInsets, Sense, Ui,
        Vec2, pos2, vec2,
    };
    use eframe::{App, AppCreator, Frame, WebOptions, WebRunner};
    use js_sys::{Function, Promise, Reflect};
    use slideglance_doc::Files;
    use slideglance_l10n::{Args, Message};
    use slideglance_look::Icon;
    use slideglance_look::palette::colors;
    use slideglance_look::widgets::{
        Button, Edge, Label, MenuItem, MenuKind, MessageKind, Surface, Tone, ToolbarButton,
        WindowLayout, menu_frame,
    };
    use slideglance_viewer::app_data::AppData;
    use slideglance_viewer::commands::{Chord, Command};
    use slideglance_viewer::keys::{
        VIEWER_FETCHING_FACES, VIEWER_FETCHING_FONTS, VIEWER_OPEN_FAILED,
        VIEWER_PDF_DOWNLOAD_FAILED, VIEWER_PDF_DOWNLOADED, VIEWER_PPTX_DOWNLOAD_FAILED,
        VIEWER_PPTX_DOWNLOADED, VIEWER_PPTX_FAILURE, VIEWER_SIGNATURE_DROPPED, VIEWER_WEB_OPEN,
        VIEWER_WEB_OPEN_FILE, VIEWER_WEB_OPEN_FOLDER,
    };
    use slideglance_viewer::reason;
    use slideglance_viewer::recent::RecentKind;
    use slideglance_viewer::web_media::WebMedia;
    use slideglance_viewer::web_page::fonts::Fonts;
    use slideglance_viewer::web_page::input::{
        Listener, browser_languages, claim_keys, coarse_pointer, count_clicks, fit_canvas,
        give_keyboard_on_tap, reduced_motion, track_pen,
    };
    use slideglance_viewer::{AheadLimits, OpenAgain, OpenRequest, View, Viewer, place_message};
    use wasm_bindgen::JsCast as _;
    use wasm_bindgen::prelude::{Closure, JsValue};
    use wasm_bindgen_futures::{JsFuture, spawn_local};

    mod about {
        include!(concat!(env!("OUT_DIR"), "/about.rs"));
    }
    use about::ABOUT;

    /// The name the PDF export is downloaded under when the presentation came from no file or
    /// folder.
    const PDF_NAME: &str = "deck.pdf";
    const PDF_MIME: &str = "application/pdf";
    const PPTX_MIME: &str =
        "application/vnd.openxmlformats-officedocument.presentationml.presentation";

    /// The most pixels a still frame of the show rasterises ahead on the page: a raster this
    /// size takes well under a display frame here.
    const AHEAD_PIXELS: usize = 65_536;

    /// A presentation chosen in a picker or dropped on the page, read into memory.
    enum Chosen {
        /// The files of the folder named `name`, by their paths below it.
        Folder { name: String, files: Files },
        /// The file named `name`.
        File { name: String, bytes: Vec<u8> },
    }

    /// The browser's pickers, hidden in the page: a PPTX file's, and a folder's where the
    /// browser picks folders ([`picks_folders`]).
    struct Pickers {
        folder: Option<web_sys::HtmlInputElement>,
        file: web_sys::HtmlInputElement,
    }

    /// What the page's callbacks hand the app between frames.
    #[derive(Default)]
    struct Inbox {
        /// The presentation chosen and read, until the first face arrived and it is opened.
        chosen: Option<Chosen>,
        /// The presentation chosen and being read: its name, whether it is a folder, and the
        /// bytes read of all its bytes.
        reading: Option<(String, RecentKind, u64, u64)>,
        /// Why something could not be read.
        failure: Option<Message>,
        /// The app's context, once it runs, which a callback asks for the frame that takes
        /// what it handed over: the page draws only when something asks it to.
        repaint: Option<Context>,
        /// Where the last frame drew a field that takes text, in CSS pixels of the canvas.
        text_field: Option<Rect>,
        /// The click count (`detail`) of each primary press on the canvas since the last frame.
        click_counts: Vec<u32>,
        /// The pressure of the pen touching the canvas, as the page's pointer events last said.
        pen: Option<f32>,
        /// Whether the page left the browser's full screen since the app last looked.
        left_full_screen: bool,
        /// The keys the viewer claims from the browser as of the last frame
        /// ([`Viewer::claimed_chords`]).
        claimed: Vec<Chord>,
    }

    /// Where the page stands on the moments it marks for a timing harness.
    #[derive(Default, PartialEq, Eq)]
    enum Marked {
        /// No deck drawn yet.
        #[default]
        Nothing,
        /// The deck's first slide drawn, faces still arriving.
        Drawn,
        /// Every face asked for arrived and drawn.
        Settled,
    }

    struct Page {
        viewer: Viewer,
        inbox: Rc<RefCell<Inbox>>,
        pickers: Option<Pickers>,
        /// The object URL of the last PDF handed to the browser, held until the next one so
        /// the browser can finish reading it: one document's bytes at most.
        download: Option<String>,
        /// The app font set and its fetches.
        fonts: Fonts,
        /// The page's listeners, taken off it when the app ends.
        _listeners: Vec<Listener>,
        marked: Marked,
        /// Whether the domains the fonts are fetched from were marked.
        fonts_marked: bool,
        /// Whether the page was told the viewer drew its first frame.
        started: bool,
        /// Whether the page asked for full screen for the show running.
        full_screen: bool,
        /// Whether the frame that says the presentation read is being made was drawn, so the
        /// next one makes it: making it holds the page until it is made.
        told_making: bool,
        /// The canvas the viewer draws in, whose backing store the page keeps at its size on
        /// the screen in device pixels ([`fit_canvas`]).
        canvas: web_sys::HtmlCanvasElement,
    }

    impl App for Page {
        /// Hands egui the page's safe-area insets each frame, which its content rect leaves out
        /// and the viewer's bars keep their content out of (viewer.md 「너비 등급과 터치 배치」
        /// 웹 페이지).
        fn raw_input_hook(&mut self, _ctx: &Context, raw_input: &mut RawInput) {
            if let Some(insets) = safe_area() {
                raw_input.safe_area_insets = Some(insets);
            }
        }

        fn logic(&mut self, ctx: &Context, _frame: &mut Frame) {
            fit_canvas(&self.canvas, ctx);
            if let Some(reduce) = reduced_motion() {
                self.viewer.set_system_motion(reduce);
            }
            if let Some(touch) = coarse_pointer() {
                self.viewer.set_touch_input(touch);
            }
            // The orientation and the phone class are read from the layout viewport, which the
            // on-screen keyboard does not shorten (viewer.md 「너비 등급과 터치 배치」 방향).
            self.viewer.set_layout_size(layout_viewport());
            let mut inbox = self.inbox.borrow_mut();
            self.viewer
                .press_counts(std::mem::take(&mut inbox.click_counts));
            self.viewer.set_pen(inbox.pen);
            if let Some(failure) = inbox.failure.take() {
                self.viewer.fail(failure);
            }
            if let Some((name, kind, read, total)) = inbox.reading.take() {
                self.viewer.read_progress(&name, kind, read, total);
                // A timing harness reads that the reading state was drawn.
                performance_mark("slideglance-reading");
            }
            // The frame that says the presentation is being made is drawn before it is made,
            // which holds the page until it is done.
            if inbox.chosen.is_some() && !self.told_making {
                self.told_making = true;
                self.viewer.read_all();
                ctx.request_repaint();
            } else if !self.fonts.fetching()
                && let Some(chosen) = inbox.chosen.take()
            {
                self.told_making = false;
                let fonts = self.fonts.set();
                let generation = fonts.as_ref().map_or(0, |f| f.generation());
                let opened = match chosen {
                    Chosen::Folder { name, files } => self.viewer.open_files(&name, files, fonts),
                    Chosen::File { name, bytes } => self.viewer.open_bytes(&name, bytes, fonts),
                };
                if opened {
                    self.fonts.built_at(generation);
                    self.marked = Marked::Nothing;
                }
            }
            let reading = inbox.chosen.is_some();
            drop(inbox);
            self.fonts.pump(ctx, &mut self.viewer);
            if reading {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
            self.viewer.logic(ctx);
            self.inbox.borrow_mut().claimed = self.viewer.claimed_chords();
        }

        fn ui(&mut self, ui: &mut Ui, _frame: &mut Frame) {
            // The page's loading display stands until the first frame is drawn.
            if !self.started {
                self.started = true;
                call_page("startupDone", None);
            }
            if let Some(exported) = self.viewer.take_pdf() {
                // Named after the presentation, as the desktop's export names it.
                let name = self
                    .viewer
                    .pdf_name()
                    .unwrap_or_else(|| PDF_NAME.to_string());
                let (kind, notice) = match exported {
                    Ok(out) => match download(&name, &out.pdf, PDF_MIME, &mut self.download) {
                        Ok(()) => (
                            MessageKind::Info,
                            Message::new(VIEWER_PDF_DOWNLOADED, Args::new().text("file", name)),
                        ),
                        Err(e) => {
                            web_sys::console::error_1(&e);
                            (
                                MessageKind::Error,
                                Message::from(VIEWER_PDF_DOWNLOAD_FAILED),
                            )
                        }
                    },
                    Err(e) => (MessageKind::Error, e.message()),
                };
                self.viewer.tell_download(kind, notice);
            }
            if let Some(exported) = self.viewer.take_pptx() {
                let name = self.viewer.pptx_name();
                let (kind, notice) = match exported {
                    Ok(written) => {
                        match download(&name, &written.bytes, PPTX_MIME, &mut self.download) {
                            // A signature the ink or the hidden slides broke is the one thing the
                            // person has to be told; the download itself needs no words then.
                            Ok(()) if !written.warnings.is_empty() => (
                                MessageKind::Warning,
                                Message::from(VIEWER_SIGNATURE_DROPPED),
                            ),
                            Ok(()) => (
                                MessageKind::Info,
                                Message::new(
                                    VIEWER_PPTX_DOWNLOADED,
                                    Args::new().text("file", name),
                                ),
                            ),
                            Err(e) => {
                                web_sys::console::error_1(&e);
                                (
                                    MessageKind::Error,
                                    Message::from(VIEWER_PPTX_DOWNLOAD_FAILED),
                                )
                            }
                        }
                    }
                    Err(e) => (
                        MessageKind::Error,
                        Message::new(
                            VIEWER_PPTX_FAILURE,
                            Args::new().message("reason", reason::pptx_export_error(&e)),
                        ),
                    ),
                };
                self.viewer.tell_download(kind, notice);
            }
            // The page's open button gives 「열기」 through the command table, as ⌘O and the
            // viewer's own 「열기」 do; the request is answered below with the pickers' menu.
            let mut run_open = false;
            let mut opener = None;
            // The show takes the whole page: the page bar is left out while it runs. A touch
            // screen draws no page bar over a presentation or one being opened: 「열기」 is the
            // toolbar's (viewer.md 「너비 등급과 터치 배치」 웹 페이지), and the menu of the
            // pickers opens under it.
            let showing = self.viewer.view() == View::Show;
            let bare = self.viewer.form().touch()
                && (self.viewer.presentation().is_some() || self.viewer.is_reading());
            if bare {
                let at = Rect::from_min_size(
                    pos2(8.0, self.viewer.form().metrics().toolbar_height),
                    vec2(1.0, 1.0),
                );
                opener = Some(ui.interact(at, ui.scope_id().with("toolbar open"), Sense::hover()));
            }
            if !showing && !bare {
                WindowLayout::new(ui, "web").bar(Edge::Top, Surface::Chrome, |ui| {
                    let l10n = self.viewer.localizer();
                    let enabled = self.viewer.enabled(Command::Open);
                    // A touch screen with nothing open has the page bar alone, its 「열기」 the
                    // primary button (mockup 「뷰어 태블릿 · 시작 쪽」).
                    let open = match self.viewer.form().touch() {
                        true => ui.add(
                            Button::primary(self.viewer.look(), l10n.text(VIEWER_WEB_OPEN))
                                .enabled(enabled),
                        ),
                        false => ui.add(
                            ToolbarButton::new(
                                self.viewer.look(),
                                Icon::FolderOpen,
                                l10n.text(VIEWER_WEB_OPEN),
                            )
                            .enabled(enabled),
                        ),
                    };
                    if open.clicked() {
                        run_open = true;
                    }
                    opener = Some(open);
                    let place = Args::new().message("place", place_message(&self.fonts.place()));
                    if self.fonts.fetching() {
                        let fetching = l10n.text_with(VIEWER_FETCHING_FONTS, &place);
                        ui.add(Label::new(fetching).tone(Tone::Secondary));
                    } else if self.fonts.in_flight() > 0 {
                        let args = place.number("count", self.fonts.in_flight() as f64);
                        let fetching = l10n.text_with(VIEWER_FETCHING_FACES, &args);
                        ui.add(Label::new(fetching).tone(Tone::Secondary));
                    }
                });
            }
            if run_open {
                self.viewer.run(ui.ctx(), Command::Open);
            }
            self.viewer.show(ui);
            self.follow_show();
            self.inbox.borrow_mut().text_field = self.viewer.text_field();
            if let Some(opener) = &opener {
                self.answer_open(ui, opener);
            }
            self.mark();
        }
    }

    impl Page {
        /// Keeps the page in the browser's full screen while the slide show runs: asks for it
        /// in the frame the show starts in (still within the gesture that started it), leaves
        /// it when the show ends, and ends the show when the user leaves full screen (Esc, the
        /// browser's own control), as the desktop ends it. A browser that refuses full screen
        /// shows the show filling the page.
        fn follow_show(&mut self) {
            let showing = self.viewer.view() == View::Show;
            let left = std::mem::take(&mut self.inbox.borrow_mut().left_full_screen);
            if showing && left && self.full_screen {
                self.full_screen = false;
                if let Some(ctx) = self.inbox.borrow().repaint.clone() {
                    self.viewer.run(&ctx, Command::EndShow);
                }
                return;
            }
            // A phone shows the show on the whole screen held landscape, where the browser can
            // lock the screen's orientation (Android's Chrome), and gives it back at the end
            // (viewer.md 「휴대폰 등급」 슬라이드 쇼).
            let phone = self.viewer.form().phone;
            match (showing, self.full_screen) {
                (true, false) => {
                    self.full_screen = true;
                    request_full_screen();
                    if phone {
                        orientation("lock", Some("landscape"));
                    }
                }
                (false, true) => {
                    self.full_screen = false;
                    if phone {
                        orientation("unlock", None);
                    }
                    exit_full_screen();
                }
                _ => {}
            }
        }

        /// Answers 「열기」 with what it asked for: the menu of the two pickers under the page's
        /// open button, or the picker a refusal's bar names; on a browser that picks no
        /// folders, the file picker alone, with no menu of one row. A row of the menu opens its
        /// picker within the click that chose it, which the browser requires of a picker.
        fn answer_open(&mut self, ui: &Ui, opener: &Response) {
            let Some(pickers) = &self.pickers else {
                return;
            };
            let menu = opener.id.with("open-menu");
            // A phone opens files only (viewer.md 「휴대폰의 제약」), whatever the browser picks.
            let folders = pickers
                .folder
                .as_ref()
                .filter(|_| self.viewer.offers_folders());
            match (self.viewer.take_open(), folders) {
                (None, _) => {}
                (Some(_), None) => pickers.file.click(),
                (Some(OpenRequest::Any), Some(_)) => Popup::open_id(ui.ctx(), menu),
                (Some(OpenRequest::Again(OpenAgain::Folder)), Some(folder)) => folder.click(),
                (Some(OpenRequest::Again(OpenAgain::File)), Some(_)) => pickers.file.click(),
            }
            let Some(folder_picker) = folders else {
                return;
            };
            let look = self.viewer.look();
            let l10n = self.viewer.localizer();
            Popup::from_response(opener)
                .id(menu)
                .open_memory(None)
                .close_behavior(PopupCloseBehavior::CloseOnClick)
                .frame(menu_frame(MenuKind::Light, colors(ui)))
                .show(|ui| {
                    let folder =
                        MenuItem::new(look, MenuKind::Light, l10n.text(VIEWER_WEB_OPEN_FOLDER))
                            .icon(Icon::Folder);
                    if ui.add(folder).clicked() {
                        folder_picker.click();
                    }
                    let file =
                        MenuItem::new(look, MenuKind::Light, l10n.text(VIEWER_WEB_OPEN_FILE))
                            .icon(Icon::DocumentText);
                    if ui.add(file).clicked() {
                        pickers.file.click();
                    }
                });
        }

        /// Marks the moments a timing harness reads, once per deck: its first slide drawn, and
        /// every face its builds asked for arrived and drawn.
        fn mark(&mut self) {
            if !self.fonts_marked {
                self.fonts_marked = true;
                for host in self.fonts.hosts() {
                    performance_mark(&format!("slideglance-fonts-from:{host}"));
                }
                for base in self.fonts.bases() {
                    performance_mark(&format!("slideglance-fonts-at:{base}"));
                }
            }
            let Some(session) = self.viewer.session() else {
                return;
            };
            if session.built().is_none() || self.marked == Marked::Settled {
                return;
            }
            if self.marked == Marked::Nothing {
                self.marked = Marked::Drawn;
                performance_mark("slideglance-deck-drawn");
            }
            // Nothing in flight, the last arrival built, and every file of the app's own still
            // pending fetched and failed; a group the user has to confirm is not waited for.
            let settled = self.fonts.settled();
            if settled {
                self.marked = Marked::Settled;
                performance_mark("slideglance-faces-settled");
            }
        }
    }

    fn performance_mark(name: &str) {
        if let Some(performance) = web_sys::window().and_then(|w| w.performance())
            && let Err(e) = performance.mark(name)
        {
            web_sys::console::error_1(&e);
        }
    }

    /// Puts a canvas filling the page into its body and runs the viewer in it.
    pub fn start() {
        // The `log` lines of the shared code go to the browser's console.
        if let Err(e) = eframe::WebLogger::init(log::LevelFilter::Warn) {
            web_sys::console::error_1(&format!("slideglance-viewer-web: no log: {e}").into());
        }
        let fonts = Fonts::start("fonts/", Vec::new());
        let inbox = Rc::new(RefCell::new(Inbox::default()));
        let pickers = pickers(&inbox);
        if listen_for_drops(&inbox).is_none() {
            web_sys::console::error_1(&"slideglance-viewer-web: drops are not taken".into());
        }
        let Some(canvas) = page_canvas() else {
            startup_failed(&"slideglance-viewer-web: no page body to draw in".into());
            return;
        };
        let drawn_in = canvas.clone();
        let mut listeners = Vec::new();
        let clicks = Rc::clone(&inbox);
        match count_clicks(&canvas, move |count| {
            clicks.borrow_mut().click_counts.push(count);
        }) {
            Some(listener) => listeners.push(listener),
            None => {
                web_sys::console::error_1(&"slideglance-viewer-web: clicks are not counted".into());
            }
        }
        let pen = Rc::clone(&inbox);
        listeners.extend(track_pen(&canvas, move |pressure| {
            pen.borrow_mut().pen = pressure;
        }));
        let field = Rc::clone(&inbox);
        match give_keyboard_on_tap(&canvas, move || field.borrow().text_field) {
            Some(listener) => listeners.push(listener),
            None => {
                web_sys::console::error_1(&"slideglance-viewer-web: taps give no keyboard".into());
            }
        }
        if follow_full_screen(&inbox).is_none() {
            web_sys::console::error_1(
                &"slideglance-viewer-web: full screen is not followed".into(),
            );
        }
        let claimed = Rc::clone(&inbox);
        let keys = web_sys::window().and_then(|window| {
            claim_keys(window.as_ref(), move |key, modifiers| {
                claimed
                    .borrow()
                    .claimed
                    .iter()
                    .any(|c| c.matches(key, modifiers))
            })
        });
        match keys {
            Some(listener) => listeners.push(listener),
            None => {
                web_sys::console::error_1(&"slideglance-viewer-web: keys are not claimed".into());
            }
        }
        if ask_for_frames_on_resize(&inbox).is_none() {
            web_sys::console::error_1(&"slideglance-viewer-web: resizes are not followed".into());
        }
        spawn_local(async move {
            let creator: AppCreator<'static> = Box::new(move |creation| {
                let mut viewer = Viewer::default();
                if let Some(store) = fonts.store() {
                    viewer.set_font_store(store);
                }
                // The page's frames and its drawing share one thread: a still frame of the show
                // draws ahead only slides already laid out, and no raster past a size it makes
                // within a frame.
                viewer.set_ahead(AheadLimits {
                    layers: 1,
                    lay_out: false,
                    pixels: Some(AHEAD_PIXELS),
                });
                viewer.set_system_languages(browser_languages());
                viewer.set_media_host(Arc::new(WebMedia::page()));
                viewer.set_about(ABOUT);
                if runs_slowly_here() {
                    viewer.slow_origin();
                }
                if let Some(data) = AppData::system() {
                    viewer.set_app_data(data);
                }
                viewer.look().apply(&creation.egui_ctx);
                inbox.borrow_mut().repaint = Some(creation.egui_ctx.clone());
                fonts.set_repaint(&creation.egui_ctx);
                // The page answers 「열기」 with the browser's pickers, when it has them.
                if let Some(pickers) = &pickers {
                    viewer.answer_open();
                    viewer.offer_folders(pickers.folder.is_some());
                }
                Ok(Box::new(Page {
                    viewer,
                    inbox,
                    pickers,
                    download: None,
                    fonts,
                    _listeners: listeners,
                    marked: Marked::Nothing,
                    fonts_marked: false,
                    started: false,
                    told_making: false,
                    full_screen: false,
                    canvas: drawn_in,
                }))
            });
            let runner = WebRunner::new();
            if let Err(e) = runner.start(canvas, WebOptions::default(), creator).await {
                startup_failed(&e);
            }
        });
    }

    /// Tells that the viewer could not start, `reason` to the console and to the page's
    /// startup message (index.html's `startupFailed`), so the page is not left blank.
    fn startup_failed(reason: &JsValue) {
        web_sys::console::error_1(reason);
        let text = match reason.dyn_ref::<js_sys::Error>() {
            Some(error) => String::from(error.message()),
            None => reason.as_string().unwrap_or_else(|| format!("{reason:?}")),
        };
        call_page("startupFailed", Some(&JsValue::from_str(&text)));
    }

    /// Calls the page's function `name` (index.html), with `argument` when there is one; a
    /// page without it is left as it is.
    fn call_page(name: &str, argument: Option<&JsValue>) {
        let function = web_sys::window()
            .and_then(|w| Reflect::get(&w, &JsValue::from_str(name)).ok())
            .and_then(|f| f.dyn_into::<js_sys::Function>().ok());
        let Some(function) = function else {
            return;
        };
        let called = match argument {
            Some(argument) => function.call1(&JsValue::NULL, argument),
            None => function.call0(&JsValue::NULL),
        };
        if let Err(e) = called {
            web_sys::console::error_1(&e);
        }
    }

    /// Asks the browser to show the page in full screen. Where it has no full screen for an
    /// element (iPhone Safari) or refuses it, the page stays as it is and the show fills it.
    fn request_full_screen() {
        let Some(page) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.document_element())
        else {
            return;
        };
        let request = Reflect::get(&page, &JsValue::from_str("requestFullscreen"))
            .ok()
            .and_then(|f| f.dyn_into::<js_sys::Function>().ok());
        let Some(request) = request else {
            return;
        };
        match request.call0(&page) {
            Ok(asked) => {
                if let Ok(asked) = asked.dyn_into::<js_sys::Promise>() {
                    spawn_local(async move {
                        if let Err(e) = JsFuture::from(asked).await {
                            web_sys::console::warn_1(&e);
                        }
                    });
                }
            }
            Err(e) => web_sys::console::warn_1(&e),
        }
    }

    /// Leaves the browser's full screen, if the page is in it.
    fn exit_full_screen() {
        let Some(document) = web_sys::window().and_then(|w| w.document()) else {
            return;
        };
        if document.fullscreen_element().is_some() {
            document.exit_fullscreen();
        }
    }

    /// Notes when the page leaves the browser's full screen, and asks for the frame that
    /// ends the show it was in.
    fn follow_full_screen(inbox: &Rc<RefCell<Inbox>>) -> Option<()> {
        let document = web_sys::window()?.document()?;
        let watched = document.clone();
        let inbox = Rc::clone(inbox);
        let changed = Closure::<dyn FnMut()>::new(move || {
            if watched.fullscreen_element().is_none() {
                let mut inbox = inbox.borrow_mut();
                inbox.left_full_screen = true;
                if let Some(ctx) = &inbox.repaint {
                    ctx.request_repaint();
                }
            }
        });
        document
            .add_event_listener_with_callback("fullscreenchange", changed.as_ref().unchecked_ref())
            .ok()?;
        // The listener lives as long as the page.
        changed.forget();
        Some(())
    }

    /// Asks for a frame when the window's size or what the browser shows of the page changes
    /// (a resize, a rotation, the browser's zoom, its toolbars showing or hiding), whose
    /// [`fit_canvas`] then sizes the canvas's backing store.
    fn ask_for_frames_on_resize(inbox: &Rc<RefCell<Inbox>>) -> Option<()> {
        let window = web_sys::window()?;
        let inbox = Rc::clone(inbox);
        let resized = Closure::<dyn FnMut()>::new(move || {
            if let Some(ctx) = &inbox.borrow().repaint {
                ctx.request_repaint();
            }
        });
        window
            .add_event_listener_with_callback("resize", resized.as_ref().unchecked_ref())
            .ok()?;
        // What the browser shows of the page changes on its own as well, when its toolbars
        // show or hide (iOS, Android).
        if let Some(visible) = window.visual_viewport() {
            visible
                .add_event_listener_with_callback("resize", resized.as_ref().unchecked_ref())
                .ok()?;
        }
        // The listener lives as long as the page.
        resized.forget();
        Some(())
    }

    /// A canvas appended to the page's body, filling it.
    fn page_canvas() -> Option<web_sys::HtmlCanvasElement> {
        let document = web_sys::window()?.document()?;
        let body = document.body()?;
        let canvas = document
            .create_element("canvas")
            .ok()?
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .ok()?;
        // Fixed to the page's edges, it fills what the browser shows of the page, its toolbars
        // left out: iOS draws them over the bottom of a `100vh` box.
        canvas
            .set_attribute(
                "style",
                "display:block;position:fixed;left:0;top:0;width:100%;height:100%",
            )
            .ok()?;
        body.append_child(&canvas).ok()?;
        Some(canvas)
    }

    /// The page's two pickers, each a hidden file input in the body named by its
    /// `data-open` (`folder`, `file`), whose choice is read into `inbox`.
    fn pickers(inbox: &Rc<RefCell<Inbox>>) -> Option<Pickers> {
        let folder = match picks_folders() {
            true => Some(picker("folder", inbox, |input| {
                input.set_multiple(true);
                input.set_webkitdirectory(true);
            })?),
            false => None,
        };
        let file = picker("file", inbox, |input| {
            input.set_accept(PPTX_TYPES);
        })?;
        Some(Pickers { folder, file })
    }

    /// Whether the browser picks folders: a file input knows `webkitdirectory`, and the system
    /// is not iOS or iPadOS, whose Safari knows the attribute and still picks files only.
    /// iPadOS's Safari calls itself a Mac; its touch points tell it apart.
    fn picks_folders() -> bool {
        let Some(window) = web_sys::window() else {
            return false;
        };
        let knows = window
            .document()
            .and_then(|d| d.create_element("input").ok())
            .is_some_and(|input| {
                js_sys::Reflect::has(&input, &JsValue::from_str("webkitdirectory")).unwrap_or(false)
            });
        let navigator = window.navigator();
        let agent = navigator.user_agent().unwrap_or_default();
        let platform = navigator.platform().unwrap_or_default();
        let ios = ["iPad", "iPhone", "iPod"].iter().any(|d| agent.contains(d))
            || (platform == "MacIntel" && navigator.max_touch_points() > 1);
        knows && !ios
    }

    /// Whether the browser runs the page's WebAssembly without its compiler: WebKit (Safari, and
    /// every browser on iOS and iPadOS) does so for a page that is not a secure context, which
    /// a page served over plain HTTP from anywhere but this computer is. Opening a presentation
    /// then takes many times longer (viewer.md 「웹」 느리게 실행하는 주소).
    fn runs_slowly_here() -> bool {
        let Some(window) = web_sys::window() else {
            return false;
        };
        let agent = window.navigator().user_agent().unwrap_or_default();
        let blink_or_gecko = ["Chrome/", "Chromium/", "Edg/", "Firefox/"]
            .iter()
            .any(|engine| agent.contains(engine));
        let webkit = agent.contains("AppleWebKit/") && !blink_or_gecko;
        let ios = ["iPad", "iPhone", "iPod"].iter().any(|d| agent.contains(d));
        (webkit || ios) && !window.is_secure_context()
    }

    /// The file types the file picker offers: the presentation packages the viewer opens
    /// (`PPTX_EXTENSIONS`), each by its extension and its media type, since iOS greys out a
    /// file that matches neither.
    const PPTX_TYPES: &str = ".pptx,.pptm,.ppsx,.ppsm,.potx,.potm,.ppt,.pps,.pot,\
        application/vnd.ms-powerpoint,\
        application/vnd.openxmlformats-officedocument.presentationml.presentation,\
        application/vnd.ms-powerpoint.presentation.macroEnabled.12,\
        application/vnd.openxmlformats-officedocument.presentationml.slideshow,\
        application/vnd.ms-powerpoint.slideshow.macroEnabled.12,\
        application/vnd.openxmlformats-officedocument.presentationml.template,\
        application/vnd.ms-powerpoint.template.macroEnabled.12";

    /// A hidden file input named `kind`, set up by `shape`, appended to the page's body; what is
    /// chosen in it is read into `inbox`: every file of a folder below the folder picked, or the
    /// one file picked. The input is emptied after each choice, so the same choice made again
    /// is read again.
    fn picker(
        kind: &'static str,
        inbox: &Rc<RefCell<Inbox>>,
        shape: impl FnOnce(&web_sys::HtmlInputElement),
    ) -> Option<web_sys::HtmlInputElement> {
        let document = web_sys::window()?.document()?;
        let input = document
            .create_element("input")
            .ok()?
            .dyn_into::<web_sys::HtmlInputElement>()
            .ok()?;
        input.set_type("file");
        input.set_hidden(true);
        input.set_attribute("data-open", kind).ok()?;
        shape(&input);
        document.body()?.append_child(&input).ok()?;
        let reading = input.clone();
        let inbox = Rc::clone(inbox);
        let changed = Closure::<dyn FnMut()>::new(move || {
            let Some(list) = reading.files() else {
                return;
            };
            let files: Vec<web_sys::File> =
                (0..list.length()).filter_map(|i| list.get(i)).collect();
            reading.set_value("");
            match kind {
                "folder" => spawn_local(read_folder(files, Rc::clone(&inbox))),
                _ => {
                    if let Some(file) = files.into_iter().next() {
                        spawn_local(read_file(file, Rc::clone(&inbox)));
                    }
                }
            }
        });
        input.set_onchange(Some(changed.as_ref().unchecked_ref()));
        // The input lives as long as the page, and so does its handler.
        changed.forget();
        Some(input)
    }

    /// Takes a folder or a file dropped on the page, the first of several, before the canvas
    /// does: the browser hands a dropped folder's contents only to its entry, read while the
    /// drop is handled (`webkitGetAsEntry`), which the canvas does not ask for.
    fn listen_for_drops(inbox: &Rc<RefCell<Inbox>>) -> Option<()> {
        let window = web_sys::window()?;
        let capture = web_sys::AddEventListenerOptions::new();
        capture.set_capture(true);
        // The page takes drops wherever they land, so the browser never opens a file itself.
        let over = Closure::<dyn FnMut(web_sys::DragEvent)>::new(|event: web_sys::DragEvent| {
            event.prevent_default();
        });
        let inbox = Rc::clone(inbox);
        let dropped =
            Closure::<dyn FnMut(web_sys::DragEvent)>::new(move |event: web_sys::DragEvent| {
                event.prevent_default();
                let Some(items) = event.data_transfer().map(|t| t.items()) else {
                    return;
                };
                let Some(item) = (0..items.length())
                    .filter_map(|i| items.get(i))
                    .find(|item| item.kind() == "file")
                else {
                    return;
                };
                // An item without an entry (a browser that gives none) is read as a file.
                match item.webkit_get_as_entry() {
                    Ok(Some(entry)) => spawn_local(read_entry(entry, Rc::clone(&inbox))),
                    _ => {
                        if let Ok(Some(file)) = item.get_as_file() {
                            spawn_local(read_file(file, Rc::clone(&inbox)));
                        }
                    }
                }
            });
        for (name, listener) in [("dragover", &over), ("drop", &dropped)] {
            window
                .add_event_listener_with_callback_and_add_event_listener_options(
                    name,
                    listener.as_ref().unchecked_ref(),
                    &capture,
                )
                .ok()?;
        }
        // The listeners live as long as the page.
        over.forget();
        dropped.forget();
        Some(())
    }

    /// The layout viewport's size in CSS pixels (`innerWidth` x `innerHeight`), the points the
    /// viewer reads its orientation and phone class from.
    fn layout_viewport() -> Option<Vec2> {
        let window = web_sys::window()?;
        let width = window.inner_width().ok()?.as_f64()?;
        let height = window.inner_height().ok()?.as_f64()?;
        Some(vec2(width as f32, height as f32))
    }

    /// Calls `screen.orientation[method](argument)`, where the browser has it: Android's Chrome
    /// locks the orientation of a page in full screen; iOS has no lock and is left as it is.
    fn orientation(method: &str, argument: Option<&str>) {
        let Some(screen) = web_sys::window().and_then(|w| w.screen().ok()) else {
            return;
        };
        let Some(orientation) = Reflect::get(&screen, &JsValue::from_str("orientation")).ok()
        else {
            return;
        };
        let call = Reflect::get(&orientation, &JsValue::from_str(method))
            .ok()
            .and_then(|f| f.dyn_into::<Function>().ok());
        let Some(call) = call else {
            return;
        };
        let asked = match argument {
            Some(a) => call.call1(&orientation, &JsValue::from_str(a)),
            None => call.call0(&orientation),
        };
        // A lock the browser refuses (not in full screen yet, or no lock) leaves the page as it
        // is; its rejected promise is handled so the console shows no unhandled rejection.
        if let Ok(promise) = asked.and_then(|p| p.dyn_into::<Promise>()) {
            spawn_local(async move {
                if let Err(e) = JsFuture::from(promise).await {
                    web_sys::console::info_1(&e);
                }
            });
        }
    }

    /// The safe-area insets in CSS pixels, the points the viewer lays out in: the computed
    /// padding of the page's `#safe-area`, which index.html sets from `env(safe-area-inset-*)`
    /// (the browser resolves `env()` for CSS only); `None` when the page cannot tell.
    fn safe_area() -> Option<SafeAreaInsets> {
        let window = web_sys::window()?;
        let probe = window.document()?.get_element_by_id("safe-area")?;
        let style = window.get_computed_style(&probe).ok()??;
        let side = |name: &str| -> Option<f32> {
            let value = style.get_property_value(name).ok()?;
            let px = value.trim().strip_suffix("px")?.parse::<f32>().ok()?;
            Some(if px.is_finite() { px.max(0.0) } else { 0.0 })
        };
        Some(SafeAreaInsets(MarginF32 {
            left: side("padding-left")?,
            right: side("padding-right")?,
            top: side("padding-top")?,
            bottom: side("padding-bottom")?,
        }))
    }

    /// Reads the files of a folder picked, by their paths below it, into the presentation
    /// chosen.
    async fn read_folder(files: Vec<web_sys::File>, inbox: Rc<RefCell<Inbox>>) {
        let mut name = String::new();
        let mut below = Vec::new();
        for file in files {
            let path = Reflect::get(&file, &JsValue::from_str("webkitRelativePath"))
                .ok()
                .and_then(|v| v.as_string())
                .unwrap_or_else(|| file.name());
            // The first part is the folder picked.
            let (picked, rest) = path.split_once('/').unwrap_or(("", path.as_str()));
            if name.is_empty() {
                name = picked.to_string();
            }
            below.push((rest.to_string(), file));
        }
        match read_all(&name, RecentKind::Folder, below, &inbox).await {
            Ok(files) => chose(&inbox, Chosen::Folder { name, files }),
            Err(e) => unreadable(&inbox, &format!("{name}: {e:?}")),
        }
    }

    /// Reads the file picked into the presentation chosen.
    async fn read_file(file: web_sys::File, inbox: Rc<RefCell<Inbox>>) {
        let name = file.name();
        match read_one(&name, file, &inbox).await {
            Ok(bytes) => chose(&inbox, Chosen::File { name, bytes }),
            Err(e) => unreadable(&inbox, &format!("{name}: {e:?}")),
        }
    }

    /// Reads the folder or file dropped, `entry`, into the presentation chosen: every file
    /// below a folder by its path below it.
    async fn read_entry(entry: web_sys::FileSystemEntry, inbox: Rc<RefCell<Inbox>>) {
        let name = entry.name();
        let chosen = match entry.is_directory() {
            true => match list_tree(entry.unchecked_into()).await {
                Ok(files) => read_all(&name, RecentKind::Folder, files, &inbox)
                    .await
                    .map(|files| Chosen::Folder {
                        name: name.clone(),
                        files,
                    }),
                Err(e) => Err(e),
            },
            false => match entry_file(entry.unchecked_ref()).await {
                Ok(file) => read_one(&name, file, &inbox)
                    .await
                    .map(|bytes| Chosen::File {
                        name: name.clone(),
                        bytes,
                    }),
                Err(e) => Err(e),
            },
        };
        match chosen {
            Ok(chosen) => chose(&inbox, chosen),
            Err(e) => unreadable(&inbox, &format!("{name}: {e:?}")),
        }
    }

    /// The bytes of the PPTX file `name` chosen, read with its progress told.
    async fn read_one(
        name: &str,
        file: web_sys::File,
        inbox: &Rc<RefCell<Inbox>>,
    ) -> Result<Vec<u8>, JsValue> {
        let mut files =
            read_all(name, RecentKind::Pptx, vec![(String::new(), file)], inbox).await?;
        Ok(files
            .pop_first()
            .map(|(_, bytes)| bytes)
            .unwrap_or_default())
    }

    /// The bytes of `files`, by the paths they are given with, read piece by piece; how many of
    /// all their bytes have been read is told to the page as each piece arrives, under the
    /// presentation's `name` and `kind`.
    async fn read_all(
        name: &str,
        kind: RecentKind,
        files: Vec<(String, web_sys::File)>,
        inbox: &Rc<RefCell<Inbox>>,
    ) -> Result<Files, JsValue> {
        let total = files.iter().map(|(_, f)| f.size() as u64).sum::<u64>();
        let mut read = 0u64;
        let tell = |read: u64| {
            let mut inbox = inbox.borrow_mut();
            inbox.reading = Some((name.to_string(), kind, read, total));
            if let Some(ctx) = &inbox.repaint {
                ctx.request_repaint();
            }
        };
        tell(0);
        let mut out = Files::new();
        for (path, file) in files {
            let reader: web_sys::ReadableStreamDefaultReader =
                file.stream().get_reader().unchecked_into();
            let mut bytes = Vec::with_capacity(file.size() as usize);
            loop {
                let piece = JsFuture::from(reader.read()).await?;
                let done = Reflect::get(&piece, &JsValue::from_str("done"))?;
                if done.as_bool() == Some(true) {
                    break;
                }
                let value: js_sys::Uint8Array =
                    Reflect::get(&piece, &JsValue::from_str("value"))?.dyn_into()?;
                let at = bytes.len();
                bytes.resize(at + value.length() as usize, 0);
                value.copy_to(&mut bytes[at..]);
                read += u64::from(value.length());
                tell(read);
            }
            out.insert(path, bytes);
        }
        Ok(out)
    }

    /// Every file below the folder `root`, by its path below it.
    async fn list_tree(
        root: web_sys::FileSystemDirectoryEntry,
    ) -> Result<Vec<(String, web_sys::File)>, JsValue> {
        // An entry's full path starts with the root's own: `/<root>/`.
        let prefix = format!("{}/", root.full_path());
        let mut files = Vec::new();
        let mut folders = vec![root];
        while let Some(folder) = folders.pop() {
            let reader = folder.create_reader();
            // A reader hands its entries in batches until one comes back empty.
            loop {
                let batch = read_entries(&reader).await?;
                if batch.length() == 0 {
                    break;
                }
                for entry in batch.iter() {
                    let entry: web_sys::FileSystemEntry = entry.unchecked_into();
                    if entry.is_directory() {
                        folders.push(entry.unchecked_into());
                        continue;
                    }
                    let full = entry.full_path();
                    let path = full.strip_prefix(&prefix).unwrap_or(&full).to_string();
                    files.push((path, entry_file(entry.unchecked_ref()).await?));
                }
            }
        }
        Ok(files)
    }

    /// The next batch of `reader`'s entries; an empty one once it has handed them all.
    async fn read_entries(
        reader: &web_sys::FileSystemDirectoryReader,
    ) -> Result<js_sys::Array, JsValue> {
        let mut called = Ok(());
        let promise = js_sys::Promise::new(&mut |resolve, reject| {
            called = reader.read_entries_with_callback_and_callback(&resolve, &reject);
        });
        called?;
        Ok(JsFuture::from(promise).await?.unchecked_into())
    }

    /// The file of the file entry `entry`.
    async fn entry_file(entry: &web_sys::FileSystemFileEntry) -> Result<web_sys::File, JsValue> {
        let promise = js_sys::Promise::new(&mut |resolve, reject| {
            entry.file_with_callback_and_callback(&resolve, &reject);
        });
        JsFuture::from(promise).await?.dyn_into()
    }

    /// Hands the presentation chosen and read to the app, and asks for the frame that opens it.
    fn chose(inbox: &Rc<RefCell<Inbox>>, chosen: Chosen) {
        let mut inbox = inbox.borrow_mut();
        inbox.chosen = Some(chosen);
        if let Some(ctx) = &inbox.repaint {
            ctx.request_repaint();
        }
    }

    /// Tells that a presentation chosen could not be read; the cause goes to the console.
    fn unreadable(inbox: &Rc<RefCell<Inbox>>, cause: &str) {
        web_sys::console::error_1(&cause.into());
        let mut inbox = inbox.borrow_mut();
        inbox.failure = Some(Message::from(VIEWER_OPEN_FAILED));
        if let Some(ctx) = &inbox.repaint {
            ctx.request_repaint();
        }
    }

    /// Hands `bytes` to the browser as a PDF download named `name`, releasing the URL of the
    /// download before it held in `last`.
    fn download(
        name: &str,
        bytes: &[u8],
        mime: &str,
        last: &mut Option<String>,
    ) -> Result<(), JsValue> {
        if let Some(url) = last.take() {
            web_sys::Url::revoke_object_url(&url)?;
        }
        let document = web_sys::window()
            .and_then(|w| w.document())
            .ok_or_else(|| JsValue::from_str("no document"))?;
        let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(bytes));
        let options = web_sys::BlobPropertyBag::new();
        options.set_type(mime);
        let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &options)?;
        let url = web_sys::Url::create_object_url_with_blob(&blob)?;
        let link = document
            .create_element("a")?
            .dyn_into::<web_sys::HtmlAnchorElement>()?;
        link.set_href(&url);
        link.set_download(name);
        link.click();
        *last = Some(url);
        Ok(())
    }
}
