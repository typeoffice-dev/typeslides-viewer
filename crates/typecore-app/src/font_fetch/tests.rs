//! A group is fetched only once it was asked for, from the mirror the app data names, one
//! file at a time, and a cancel, a missing file and a retry end as the bar says.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::Context;

use super::{FetchFailure, FontOrigin, FontPlace, FontTransport, GroupState};
use crate::font_store::FontStore;
use typecore_apphost::app_data::Document;

/// The fetching the tests drive: nothing follows a fetch.
type FontDownloads = super::FontDownloads<()>;

/// A transport over the app font set's folder that records every address asked for and
/// answers a file it does not hold as missing; `gate` holds each part back until it is
/// opened, so a test can cancel a fetch under way.
struct Recorder {
    dir: PathBuf,
    asked: Mutex<Vec<String>>,
    parts: AtomicUsize,
    gate: Option<Arc<AtomicUsize>>,
}

impl Recorder {
    fn new(gate: Option<Arc<AtomicUsize>>) -> Self {
        Recorder {
            dir: std::env::var_os("SLIDEGLANCE_FONTS")
                .map(PathBuf::from)
                .expect("SLIDEGLANCE_FONTS names the app font set"),
            asked: Mutex::new(Vec::new()),
            parts: AtomicUsize::new(0),
            gate,
        }
    }

    fn asked(&self) -> Vec<String> {
        self.asked.lock().expect("not poisoned").clone()
    }
}

