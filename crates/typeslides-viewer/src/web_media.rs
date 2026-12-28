//! The browser's media host (viewer.md 「보기」 미디어, decision D4): the show's video and sound
//! play in HTML media elements over a canvas. A video stands over its shape's place on the
//! slide, a sound plays in an element that shows nothing, an online video in a frame of its
//! address, and a cameo's live feed in a video element given the camera's stream. The elements
//! let the pointer through to the canvas, which draws the media controls.
//!
//! Where the elements stand is the host's [`Layout`]: the canvas whose bounding box the
//! viewer's points are relative to (a canvas that fills the page stands at the page's origin),
//! and the element the elements are added to, which is the element a show takes full screen
//! so that a video stays visible in it. Each [`WebMedia`] has a layer of its own inside that
//! element, so several canvases of one page play their shows side by side.
//!
//! A file of the deck is handed to its element as a blob address, which the elements that play the
//! same file share and which is revoked when the last of them is removed. The page and its frames share one thread, so the host's elements live in this
//! thread's state and the host itself holds only its number.
//!
//! The browser lets a page play sound only after the person has acted on it, and Safari
//! counts that per element. [`WebMedia::prime`], called inside the action that starts a show,
//! plays a silent file in a few elements and keeps them for the media the show plays; a play
//! the browser refuses anyway is reported by [`WebMedia::take_blocked`] and tried again by
//! [`WebMedia::resume`] inside another action.
//!
//! The browser starts a sound a moment after `play`, the first one of a page up to a second later,
//! and its `playing` event comes before the sound is heard. A media has begun once its element's
//! point has moved from where it was to start ([`MediaHost::began`]), be it the start of the media,
//! the end of a pause or a move by the controls; an online video's frame tells nothing, so the show
//! does not wait for it, nor for a play the browser refuses.
//!
//! Bound: one element a media playing, one a camera feed shown, and at most [`POOL_AUDIO`] and
//! [`POOL_VIDEO`] primed elements kept; all removed when the host is dropped.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use egui::Rect;
use js_sys::{Array, Reflect, Uint8Array};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Blob, BlobPropertyBag, Document, HtmlCanvasElement, HtmlElement, HtmlMediaElement,
    HtmlTrackElement, MediaStream, MediaStreamConstraints, MediaStreamTrack, Url,
};

use crate::media::{Caption, HostCommand, MediaFile, MediaHost, MediaKind, PlayerId, WebAddress};
use typecore_app::online_video::OnlineVideo;

/// The class names of what the host adds to a page, namespaced so a page can style or find them:
/// each its own name, then the name earlier versions gave it, which a page's styles may still
/// select.
pub const LAYER_CLASS: &str = "typeslides-media-layer slideglance-media-layer";
pub const FRAME_CLASS: &str = "typeslides-media-frame slideglance-media-frame";
/// The sandbox of a frame of an online video.
pub const FRAME_SANDBOX: &str = "allow-scripts allow-same-origin allow-presentation";

/// The most primed audio elements kept for the media a show plays.
pub const POOL_AUDIO: usize = 4;
/// The most primed video elements kept.
pub const POOL_VIDEO: usize = 2;

/// How far an element's point has to be from where it was to start for the media to play, in
/// seconds: a point the browser rounded to its own clock has not moved yet.
const MOVED: f64 = 0.005;

