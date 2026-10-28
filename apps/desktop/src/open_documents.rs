//! The system's open-documents events on macOS: a presentation the Finder opens with the running
//! viewer (「다음으로 열기」, a double click, `open -a`) arrives as the application delegate's
//! `application:openURLs:`, and a press on the app's Dock icon as
//! `applicationShouldHandleReopen:hasVisibleWindows:`. winit installs its own delegate
//! (`WinitApplicationDelegate`), so the methods are added to that class, not a delegate of the
//! app's own, and winit's launch and terminate handling stays as it is. The first turns each file
//! URL into a path and queues it; the app takes the queue each frame ([`take`]) and opens the
//! paths as 「열기」 does. The second notes that the app was asked to come back with no window
//! shown ([`take_reopen`]), which opens the start page as the system's presentation app opens
//! its start gallery (viewer.md 「여러 창」).
//!
//! This module and the click-counts module are the only code of the workspace with `unsafe`:
//! it receives the system's open events and does nothing else.

use std::ffi::{CStr, c_char};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::{mem, ptr};

use eframe::egui::Context;
use objc2::ffi::class_addMethod;
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};
use objc2::sel;
use objc2_foundation::{NSArray, NSURL};

/// The class winit registers as the application's delegate.
const DELEGATE_CLASS: &CStr = c"WinitApplicationDelegate";

/// `application:openURLs:`'s Objective-C type encoding: returns void, takes the receiver, the
/// selector, the application and the array of URLs.
const OPEN_URLS_TYPES: &CStr = c"v@:@@";

/// `applicationShouldHandleReopen:hasVisibleWindows:`'s type encoding: returns `BOOL`, takes
/// the receiver, the selector, the application and a `BOOL`.
const REOPEN_TYPES: &CStr = c"c@:@c";

/// The paths the system asked to open, until the app takes them, whether it asked the app to
/// come back with no window shown, and the context whose app is woken to take them.
static QUEUE: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
static REOPEN: AtomicBool = AtomicBool::new(false);
static WAKE: OnceLock<Context> = OnceLock::new();

/// Why the event could not be received.
#[derive(Debug, PartialEq, Eq)]
pub enum InstallError {
    /// winit's delegate class is not registered yet: the event loop has not been built.
    NoDelegate,
    /// The class already answers `application:openURLs:`, so it was not replaced.
    AlreadyAnswered,
    /// The runtime refused to add the method.
    Refused,
}

/// Makes winit's application delegate answer `application:openURLs:` and
/// `applicationShouldHandleReopen:hasVisibleWindows:`, waking `ctx`'s app for each event.
/// Called once the event loop exists (from the app's creator, inside
/// `applicationDidFinishLaunching:`, before the system hands over the documents a launch was
/// asked to open).
pub fn install(ctx: &Context) -> Result<(), InstallError> {
    let _ = WAKE.set(ctx.clone());
    let class = AnyClass::get(DELEGATE_CLASS).ok_or(InstallError::NoDelegate)?;
    let selector = sel!(application:openURLs:);
    if class.responds_to(selector) {
        return Err(InstallError::AlreadyAnswered);
    }
    type OpenUrls =
        unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject, *mut NSArray<NSURL>);
    let method: OpenUrls = open_urls;
    // SAFETY: `Imp` is the untyped function pointer the runtime stores; the runtime calls it
    // with the arguments `OPEN_URLS_TYPES` declares, which are `open_urls`'s own, so the call
    // through the erased type matches the function's signature and calling convention.
    let imp: Imp = unsafe { mem::transmute::<OpenUrls, Imp>(method) };
    let class_ptr = ptr::from_ref::<AnyClass>(class).cast_mut();
    // SAFETY: `class_ptr` is a registered class the runtime returned, the selector is a valid
    // `Sel`, `imp` has the signature the encoding states, and the encoding is a NUL-terminated
    // C string that lives for the program (`'static`).
    let added = unsafe {
        class_addMethod(
            class_ptr,
            selector,
            imp,
            OPEN_URLS_TYPES.as_ptr().cast::<c_char>(),
        )
    };
    if added.as_bool() {
        install_reopen(class)
    } else {
        Err(InstallError::Refused)
    }
}

/// Adds `applicationShouldHandleReopen:hasVisibleWindows:` to winit's delegate `class`.
fn install_reopen(class: &AnyClass) -> Result<(), InstallError> {
    let selector = sel!(applicationShouldHandleReopen:hasVisibleWindows:);
    if class.responds_to(selector) {
        return Err(InstallError::AlreadyAnswered);
    }
    type Reopen = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject, Bool) -> Bool;
    let method: Reopen = reopen;
    // SAFETY: as for `application:openURLs:` below: the runtime calls the stored pointer with
    // the arguments `REOPEN_TYPES` declares, which are `reopen`'s own.
    let imp: Imp = unsafe { mem::transmute::<Reopen, Imp>(method) };
    let class_ptr = ptr::from_ref::<AnyClass>(class).cast_mut();
    // SAFETY: `class_ptr` is a registered class the runtime returned, the selector is a valid
    // `Sel`, `imp` has the signature the encoding states, and the encoding is a NUL-terminated
    // C string that lives for the program.
    let added = unsafe {
        class_addMethod(
            class_ptr,
            selector,
            imp,
            REOPEN_TYPES.as_ptr().cast::<c_char>(),
        )
    };
    if added.as_bool() {
        Ok(())
    } else {
        Err(InstallError::Refused)
    }
}

