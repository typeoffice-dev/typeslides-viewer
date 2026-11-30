//! The app font set in a browser page: its first face fetched from a folder URL, the other files
//! as the builds ask for them, the groups the user confirmed fetched on request and kept in the
//! browser's storage, and everything handed to the app a frame at a time ([`Fonts::pump`]).
//!
//! The web app and the embedding run this one copy; they differ in the folder URL.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use egui::Context;
use js_sys::Uint8Array;
use slideglance_font::{
    AppFonts, AppStyle, HostedFace, HostedFonts, LAST_RESORT_FAMILIES, app_font_files,
};
use typecore_l10n::{Args, Message};
use wasm_bindgen::JsCast as _;
use wasm_bindgen::prelude::JsValue;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::Cache;

use crate::font_fetch::{FetchFailure, FontFetchRequest, FontPlace, base_resolved};
use crate::font_store::{FontStore, readable_fonts};
use crate::fonts_ui::FontsUiCore;
use crate::fonts_ui::place_message;
use crate::hooks::AppHooks;
use crate::keys::{VIEWER_FONTS_UNFETCHED, VIEWER_FONTS_UNREAD, VIEWER_WEB_FONTS_FAILED_MESSAGE};
use crate::keys::{VIEWER_REASON_DOWNLOAD, VIEWER_REASON_DOWNLOAD_MISSING};

/// What the fetches hand to the frames.
#[derive(Default)]
struct Inbox {
    /// The app font set, once its first face arrived.
    fonts: Option<Arc<AppFonts>>,
    /// Where the fetched files arrive, each checked against the lock; the set reads through a
    /// clone of it, and so does the app, which fetches the groups the user confirms.
    source: Option<FontStore>,
    /// How far the group being fetched is: its id and the bytes received.
    group_received: Option<(String, u64)>,
    /// The fetch of a group that ended, and how.
    group_ended: Option<(String, Result<(), FetchFailure>)>,
    /// The files fetched or being fetched.
    requested: BTreeSet<String>,
    /// The urls of the hosted index fetched or being fetched.
    requested_hosted: BTreeSet<String>,
    /// Files that could not be fetched, not yet reported.
    unfetched: Vec<String>,
    /// The fetches not finished.
    in_flight: usize,
    /// Why the app font set could not be read, which the fonts bar says.
    failure: Option<Message>,
    /// Whether the first face is still being fetched.
    fetching: bool,
    /// The context of the page's frames, which an arrival asks for the frame that takes it.
    repaint: Option<Context>,
    /// The name of the browser's cache that keeps the font groups the user confirmed.
    kept: &'static str,
}

/// The app font set of a page and the fetches that fill it.
pub struct Fonts {
    inbox: Rc<RefCell<Inbox>>,
    /// The folder URL the files are fetched from, ending in `/`.
    base: Rc<str>,
    /// The faces the page's host serves, which the set reads where it reads installed faces.
    hosted: Arc<HostedFonts>,
    /// The set's generation the document was last built at.
    built_at: u64,
    /// The set's generation the UI fonts were last made at.
    ui_fonts_at: Option<u64>,
    /// The files that could not be fetched, which the fonts bar names.
    unfetched: BTreeSet<String>,
    /// Where the folder of the app font set is: the page's server or another domain.
    place: FontPlace,
    /// The urls of the hosted index, whose domains the page contacts too.
    hosted_urls: Vec<String>,
    /// Whether the app was told where its confirmed groups are fetched from.
    placed: bool,
}

impl Fonts {
    /// Starts fetching the font set from the folder `base` (with or without its trailing `/`),
    /// beginning with its first face, and reads back the groups the user confirmed on an
    /// earlier visit from the browser's cache `kept`. `hosted` indexes the faces the page's host serves; a file of it is
    /// fetched, from the url the page gave and no other, when the document's text first asks for it.
    #[must_use]
    pub fn start(base: &str, hosted: Vec<HostedFace>, kept: &'static str) -> Fonts {
        let base: Rc<str> = match base.ends_with('/') || base.is_empty() {
            true => base.into(),
            false => format!("{base}/").into(),
        };
        let source = FontStore::browser()
            .map_err(|e| web_sys::console::error_1(&format!("fonts.lock: {e}").into()))
            .ok();
        let inbox = Rc::new(RefCell::new(Inbox {
            fetching: true,
            source,
            kept,
            ..Inbox::default()
        }));
        let place = FontPlace::of_folder(&base, &page_address());
        let hosted_urls = hosted.iter().map(|face| face.file().to_owned()).collect();
        let hosted = Arc::new(HostedFonts::new(hosted));
        spawn_local(fetch_first(
            Rc::clone(&base),
            Arc::clone(&hosted),
            Rc::clone(&inbox),
            place.clone(),
        ));
        // The groups fetched on an earlier visit come back from the browser's storage.
        spawn_local(read_kept_groups(Rc::clone(&base), Rc::clone(&inbox)));
        Fonts {
            inbox,
            base,
            hosted,
            built_at: 0,
            ui_fonts_at: None,
            unfetched: BTreeSet::new(),
            place,
            hosted_urls,
            placed: false,
        }
    }