/// An event listener an element holds, with the event it listens to.
type Listener = (&'static str, Closure<dyn FnMut()>);

/// Where the host puts its elements.
#[derive(Clone, Default)]
pub struct Layout {
    /// The canvas the viewer's points are relative to; none for a canvas that fills the page.
    pub canvas: Option<HtmlCanvasElement>,
    /// The element the layer is added to; the page's body when none.
    pub container: Option<HtmlElement>,
}

/// The blob address of a file of the deck, revoked once nothing plays the file: the browser holds a
/// copy of the file's bytes for it.
struct BlobAddress {
    file: MediaFile,
    url: String,
}

impl Drop for BlobAddress {
    fn drop(&mut self) {
        let _ = Url::revoke_object_url(&self.url);
    }
}

/// Where the browser finds a file.
enum Address {
    Blob(Rc<BlobAddress>),
    Web(String),
}

impl Address {
    fn url(&self) -> &str {
        match self {
            Self::Blob(blob) => &blob.url,
            Self::Web(url) => url,
        }
    }
}

/// A player's element, the blob addresses it holds and the listeners it reports through.
struct Player {
    element: HtmlElement,
    blobs: Vec<Rc<BlobAddress>>,
    full_screen: bool,
    listeners: Vec<Listener>,
    /// Whether the show paused it: a seek of a paused player stays paused.
    paused: bool,
}

/// What the elements report until the viewer asks: the players that reached their file's end,
/// the lengths of the files they opened, the players the show waits for no longer, the ones whose
/// play the browser refused and the ones whose file it could not play, for the show (`closed`) and
/// for the page (`failed`).
#[derive(Clone, Default)]
struct Reports {
    ended: Rc<RefCell<Vec<PlayerId>>>,
    lengths: Rc<RefCell<Vec<(PlayerId, f64)>>>,
    began: Rc<RefCell<Vec<PlayerId>>>,
    closed: Rc<RefCell<Vec<PlayerId>>>,
    blocked: Rc<RefCell<Vec<PlayerId>>>,
    failed: Rc<RefCell<Vec<PlayerId>>>,
}

/// How a player starts: from where in its file (ms), at which gain, repeating, over the whole
/// canvas.
struct Start {
    from: f64,
    gain: f64,
    looped: bool,
    full_screen: bool,
}

/// Elements a person's action has let play, kept for the media of the show.
#[derive(Default)]
struct Pool {
    audio: Vec<HtmlMediaElement>,
    video: Vec<HtmlMediaElement>,
}

#[derive(Default)]
struct State {
    /// Which online videos play in a frame.
    online: OnlineVideo,
    players: BTreeMap<PlayerId, Player>,
    /// The players whose point has not moved yet, each with where it starts, in seconds.
    starting: BTreeMap<PlayerId, f64>,
    cameras: BTreeMap<(usize, String), HtmlElement>,
    reports: Reports,
    layout: Layout,
    layer: Option<HtmlElement>,
    pool: Pool,
    /// The address of the silent file the pool is primed with.
    silence: Option<String>,
    /// The players whose play the browser refused and that `resume` tries again.
    refused: BTreeSet<PlayerId>,
    /// Whether a cameo may show the camera, which makes the browser ask the person.
    camera: bool,
}

thread_local! {
    static STATES: RefCell<BTreeMap<u64, State>> = const { RefCell::new(BTreeMap::new()) };
    static NEXT: Cell<u64> = const { Cell::new(0) };
}

/// A browser media host. Hand the viewer a clone of the `Arc` that holds it as a
/// [`MediaHost`], and keep the `Arc` to prime, resume and read what the browser refused.
pub struct WebMedia {
    id: u64,
}

impl WebMedia {
    /// A host for a canvas that fills the page, whose elements go to the page's body. Online
    /// videos of any origin but the page's play ([`OnlineVideo::Any`]).
    #[must_use]
    pub fn page() -> Self {
        Self::over(Layout::default()).with_online_video(OnlineVideo::Any)
    }

    /// This host with `policy` for the online videos a deck names.
    #[must_use]
    pub fn with_online_video(self, policy: OnlineVideo) -> Self {
        self.with(|state| state.online = policy);
        self
    }

    /// A host whose elements stand over `layout`'s canvas. No online video plays until
    /// [`WebMedia::with_online_video`] says which may.
    #[must_use]
    pub fn over(layout: Layout) -> Self {
        let id = NEXT.with(|next| {
            let id = next.get();
            next.set(id + 1);
            id
        });
        STATES.with(|states| {
            states.borrow_mut().insert(
                id,
                State {
                    layout,
                    camera: true,
                    ..State::default()
                },
            );
        });
        WebMedia { id }
    }

    /// Moves the layer to another container, as when a show takes another element full
    /// screen.
    pub fn set_container(&self, container: Option<HtmlElement>) {
        self.with(|state| {
            state.layout.container = container;
            if let Some(layer) = state.layer.take() {
                layer.remove();
            }
            let players: Vec<HtmlElement> = state
                .players
                .values()
                .map(|p| p.element.clone())
                .chain(state.cameras.values().cloned())
                .collect();
            if players.is_empty() {
                return;
            }
            match layer_of(state) {
                Some(layer) => {
                    for element in players {
                        let _ = layer.append_child(&element);
                    }
                }
                // No place to show them in: they stop, and the camera goes off.
                None => {
                    let ids: Vec<PlayerId> = state.players.keys().cloned().collect();
                    for id in ids {
                        stop(state, &id);
                    }
                    for (_, element) in std::mem::take(&mut state.cameras) {
                        release_camera(&element);
                    }
                }
            }
        });
    }

    /// Lets a cameo show the camera, or not: the browser asks the person only when it may. A
    /// host made by [`WebMedia::page`] or [`WebMedia::over`] may.
    pub fn set_camera(&self, allowed: bool) {
        self.with(|state| {
            state.camera = allowed;
            if !allowed {
                for (_, element) in std::mem::take(&mut state.cameras) {
                    release_camera(&element);
                }
            }
        });
    }

    /// Lets the browser play sound in a few elements the show will use: called inside the
    /// action (a click, a key) that starts the show.
    pub fn prime(&self) {
        self.with(prime);
    }

    /// Tries again the plays the browser refused: called inside a person's action.
    pub fn resume(&self) {
        self.with(|state| {
            let refused = std::mem::take(&mut state.refused);
            for id in refused {
                let paused = state.players.get(&id).is_some_and(|p| p.paused);
                if paused {
                    continue;
                }
                if let Some(media) = media_of(state, &id) {
                    play(&media, &id, &state.reports);
                }
            }
        });
    }

    /// The players whose play the browser refused since the last call.
    pub fn take_blocked(&self) -> Vec<PlayerId> {
        self.with(|state| {
            let blocked = std::mem::take(&mut *state.reports.blocked.borrow_mut());
            for id in &blocked {
                state.starting.remove(id);
                state.refused.insert(id.clone());
            }
            blocked
        })
    }

    /// The players whose file the browser could not play since the last call.
    pub fn take_failed(&self) -> Vec<PlayerId> {
        self.with(|state| std::mem::take(&mut *state.reports.failed.borrow_mut()))
    }

    fn with<T: Default>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        STATES.with(|states| {
            states
                .borrow_mut()
                .get_mut(&self.id)
                .map(f)
                .unwrap_or_default()
        })
    }
}

