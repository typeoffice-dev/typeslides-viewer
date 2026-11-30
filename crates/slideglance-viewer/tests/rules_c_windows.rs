//! What the windows of one app share and what they keep apart (viewer.md 「실시간 편집 경로」
//! and 「상태의 소유와 한도」): an edit wakes the window that owns the presentation alone, the
//! decoded pictures and the installed fonts' change are the app's, and the decoded pictures are
//! keyed by what they hold.
#![cfg(not(target_arch = "wasm32"))]

mod support;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

use egui::{Context, RawInput, Rect, ViewportId, ViewportInfo, pos2, vec2};
use slideglance_font::InstalledFonts;
use slideglance_viewer::AppCore;
use slideglance_viewer::opening::OpeningCore;
use slideglance_viewer::{IMAGE_BUDGET, ImageCache, View, Viewer};
use support::live::{Live, add_picture, replace_in, write_picture};
use support::{deck_in, fonts_with, scratch};

/// One frame of the window `id` of the app's one context.
fn frame_of(ctx: &Context, id: ViewportId, v: &mut Viewer) {
    let input = RawInput {
        viewport_id: id,
        viewports: std::iter::once((id, ViewportInfo::default())).collect(),
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
        ..RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        v.logic(ui.ctx());
        v.show(ui);
    });
    output.textures_delta.clear();
}

/// Two windows of one context: an edit made to the presentation of one wakes that window's
/// viewport and no other; a change in the other's presentation does wake the other.
#[test]
fn an_edit_wakes_the_window_that_owns_the_presentation_and_no_other() {
    let dir = scratch("rules-c-windows-wake");
    let (first_deck, second_deck) = (deck_in(&dir, "first"), deck_in(&dir, "second"));
    let (first, second) = (ViewportId::ROOT, ViewportId::from_hash_of("second"));
    let ctx = Context::default();
    let woken: Arc<Mutex<Vec<ViewportId>>> = Arc::default();
    {
        let woken = Arc::clone(&woken);
        ctx.set_request_repaint_callback(move |info| woken.lock().unwrap().push(info.viewport_id));
    }
    let mut a = support::viewer_in(&dir);
    let mut b = support::viewer_in(&dir);
    a.open_path(&first_deck);
    b.open_path(&second_deck);
    let end = Instant::now() + Duration::from_secs(60);
    while a.opening_pending()
        || b.opening_pending()
        || a.presentation().is_none()
        || b.presentation().is_none()
    {
        assert!(Instant::now() < end, "the windows never opened");
        frame_of(&ctx, second, &mut b);
        frame_of(&ctx, first, &mut a);
        sleep(Duration::from_millis(5));
    }
    // Both windows run frames until their watches have said all they have to say of the copy.
    for _ in 0..30 {
        frame_of(&ctx, second, &mut b);
        frame_of(&ctx, first, &mut a);
        sleep(Duration::from_millis(20));
    }
    woken.lock().unwrap().clear();

    replace_in(
        &first_deck,
        "slides/words.tsx",
        "Costs held.",
        "Costs fell.",
    );
    let end = Instant::now() + Duration::from_secs(10);
    while !woken.lock().unwrap().contains(&first) {
        assert!(Instant::now() < end, "the owner was never woken");
        sleep(Duration::from_millis(10));
    }
    let seen = woken.lock().unwrap().clone();
    assert!(
        !seen.contains(&second),
        "the other window was asked for a frame: {seen:?}"
    );

    // The same instrument sees the other window woken by its own presentation.
    replace_in(
        &second_deck,
        "slides/words.tsx",
        "Costs held.",
        "Costs fell.",
    );
    let end = Instant::now() + Duration::from_secs(10);
    while !woken.lock().unwrap().contains(&second) {
        assert!(Instant::now() < end, "the second window was never woken");
        sleep(Duration::from_millis(10));
    }
}

/// A deck of four slides, the picture slide last, `words` set in the face the machine installs.
fn windowed(dir: &Path, name: &str, seed: u8) -> PathBuf {
    let (deck, _) = support::live::font_deck(dir, name);
    add_picture(&deck, seed, 128);
    deck
}

/// The app's installed fonts and a window over a deck of its own, all sharing `images`.
fn window(
    dir: &Path,
    name: &str,
    installed: &Arc<InstalledFonts>,
    images: &Arc<ImageCache>,
) -> Live {
    let deck = windowed(dir, name, 40);
    let images = Arc::clone(images);
    Live::build(
        deck,
        View::Sorter,
        fonts_with(Arc::clone(installed)),
        move |v| {
            v.share_images(images);
        },
    )
}

/// The decoded pictures the windows share are keyed by what the pictures hold: the same picture
/// in two windows is held once, an edit empties nothing, a changed picture enters under a new
/// key, and a change of the installed fonts redraws in every window the slides set in them and
/// no others (one event for all windows).
#[test]
fn the_shared_picture_cache_is_keyed_by_content_and_the_fonts_change_reaches_every_window() {
    assert_eq!(IMAGE_BUDGET, 256 << 20, "the app's budget");
    let dir = scratch("rules_c-windows-cache");
    let face_dir = dir.join("installed");
    std::fs::create_dir_all(&face_dir).unwrap();
    let (_, face) = support::live::font_deck(&scratch("rules-c-windows-face"), "unused");
    std::fs::copy(&face, face_dir.join("SlideglanceTest-MtxSample.ttf")).unwrap();
    let installed = Arc::new(InstalledFonts::in_directories(vec![face_dir.clone()]));
    let images = Arc::new(ImageCache::new(IMAGE_BUDGET));

    let mut a = window(&dir, "a", &installed, &images);
    let one_picture = images.bytes();
    assert!(one_picture > 0, "the picture is decoded");
    let mut b = window(&dir, "b", &installed, &images);
    assert_eq!(
        images.bytes(),
        one_picture,
        "the same picture in a second window is held once"
    );

    // An edit to a slide with no picture empties nothing and decodes nothing.
    a.edit(|root| replace_in(root, "slides/words.tsx", "Costs held.", "Costs fell."));
    assert_eq!(
        images.bytes(),
        one_picture,
        "an edit does not empty the cache"
    );

    // A changed picture is a new key: both are held.
    a.edit(|root| write_picture(root, 200, 128));
    assert_eq!(
        images.bytes(),
        2 * one_picture,
        "the changed picture enters under a key of its own"
    );

    // The installed font goes: one event, and each window draws again the slide set in it.
    let (a_before, b_before) = (a.cost(), b.cost());
    std::fs::remove_file(face_dir.join("SlideglanceTest-MtxSample.ttf")).unwrap();
    assert!(installed.refresh(), "the listing changed");
    a.viewer.installed_fonts_changed();
    b.viewer.installed_fonts_changed();
    a.draw();
    b.draw();
    let (a_after, b_after) = (a.cost(), b.cost());
    assert_eq!(
        a_after.drawn - a_before.drawn,
        1,
        "{a_before:?} {a_after:?}"
    );
    assert_eq!(
        b_after.drawn - b_before.drawn,
        1,
        "{b_before:?} {b_after:?}"
    );
    assert!(
        images.bytes() >= one_picture,
        "the cache keeps what it holds"
    );
}
