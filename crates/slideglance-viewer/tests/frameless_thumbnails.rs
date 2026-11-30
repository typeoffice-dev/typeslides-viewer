//! The thumbnails a frameless viewer hands a host: the pixels of a slide at a width, asked for
//! and answered in the viewer's frames, drawn one a still frame by the order of their priority.

#[path = "../../typecore-look/tests/common/pseudo.rs"]
mod pseudo;
mod support;

use egui::{Rect, pos2, vec2};
use slideglance_viewer::Viewer;
use slideglance_viewer::frameless::{Thumbnail, ThumbnailError};
use slideglance_viewer::opening::OpeningCore;
use support::{Framed, deck_in, framed, scratch, viewer_in};
use typecore_l10n::Language;

type Answers = Vec<(u64, Result<Thumbnail, ThumbnailError>)>;

/// A frameless viewer of the canvas's test deck, drawn in a window.
fn window(name: &str) -> egui_kittest::Harness<'static, Framed> {
    window_in(name, Language::English)
}

/// [`window`] in `language`.
fn window_in(name: &str, language: Language) -> egui_kittest::Harness<'static, Framed> {
    let dir = scratch(name);
    let mut v = viewer_in(&dir);
    v.set_frameless(true);
    v.open_path(&deck_in(&dir, "분기 보고"));
    support::opened(&mut v);
    framed(v, language, (800.0, 450.0))
}

/// Steps the window until `n` answers came, taking them in the order they came.
fn answers(h: &mut egui_kittest::Harness<'static, Framed>, n: usize) -> Answers {
    let mut out = Vec::new();
    for _ in 0..400 {
        h.step();
        // The drawing threads of the cache run in real time, not in the harness's steps.
        std::thread::sleep(std::time::Duration::from_millis(15));
        out.extend(h.state_mut().viewer.take_thumbnails());
        if out.len() >= n {
            return out;
        }
    }
    panic!("{} of {n} answers", out.len());
}

fn viewer<'h>(h: &'h mut egui_kittest::Harness<'static, Framed>) -> &'h mut Viewer {
    &mut h.state_mut().viewer
}

#[test]
fn a_thumbnail_is_the_slide_drawn_at_the_width_asked() {
    let mut h = window("thumbs-width");
    let token = viewer(&mut h).request_thumbnail(0, 240, 0).unwrap();
    let got = answers(&mut h, 1);
    assert_eq!(got[0].0, token);
    let thumb = got[0].1.as_ref().unwrap();
    assert_eq!((thumb.index, thumb.key.as_str()), (0, "words"));
    assert_eq!(thumb.pixels.width, 240);
    assert!(thumb.pixels.height > 0 && thumb.pixels.height < 240);
    assert_eq!(
        thumb.pixels.rgba.len(),
        thumb.pixels.width * thumb.pixels.height * 4
    );
    assert!(
        thumb
            .pixels
            .rgba
            .chunks(4)
            .any(|p| p[..3] != [255, 255, 255]),
        "the slide's words are drawn"
    );
}

/// Answering a thumbnail request draws nothing the frame has to hold: the window stays whole in
/// every language while the slides are drawn for the host.
#[test]
fn the_window_fits_in_every_language_while_thumbnails_are_drawn() {
    let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 450.0));
    pseudo::every_language(|language| {
        let mut h = window_in(&format!("thumbs-fits-{language:?}"), language);
        viewer(&mut h).request_thumbnail(0, 240, 0).unwrap();
        answers(&mut h, 1);
        pseudo::assert_fits(h.output(), screen, &format!("thumbnails, {language:?}"));
    });
}

#[test]
fn requests_that_cannot_be_made_say_why() {
    let mut h = window("thumbs-refused");
    let v = viewer(&mut h);
    assert_eq!(
        v.request_thumbnail(0, 0, 0),
        Err(ThumbnailError::BadWidth(0))
    );
    assert_eq!(
        v.request_thumbnail(0, 5000, 0),
        Err(ThumbnailError::BadWidth(5000))
    );
    assert_eq!(
        v.request_thumbnail(9, 100, 0),
        Err(ThumbnailError::NoSlide(9))
    );
    assert_eq!(ThumbnailError::NoSlide(9).code(), "no-slide");
    let mut none = Viewer::default();
    none.set_frameless(true);
    assert_eq!(
        none.request_thumbnail(0, 100, 0),
        Err(ThumbnailError::NoDeck)
    );
}

#[test]
fn the_lowest_priority_is_drawn_first_and_a_cancelled_request_answers_cancelled() {
    let mut h = window("thumbs-order");
    let (late, early, dropped) = {
        let v = viewer(&mut h);
        (
            v.request_thumbnail(0, 120, 5).unwrap(),
            v.request_thumbnail(1, 120, 0).unwrap(),
            v.request_thumbnail(2, 120, 0).unwrap(),
        )
    };
    assert!(viewer(&mut h).cancel_thumbnail(dropped));
    assert!(!viewer(&mut h).cancel_thumbnail(dropped));
    let got = answers(&mut h, 3);
    let order: Vec<u64> = got.iter().map(|(t, _)| *t).collect();
    assert_eq!(order, vec![dropped, early, late], "{order:?}");
    assert_eq!(got[0].1, Err(ThumbnailError::Cancelled));
    assert!(got[1].1.is_ok() && got[2].1.is_ok());
    assert_eq!(viewer(&mut h).thumbnails_waiting(), 0);
}