impl Drop for WebMedia {
    fn drop(&mut self) {
        let state = STATES.with(|states| states.borrow_mut().remove(&self.id));
        if let Some(mut state) = state {
            let ids: Vec<PlayerId> = state.players.keys().cloned().collect();
            for id in ids {
                stop(&mut state, &id);
            }
            for (_, element) in std::mem::take(&mut state.cameras) {
                release_camera(&element);
            }
            for media in std::mem::take(&mut state.pool.audio)
                .into_iter()
                .chain(std::mem::take(&mut state.pool.video))
            {
                release_media(&media);
            }
            if let Some(layer) = state.layer.take() {
                layer.remove();
            }
            if let Some(url) = state.silence.take() {
                let _ = Url::revoke_object_url(&url);
            }
        }
    }
}

/// Whether the page lets a frame of `address` play over its canvas: the deck names the address, so
/// the page's policy decides, and only an https address of an origin other than the page's is ever
/// admitted. The pair of `allow-scripts` and `allow-same-origin` in [`FRAME_SANDBOX`] then gives
/// the player its own origin's rights and never the page's.
fn admitted(state: &State, address: &WebAddress) -> bool {
    let origin = web_sys::window().and_then(|w| w.location().origin().ok());
    origin.is_some_and(|origin| state.online.admits(address.as_str(), &origin))
}

