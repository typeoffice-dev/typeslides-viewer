//! The TypeSlides viewer in the browser: a canvas filling the page, with the viewer in it.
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
//! download named after the presentation, as the desktop names its file, and 「Print」 prints the
//! pages it made from a frame the page does not show.
//!
//! The page marks two moments on the browser's performance timeline for a timing harness:
//! `typeslides-deck-drawn` when a deck's first slide is first drawn, and
//! `typeslides-faces-settled` when every face its builds asked for has arrived and been drawn.
//! It also marks, once, each domain it fetches fonts from as `typeslides-fonts-from:<domain>` and its base address as `typeslides-fonts-at:<address>`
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
    eprintln!("typeslides-viewer-web runs in a browser: build it for wasm32-unknown-unknown.");
    std::process::exit(2);
}

#[cfg(target_arch = "wasm32")]
mod web {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::Duration;

    use eframe::egui::{
        Context, Popup, PopupCloseBehavior, RawInput, Rect, Response, Sense, Ui, pos2, vec2,
    };
    use eframe::{App, AppCreator, Frame, WebOptions, WebRunner};
    use typecore_app::AppCore;
    use typecore_app::dispatch::DispatchCore;
    use typecore_app::dispatch::OpenRequest;
    use typecore_app::fonts_ui::place_message;
    use typecore_app::refusal::OpenAgain;
    use typecore_app::refusal::RefusalCore;
    use typecore_app::settings::SettingsCore;
    use typecore_app::web_page::fonts::Fonts;
    use typecore_app::web_page::input::{
        Listener, browser_languages, claim_keys, coarse_pointer, count_clicks, fine_pointer,
        fit_canvas, give_keyboard_on_tap, on_press, reduced_motion, track_pen,
    };
    use typecore_app::wheel::WheelEnds;
    use typecore_apphost::app_data::AppData;
    use typecore_commands::CoreCommand;
    use typecore_l10n::{Args, Message};
    use typecore_look::Icon;
    use typecore_look::palette::colors;
    use typecore_look::widgets::{
        Button, Edge, Label, MenuItem, MenuKind, MessageKind, Surface, Tone, ToolbarButton,
        WindowLayout, menu_frame,
    };
    use typecore_web::page::{
        Chosen, Documents, Inbox, Pickers, ask_for_frames_on_resize, call_page, download,
        exit_full_screen, follow_full_screen, layout_viewport, listen_for_drops, orientation,
        page_canvas, performance_mark, pickers, request_full_screen, runs_slowly_here, safe_area,
        startup_failed,
    };
    use typecore_web::print::{Printout, print};
    use typeslides_session::{FOLDER, PPTX};
    use typeslides_viewer::AheadLimits;
    use typeslides_viewer::VIEWER;
    use typeslides_viewer::View;
    use typeslides_viewer::Viewer;
    use typeslides_viewer::WEB_FONT_CACHE;
    use typeslides_viewer::commands::{Command, ViewerCommand};
    use typeslides_viewer::keys::{
        VIEWER_FETCHING_FACES, VIEWER_FETCHING_FONTS, VIEWER_OPEN_FAILED,
        VIEWER_PDF_DOWNLOAD_FAILED, VIEWER_PDF_DOWNLOADED, VIEWER_WEB_OPEN, VIEWER_WEB_OPEN_FILE,
        VIEWER_WEB_OPEN_FOLDER,
    };
    use typeslides_viewer::pptx_download_notice;
    use typeslides_viewer::web_media::WebMedia;
    use wasm_bindgen_futures::spawn_local;

    mod about {
        include!(concat!(env!("OUT_DIR"), "/about.rs"));
    }
    use about::ABOUT;

    /// The name the PDF export is downloaded under when the presentation came from no file or
    /// folder.
    /// The presentations the page opens.
    const DOCUMENTS: Documents = Documents {
        accept: PPTX_TYPES,
        file_kind: PPTX,
        folder_kind: FOLDER,
        open_failed: VIEWER_OPEN_FAILED,
    };

    const PDF_NAME: &str = "deck.pdf";
    const PDF_MIME: &str = "application/pdf";
    const PPTX_MIME: &str =
        "application/vnd.openxmlformats-officedocument.presentationml.presentation";