#[test]
fn a_slide_asked_for_again_is_answered_at_once() {
    let mut h = window("thumbs-again");
    viewer(&mut h).request_thumbnail(0, 200, 0).unwrap();
    answers(&mut h, 1);
    let token = viewer(&mut h).request_thumbnail(0, 200, 0).unwrap();
    let got = viewer(&mut h).take_thumbnails();
    assert_eq!(got.len(), 1, "answered at once");
    assert_eq!(got[0].0, token);
}

#[test]
fn opening_another_presentation_ends_the_requests_that_wait() {
    let mut h = window("thumbs-superseded");
    let token = viewer(&mut h).request_thumbnail(0, 300, 0).unwrap();
    let dir = scratch("thumbs-superseded-other");
    let path = deck_in(&dir, "다른 덱");
    viewer(&mut h).open_path(&path);
    support::opened(viewer(&mut h));
    let got = viewer(&mut h).take_thumbnails();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].0, token);
    assert_eq!(got[0].1, Err(ThumbnailError::Superseded));
}

#[test]
fn a_host_that_asks_for_thousands_is_told_to_wait() {
    let mut h = window("thumbs-busy");
    let v = viewer(&mut h);
    let mut asked = 0;
    let refused = loop {
        match v.request_thumbnail(0, 200, 0) {
            Ok(_) => asked += 1,
            Err(e) => break e,
        }
        assert!(
            asked <= typecore_canvas::MAX_PIXEL_REQUESTS,
            "a queue without a bound"
        );
    };
    assert_eq!(refused, ThumbnailError::Busy);
    assert_eq!(refused.code(), "busy");
    assert_eq!(asked, typecore_canvas::MAX_PIXEL_REQUESTS);
}

#[test]
fn answers_a_host_never_takes_count_against_its_requests_k_times() {
    use typecore_canvas::MAX_PIXEL_REQUESTS;
    let mut h = window("thumbs-untaken");
    viewer(&mut h).request_thumbnail(0, 200, 0).unwrap();
    answers(&mut h, 1);
    // The slide is kept now: each ask is answered at once, and the host takes none.
    for round in 0..3 {
        let mut asked = 0;
        for _ in 0..(2 * MAX_PIXEL_REQUESTS) {
            match viewer(&mut h).request_thumbnail(0, 200, 0) {
                Ok(_) => asked += 1,
                Err(e) => assert_eq!(e, ThumbnailError::Busy),
            }
        }
        assert_eq!(
            asked, MAX_PIXEL_REQUESTS,
            "round {round}: the answers held stopped it"
        );
        assert_eq!(viewer(&mut h).take_thumbnails().len(), MAX_PIXEL_REQUESTS);
    }
}

/// A frameless viewer of the test deck with the slide size `width` by `height` (a TSX length).
fn shaped(name: &str, width: &str, height: &str) -> egui_kittest::Harness<'static, Framed> {
    let dir = scratch(name);
    let deck = deck_in(&dir, "분기 보고");
    let entry = deck.join("deck.tsx");
    let source = std::fs::read_to_string(&entry).unwrap();
    let shaped = source.replace(
        "width: \"33.867cm\", height: \"19.05cm\"",
        &format!("width: \"{width}\", height: \"{height}\""),
    );
    assert_ne!(shaped, source, "the slide size was found");
    std::fs::write(&entry, shaped).unwrap();
    let mut v = viewer_in(&dir);
    v.set_frameless(true);
    v.open_path(&deck);
    support::opened(&mut v);
    framed(v, Language::English, (800.0, 450.0))
}

#[test]
fn a_slide_of_the_most_extreme_shape_pptx_allows_is_drawn_within_the_limits() {
    use typecore_canvas::{MAX_PIXELS_AREA, MAX_PIXELS_SIDE};
    // p:sldSz holds each side between 914400 and 51206400 EMU: 1 inch and 56 inches.
    for (name, width, height) in [("tall", "1in", "56in"), ("wide", "56in", "1in")] {
        let mut h = shaped(&format!("thumbs-{name}"), width, height);
        let token = viewer(&mut h)
            .request_thumbnail(0, MAX_PIXELS_SIDE, 0)
            .unwrap();
        let got = answers(&mut h, 1);
        assert_eq!(got[0].0, token);
        let p = &got[0].1.as_ref().unwrap().pixels;
        assert!(
            p.width >= 1 && p.width <= MAX_PIXELS_SIDE,
            "{name}: {}",
            p.width
        );
        assert!(
            p.height >= 1 && p.height <= MAX_PIXELS_SIDE,
            "{name}: {}",
            p.height
        );
        assert!(p.width * p.height <= MAX_PIXELS_AREA, "{name}");
        assert_eq!(p.rgba.len(), p.width * p.height * 4);
    }
}