impl MediaHost for WebMedia {
    fn plays_online(&self, address: &WebAddress) -> bool {
        self.with(|state| admitted(state, address))
    }

    fn command(&self, command: HostCommand) {
        let Some(document) = web_sys::window().and_then(|w| w.document()) else {
            return;
        };
        self.with(|state| run(state, &document, command));
    }

    fn ended(&self) -> Vec<PlayerId> {
        self.with(|state| std::mem::take(&mut *state.reports.ended.borrow_mut()))
    }

    fn lengths(&self) -> Vec<(PlayerId, f64)> {
        self.with(|state| std::mem::take(&mut *state.reports.lengths.borrow_mut()))
    }

    fn closed(&self) -> Vec<PlayerId> {
        self.with(|state| std::mem::take(&mut *state.reports.closed.borrow_mut()))
    }

    fn tells_begin(&self) -> bool {
        true
    }

    fn began(&self) -> Vec<PlayerId> {
        self.with(|state| {
            let moved: Vec<PlayerId> = state
                .starting
                .iter()
                .filter(|(id, from)| {
                    media_of(state, id).is_some_and(|m| (m.current_time() - **from).abs() > MOVED)
                })
                .map(|(id, _)| id.clone())
                .collect();
            for id in &moved {
                state.starting.remove(id);
            }
            let mut began = std::mem::take(&mut *state.reports.began.borrow_mut());
            began.extend(moved);
            began
        })
    }
}

fn run(state: &mut State, document: &Document, command: HostCommand) {
    match command {
        HostCommand::Start {
            id,
            file,
            kind,
            from,
            gain,
            looped,
            full_screen,
            captions,
            // A web page's show has no display of its own.
            display: _,
        } => {
            stop(state, &id);
            let how = Start {
                from,
                gain,
                looped,
                full_screen,
            };
            match start(state, document, &id, (&file, kind), &how, &captions) {
                Some(player) => {
                    state.players.insert(id.clone(), player);
                    awaited(state, id, from);
                }
                None => state.reports.closed.borrow_mut().push(id),
            }
        }
        HostCommand::Pause { id, at } => {
            if let Some(player) = state.players.get_mut(&id) {
                player.paused = true;
            }
            state.refused.remove(&id);
            state.starting.remove(&id);
            if let Some(media) = media_of(state, &id) {
                let _ = media.pause();
                media.set_current_time(at / 1000.0);
            }
        }
        HostCommand::Resume { id, from } => {
            if let Some(player) = state.players.get_mut(&id) {
                player.paused = false;
            }
            if let Some(media) = media_of(state, &id) {
                media.set_current_time(from / 1000.0);
                play(&media, &id, &state.reports);
            }
            awaited(state, id, from);
        }
        HostCommand::Seek { id, to } => {
            // A player not paused plays on from the point, also after it stopped at its file's
            // end (a repeat of its span).
            let paused = state.players.get(&id).is_some_and(|p| p.paused);
            if let Some(media) = media_of(state, &id) {
                media.set_current_time(to / 1000.0);
                if !paused {
                    play(&media, &id, &state.reports);
                }
            }
            if !paused {
                awaited(state, id, to);
            }
        }
        // A web page's show has no display of its own.
        HostCommand::Display { .. } => {}
        HostCommand::Gain { id, gain } => {
            if let Some(media) = media_of(state, &id) {
                media.set_volume(gain.clamp(0.0, 1.0));
            }
        }
        HostCommand::Stop { id } => stop(state, &id),
        HostCommand::Place { id, rect, .. } => {
            if let Some(player) = state.players.get(&id) {
                place(state, &player.element, rect, player.full_screen);
            }
        }
        HostCommand::Camera {
            slide, spid, rect, ..
        } => camera(state, document, (slide, spid), rect),
    }
}