    /// Where the page fetches fonts from, as the sentences say it: the folder of the app font
    /// set, and the folders of the hosted index when they are others.
    #[must_use]
    pub fn place(&self) -> FontPlace {
        let page = page_address();
        let hosted: Vec<String> = self
            .hosted_urls
            .iter()
            .filter_map(|url| base_resolved(url, &page))
            .collect();
        let own = self.place.bases();
        if hosted.iter().all(|base| own.contains(base)) {
            return self.place.clone();
        }
        let mut bases = own;
        for base in hosted {
            if !bases.contains(&base) {
                bases.push(base);
            }
        }
        FontPlace::Lock(bases)
    }

    /// The domains the page contacts for fonts: the folder of the app font set and the hosted
    /// index, each once.
    #[must_use]
    pub fn hosts(&self) -> Vec<String> {
        self.place().hosts()
    }

    /// The base addresses the page fetches fonts from, each once.
    #[must_use]
    pub fn bases(&self) -> Vec<String> {
        self.place().bases()
    }

    /// The store the files arrive in, for the app's own fetches of groups.
    #[must_use]
    pub fn store(&self) -> Option<FontStore> {
        self.inbox.borrow().source.clone()
    }

    /// Lets the fetches ask `ctx` for the frame that takes what they bring.
    pub fn set_repaint(&self, ctx: &Context) {
        self.inbox.borrow_mut().repaint = Some(ctx.clone());
    }

    /// The set, once its first face arrived.
    #[must_use]
    pub fn set(&self) -> Option<Arc<AppFonts>> {
        self.inbox.borrow().fonts.clone()
    }

    /// Whether the first face is still being fetched.
    #[must_use]
    pub fn fetching(&self) -> bool {
        self.inbox.borrow().fetching
    }

    /// How many files are being fetched.
    #[must_use]
    pub fn in_flight(&self) -> usize {
        self.inbox.borrow().in_flight
    }

    /// Whether anything is being fetched, so the page asks for a frame to take the arrival.
    #[must_use]
    pub fn busy(&self) -> bool {
        let inbox = self.inbox.borrow();
        inbox.fetching
    }

    /// Notes that a document was built from the set at `generation`.
    pub fn built_at(&mut self, generation: u64) {
        self.built_at = generation;
    }

    /// The URL of the folder the files are fetched from.
    #[must_use]
    pub fn base(&self) -> &str {
        &self.base
    }

    /// Whether nothing is in flight, the last arrival is built, and every file of the set still
    /// pending was fetched or failed; a group the user has to confirm is not waited for.
    #[must_use]
    pub fn settled(&self) -> bool {
        let inbox = self.inbox.borrow();
        inbox.in_flight == 0
            && inbox.fonts.as_ref().is_some_and(|fonts| {
                fonts.generation() == self.built_at
                    && fonts.pending().iter().all(|file| {
                        inbox.requested.contains(file)
                            || !inbox
                                .source
                                .as_ref()
                                .and_then(|s| s.file(file))
                                .is_some_and(|f| f.essential)
                    })
            })
    }

    /// Fetches again the files that could not be fetched (the fonts bar's 「다시 시도」): the
    /// first face when the set never arrived, else the files that failed, which the next frame
    /// asks for again since they are no longer marked requested.
    pub fn retry(&mut self, ctx: &Context) {
        let mut inbox = self.inbox.borrow_mut();
        if inbox.fonts.is_none() {
            if !inbox.fetching {
                inbox.fetching = true;
                spawn_local(fetch_first(
                    Rc::clone(&self.base),
                    Arc::clone(&self.hosted),
                    Rc::clone(&self.inbox),
                    self.place.clone(),
                ));
            }
        } else {
            for file in std::mem::take(&mut self.unfetched) {
                inbox.requested.remove(&file);
            }
        }
        ctx.request_repaint();
    }