/// `applicationShouldHandleReopen:hasVisibleWindows:`: with no window shown, notes that the app
/// opens the start page and wakes it; answers `NO` either way, so the system does nothing more
/// (it would bring back a minimized window, which the app does as the user does, from the Dock's
/// own icon of that window).
unsafe extern "C-unwind" fn reopen(
    _this: *mut AnyObject,
    _cmd: Sel,
    _app: *mut AnyObject,
    visible: Bool,
) -> Bool {
    if !visible.as_bool() {
        REOPEN.store(true, Ordering::Relaxed);
        if let Some(ctx) = WAKE.get() {
            ctx.request_repaint();
        }
    }
    Bool::NO
}

/// Whether the system asked the app to come back with no window shown since the last call.
pub fn take_reopen() -> bool {
    REOPEN.swap(false, Ordering::Relaxed)
}

/// `application:openURLs:`: queues the paths of the file URLs and wakes the window.
unsafe extern "C-unwind" fn open_urls(
    _this: *mut AnyObject,
    _cmd: Sel,
    _app: *mut AnyObject,
    urls: *mut NSArray<NSURL>,
) {
    // SAFETY: AppKit calls this method with an `NSArray<NSURL *> *` that it keeps alive for the
    // call (NSApplicationDelegate, application:openURLs:); a null pointer is answered by
    // opening nothing.
    let Some(urls) = (unsafe { urls.as_ref() }) else {
        return;
    };
    let paths: Vec<PathBuf> = urls
        .iter()
        .filter_map(|url| url.absoluteString().map(|s| s.to_string()))
        .filter_map(|text| file_url_path(&text))
        .collect();
    if paths.is_empty() {
        return;
    }
    if let Ok(mut queue) = QUEUE.lock() {
        queue.extend(paths);
    }
    if let Some(ctx) = WAKE.get() {
        ctx.request_repaint();
    }
}

/// The paths the system asked to open since the last call, in the order it gave them.
pub fn take() -> Vec<PathBuf> {
    match QUEUE.lock() {
        Ok(mut queue) => mem::take(&mut *queue),
        Err(_) => Vec::new(),
    }
}

/// The local path a `file:` URL names, its percent-escapes decoded; none for another scheme, a
/// remote host or an escape that does not decode to UTF-8.
pub fn file_url_path(url: &str) -> Option<PathBuf> {
    let rest = url.strip_prefix("file://")?;
    let (host, path) = rest.split_at(rest.find('/')?);
    if !(host.is_empty() || host.eq_ignore_ascii_case("localhost")) {
        return None;
    }
    let path = path.split(['?', '#']).next().unwrap_or(path);
    let mut bytes = Vec::with_capacity(path.len());
    let mut chars = path.bytes();
    while let Some(b) = chars.next() {
        if b == b'%' {
            let hi = chars.next().and_then(hex)?;
            let lo = chars.next().and_then(hex)?;
            bytes.push(hi << 4 | lo);
        } else {
            bytes.push(b);
        }
    }
    let decoded = String::from_utf8(bytes).ok()?;
    let trimmed = match decoded.len() > 1 {
        true => decoded.trim_end_matches('/'),
        false => decoded.as_str(),
    };
    Some(PathBuf::from(trimmed))
}

/// The value of one hexadecimal digit.
fn hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::file_url_path;

    /// A file URL gives its path, percent-escapes decoded (Korean names, spaces) and a folder's
    /// trailing slash dropped; `localhost` is this machine.
    #[test]
    fn a_file_url_gives_its_decoded_path() {
        assert_eq!(
            file_url_path("file:///Users/me/Decks/%EB%B6%84%EA%B8%B0%20%EB%B3%B4%EA%B3%A0/"),
            Some(PathBuf::from("/Users/me/Decks/분기 보고"))
        );
        assert_eq!(
            file_url_path("file://localhost/tmp/%EB%A7%A4%EC%B6%9C.xlsx"),
            Some(PathBuf::from("/tmp/매출.xlsx"))
        );
        assert_eq!(
            file_url_path("file:///tmp/a%2Bb.pptx"),
            Some(PathBuf::from("/tmp/a+b.pptx"))
        );
        assert_eq!(file_url_path("file:///"), Some(PathBuf::from("/")));
    }

    /// Another scheme, a remote host, a URL with no path and a broken escape are refused.
    #[test]
    fn other_urls_are_refused() {
        assert_eq!(file_url_path("https://example.com/deck.pptx"), None);
        assert_eq!(file_url_path("file://server/share/deck.pptx"), None);
        assert_eq!(file_url_path("file://"), None);
        assert_eq!(file_url_path("file:///tmp/%E"), None);
        assert_eq!(file_url_path("file:///tmp/%ZZ"), None);
        assert_eq!(file_url_path("file:///tmp/%FF"), None);
    }
}
