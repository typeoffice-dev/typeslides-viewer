//! The SlideGlance viewer in the browser: a canvas filling the page, with the viewer in it.
//!
//! 「Open deck folder」 picks a deck folder; its files are read into memory and shown through
//! `Session::view_files`. The app font set is fetched from `fonts/` beside the page as a
//! deck's text asks for its faces: only Liberation Sans, the face a family nothing maps draws
//! in, is fetched before the first deck opens. A face asked for and not arrived answers absent,
//! so the deck is measured and drawn with the faces that stand in for it, the file is fetched,
//! and when it arrives the deck is built and drawn again with it; once every face asked for has
//! arrived the slides are the ones the whole set draws. A file that cannot be fetched stays
//! absent and the status line names it. 「Export PDF」 hands the document to the browser as a
//! download named `deck.pdf`.
//!
//! The page marks two moments on the browser's performance timeline for a timing harness:
//! `slideglance-deck-drawn` when a deck's first slide is first drawn, and
//! `slideglance-faces-settled` when every face its builds asked for has arrived and been drawn.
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
    use std::collections::BTreeSet;
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::Duration;

    use eframe::egui::{Context, Ui};
    use eframe::{App, AppCreator, Frame, WebOptions, WebRunner};
    use slideglance_doc::{ENTRY, Files};
    use slideglance_font::{
        AppFonts, AppStyle, ArrivingSource, LAST_RESORT_FAMILIES, app_font_files,
    };
    use slideglance_l10n::{Args, Message};
    use slideglance_look::Icon;
    use slideglance_look::widgets::{Edge, Label, Surface, Tone, ToolbarButton, WindowLayout};
    use slideglance_session::Session;
    use slideglance_viewer::app_data::AppData;
    use slideglance_viewer::commands::Command;
    use slideglance_viewer::keys::{
        VIEWER_FETCHING_FACES, VIEWER_FETCHING_FONTS, VIEWER_FONTS_UNFETCHED, VIEWER_FONTS_UNREAD,
        VIEWER_OPEN_FAILED, VIEWER_OPEN_FOLDER, VIEWER_PDF_DOWNLOAD_FAILED, VIEWER_PDF_DOWNLOADED,
    };
    use slideglance_viewer::{Viewer, readable_fonts};
    use wasm_bindgen::JsCast as _;
    use wasm_bindgen::prelude::{Closure, JsValue};
    use wasm_bindgen_futures::{JsFuture, spawn_local};

    mod about {
        include!(concat!(env!("OUT_DIR"), "/about.rs"));
    }
    use about::ABOUT;

    /// The name the PDF export is downloaded under.
    const PDF_NAME: &str = "deck.pdf";

    /// What the page's callbacks hand the app between frames.
    #[derive(Default)]
    struct Inbox {
        /// The app font set, once its first face arrived.
        fonts: Option<Arc<AppFonts>>,
        /// Where the fetched files arrive; the set reads through a clone of it.
        source: ArrivingSource,
        /// The files fetched or being fetched.
        requested: BTreeSet<String>,
        /// Files that could not be fetched, not yet reported.
        unfetched: Vec<String>,
        /// The fetches not finished.
        in_flight: usize,
        /// The files of a deck folder picked and read.
        deck: Option<Files>,
        /// Why something could not be read.
        failure: Option<Message>,
        /// Whether the first face is still being fetched.
        fetching: bool,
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
        picker: Option<web_sys::HtmlInputElement>,
        /// The object URL of the last PDF handed to the browser, held until the next one so
        /// the browser can finish reading it: one document's bytes at most.
        download: Option<String>,
        /// The set's generation the deck was last built at.
        built_at: u64,
        /// The set's generation the UI fonts were last made at.
        ui_fonts_at: Option<u64>,
        marked: Marked,
    }

    impl App for Page {
        fn logic(&mut self, ctx: &Context, _frame: &mut Frame) {
            if let Some(reduce) = reduced_motion() {
                self.viewer.set_system_motion(reduce);
            }
            if let Some(touch) = coarse_pointer() {
                self.viewer.set_touch_input(touch);
            }
            let mut inbox = self.inbox.borrow_mut();
            if let Some(failure) = inbox.failure.take() {
                self.viewer.fail(failure);
            }
            if !inbox.fetching
                && let Some(files) = inbox.deck.take()
            {
                let fonts = inbox.fonts.clone();
                self.built_at = fonts.as_ref().map_or(0, |f| f.generation());
                self.viewer.open(Session::view_files(files, ENTRY, fonts));
                self.marked = Marked::Nothing;
            }
            if !inbox.unfetched.is_empty() {
                let files = std::mem::take(&mut inbox.unfetched).join(", ");
                self.viewer.notify(Message::new(
                    VIEWER_FONTS_UNFETCHED,
                    Args::new().text("files", files),
                ));
            }
            if let Some(fonts) = inbox.fonts.clone() {
                // The UI fonts take the faces that arrived, until the ones they use have all.
                // They also follow the UI language the settings can change.
                let generation = fonts.generation();
                let language = self.viewer.language();
                let made_for = self.viewer.look().fonts().map(|(l, _)| l);
                if self.ui_fonts_at != Some(generation) || made_for != Some(language) {
                    self.ui_fonts_at = Some(generation);
                    self.viewer.look_mut().set_fonts(ctx, &fonts, language);
                }
                // Coalesces the faces that arrived since the last build into one build.
                if generation != self.built_at && self.viewer.session().is_some() {
                    self.built_at = generation;
                    self.viewer.faces_arrived();
                }
                for file in fonts.pending() {
                    if inbox.requested.insert(file.clone()) {
                        inbox.in_flight += 1;
                        spawn_local(fetch_face(file, Rc::clone(&self.inbox), ctx.clone()));
                    }
                }
            }
            if inbox.fetching || inbox.deck.is_some() {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
            drop(inbox);
            self.viewer.logic(ctx);
        }

        fn ui(&mut self, ui: &mut Ui, _frame: &mut Frame) {
            if let Some(exported) = self.viewer.take_pdf() {
                let notice = match exported {
                    Ok(out) => match download(PDF_NAME, &out.pdf, &mut self.download) {
                        Ok(()) => {
                            Message::new(VIEWER_PDF_DOWNLOADED, Args::new().text("file", PDF_NAME))
                        }
                        Err(e) => {
                            web_sys::console::error_1(&e);
                            Message::from(VIEWER_PDF_DOWNLOAD_FAILED)
                        }
                    },
                    Err(e) => e.message(),
                };
                self.viewer.notify(notice);
            }
            // The page's folder button gives 「열기」 through the command table, as ⌘O and the
            // viewer's own 「열기」 do; the request is answered below with the browser's picker.
            let mut run_open = false;
            WindowLayout::new(ui, "web").bar(Edge::Top, Surface::Chrome, |ui| {
                let l10n = self.viewer.localizer();
                let open = ToolbarButton::new(
                    self.viewer.look(),
                    Icon::FolderOpen,
                    l10n.text(VIEWER_OPEN_FOLDER),
                )
                .enabled(self.viewer.enabled(Command::Open));
                if ui.add(open).clicked() {
                    run_open = true;
                }
                let inbox = self.inbox.borrow();
                if inbox.fetching {
                    ui.add(Label::new(l10n.text(VIEWER_FETCHING_FONTS)).tone(Tone::Secondary));
                } else if inbox.in_flight > 0 {
                    let args = Args::new().number("count", inbox.in_flight as f64);
                    let fetching = l10n.text_with(VIEWER_FETCHING_FACES, &args);
                    ui.add(Label::new(fetching).tone(Tone::Secondary));
                }
            });
            if run_open {
                self.viewer.run(ui.ctx(), Command::Open);
            }
            self.viewer.show(ui);
            if self.viewer.take_open_request()
                && let Some(picker) = &self.picker
            {
                picker.click();
            }
            self.mark();
        }
    }

    impl Page {
        /// Marks the moments a timing harness reads, once per deck: its first slide drawn, and
        /// every face its builds asked for arrived and drawn.
        fn mark(&mut self) {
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
            let inbox = self.inbox.borrow();
            // Nothing in flight, the last arrival built, and every file still pending fetched
            // and failed.
            let settled = inbox.in_flight == 0
                && inbox.fonts.as_ref().is_some_and(|fonts| {
                    fonts.generation() == self.built_at
                        && fonts
                            .pending()
                            .iter()
                            .all(|file| inbox.requested.contains(file))
                });
            drop(inbox);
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
        let inbox = Rc::new(RefCell::new(Inbox {
            fetching: true,
            ..Inbox::default()
        }));
        spawn_local(fetch_fonts(Rc::clone(&inbox)));
        let picker = folder_picker(Rc::clone(&inbox));
        let Some(canvas) = page_canvas() else {
            web_sys::console::error_1(&"slideglance-viewer-web: no page body to draw in".into());
            return;
        };
        spawn_local(async move {
            let creator: AppCreator<'static> = Box::new(move |creation| {
                let mut viewer = Viewer::default();
                viewer.set_system_languages(browser_languages());
                viewer.set_about(ABOUT);
                if let Some(data) = AppData::system() {
                    viewer.set_app_data(data);
                }
                viewer.look().apply(&creation.egui_ctx);
                // The page answers 「열기」 with the browser's folder picker, when it has one.
                if picker.is_some() {
                    viewer.answer_open();
                }
                Ok(Box::new(Page {
                    viewer,
                    inbox,
                    picker,
                    download: None,
                    built_at: 0,
                    ui_fonts_at: None,
                    marked: Marked::Nothing,
                }))
            });
            let runner = WebRunner::new();
            if let Err(e) = runner.start(canvas, WebOptions::default(), creator).await {
                web_sys::console::error_1(&e);
            }
        });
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
        canvas
            .set_attribute("style", "display:block;width:100vw;height:100vh")
            .ok()?;
        body.append_child(&canvas).ok()?;
        Some(canvas)
    }

    /// A hidden folder input whose choice is read into `inbox`, every file under the deck
    /// path it has below the folder picked.
    fn folder_picker(inbox: Rc<RefCell<Inbox>>) -> Option<web_sys::HtmlInputElement> {
        let document = web_sys::window()?.document()?;
        let input = document
            .create_element("input")
            .ok()?
            .dyn_into::<web_sys::HtmlInputElement>()
            .ok()?;
        input.set_type("file");
        input.set_multiple(true);
        input.set_webkitdirectory(true);
        let reading = input.clone();
        let changed = Closure::<dyn FnMut()>::new(move || {
            let Some(list) = reading.files() else {
                return;
            };
            let files: Vec<web_sys::File> =
                (0..list.length()).filter_map(|i| list.get(i)).collect();
            spawn_local(read_folder(files, Rc::clone(&inbox)));
        });
        input.set_onchange(Some(changed.as_ref().unchecked_ref()));
        // The input lives as long as the page, and so does its handler.
        changed.forget();
        Some(input)
    }

    /// The browser's languages, most wanted first (`navigator.languages`).
    /// Whether the browser asks for reduced motion (`prefers-reduced-motion: reduce`), which
    /// the viewer's 「애니메이션과 화면 전환」 follows while it is set to follow the system;
    /// `None` when the page cannot ask.
    fn reduced_motion() -> Option<bool> {
        let query = web_sys::window()?
            .match_media("(prefers-reduced-motion: reduce)")
            .ok()??;
        Some(query.matches())
    }

    /// Whether the page's main pointer is a finger (`pointer: coarse`): the viewer then draws
    /// its widgets at their touch sizes; `None` when the page cannot ask.
    fn coarse_pointer() -> Option<bool> {
        let query = web_sys::window()?.match_media("(pointer: coarse)").ok()??;
        Some(query.matches())
    }

    fn browser_languages() -> Vec<String> {
        let Some(window) = web_sys::window() else {
            return Vec::new();
        };
        window
            .navigator()
            .languages()
            .iter()
            .filter_map(|l| l.as_string())
            .collect()
    }

    /// The message that the app font set could not be read; the cause goes to the console.
    fn unread(cause: &impl std::fmt::Debug) -> Message {
        web_sys::console::error_1(&format!("{cause:?}").into());
        Message::from(VIEWER_FONTS_UNREAD)
    }

    /// Reads the files of a folder picked into a deck, by their paths below it.
    async fn read_folder(files: Vec<web_sys::File>, inbox: Rc<RefCell<Inbox>>) {
        let mut deck = Files::new();
        for file in files {
            let path = js_sys::Reflect::get(&file, &JsValue::from_str("webkitRelativePath"))
                .ok()
                .and_then(|v| v.as_string())
                .unwrap_or_else(|| file.name());
            // The first part is the folder picked.
            let path = path
                .split_once('/')
                .map_or(path.as_str(), |(_, rest)| rest)
                .to_string();
            match bytes(JsFuture::from(file.array_buffer()).await) {
                Ok(b) => {
                    deck.insert(path, b);
                }
                Err(e) => {
                    web_sys::console::error_1(&format!("{path}: {e:?}").into());
                    inbox.borrow_mut().failure = Some(Message::from(VIEWER_OPEN_FAILED));
                    return;
                }
            }
        }
        inbox.borrow_mut().deck = Some(deck);
    }

    /// Hands `bytes` to the browser as a PDF download named `name`, releasing the URL of the
    /// download before it held in `last`.
    fn download(name: &str, bytes: &[u8], last: &mut Option<String>) -> Result<(), JsValue> {
        if let Some(url) = last.take() {
            web_sys::Url::revoke_object_url(&url)?;
        }
        let document = web_sys::window()
            .and_then(|w| w.document())
            .ok_or_else(|| JsValue::from_str("no document"))?;
        let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(bytes));
        let options = web_sys::BlobPropertyBag::new();
        options.set_type("application/pdf");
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

    /// Fetches the first face of the app font set from `fonts/` beside the page: the regular
    /// face of the first last-resort family, which a family nothing maps draws in. The other
    /// files are fetched as builds ask for them ([`fetch_face`]).
    async fn fetch_fonts(inbox: Rc<RefCell<Inbox>>) {
        let first = app_font_files()
            .map_err(|e| e.to_string())
            .and_then(|files| {
                files
                    .into_iter()
                    .find(|f| {
                        f.family == LAST_RESORT_FAMILIES[0]
                            && matches!(f.style, AppStyle::Regular | AppStyle::Variable)
                    })
                    .map(|f| f.file)
                    .ok_or_else(|| format!("fonts.lock pins no {}", LAST_RESORT_FAMILIES[0]))
            });
        let source = inbox.borrow().source.clone();
        let read = match first {
            Ok(file) => match fetch(&format!("fonts/{file}")).await {
                Ok(b) => {
                    source.insert(file.clone(), Arc::new(b));
                    inbox.borrow_mut().requested.insert(file);
                    readable_fonts(AppFonts::new(source))
                }
                Err(e) => Err(unread(&e)),
            },
            Err(why) => Err(unread(&why)),
        };
        let mut inbox = inbox.borrow_mut();
        match read {
            Ok(fonts) => inbox.fonts = Some(fonts),
            Err(why) => inbox.failure = Some(why),
        }
        inbox.fetching = false;
    }

    /// Fetches one file of the app font set a build asked for from `fonts/` beside the page,
    /// and asks `ctx` for the frame that builds the deck again with it.
    async fn fetch_face(file: String, inbox: Rc<RefCell<Inbox>>, ctx: Context) {
        let fetched = fetch(&format!("fonts/{file}")).await;
        let mut inbox = inbox.borrow_mut();
        inbox.in_flight -= 1;
        match fetched {
            Ok(b) => inbox.source.insert(file, Arc::new(b)),
            Err(_) => inbox.unfetched.push(file),
        }
        drop(inbox);
        ctx.request_repaint();
    }

    async fn fetch(url: &str) -> Result<Vec<u8>, JsValue> {
        let window = web_sys::window().ok_or_else(|| JsValue::from_str("no window"))?;
        let response: web_sys::Response = JsFuture::from(window.fetch_with_str(url))
            .await?
            .dyn_into()?;
        if !response.ok() {
            return Err(JsValue::from_str(&format!("{url}: {}", response.status())));
        }
        bytes(JsFuture::from(response.array_buffer()?).await)
    }

    fn bytes(buffer: Result<JsValue, JsValue>) -> Result<Vec<u8>, JsValue> {
        Ok(js_sys::Uint8Array::new(&buffer?).to_vec())
    }
}
