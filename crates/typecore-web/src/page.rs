//! The browser page an app runs in on the web: its canvas, the pickers and drops a document is
//! chosen with and the reading of what was chosen, the full screen, the orientation and the safe
//! area, the downloads, and the calls to the page's own script.

use std::cell::RefCell;
use std::rc::Rc;

use eframe::egui::epaint::MarginF32;
use eframe::egui::{Context, Rect, SafeAreaInsets, Vec2, vec2};
use js_sys::{Function, Promise, Reflect};
use typecore_apphost::recent::RecentKind;
use typecore_commands::Chord;
use typecore_doc::Files;
use typecore_l10n::{Key, Message};
use wasm_bindgen::JsCast as _;
use wasm_bindgen::prelude::{Closure, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};

/// The documents a page opens: what its file picker accepts, the recent kinds of a file and a
/// folder, and what the page says when one chosen could not be read.
#[derive(Clone, Copy)]
pub struct Documents {
    /// The `accept` of the file picker: the extensions and media types of the files it opens.
    pub accept: &'static str,
    /// The recent kind of a document opened from a file.
    pub file_kind: RecentKind,
    /// The recent kind of a document opened from a folder.
    pub folder_kind: RecentKind,
    /// What the page says when a document chosen could not be read.
    pub open_failed: Key,
}

/// A presentation chosen in a picker or dropped on the page, read into memory.
pub enum Chosen {
    /// The files of the folder named `name`, by their paths below it.
    Folder { name: String, files: Files },
    /// The file named `name`.
    File { name: String, bytes: Vec<u8> },
}

/// The browser's pickers, hidden in the page: a PPTX file's, and a folder's where the
/// browser picks folders ([`picks_folders`]).
pub struct Pickers {
    pub folder: Option<web_sys::HtmlInputElement>,
    pub file: web_sys::HtmlInputElement,
}

/// What the page's callbacks hand the app between frames.
pub struct Inbox {
    /// The presentation chosen and read, until the first face arrived and it is opened.
    pub chosen: Option<Chosen>,
    /// The presentation chosen and being read: its name, whether it is a folder, and the
    /// bytes read of all its bytes.
    pub reading: Option<(String, RecentKind, u64, u64)>,
    /// Why something could not be read.
    pub failure: Option<Message>,
    /// The app's context, once it runs, which a callback asks for the frame that takes
    /// what it handed over: the page draws only when something asks it to.
    pub repaint: Option<Context>,
    /// Where the last frame drew a field that takes text, in CSS pixels of the canvas.
    pub text_field: Option<Rect>,
    /// The click count (`detail`) of each primary press on the canvas since the last frame.
    pub click_counts: Vec<u32>,
    /// The pressure of the pen touching the canvas, as the page's pointer events last said.
    pub pen: Option<f32>,
    /// Whether the page left the browser's full screen since the app last looked.
    pub left_full_screen: bool,
    /// The keys the viewer claims from the browser as of the last frame
    /// ([`Viewer::claimed_chords`]).
    pub claimed: Vec<Chord>,
    /// The documents the page opens.
    pub documents: Documents,
}

impl Inbox {
    /// An inbox that holds nothing yet, for a page that opens `documents`.
    #[must_use]
    pub fn new(documents: Documents) -> Self {
        Inbox {
            chosen: None,
            reading: None,
            failure: None,
            repaint: None,
            text_field: None,
            click_counts: Vec::new(),
            pen: None,
            left_full_screen: false,
            claimed: Vec::new(),
            documents,
        }
    }
}

pub fn performance_mark(name: &str) {
    if let Some(performance) = web_sys::window().and_then(|w| w.performance())
        && let Err(e) = performance.mark(name)
    {
        web_sys::console::error_1(&e);
    }
}

/// Tells that the viewer could not start, `reason` to the console and to the page's
/// startup message (index.html's `startupFailed`), so the page is not left blank.
pub fn startup_failed(reason: &JsValue) {
    web_sys::console::error_1(reason);
    let text = match reason.dyn_ref::<js_sys::Error>() {
        Some(error) => String::from(error.message()),
        None => reason.as_string().unwrap_or_else(|| format!("{reason:?}")),
    };
    call_page("startupFailed", Some(&JsValue::from_str(&text)));
}