/// The player `id` plays from `from` ms: the show hears of it once its point has moved from there, and
/// at once of an online video's, whose point is not known. A command before this one that still waits
/// is answered now, so each has its word ([`MediaHost::began`]).
fn awaited(state: &mut State, id: PlayerId, from: f64) {
    if media_of(state, &id).is_none() || state.starting.insert(id.clone(), from / 1000.0).is_some()
    {
        state.reports.began.borrow_mut().push(id);
    }
}

/// The media element of `id`'s player, when it plays a file.
fn media_of(state: &State, id: &PlayerId) -> Option<HtmlMediaElement> {
    state
        .players
        .get(id)?
        .element
        .clone()
        .dyn_into::<HtmlMediaElement>()
        .ok()
}

/// Plays `media`; a play the browser refuses for want of a person's action is reported as
/// blocked for the player `id`, and the show does not wait for it.
fn play(media: &HtmlMediaElement, id: &PlayerId, reports: &Reports) {
    let Ok(promise) = media.play() else {
        return;
    };
    let (blocked, began) = (Rc::clone(&reports.blocked), Rc::clone(&reports.began));
    let id = id.clone();
    wasm_bindgen_futures::spawn_local(async move {
        if let Err(e) = JsFuture::from(promise).await
            && refused(&e)
        {
            began.borrow_mut().push(id.clone());
            blocked.borrow_mut().push(id);
        }
    });
}

/// Whether a rejected play is the browser's refusal to play without a person's action. A play
/// cut short by a new load or a pause is no refusal.
fn refused(error: &wasm_bindgen::JsValue) -> bool {
    Reflect::get(error, &"name".into())
        .ok()
        .and_then(|name| name.as_string())
        .is_some_and(|name| name == "NotAllowedError")
}

fn stop(state: &mut State, id: &PlayerId) {
    state.refused.remove(id);
    state.starting.remove(id);
    let Some(player) = state.players.remove(id) else {
        return;
    };
    let media = player.element.clone().dyn_into::<HtmlMediaElement>().ok();
    if let Some(media) = &media {
        let _ = media.pause();
    }
    for (event, listener) in &player.listeners {
        let _ = player
            .element
            .remove_event_listener_with_callback(event, listener.as_ref().unchecked_ref());
    }
    player.element.remove();
    drop(player.blobs);
    // A media element a person's action let play stays primed for the next media.
    let Some(media) = media else {
        return;
    };
    media.set_inner_html("");
    release_media(&media);
    if state.silence.is_some() {
        media.set_loop(false);
        media.style().set_css_text("");
        let pool = match media.tag_name().as_str() {
            "VIDEO" => (&mut state.pool.video, POOL_VIDEO),
            _ => (&mut state.pool.audio, POOL_AUDIO),
        };
        if pool.0.len() < pool.1 {
            pool.0.push(media);
        }
    }
}

/// The MIME type a file of the deck plays as, by its name's extension.
fn mime(name: &str) -> &'static str {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "wmv" => "video/x-ms-wmv",
        "avi" => "video/x-msvideo",
        "m4a" => "audio/mp4",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "aac" => "audio/aac",
        "aiff" | "aif" => "audio/aiff",
        "vtt" => "text/vtt",
        _ => "application/octet-stream",
    }
}

/// The address of `file`: the one a player of `state` or one of `held` has of the same file, else a
/// new one; `None` for a file the browser cannot be handed.
fn address(state: &State, held: &[Rc<BlobAddress>], file: &MediaFile) -> Option<Address> {
    let (name, bytes) = match file {
        MediaFile::Bytes { name, bytes } => (name, bytes),
        MediaFile::Web(url) => return Some(Address::Web(url.as_str().to_owned())),
    };
    let players = state.players.values().flat_map(|player| &player.blobs);
    if let Some(blob) = held.iter().chain(players).find(|blob| blob.file == *file) {
        return Some(Address::Blob(Rc::clone(blob)));
    }
    let array = Uint8Array::from(&bytes[..]);
    let parts = Array::of1(&array);
    let options = BlobPropertyBag::new();
    options.set_type(mime(name));
    let blob = Blob::new_with_u8_array_sequence_and_options(&parts, &options).ok()?;
    Some(Address::Blob(Rc::new(BlobAddress {
        file: file.clone(),
        url: Url::create_object_url_with_blob(&blob).ok()?,
    })))
}