impl FontTransport for Recorder {
    fn get(&self, url: &str, part: &mut dyn FnMut(&[u8]) -> bool) -> Result<bool, FetchFailure> {
        self.asked
            .lock()
            .expect("not poisoned")
            .push(url.to_string());
        let name = url.rsplit('/').next().unwrap_or_default();
        let bytes = std::fs::read(self.dir.join(name)).map_err(|_| FetchFailure::Missing)?;
        for chunk in bytes.chunks(1 << 20) {
            if let Some(gate) = &self.gate {
                let deadline = Instant::now() + Duration::from_secs(20);
                while gate.load(Ordering::Acquire) == 0 && Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
            self.parts.fetch_add(1, Ordering::AcqRel);
            if !part(chunk) {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

/// Removes the folder the store of `store` keeps fetched files in.
fn clean(store: &FontStore) {
    if let Some(dir) = store.fetched_folder() {
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// An empty folder of its own in the system's temporary folder.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "slideglance-font-fetch-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the scratch folder is made");
    dir
}

fn downloads(name: &str, transport: Arc<Recorder>) -> (FontDownloads, FontStore) {
    let store = FontStore::desktop(None, Some(scratch(name))).expect("the lock reads");
    let mut d = FontDownloads::default();
    d.set_store(store.clone());
    d.set_transport(transport);
    let mut origin = FontOrigin {
        mirror: Some("https://fonts.example.test/set/".to_string()),
    };
    origin.bound();
    d.set_origin(origin);
    (d, store)
}

/// Polls `d` until `done` holds of it, for at most a minute.
fn poll_until(
    d: &mut FontDownloads,
    ctx: &Context,
    mut done: impl FnMut(&FontDownloads) -> bool,
) -> bool {
    let mut arrived = false;
    let deadline = Instant::now() + Duration::from_secs(60);
    while Instant::now() < deadline {
        arrived |= d.poll(ctx).arrived;
        if done(d) {
            return arrived;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("the fetch did not end in a minute");
}

#[test]
fn nothing_is_fetched_until_a_group_is_asked_for() {
    let transport = Arc::new(Recorder::new(None));
    let (mut d, store) = downloads("unasked", Arc::clone(&transport));
    let ctx = Context::default();
    for _ in 0..20 {
        let polled = d.poll(&ctx);
        assert!(!polled.arrived && polled.after.is_none());
    }
    assert!(d.missing("sans-jp"));
    assert_eq!(d.started(), 0);
    assert!(transport.asked().is_empty(), "{:?}", transport.asked());
    // A shipped group is never fetched, asked or not.
    d.fetch(["base", "sans-kr"]);
    d.poll(&ctx);
    assert_eq!(d.started(), 0);
    assert!(transport.asked().is_empty());
    assert!(!store.holds_group("sans-jp"));
    clean(&store);
}

#[test]
fn a_group_asked_for_is_fetched_from_the_mirror_and_kept() {
    let transport = Arc::new(Recorder::new(None));
    let (mut d, store) = downloads("asked", Arc::clone(&transport));
    let ctx = Context::default();
    d.fetch(["sans-jp"]);
    assert_eq!(
        d.state_of(store.group("sans-jp").expect("sans-jp")),
        GroupState::Queued
    );
    let arrived = poll_until(&mut d, &ctx, |d| !d.busy());
    assert!(arrived);
    assert_eq!(d.failure(), None);
    assert!(store.holds_group("sans-jp"));
    assert_eq!(
        d.state_of(store.group("sans-jp").expect("sans-jp")),
        GroupState::Fetched
    );
    let files = store.group("sans-jp").expect("sans-jp").files.clone();
    let expected: Vec<String> = files
        .iter()
        .map(|f| format!("https://fonts.example.test/set/{f}"))
        .collect();
    assert_eq!(transport.asked(), expected);
    assert_eq!(d.started(), 1);
    // Asking again for a group held fetches nothing.
    d.fetch(["sans-jp"]);
    d.poll(&ctx);
    assert_eq!(transport.asked().len(), files.len());
    clean(&store);
}

/// A group asked for K times over, in a row and while it is fetched, is fetched once and queued
/// once: the queue holds at most one entry a group, and a group held is not fetched again.
#[test]
fn a_group_asked_for_k_times_is_queued_and_fetched_once() {
    const K: usize = 200;
    let gate = Arc::new(AtomicUsize::new(0));
    let transport = Arc::new(Recorder::new(Some(Arc::clone(&gate))));
    let (mut d, store) = downloads("asked-k-times", Arc::clone(&transport));
    let ctx = Context::default();
    let groups = ["sans-jp", "sans-sc", "sans-tc"];
    for round in 0..K {
        d.fetch(groups);
        d.fetch(groups.iter().copied().rev());
        d.poll(&ctx);
        assert!(
            d.queue.len() <= groups.len(),
            "round {round}: {}",
            d.queue.len()
        );
    }
    // Let the fetches through, every file of every group.
    gate.store(usize::MAX / 2, Ordering::Relaxed);
    poll_until(&mut d, &ctx, |d| !d.busy());
    assert_eq!(d.started(), groups.len() as u64, "one fetch a group");
    for group in groups {
        assert!(store.holds_group(group), "{group}");
    }
    let asked = transport.asked().len();
    for _ in 0..K {
        d.fetch(groups);
        d.poll(&ctx);
    }
    assert_eq!(
        transport.asked().len(),
        asked,
        "groups held are not fetched again"
    );
    assert_eq!(d.started(), groups.len() as u64);
    clean(&store);
}

/// A transport that tells how many requests are open at once.
struct Overlap {
    inner: Recorder,
    open: AtomicUsize,
    peak: AtomicUsize,
}

impl FontTransport for Overlap {
    fn get(&self, url: &str, part: &mut dyn FnMut(&[u8]) -> bool) -> Result<bool, FetchFailure> {
        let now = self.open.fetch_add(1, Ordering::AcqRel) + 1;
        self.peak.fetch_max(now, Ordering::AcqRel);
        let end = self.inner.get(url, part);
        self.open.fetch_sub(1, Ordering::AcqRel);
        end
    }
}

/// Groups chosen together are fetched one group at a time, each group's files before the next
/// group's, and no two requests are open at once.
#[test]
fn chosen_groups_are_fetched_in_turn_one_at_a_time() {
    let transport = Arc::new(Overlap {
        inner: Recorder::new(None),
        open: AtomicUsize::new(0),
        peak: AtomicUsize::new(0),
    });
    let store = FontStore::desktop(None, Some(scratch("in-turn"))).expect("the lock reads");
    let mut d = FontDownloads::default();
    d.set_store(store.clone());
    d.set_transport(Arc::clone(&transport) as Arc<dyn FontTransport>);
    let mut origin = FontOrigin {
        mirror: Some("https://fonts.example.test/set/".to_string()),
    };
    origin.bound();
    d.set_origin(origin);
    let ctx = Context::default();
    let groups = ["sans-jp", "sans-sc", "sans-tc"];
    d.fetch(groups);
    poll_until(&mut d, &ctx, |d| !d.busy());
    assert_eq!(
        transport.peak.load(Ordering::Acquire),
        1,
        "one request at a time"
    );
    let asked = transport.inner.asked();
    let group_of = |url: &str| {
        let name = url.rsplit('/').next().unwrap_or_default();
        groups
            .iter()
            .position(|g| {
                store
                    .group(g)
                    .is_some_and(|g| g.files.iter().any(|f| f == name))
            })
            .expect("a file of a chosen group")
    };
    let order: Vec<usize> = asked.iter().map(|u| group_of(u)).collect();
    assert!(
        order.windows(2).all(|w| w[0] <= w[1]),
        "a group's files come before the next group's: {order:?}"
    );
    for group in groups {
        assert!(store.holds_group(group), "{group}");
    }
    clean(&store);
}

#[test]
fn a_cancelled_fetch_stops_and_keeps_nothing_of_the_file_under_way() {
    let gate = Arc::new(AtomicUsize::new(0));
    let transport = Arc::new(Recorder::new(Some(Arc::clone(&gate))));
    let (mut d, store) = downloads("cancel", Arc::clone(&transport));
    let ctx = Context::default();
    d.fetch(["serif-jp"]);
    d.poll(&ctx);
    assert!(
        d.progress()
            .is_some_and(|(g, _, total)| g == "serif-jp" && total > 0)
    );
    d.cancel();
    gate.store(1, Ordering::Release);
    assert!(!d.busy());
    assert!(d.progress().is_none());
    // The job stops at its next part; nothing it read is kept.
    let deadline = Instant::now() + Duration::from_secs(20);
    while transport.parts.load(Ordering::Acquire) < 1 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(100));
    assert!(!store.holds_group("serif-jp"));
    assert_eq!(store.missing_of("serif-jp").len(), 2);
    assert_eq!(d.failure(), None);
    clean(&store);
}

#[test]
fn a_file_the_mirror_lacks_fails_the_group_and_the_retry_asks_again() {
    let transport = Arc::new(Recorder::new(None));
    let (mut d, store) = downloads("missing", Arc::clone(&transport));
    let missing_dir = scratch("missing-mirror");
    // A mirror whose folder lacks the files: the recorder answers each as missing.
    let empty = Arc::new(Recorder {
        dir: missing_dir,
        asked: Mutex::new(Vec::new()),
        parts: AtomicUsize::new(0),
        gate: None,
    });
    d.set_transport(Arc::clone(&empty) as Arc<dyn FontTransport>);
    let ctx = Context::default();
    d.fetch(["sans-sc"]);
    poll_until(&mut d, &ctx, |d| !d.busy());
    assert_eq!(d.failure(), Some(("sans-sc", FetchFailure::Missing)));
    assert!(!store.holds_group("sans-sc"));
    d.set_transport(Arc::clone(&transport) as Arc<dyn FontTransport>);
    d.retry();
    assert_eq!(d.failure(), None);
    let arrived = poll_until(&mut d, &ctx, |d| !d.busy());
    assert!(arrived);
    assert!(store.holds_group("sans-sc"));
    clean(&store);
}

#[test]
fn a_mirror_that_is_not_http_is_no_mirror() {
    for (given, kept) in [
        (Some("https://m.example/f"), true),
        (Some("http://10.0.0.2/fonts"), true),
        (Some("file:///etc"), false),
        (Some("ftp://m.example"), false),
        (None, false),
    ] {
        let mut origin = FontOrigin {
            mirror: given.map(str::to_string),
        };
        origin.bound();
        assert_eq!(origin.mirror.is_some(), kept, "{given:?}");
    }
    let mut long = FontOrigin {
        mirror: Some(format!("https://{}", "a".repeat(3000))),
    };
    long.bound();
    assert_eq!(long.mirror, None);
}

/// An address of 2048 characters is a mirror and one of 2049 is none.
#[test]
fn a_mirror_address_is_kept_up_to_2048_characters() {
    let of = |len: usize| {
        let prefix = "https://";
        let mut origin = FontOrigin {
            mirror: Some(format!("{prefix}{}", "a".repeat(len - prefix.len()))),
        };
        origin.bound();
        origin.mirror.map(|m| m.len())
    };
    assert_eq!(of(2048), Some(2048));
    assert_eq!(of(2049), None);
    assert_eq!(of(100), Some(100));
}

#[test]
fn only_the_domain_of_an_address_is_told_as_a_host() {
    use super::host_of;
    for (address, host) in [
        (
            "https://raw.githubusercontent.com/notofonts/noto-cjk/Sans2.004/a.otf",
            Some("raw.githubusercontent.com"),
        ),
        (
            "http://Fonts.Example.TEST:8443/set/a.otf?x=1#y",
            Some("fonts.example.test"),
        ),
        (
            "https://user:secret@mirror.example.org/fonts",
            Some("mirror.example.org"),
        ),
        ("https://[2001:db8::1]:8443/fonts", Some("[2001:db8::1]")),
        ("ftp://fonts.example.org/a.otf", None),
        ("fonts/a.otf", None),
        ("", None),
    ] {
        assert_eq!(host_of(address).as_deref(), host, "{address}");
    }
}

/// The base address keeps the scheme, host, port and the path up to the folder, and drops the
/// file, the query, the fragment and the credentials.
#[test]
fn the_base_address_is_the_folder_and_nothing_after_or_before_it() {
    use super::base_of;
    for (address, base) in [
        (
            "https://raw.githubusercontent.com/notofonts/noto-cjk/Sans2.004/Sans/OTF/Japanese/NotoSansCJKjp-Regular.otf",
            Some(
                "https://raw.githubusercontent.com/notofonts/noto-cjk/Sans2.004/Sans/OTF/Japanese/",
            ),
        ),
        (
            "http://Fonts.Example.TEST:8443/set/a.otf?token=1#y",
            Some("http://fonts.example.test:8443/set/"),
        ),
        (
            "https://user:secret@mirror.example.org/fonts/a.otf",
            Some("https://mirror.example.org/fonts/"),
        ),
        (
            "https://mirror.example.org/a.otf",
            Some("https://mirror.example.org/"),
        ),
        ("ftp://fonts.example.org/a.otf", None),
        ("fonts/a.otf", None),
    ] {
        assert_eq!(base_of(address).as_deref(), base, "{address}");
        assert!(
            !base.is_some_and(|b| b.contains("secret") || b.contains("token") || b.contains('#')),
            "{address}"
        );
    }
}

#[test]
fn a_group_comes_from_the_base_addresses_of_its_lock_addresses_or_from_the_mirror() {
    let store = FontStore::desktop(None, Some(scratch("place"))).expect("the lock reads");
    let mut downloads = FontDownloads::default();
    downloads.set_store(store);
    assert_eq!(
        downloads.place_of("sans-jp"),
        Some(FontPlace::Lock(vec![
            "https://raw.githubusercontent.com/notofonts/noto-cjk/Sans2.004/Sans/OTF/Japanese/"
                .to_owned()
        ]))
    );
    assert_eq!(downloads.place_of("no-such-group"), None);
    downloads.set_origin(FontOrigin {
        mirror: Some("https://fonts.example.test:8443/set".to_owned()),
    });
    assert_eq!(
        downloads.place_of("sans-jp"),
        Some(FontPlace::Mirror(
            "https://fonts.example.test:8443/set/".to_owned()
        ))
    );
    downloads.set_web_place(FontPlace::Page(None));
    assert_eq!(downloads.place_of("sans-jp"), Some(FontPlace::Page(None)));
}

#[test]
fn an_address_is_resolved_against_the_page_before_its_domain_is_told() {
    use super::host_resolved;
    let page = "https://viewer.example.org/app/index.html";
    for (address, host) in [
        ("fonts/a.otf", Some("viewer.example.org")),
        ("/hosted/a.ttf", Some("viewer.example.org")),
        ("//cdn.example.net/a.ttf", Some("cdn.example.net")),
        (
            "https://Fonts.Example.Net:9000/a.ttf",
            Some("fonts.example.net"),
        ),
        ("data:font/ttf;base64,AAAA", None),
    ] {
        assert_eq!(host_resolved(address, page).as_deref(), host, "{address}");
    }
}

#[test]
fn the_web_folder_is_the_pages_server_unless_it_is_on_another_domain() {
    let page = "https://viewer.example.org/app/index.html";
    assert_eq!(
        FontPlace::of_folder("fonts/", page),
        FontPlace::Page(Some("https://viewer.example.org/app/fonts/".to_owned()))
    );
    assert_eq!(
        FontPlace::of_folder("https://viewer.example.org/cdn/fonts/", page),
        FontPlace::Page(Some("https://viewer.example.org/cdn/fonts/".to_owned()))
    );
    assert_eq!(
        FontPlace::of_folder("https://cdn.example.net/fonts/", page),
        FontPlace::Lock(vec!["https://cdn.example.net/fonts/".to_owned()])
    );
    assert_eq!(
        FontPlace::of_folder("fonts/", "file:///Users/me/index.html"),
        FontPlace::Page(None)
    );
}
