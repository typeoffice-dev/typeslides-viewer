//! The browser's media host (viewer.md 「보기」 미디어, decision D4): the show's video and sound
//! play in HTML media elements over the canvas. A video stands over its shape's place on the
//! slide (the canvas fills the page from its top left, so the viewer's points are the page's
//! CSS pixels), a sound plays in an element that shows nothing, an online video in a frame of
//! its address, and a cameo's live feed in a video element given the camera's stream. The
//! elements let the pointer through to the canvas, which draws the media controls.
//!
//! A file of the deck is handed to its element as a blob address, revoked when the element is
//! removed. The page and its frames share one thread, so the host's elements live in this
//! thread's state and the host itself holds nothing.
//!
//! Bound: one element a media playing and one a camera feed shown, removed when they stop or
//! the show ends.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use eframe::egui::Rect;
use js_sys::{Array, Uint8Array};
use slideglance_viewer::media::{Caption, HostCommand, MediaFile, MediaHost, MediaKind, PlayerId};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Blob, BlobPropertyBag, Document, HtmlElement, HtmlMediaElement, HtmlTrackElement, MediaStream,
    MediaStreamConstraints, MediaStreamTrack, Url,
};

/// An event listener an element holds, with the event it listens to.
type Listener = (&'static str, Closure<dyn FnMut()>);

/// A player's element, the blob addresses it holds and the listeners it reports through.
struct Player {
    element: HtmlElement,
    urls: Vec<String>,
    full_screen: bool,
    listeners: Vec<Listener>,
    /// Whether the show paused it: a seek of a paused player stays paused.
    paused: bool,
}

/// What the elements report until the viewer asks: the players that reached their file's end,
/// and the lengths of the files they opened.
#[derive(Clone, Default)]
struct Reports {
    ended: Rc<RefCell<Vec<PlayerId>>>,
    lengths: Rc<RefCell<Vec<(PlayerId, f64)>>>,
}

/// How a player starts: from where in its file (ms), at which gain, repeating, over the whole
/// page.
struct Start {
    from: f64,
    gain: f64,
    looped: bool,
    full_screen: bool,
}

#[derive(Default)]
struct State {
    players: BTreeMap<PlayerId, Player>,
    cameras: BTreeMap<(usize, String), HtmlElement>,
    reports: Reports,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

/// The page's media host.
pub struct WebMedia;

impl MediaHost for WebMedia {
    fn command(&self, command: HostCommand) {
        let Some(document) = web_sys::window().and_then(|w| w.document()) else {
            return;
        };
        STATE.with(|state| run(&mut state.borrow_mut(), &document, command));
    }

    fn ended(&self) -> Vec<PlayerId> {
        STATE.with(|state| std::mem::take(&mut *state.borrow().reports.ended.borrow_mut()))
    }

    fn lengths(&self) -> Vec<(PlayerId, f64)> {
        STATE.with(|state| std::mem::take(&mut *state.borrow().reports.lengths.borrow_mut()))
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
        } => {
            stop(state, &id);
            let how = Start {
                from,
                gain,
                looped,
                full_screen,
            };
            if let Some(player) = start(
                document,
                &state.reports,
                &id,
                (&file, kind),
                &how,
                &captions,
            ) {
                state.players.insert(id, player);
            }
        }
        HostCommand::Pause { id, at } => {
            if let Some(player) = state.players.get_mut(&id) {
                player.paused = true;
            }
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
                let _ = media.play();
            }
        }
        HostCommand::Seek { id, to } => {
            // A player not paused plays on from the point, also after it stopped at its file's
            // end (a repeat of its span).
            let paused = state.players.get(&id).is_some_and(|p| p.paused);
            if let Some(media) = media_of(state, &id) {
                media.set_current_time(to / 1000.0);
                if !paused {
                    let _ = media.play();
                }
            }
        }
        HostCommand::Gain { id, gain } => {
            if let Some(media) = media_of(state, &id) {
                media.set_volume(gain.clamp(0.0, 1.0));
            }
        }
        HostCommand::Stop { id } => stop(state, &id),
        HostCommand::Place { id, rect, .. } => {
            if let Some(player) = state.players.get(&id) {
                place(&player.element, rect, player.full_screen);
            }
        }
        HostCommand::Camera {
            slide, spid, rect, ..
        } => camera(state, document, (slide, spid), rect),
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

fn stop(state: &mut State, id: &PlayerId) {
    let Some(player) = state.players.remove(id) else {
        return;
    };
    if let Ok(media) = player.element.clone().dyn_into::<HtmlMediaElement>() {
        let _ = media.pause();
    }
    for (event, listener) in &player.listeners {
        let _ = player
            .element
            .remove_event_listener_with_callback(event, listener.as_ref().unchecked_ref());
    }
    player.element.remove();
    for url in player.urls {
        let _ = Url::revoke_object_url(&url);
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

/// A blob address of `file`; `None` for a file the browser cannot be handed.
fn address(file: &MediaFile) -> Option<(String, bool)> {
    match file {
        MediaFile::Bytes { name, bytes } => {
            let array = Uint8Array::from(&bytes[..]);
            let parts = Array::of1(&array);
            let options = BlobPropertyBag::new();
            options.set_type(mime(name));
            let blob = Blob::new_with_u8_array_sequence_and_options(&parts, &options).ok()?;
            Some((Url::create_object_url_with_blob(&blob).ok()?, true))
        }
        MediaFile::Web(url) => Some((url.as_str().to_owned(), false)),
    }
}

fn start(
    document: &Document,
    reports: &Reports,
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
    let body = document.body()?;
    let (src, blob) = address(file)?;
    let mut urls = Vec::new();
    if blob {
        urls.push(src.clone());
    }
    // An online video plays in a frame of its address, which takes no command but its place.
    if let MediaFile::Web(_) = file {
        let frame = document.create_element("iframe").ok()?;
        frame.set_attribute("src", &src).ok()?;
        frame
            .set_attribute("allow", "autoplay; encrypted-media; picture-in-picture")
            .ok()?;
        frame
            .set_attribute("referrerpolicy", "strict-origin-when-cross-origin")
            .ok()?;
        // The deck names the address: the frame may run its player but never move the page.
        frame
            .set_attribute(
                "sandbox",
                "allow-scripts allow-same-origin allow-presentation",
            )
            .ok()?;
        let element: HtmlElement = frame.dyn_into().ok()?;
        place(&element, None, full_screen);
        body.append_child(&element).ok()?;
        return Some(Player {
            element,
            urls,
            full_screen,
            listeners: Vec::new(),
            paused: false,
        });
    }
    let tag = match kind {
        MediaKind::Video => "video",
        MediaKind::Audio => "audio",
    };
    let element: HtmlMediaElement = document.create_element(tag).ok()?.dyn_into().ok()?;
    element.set_src(&src);
    element.set_loop(looped);
    element.set_volume(gain.clamp(0.0, 1.0));
    element.set_attribute("playsinline", "").ok()?;
    element.set_attribute("aria-hidden", "true").ok()?;
    for (i, caption) in captions.iter().enumerate() {
        let Some((url, blob)) = address(&caption.file) else {
            continue;
        };
        if blob {
            urls.push(url.clone());
        }
        let track: HtmlTrackElement = document.create_element("track").ok()?.dyn_into().ok()?;
        track.set_kind("captions");
        track.set_src(&url);
        track.set_label(&caption.label);
        if let Some(lang) = &caption.lang {
            track.set_srclang(lang);
        }
        track.set_default(i == 0);
        element.append_child(&track).ok()?;
    }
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
    let html: HtmlElement = element.clone().unchecked_into();
    place(&html, None, full_screen);
    body.append_child(&html).ok()?;
    element.set_current_time(from / 1000.0);
    let _ = element.play();
    // The player holds its listeners, and `stop` takes them off before they drop.
    Some(Player {
        element: html,
        urls,
        full_screen,
        listeners: vec![("ended", on_end), ("loadedmetadata", on_meta)],
        paused: false,
    })
}

/// Puts `element` over `rect` of the page, or over the whole page for a video played full
/// screen, or hides it.
fn place(element: &HtmlElement, rect: Option<Rect>, full_screen: bool) {
    let style = element.style();
    let common =
        "position:fixed;pointer-events:none;border:0;background:#000;object-fit:contain;z-index:2";
    let css = match (rect, full_screen) {
        (Some(_), true) => format!("{common};left:0;top:0;width:100%;height:100%"),
        (Some(r), false) => format!(
            "{common};left:{}px;top:{}px;width:{}px;height:{}px",
            r.left(),
            r.top(),
            r.width(),
            r.height()
        ),
        (None, _) => format!("{common};display:none"),
    };
    style.set_css_text(&css);
}

/// Shows the camera's stream over `rect` for a cameo, or takes it away.
fn camera(state: &mut State, document: &Document, key: (usize, String), rect: Option<Rect>) {
    match (rect, state.cameras.get(&key)) {
        (Some(rect), Some(element)) => place(element, Some(rect), false),
        (Some(rect), None) => {
            let Some(element) = camera_element(document) else {
                return;
            };
            place(&element, Some(rect), false);
            state.cameras.insert(key, element);
        }
        (None, _) => {
            if let Some(element) = state.cameras.remove(&key) {
                if let Ok(media) = element.clone().dyn_into::<HtmlMediaElement>()
                    && let Some(stream) = media.src_object()
                {
                    let tracks = stream.get_tracks();
                    for track in tracks.iter() {
                        if let Ok(track) = track.dyn_into::<MediaStreamTrack>() {
                            track.stop();
                        }
                    }
                }
                element.remove();
            }
        }
    }
}

/// A video element in the page that shows the camera's stream once the browser gives it.
fn camera_element(document: &Document) -> Option<HtmlElement> {
    let body = document.body()?;
    let video: HtmlMediaElement = document.create_element("video").ok()?.dyn_into().ok()?;
    video.set_muted(true);
    video.set_autoplay(true);
    video.set_attribute("playsinline", "").ok()?;
    video.set_attribute("aria-hidden", "true").ok()?;
    let element: HtmlElement = video.clone().unchecked_into();
    body.append_child(&element).ok()?;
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