/// The layer of `state`, made inside its container on first use.
fn layer_of(state: &mut State) -> Option<HtmlElement> {
    if let Some(layer) = &state.layer {
        return Some(layer.clone());
    }
    let document = web_sys::window()?.document()?;
    let container = match &state.layout.container {
        Some(container) => container.clone(),
        None => document.body()?,
    };
    let layer: HtmlElement = document.create_element("div").ok()?.dyn_into().ok()?;
    layer.set_attribute("aria-hidden", "true").ok()?;
    layer.set_attribute("class", LAYER_CLASS).ok()?;
    layer
        .style()
        .set_css_text("position:static;pointer-events:none");
    container.append_child(&layer).ok()?;
    state.layer = Some(layer.clone());
    Some(layer)
}

/// A silent file of a twentieth of a second, as a blob address.
fn silence_of(state: &mut State) -> Option<String> {
    if let Some(url) = &state.silence {
        return Some(url.clone());
    }
    let samples: u32 = 400;
    let mut wav = Vec::with_capacity(44 + samples as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + samples).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&8000u32.to_le_bytes());
    wav.extend_from_slice(&8000u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&8u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&samples.to_le_bytes());
    wav.extend(std::iter::repeat_n(128u8, samples as usize));
    let array = Uint8Array::from(&wav[..]);
    let parts = Array::of1(&array);
    let options = BlobPropertyBag::new();
    options.set_type("audio/wav");
    let blob = Blob::new_with_u8_array_sequence_and_options(&parts, &options).ok()?;
    let url = Url::create_object_url_with_blob(&blob).ok()?;
    state.silence = Some(url.clone());
    Some(url)
}

/// Plays the silent file in the elements the pool lacks, which makes the browser let them
/// play later without another action of the person's.
fn prime(state: &mut State) {
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let Some(silence) = silence_of(state) else {
        return;
    };
    for (tag, want) in [("audio", POOL_AUDIO), ("video", POOL_VIDEO)] {
        loop {
            let have = match tag {
                "video" => state.pool.video.len(),
                _ => state.pool.audio.len(),
            };
            if have >= want {
                break;
            }
            let Some(element) = document
                .create_element(tag)
                .ok()
                .and_then(|e| e.dyn_into::<HtmlMediaElement>().ok())
            else {
                break;
            };
            element.set_src(&silence);
            let _ = element.set_attribute("playsinline", "");
            let _ = element.play();
            match tag {
                "video" => state.pool.video.push(element),
                _ => state.pool.audio.push(element),
            }
        }
    }
}

/// A media element for `kind`, a primed one when the pool has it.
fn element_for(
    state: &mut State,
    document: &Document,
    kind: MediaKind,
) -> Option<HtmlMediaElement> {
    let pooled = match kind {
        MediaKind::Video => state.pool.video.pop(),
        MediaKind::Audio => state.pool.audio.pop(),
    };
    match pooled {
        Some(element) => Some(element),
        None => {
            let tag = match kind {
                MediaKind::Video => "video",
                MediaKind::Audio => "audio",
            };
            document.create_element(tag).ok()?.dyn_into().ok()
        }
    }
}