    /// The most pixels a still frame of the show rasterises ahead on the page: a raster this
    /// size takes well under a display frame here.
    const AHEAD_PIXELS: usize = 65_536;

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
        /// The document given to the browser to print, held until the next one.
        printout: Option<Printout>,
        /// The app font set and its fetches.
        fonts: Fonts,
        /// The page's listeners, taken off it when the app ends.
        _listeners: Vec<Listener>,
        marked: Marked,
        /// Whether the domains the fonts are fetched from were marked.
        fonts_marked: bool,
        /// Whether the page was told the viewer drew its first frame.
        started: bool,
        /// Whether the page asked for full screen for the show running or waiting.
        full_screen: bool,
        /// The elements the show's media play in.
        media: Arc<WebMedia>,
        /// Whether the frame that says the presentation read is being made was drawn, so the
        /// next one makes it: making it holds the page until it is made.
        told_making: bool,
        /// The canvas the viewer draws in, whose backing store the page keeps at its size on
        /// the screen in device pixels ([`fit_canvas`]).
        canvas: web_sys::HtmlCanvasElement,
        /// The ends of scroll gestures held a frame, so that a slow frame does not discard the moves.
        wheel: WheelEnds,
    }

    /// The page's own bar over the viewer, drawn after the frame's keys: its open button gives
    /// 「열기」 through the command table, as ⌘O and the viewer's own 「열기」 do, and the page
    /// answers the request with the pickers' menu under what this returns.
    ///
    /// The show takes the whole page: the bar is left out while it runs, from its first frame. A
    /// touch screen draws no bar over a presentation or one being opened: 「열기」 is the
    /// toolbar's (viewer.md 「너비 등급과 터치 배치」 웹 페이지), and the menu of the pickers opens
    /// under it.
    fn page_bar(viewer: &mut Viewer, fonts: &Fonts, ui: &mut Ui) -> Option<Response> {
        let touch = viewer.form().touch();
        if touch && (viewer.presentation().is_some() || viewer.is_reading()) {
            let below = pos2(8.0, viewer.form().metrics().toolbar_height);
            let at = Rect::from_min_size(below, vec2(1.0, 1.0));
            return Some(ui.interact(at, ui.scope_id().with("toolbar open"), Sense::hover()));
        }
        if viewer.view() == View::Show {
            return None;
        }
        let mut opener = None;
        WindowLayout::new(ui, "web").bar(Edge::Top, Surface::Chrome, |ui| {
            let l10n = viewer.localizer();
            let enabled = viewer.enabled(Command::Core(CoreCommand::Open));
            let label = l10n.text(VIEWER_WEB_OPEN);
            // A touch screen with nothing open has the page bar alone, its 「열기」 the primary
            // button (mockup 「뷰어 태블릿 · 시작 쪽」).
            opener = Some(match touch {
                true => ui.add(Button::primary(viewer.look(), label).enabled(enabled)),
                false => ui.add(
                    ToolbarButton::new(viewer.look(), Icon::FolderOpen, label).enabled(enabled),
                ),
            });
            let place = Args::new().message("place", place_message(&fonts.place()));
            if fonts.fetching() {
                let fetching = l10n.text_with(VIEWER_FETCHING_FONTS, &place);
                ui.add(Label::new(fetching).tone(Tone::Secondary));
            } else if fonts.in_flight() > 0 {
                let args = place.number("count", fonts.in_flight() as f64);
                let fetching = l10n.text_with(VIEWER_FETCHING_FACES, &args);
                ui.add(Label::new(fetching).tone(Tone::Secondary));
            }
        });
        if opener.as_ref().is_some_and(Response::clicked) {
            viewer.run(ui.ctx(), Command::Core(CoreCommand::Open));
        }
        opener
    }

    impl App for Page {
        /// Hands egui the page's safe-area insets each frame, which its content rect leaves out
        /// and the viewer's bars keep their content out of (viewer.md 「너비 등급과 터치 배치」
        /// 웹 페이지).
        fn raw_input_hook(&mut self, ctx: &Context, raw_input: &mut RawInput) {
            if let Some(insets) = safe_area() {
                raw_input.safe_area_insets = Some(insets);
            }
            self.wheel.apply(ctx, raw_input);
        }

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
                performance_mark("typeslides-reading");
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
                let download_state = &mut self.download;
                let (kind, notice) =
                    pptx_download_notice(&exported, &name, |written| {
                        match download(&name, &written.bytes, PPTX_MIME, download_state) {
                            Ok(()) => true,
                            Err(e) => {
                                web_sys::console::error_1(&e);
                                false
                            }
                        }
                    });
                self.viewer.tell_download(kind, notice);
            }
            let printed = self.inbox.borrow_mut().printed.take();
            if let Some(printed) = printed {
                self.viewer.answer_print(printed);
            }
            if let Some(document) = self.viewer.take_print_request() {
                print(&document, &self.inbox, &mut self.printout);
            }
            let mut opener = None;
            let fonts = &self.fonts;
            self.viewer
                .show_under(ui, |viewer, ui| opener = page_bar(viewer, fonts, ui));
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
        ///
        /// A show asked for before its slides are made takes the full screen and the elements its
        /// sound plays in at once, while it waits: the browser gives both within seconds of the
        /// press only. Leaving full screen meanwhile drops it.
        fn follow_show(&mut self) {
            let running = self.viewer.view() == View::Show;
            let showing = running || self.viewer.show_awaits_slides();
            let left = std::mem::take(&mut self.inbox.borrow_mut().left_full_screen);
            if showing && left && self.full_screen {
                self.full_screen = false;
                self.viewer.drop_waiting_show();
                if let Some(ctx) = self.inbox.borrow().repaint.clone() {
                    match running {
                        true => {
                            self.viewer
                                .run(&ctx, Command::Product(ViewerCommand::EndShow));
                        }
                        // The slide area says no longer that the show starts next.
                        false => ctx.request_repaint(),
                    }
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
                    self.media.prime();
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
                    performance_mark(&format!("typeslides-fonts-from:{host}"));
                }
                for base in self.fonts.bases() {
                    performance_mark(&format!("typeslides-fonts-at:{base}"));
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
                performance_mark("typeslides-deck-drawn");
            }
            // Nothing in flight, the last arrival built, and every file of the app's own still
            // pending fetched and failed; a group the user has to confirm is not waited for.
            let settled = self.fonts.settled();
            if settled {
                self.marked = Marked::Settled;
                performance_mark("typeslides-faces-settled");
            }
        }
    }

    /// Puts a canvas filling the page into its body and runs the viewer in it.
    pub fn start() {
        // The `log` lines of the shared code go to the browser's console.
        if let Err(e) = eframe::WebLogger::init(log::LevelFilter::Warn) {
            web_sys::console::error_1(&format!("typeslides-viewer-web: no log: {e}").into());
        }
        let fonts = Fonts::start("fonts/", Vec::new(), WEB_FONT_CACHE);
        let inbox = Rc::new(RefCell::new(Inbox::new(DOCUMENTS)));
        let pickers = pickers(&inbox);
        if listen_for_drops(&inbox).is_none() {
            web_sys::console::error_1(&"typeslides-viewer-web: drops are not taken".into());
        }
        let Some(canvas) = page_canvas() else {
            startup_failed(&"typeslides-viewer-web: no page body to draw in".into());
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
                web_sys::console::error_1(&"typeslides-viewer-web: clicks are not counted".into());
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
                web_sys::console::error_1(&"typeslides-viewer-web: taps give no keyboard".into());
            }
        }
        // A sound the browser refused to play starts with the next press.
        let media = Arc::new(WebMedia::page());
        let refused = Arc::clone(&media);
        listeners.extend(on_press(move || {
            refused.take_blocked();
            refused.resume();
        }));
        if follow_full_screen(&inbox).is_none() {
            web_sys::console::error_1(&"typeslides-viewer-web: full screen is not followed".into());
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
                web_sys::console::error_1(&"typeslides-viewer-web: keys are not claimed".into());
            }
        }
        if ask_for_frames_on_resize(&inbox).is_none() {
            web_sys::console::error_1(&"typeslides-viewer-web: resizes are not followed".into());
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
                viewer.set_media_host(media.clone());
                viewer.set_about(ABOUT);
                if runs_slowly_here() {
                    viewer.slow_origin();
                }
                if let Some(data) = AppData::system(VIEWER) {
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
                    printout: None,
                    fonts,
                    _listeners: listeners,
                    marked: Marked::Nothing,
                    fonts_marked: false,
                    started: false,
                    told_making: false,
                    wheel: WheelEnds::default(),
                    full_screen: false,
                    media,
                    canvas: drawn_in,
                }))
            });
            let runner = WebRunner::new();
            if let Err(e) = runner.start(canvas, WebOptions::default(), creator).await {
                startup_failed(&e);
            }
        });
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
}
