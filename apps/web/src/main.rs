//! The SlideGlance viewer in the browser: a canvas filling the page, with the viewer in it.
//!
//! 「Open deck folder」 picks a deck folder; its files are read into memory and shown through
//! `Session::view_files`. The app font set is fetched from `fonts/` beside the page, file by
//! file as its lock names them, before the first deck opens; a file that cannot be fetched is
//! left out and the font set reports it when a face of it is asked for. 「Export PDF」 hands
//! the document to the browser as a download named `deck.pdf`. The UI language is the first
//! of the browser's languages (`navigator.languages`) the viewer supports.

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

    use eframe::egui;
    use slideglance_doc::{ENTRY, Files};
    use slideglance_font::{AppFonts, MemorySource, app_font_files};
    use slideglance_l10n::{Args, Message, choose};
    use slideglance_session::Session;
    use slideglance_viewer::keys::{
        VIEWER_FETCHING_FONTS, VIEWER_FONTS_UNREAD, VIEWER_OPEN_FAILED, VIEWER_OPEN_FOLDER,
        VIEWER_PDF_DOWNLOAD_FAILED, VIEWER_PDF_DOWNLOADED, VIEWER_PDF_FAILED,
    };
    use slideglance_viewer::{Viewer, readable_fonts};
    use wasm_bindgen::JsCast as _;
    use wasm_bindgen::prelude::{Closure, JsValue};
    use wasm_bindgen_futures::{JsFuture, spawn_local};

    /// The name the PDF export is downloaded under.
    const PDF_NAME: &str = "deck.pdf";

    /// What the page's callbacks hand the app between frames.
    #[derive(Default)]
    struct Inbox {
        /// The app font set, once fetched.
        fonts: Option<Arc<AppFonts>>,
        /// The files of a deck folder picked and read.
        deck: Option<Files>,
        /// Why something could not be read.
        failure: Option<Message>,
        /// Whether the font set is still being fetched.
        fetching: bool,
    }

    struct Page {
        viewer: Viewer,
        inbox: Rc<RefCell<Inbox>>,
        picker: Option<web_sys::HtmlInputElement>,
        /// The object URL of the last PDF handed to the browser, held until the next one so
        /// the browser can finish reading it: one document's bytes at most.
        download: Option<String>,
    }

    impl eframe::App for Page {
        fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
            let mut inbox = self.inbox.borrow_mut();
            if let Some(failure) = inbox.failure.take() {
                self.viewer.fail(failure);
            }
            if !inbox.fetching
                && let Some(files) = inbox.deck.take()
            {
                let fonts = inbox.fonts.clone();
                self.viewer.open(Session::view_files(files, ENTRY, fonts));
            }
            if inbox.fetching || inbox.deck.is_some() {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
            self.viewer.logic(ctx);
        }

        fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
            if let Some(exported) = self.viewer.take_pdf() {
                let notice = match exported {
                    Ok(out) => match download(PDF_NAME, &out.pdf, &mut self.download) {
                        Ok(()) => {
                            Message::new(VIEWER_PDF_DOWNLOADED, Args::new().text("file", PDF_NAME))
                        }
                        Err(e) => Message::new(
                            VIEWER_PDF_DOWNLOAD_FAILED,
                            Args::new().text("error", format!("{e:?}")),
                        ),
                    },
                    Err(e) => Message::new(VIEWER_PDF_FAILED, Args::new().text("error", e)),
                };
                self.viewer.notify(notice);
            }
            egui::Panel::top("slideglance-web-open").show(ui, |ui| {
                ui.horizontal(|ui| {
                    let open = self.viewer.localizer().text(VIEWER_OPEN_FOLDER);
                    if ui.button(open).clicked()
                        && let Some(picker) = &self.picker
                    {
                        picker.click();
                    }
                    if self.inbox.borrow().fetching {
                        ui.label(self.viewer.localizer().text(VIEWER_FETCHING_FONTS));
                    }
                });
            });
            self.viewer.show(ui);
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
            let creator: eframe::AppCreator<'static> = Box::new(move |_creation| {
                let mut viewer = Viewer::default();
                viewer.set_language(choose(browser_languages().iter().map(String::as_str)));
                Ok(Box::new(Page {
                    viewer,
                    inbox,
                    picker,
                    download: None,
                }))
            });
            let runner = eframe::WebRunner::new();
            if let Err(e) = runner
                .start(canvas, eframe::WebOptions::default(), creator)
                .await
            {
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
                    inbox.borrow_mut().failure = Some(Message::new(
                        VIEWER_OPEN_FAILED,
                        Args::new()
                            .text("path", &path)
                            .text("error", format!("{e:?}")),
                    ));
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

    /// Fetches the app font set from `fonts/` beside the page.
    async fn fetch_fonts(inbox: Rc<RefCell<Inbox>>) {
        let mut source = MemorySource::new();
        let listed = match app_font_files() {
            Ok(files) => files,
            Err(e) => {
                let mut inbox = inbox.borrow_mut();
                inbox.failure = Some(Message::new(
                    VIEWER_FONTS_UNREAD,
                    Args::new().text("error", e),
                ));
                inbox.fetching = false;
                return;
            }
        };
        for file in listed {
            if let Ok(b) = fetch(&format!("fonts/{}", file.file)).await {
                source.insert(file.file, Arc::new(b));
            }
        }
        let mut inbox = inbox.borrow_mut();
        match readable_fonts(AppFonts::new(source)) {
            Ok(fonts) => inbox.fonts = Some(fonts),
            Err(why) => inbox.failure = Some(why),
        }
        inbox.fetching = false;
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