fn start(
    state: &mut State,
    document: &Document,
    id: &PlayerId,
    (file, kind): (&MediaFile, MediaKind),
    how: &Start,
    captions: &[Caption],
) -> Option<Player> {
    let Start {
        from,
        gain,
        looped,
        full_screen,
    } = *how;
    let layer = layer_of(state)?;
    let source = address(state, &[], file)?;
    let mut blobs = Vec::new();
    if let Address::Blob(blob) = &source {
        blobs.push(Rc::clone(blob));
    }
    // An online video plays in a frame of its address, which takes no command but its place.
    if let MediaFile::Web(address) = file {
        if !admitted(state, address) {
            return None;
        }
        let frame = document.create_element("iframe").ok()?;
        frame.set_attribute("src", source.url()).ok()?;
        frame.set_attribute("class", FRAME_CLASS).ok()?;
        frame
            .set_attribute("allow", "autoplay; encrypted-media; picture-in-picture")
            .ok()?;
        frame.set_attribute("referrerpolicy", "no-referrer").ok()?;
        // The frame may run its player but never move the page.
        frame.set_attribute("sandbox", FRAME_SANDBOX).ok()?;
        let element: HtmlElement = frame.dyn_into().ok()?;
        place(state, &element, None, full_screen);
        layer.append_child(&element).ok()?;
        return Some(Player {
            element,
            blobs,
            full_screen,
            listeners: Vec::new(),
            paused: false,
        });
    }
    let element = element_for(state, document, kind)?;
    element.set_src(source.url());
    element.set_loop(looped);
    element.set_volume(gain.clamp(0.0, 1.0));
    element.set_attribute("playsinline", "").ok()?;
    element.set_attribute("aria-hidden", "true").ok()?;
    for (i, caption) in captions.iter().enumerate() {
        let Some(source) = address(state, &blobs, &caption.file) else {
            continue;
        };
        let track: HtmlTrackElement = document.create_element("track").ok()?.dyn_into().ok()?;
        track.set_kind("captions");
        track.set_src(source.url());
        track.set_label(&caption.label);
        if let Some(lang) = &caption.lang {
            track.set_srclang(lang);
        }
        track.set_default(i == 0);
        element.append_child(&track).ok()?;
        // Many tracks of one file hold its address once.
        if let Address::Blob(blob) = source
            && !blobs.iter().any(|held| Rc::ptr_eq(held, &blob))
        {
            blobs.push(blob);
        }
    }
    let reports = state.reports.clone();
    let tell = Rc::clone(&reports.ended);
    let who = id.clone();
    let on_end = Closure::<dyn FnMut()>::new(move || tell.borrow_mut().push(who.clone()));
    element
        .add_event_listener_with_callback("ended", on_end.as_ref().unchecked_ref())
        .ok()?;
    let tell = Rc::clone(&reports.lengths);
    let who = id.clone();
    let media = element.clone();
    let on_meta = Closure::<dyn FnMut()>::new(move || {
        let seconds = media.duration();
        if seconds.is_finite() {
            tell.borrow_mut().push((who.clone(), seconds * 1000.0));
        }
    });
    element
        .add_event_listener_with_callback("loadedmetadata", on_meta.as_ref().unchecked_ref())
        .ok()?;
    let (failed, closed) = (Rc::clone(&reports.failed), Rc::clone(&reports.closed));
    let who = id.clone();
    let on_error = Closure::<dyn FnMut()>::new(move || {
        failed.borrow_mut().push(who.clone());
        closed.borrow_mut().push(who.clone());
    });
    element
        .add_event_listener_with_callback("error", on_error.as_ref().unchecked_ref())
        .ok()?;
    let html: HtmlElement = element.clone().unchecked_into();
    place(state, &html, None, full_screen);
    layer.append_child(&html).ok()?;
    element.set_current_time(from / 1000.0);
    play(&element, id, &reports);
    // The player holds its listeners, and `stop` takes them off before they drop.
    Some(Player {
        element: html,
        blobs,
        full_screen,
        listeners: vec![
            ("ended", on_end),
            ("loadedmetadata", on_meta),
            ("error", on_error),
        ],
        paused: false,
    })
}