/// Calls the page's function `name` (index.html), with `argument` when there is one; a
/// page without it is left as it is.
pub fn call_page(name: &str, argument: Option<&JsValue>) {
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
pub fn request_full_screen() {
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
pub fn exit_full_screen() {
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    if document.fullscreen_element().is_some() {
        document.exit_fullscreen();
    }
}

/// Notes when the page leaves the browser's full screen, and asks for the frame that
/// ends the show it was in.
pub fn follow_full_screen(inbox: &Rc<RefCell<Inbox>>) -> Option<()> {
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
pub fn ask_for_frames_on_resize(inbox: &Rc<RefCell<Inbox>>) -> Option<()> {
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
pub fn page_canvas() -> Option<web_sys::HtmlCanvasElement> {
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
pub fn pickers(inbox: &Rc<RefCell<Inbox>>) -> Option<Pickers> {
    let accept = inbox.borrow().documents.accept;
    let folder = match picks_folders() {
        true => Some(picker("folder", inbox, |input| {
            input.set_multiple(true);
            input.set_webkitdirectory(true);
        })?),
        false => None,
    };
    let file = picker("file", inbox, |input| {
        input.set_accept(accept);
    })?;
    Some(Pickers { folder, file })
}

/// Whether the browser picks folders: a file input knows `webkitdirectory`, and the system
/// is not iOS or iPadOS, whose Safari knows the attribute and still picks files only.
/// iPadOS's Safari calls itself a Mac; its touch points tell it apart.
pub fn picks_folders() -> bool {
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
pub fn runs_slowly_here() -> bool {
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

/// A hidden file input named `kind`, set up by `shape`, appended to the page's body; what is
/// chosen in it is read into `inbox`: every file of a folder below the folder picked, or the
/// one file picked. The input is emptied after each choice, so the same choice made again
/// is read again.
pub fn picker(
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
        let files: Vec<web_sys::File> = (0..list.length()).filter_map(|i| list.get(i)).collect();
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
pub fn listen_for_drops(inbox: &Rc<RefCell<Inbox>>) -> Option<()> {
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
pub fn layout_viewport() -> Option<Vec2> {
    let window = web_sys::window()?;
    let width = window.inner_width().ok()?.as_f64()?;
    let height = window.inner_height().ok()?.as_f64()?;
    Some(vec2(width as f32, height as f32))
}

/// Calls `screen.orientation[method](argument)`, where the browser has it: Android's Chrome
/// locks the orientation of a page in full screen; iOS has no lock and is left as it is.
pub fn orientation(method: &str, argument: Option<&str>) {
    let Some(screen) = web_sys::window().and_then(|w| w.screen().ok()) else {
        return;
    };
    let Some(orientation) = Reflect::get(&screen, &JsValue::from_str("orientation")).ok() else {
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
pub fn safe_area() -> Option<SafeAreaInsets> {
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
pub async fn read_folder(files: Vec<web_sys::File>, inbox: Rc<RefCell<Inbox>>) {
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
    let folder_kind = inbox.borrow().documents.folder_kind;
    match read_all(&name, folder_kind, below, &inbox).await {
        Ok(files) => chose(&inbox, Chosen::Folder { name, files }),
        Err(e) => unreadable(&inbox, &format!("{name}: {e:?}")),
    }
}

/// Reads the file picked into the presentation chosen.
pub async fn read_file(file: web_sys::File, inbox: Rc<RefCell<Inbox>>) {
    let name = file.name();
    match read_one(&name, file, &inbox).await {
        Ok(bytes) => chose(&inbox, Chosen::File { name, bytes }),
        Err(e) => unreadable(&inbox, &format!("{name}: {e:?}")),
    }
}

/// Reads the folder or file dropped, `entry`, into the presentation chosen: every file
/// below a folder by its path below it.
pub async fn read_entry(entry: web_sys::FileSystemEntry, inbox: Rc<RefCell<Inbox>>) {
    let name = entry.name();
    let folder_kind = inbox.borrow().documents.folder_kind;
    let chosen = match entry.is_directory() {
        true => match list_tree(entry.unchecked_into()).await {
            Ok(files) => read_all(&name, folder_kind, files, &inbox)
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
pub async fn read_one(
    name: &str,
    file: web_sys::File,
    inbox: &Rc<RefCell<Inbox>>,
) -> Result<Vec<u8>, JsValue> {
    let file_kind = inbox.borrow().documents.file_kind;
    let mut files = read_all(name, file_kind, vec![(String::new(), file)], inbox).await?;
    Ok(files
        .pop_first()
        .map(|(_, bytes)| bytes)
        .unwrap_or_default())
}

/// The bytes of `files`, by the paths they are given with, read piece by piece; how many of
/// all their bytes have been read is told to the page as each piece arrives, under the
/// presentation's `name` and `kind`.
pub async fn read_all(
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
pub async fn list_tree(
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
pub async fn read_entries(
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
pub async fn entry_file(entry: &web_sys::FileSystemFileEntry) -> Result<web_sys::File, JsValue> {
    let promise = js_sys::Promise::new(&mut |resolve, reject| {
        entry.file_with_callback_and_callback(&resolve, &reject);
    });
    JsFuture::from(promise).await?.dyn_into()
}

/// Hands the presentation chosen and read to the app, and asks for the frame that opens it.
pub fn chose(inbox: &Rc<RefCell<Inbox>>, chosen: Chosen) {
    let mut inbox = inbox.borrow_mut();
    inbox.chosen = Some(chosen);
    if let Some(ctx) = &inbox.repaint {
        ctx.request_repaint();
    }
}

/// Tells that a presentation chosen could not be read; the cause goes to the console.
pub fn unreadable(inbox: &Rc<RefCell<Inbox>>, cause: &str) {
    web_sys::console::error_1(&cause.into());
    let mut inbox = inbox.borrow_mut();
    inbox.failure = Some(Message::from(inbox.documents.open_failed));
    if let Some(ctx) = &inbox.repaint {
        ctx.request_repaint();
    }
}

/// Hands `bytes` to the browser as a PDF download named `name`, releasing the URL of the
/// download before it held in `last`.
pub fn download(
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