    /// Replaces the index of the faces the page's host serves. The document is built again, laying
    /// out only the pages that measured a family the new index answers otherwise, and the
    /// pages drawn in such a family are drawn again; the files already supplied stay supplied.
    /// Nothing happens when the index is the one held.
    pub fn set_hosted<H: AppHooks>(&mut self, app: &mut H, faces: Vec<HostedFace>) {
        self.hosted_urls = faces.iter().map(|face| face.file().to_owned()).collect();
        let Some(fonts) = self.set() else {
            // The set has not arrived: its first build reads the index.
            self.hosted.set_faces(faces);
            return;
        };
        let before = fonts.installed_seen();
        if !self.hosted.set_faces(faces) {
            return;
        }
        let families = before.changed_families(&fonts.installed_seen());
        self.built_at = fonts.generation();
        app.hosted_faces_changed(families);
    }

    /// The files fetched or being fetched: those of the app font set by their names, then the
    /// urls of the hosted index.
    #[must_use]
    pub fn fetched(&self) -> Vec<String> {
        let inbox = self.inbox.borrow();
        inbox
            .requested
            .iter()
            .chain(&inbox.requested_hosted)
            .cloned()
            .collect()
    }

    /// Hands the app what the fetches brought since the last frame, and starts the fetches
    /// the app and the builds ask for. Run once a frame, before the app's own `logic`.
    pub fn pump<H: AppHooks>(&mut self, ctx: &Context, app: &mut H) {
        if !self.placed {
            self.placed = true;
            app.app_mut()
                .font_downloads_mut()
                .set_web_place(self.place.clone());
        }
        if app.app_mut().take_fonts_retry() {
            self.retry(ctx);
        }
        let mut inbox = self.inbox.borrow_mut();
        if let Some(failure) = inbox.failure.take() {
            app.app_mut().fonts_failed(failure);
        }
        if !inbox.unfetched.is_empty() {
            self.unfetched.extend(std::mem::take(&mut inbox.unfetched));
            let files = self
                .unfetched
                .iter()
                .cloned()
                .collect::<Vec<_>>()
                .join(", ");
            app.app_mut().fonts_failed(Message::new(
                VIEWER_FONTS_UNFETCHED,
                Args::new()
                    .text("files", files)
                    .message("place", place_message(&self.place())),
            ));
        }
        if let Some(fonts) = inbox.fonts.clone() {
            // The UI fonts take the faces that arrived, until the ones they use have all. They
            // also follow the UI language the settings can change.
            let generation = fonts.generation();
            let language = app.app().language();
            let made_for = app.app().look().fonts().map(|(l, _)| l);
            if self.ui_fonts_at != Some(generation) || made_for != Some(language) {
                self.ui_fonts_at = Some(generation);
                app.app_mut().look_mut().set_fonts(ctx, &fonts, language);
            }
            // Coalesces the faces that arrived since the last build into one build.
            if generation != self.built_at && app.app().session().is_some() {
                self.built_at = generation;
                app.fonts_arrived();
            }
            // The app's own faces are fetched as builds ask for them; a group the app does not
            // include waits for the user's confirmation (viewer.md 「글꼴」).
            for file in fonts.pending() {
                let essential = inbox
                    .source
                    .as_ref()
                    .and_then(|s| s.file(&file))
                    .is_some_and(|f| f.essential);
                if essential && inbox.requested.insert(file.clone()) {
                    inbox.in_flight += 1;
                    spawn_local(fetch_face(
                        Rc::clone(&self.base),
                        file,
                        Rc::clone(&self.inbox),
                        ctx.clone(),
                    ));
                }
            }
        }
        if let Some(fonts) = inbox.fonts.clone() {
            // The hosted files the builds asked for: each url the page gave, once.
            for url in fonts.pending_hosted() {
                if inbox.requested_hosted.insert(url.clone()) {
                    inbox.in_flight += 1;
                    spawn_local(fetch_hosted(
                        url,
                        Arc::clone(&self.hosted),
                        Rc::clone(&self.inbox),
                        ctx.clone(),
                    ));
                }
            }
        }
        if let Some((group, received)) = inbox.group_received.take() {
            app.app_mut()
                .font_downloads_mut()
                .received_bytes(&group, received);
        }
        if let Some((group, end)) = inbox.group_ended.take() {
            app.font_group_ended(&group, end);
        }
        if let Some(request) = app.app_mut().font_downloads_mut().take_request() {
            spawn_local(fetch_group(
                Rc::clone(&self.base),
                request,
                Rc::clone(&self.inbox),
                ctx.clone(),
            ));
        }
        if inbox.fetching {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}

/// The message that the app font set could not be read; the cause goes to the console.
fn unread(cause: &impl std::fmt::Debug) -> Message {
    web_sys::console::error_1(&format!("{cause:?}").into());
    Message::from(VIEWER_FONTS_UNREAD)
}

/// The message that the first face of the app font set, `file`, could not be fetched, so no
/// face draws a page's text (viewer.md 「웹」 앱 글꼴을 받지 못함); the cause and the file go
/// to the console.
fn unfetched(file: &str, cause: &Fetched, place: &FontPlace) -> Message {
    let reason = match cause {
        Fetched::Status(status) => {
            web_sys::console::error_1(&format!("{file}: {status}").into());
            match status {
                404 => VIEWER_REASON_DOWNLOAD_MISSING,
                _ => VIEWER_REASON_DOWNLOAD,
            }
        }
        Fetched::Failed(e) => {
            web_sys::console::error_2(&file.into(), e);
            VIEWER_REASON_DOWNLOAD
        }
    };
    Message::new(
        VIEWER_WEB_FONTS_FAILED_MESSAGE,
        Args::new()
            .message("reason", Message::from(reason))
            .message("place", place_message(place)),
    )
}

/// The address of the page, or empty where there is no window.
fn page_address() -> String {
    web_sys::window()
        .and_then(|w| w.location().href().ok())
        .unwrap_or_default()
}

/// Fetches the first face of the app font set: the regular face of the first last-resort
/// family, which a family nothing maps draws in. The other files are fetched as builds ask for
/// them ([`fetch_face`]).
async fn fetch_first(
    base: Rc<str>,
    hosted: Arc<HostedFonts>,
    inbox: Rc<RefCell<Inbox>>,
    place: FontPlace,
) {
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
    let read = match (first, source) {
        (Ok(file), Some(source)) => match fetch(&format!("{base}{file}")).await {
            Ok(b) => match source.take(&file, Arc::new(b)) {
                Ok(()) => {
                    inbox.borrow_mut().requested.insert(file);
                    readable_fonts(AppFonts::new(source).map(|set| set.with_hosted(hosted)))
                }
                Err(_) => Err(unread(&format!("{file} is not the file fonts.lock pins"))),
            },
            Err(e) => Err(unfetched(&file, &e, &place)),
        },
        (Ok(_), None) => Err(unread(&"fonts.lock does not read")),
        (Err(why), _) => Err(unread(&why)),
    };
    let mut inbox = inbox.borrow_mut();
    match read {
        Ok(fonts) => inbox.fonts = Some(fonts),
        Err(why) => inbox.failure = Some(why),
    }
    inbox.fetching = false;
    if let Some(ctx) = &inbox.repaint {
        ctx.request_repaint();
    }
}

/// Fetches one file of the app font set a build asked for, and asks for the frame that builds
/// the document again with it.
async fn fetch_face(base: Rc<str>, file: String, inbox: Rc<RefCell<Inbox>>, ctx: Context) {
    let fetched = fetch(&format!("{base}{file}")).await;
    let mut inbox = inbox.borrow_mut();
    inbox.in_flight -= 1;
    let kept = match (fetched, &inbox.source) {
        (Ok(b), Some(source)) => source.take(&file, Arc::new(b)).is_ok(),
        _ => false,
    };
    if !kept {
        inbox.unfetched.push(file);
    }
    drop(inbox);
    ctx.request_repaint();
}

/// Fetches the hosted file at `url`, which the host gave and the page passes on untouched, and
/// supplies it to the index; a file that cannot be fetched is given up, so its page is drawn
/// without it. Asks for the frame that builds the document again.
async fn fetch_hosted(
    url: String,
    hosted: Arc<HostedFonts>,
    inbox: Rc<RefCell<Inbox>>,
    ctx: Context,
) {
    match fetch(&url).await {
        Ok(bytes) => hosted.supply(url, Arc::new(bytes)),
        Err(cause) => {
            web_sys::console::error_1(&format!("{url}: {cause:?}").into());
            hosted.fail(url, format!("{cause:?}"));
        }
    }
    inbox.borrow_mut().in_flight -= 1;
    ctx.request_repaint();
}

/// Fetches the files of the group the app asks for, one at a time: each checked against the
/// lock and kept in the store and in the browser's storage, the bytes received reported; ends at
/// the first that fails or when cancelled.
async fn fetch_group(
    base: Rc<str>,
    request: FontFetchRequest,
    inbox: Rc<RefCell<Inbox>>,
    ctx: Context,
) {
    let mut received: u64 = 0;
    let mut end = Ok(());
    for file in &request.files {
        if request.cancel.load(Ordering::Relaxed) {
            return;
        }
        let bytes = match fetch(&format!("{base}{}", file.file)).await {
            Ok(bytes) => bytes,
            Err(Fetched::Status(404)) => {
                end = Err(FetchFailure::Missing);
                break;
            }
            Err(e) => {
                web_sys::console::error_1(&format!("{}: {e:?}", file.file).into());
                end = Err(FetchFailure::Network);
                break;
            }
        };
        if request.cancel.load(Ordering::Relaxed) {
            return;
        }
        let Some(source) = inbox.borrow().source.clone() else {
            end = Err(FetchFailure::Corrupt);
            break;
        };
        let shared = Arc::new(bytes);
        if let Err(why) = source.take(&file.file, Arc::clone(&shared)) {
            end = Err(why);
            break;
        }
        let kept = inbox.borrow().kept;
        keep_file(kept, &base, &file.file, &shared).await;
        received += file.bytes;
        inbox.borrow_mut().group_received = Some((request.group.clone(), received));
        ctx.request_repaint();
    }
    inbox.borrow_mut().group_ended = Some((request.group.clone(), end));
    ctx.request_repaint();
}

/// Keeps `bytes` as `file` in the browser's cache, for the next visit. A page whose browser
/// gives it no cache (a page not served over a secure connection) keeps nothing.
async fn keep_file(kept: &str, base: &str, file: &str, bytes: &[u8]) {
    let Some(cache) = kept_fonts(kept).await else {
        return;
    };
    let array = Uint8Array::from(bytes);
    // The cache keeps a response; the page's own `Response` is egui's.
    let Ok(response) = web_sys::Response::new_with_opt_buffer_source(Some(&array)) else {
        return;
    };
    if let Err(e) = JsFuture::from(cache.put_with_str(&format!("{base}{file}"), &response)).await {
        web_sys::console::error_2(&format!("{file} is not kept").into(), &e);
    }
}

/// Reads back the files of the groups the user confirmed on an earlier visit, each checked
/// against the lock again.
async fn read_kept_groups(base: Rc<str>, inbox: Rc<RefCell<Inbox>>) {
    let kept = inbox.borrow().kept;
    let Some(cache) = kept_fonts(kept).await else {
        return;
    };
    let Some(source) = inbox.borrow().source.clone() else {
        return;
    };
    let files: Vec<String> = source
        .groups()
        .iter()
        .filter(|g| !g.essential)
        .flat_map(|g| g.files.clone())
        .collect();
    for file in files {
        let Ok(found) = JsFuture::from(cache.match_with_str(&format!("{base}{file}"))).await else {
            continue;
        };
        // The cache answers with a response; the page's own `Response` is egui's.
        let Ok(response) = found.dyn_into::<web_sys::Response>() else {
            continue;
        };
        let Ok(buffer) = response.array_buffer() else {
            continue;
        };
        if let Ok(bytes) = bytes(JsFuture::from(buffer).await)
            && source.take(&file, Arc::new(bytes)).is_err()
        {
            // A copy that is not the pinned file is dropped from the cache.
            let _ = JsFuture::from(cache.delete_with_str(&format!("{base}{file}"))).await;
        }
    }
    if let Some(ctx) = &inbox.borrow().repaint {
        ctx.request_repaint();
    }
}

/// The browser's cache `kept` of the confirmed groups, or `None` where the browser gives the
/// page none.
async fn kept_fonts(kept: &str) -> Option<Cache> {
    let caches = web_sys::window()?.caches().ok()?;
    JsFuture::from(caches.open(kept))
        .await
        .ok()?
        .dyn_into::<Cache>()
        .ok()
}

/// Why a file could not be fetched: the server answered with this status, or the request or the
/// read failed.
#[derive(Debug)]
pub enum Fetched {
    Status(u16),
    Failed(JsValue),
}

impl From<JsValue> for Fetched {
    fn from(e: JsValue) -> Self {
        Fetched::Failed(e)
    }
}

/// The bytes at `url`.
///
/// # Errors
///
/// [`Fetched`] when the request fails or the server answers with an error status.
pub async fn fetch(url: &str) -> Result<Vec<u8>, Fetched> {
    let window = web_sys::window().ok_or_else(|| JsValue::from_str("no window"))?;
    let response: web_sys::Response = JsFuture::from(window.fetch_with_str(url))
        .await?
        .dyn_into()?;
    if !response.ok() {
        return Err(Fetched::Status(response.status()));
    }
    Ok(bytes(JsFuture::from(response.array_buffer()?).await)?)
}

fn bytes(buffer: Result<JsValue, JsValue>) -> Result<Vec<u8>, JsValue> {
    Ok(Uint8Array::new(&buffer?).to_vec())
}