/// Puts `element` over `rect` of the canvas, or over the whole canvas for a video played full
/// screen, or hides it. Positions are the page's: the canvas's bounding box now plus `rect`.
fn place(state: &State, element: &HtmlElement, rect: Option<Rect>, full_screen: bool) {
    let style = element.style();
    let common =
        "position:fixed;pointer-events:none;border:0;background:#000;object-fit:contain;z-index:2";
    let canvas = state
        .layout
        .canvas
        .as_ref()
        .map(|c| c.get_bounding_client_rect());
    let css = match (rect, full_screen, canvas) {
        (Some(_), true, None) => format!("{common};left:0;top:0;width:100%;height:100%"),
        (Some(_), true, Some(c)) => format!(
            "{common};left:{}px;top:{}px;width:{}px;height:{}px",
            c.left(),
            c.top(),
            c.width(),
            c.height()
        ),
        (Some(r), false, c) => {
            let (dx, dy) = c.map_or((0.0, 0.0), |c| (c.left(), c.top()));
            format!(
                "{common};left:{}px;top:{}px;width:{}px;height:{}px",
                f64::from(r.left()) + dx,
                f64::from(r.top()) + dy,
                r.width(),
                r.height()
            )
        }
        (None, _, _) => format!("{common};display:none"),
    };
    style.set_css_text(&css);
}

/// Shows the camera's stream over `rect` for a cameo, or takes it away.
fn camera(state: &mut State, document: &Document, key: (usize, String), rect: Option<Rect>) {
    match (rect, state.cameras.get(&key)) {
        (Some(rect), Some(element)) => place(state, element, Some(rect), false),
        (Some(_), None) if !state.camera => {}
        (Some(rect), None) => {
            let Some(element) = camera_element(state, document) else {
                return;
            };
            place(state, &element, Some(rect), false);
            state.cameras.insert(key, element);
        }
        (None, _) => {
            if let Some(element) = state.cameras.remove(&key) {
                release_camera(&element);
            }
        }
    }
}

/// Turns the camera feed `element` shows off and takes the element away: every track of its
/// stream stops, so the browser's camera indicator goes out.
fn release_camera(element: &HtmlElement) {
    if let Ok(media) = element.clone().dyn_into::<HtmlMediaElement>() {
        if let Some(stream) = media.src_object() {
            for track in stream.get_tracks().iter() {
                if let Ok(track) = track.dyn_into::<MediaStreamTrack>() {
                    track.stop();
                }
            }
        }
        media.set_src_object(None);
    }
    element.remove();
}

/// Lets go of the file `media` plays: it stops, and its source goes, so the browser frees the
/// file and the blob address behind it.
fn release_media(media: &HtmlMediaElement) {
    let _ = media.pause();
    let _ = media.remove_attribute("src");
    media.load();
}

/// A video element in the layer that shows the camera's stream once the browser gives it.
fn camera_element(state: &mut State, document: &Document) -> Option<HtmlElement> {
    let layer = layer_of(state)?;
    let video: HtmlMediaElement = document.create_element("video").ok()?.dyn_into().ok()?;
    video.set_muted(true);
    video.set_autoplay(true);
    video.set_attribute("playsinline", "").ok()?;
    video.set_attribute("aria-hidden", "true").ok()?;
    let element: HtmlElement = video.clone().unchecked_into();
    layer.append_child(&element).ok()?;
    let devices = web_sys::window()?.navigator().media_devices().ok()?;
    let constraints = MediaStreamConstraints::new();
    constraints.set_video(&true.into());
    let asked = devices.get_user_media_with_constraints(&constraints).ok()?;
    wasm_bindgen_futures::spawn_local(async move {
        match JsFuture::from(asked).await {
            Ok(stream) => {
                if let Ok(stream) = stream.dyn_into::<MediaStream>() {
                    // The cameo went away while the browser asked: the camera goes off at once.
                    if !video.is_connected() {
                        for track in stream.get_tracks().iter() {
                            if let Ok(track) = track.dyn_into::<MediaStreamTrack>() {
                                track.stop();
                            }
                        }
                        return;
                    }
                    video.set_src_object(Some(&stream));
                    let _ = video.play();
                }
            }
            Err(e) => web_sys::console::warn_1(&e),
        }
    });
    Some(element)
}
