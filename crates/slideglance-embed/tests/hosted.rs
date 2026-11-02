//! A deck whose theme names a family only the hosted index carries: the host asks for the
//! family's file, the views draw again in it when it arrives, and a replaced index draws again
//! only the slides whose text names a family it touched.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::vec2;
use egui_kittest::Harness;
use slideglance_embed::{Host, PendingFace, SlideView};
use slideglance_font::{AppFonts, DirectorySource, HostedFace, HostedFonts};
use slideglance_session::Session;

/// The face the canvas crate's test deck carries in `fonts/`, whose family its theme names for
/// all of its text.
const FILE: &str = "fonts/SlideglanceTest-MtxSample.ttf";

struct Two {
    host: Host,
    views: [SlideView; 2],
}

fn deck() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../slideglance-canvas/tests/deck")
}

fn face_bytes() -> Arc<Vec<u8>> {
    Arc::new(std::fs::read(deck().join(FILE)).expect("the deck's face reads"))
}

/// The entries of the face the deck carries, named by the path it has in the deck.
fn entries() -> Vec<HostedFace> {
    HostedFace::from_font_bytes(&face_bytes(), FILE).expect("the face parses")
}

/// The deck without its own copy of the face, one view on its first slide (the title and notes
/// in the family) and one on its third (no text), over a font set that reads `hosted`.
fn two(hosted: &Arc<HostedFonts>) -> Harness<'static, Two> {
    let dir = std::env::var_os("SLIDEGLANCE_FONTS")
        .map(PathBuf::from)
        .expect("SLIDEGLANCE_FONTS names the app font set");
    let fonts = Arc::new(
        AppFonts::new(DirectorySource::new(dir))
            .expect("the font lock reads")
            .with_hosted(Arc::clone(hosted)),
    );
    let mut files = slideglance_doc::read_folder(&deck()).unwrap();
    assert!(files.remove(FILE).is_some(), "the deck carries the face");
    let mut host = Host::new(Some(fonts));
    let slides = host.open(Session::from_files(
        files,
        slideglance_doc::ENTRY,
        host.app_fonts().cloned(),
    ));
    assert_eq!(slides, 3);
    let first = host.view();
    let mut third = host.view();
    third.go_to(2);
    Harness::builder()
        .with_size(vec2(1200.0, 400.0))
        .build_ui_state(
            |ui, s: &mut Two| {
                ui.columns(2, |columns| {
                    for (column, view) in columns.iter_mut().zip(s.views.iter_mut()) {
                        view.ui(column, &mut s.host);
                    }
                });
            },
            Two {
                host,
                views: [first, third],
            },
        )
}

/// Whether the first view's slide was drawn in the hosted face.
fn drawn_in_hosted(h: &Harness<'static, Two>) -> bool {
    let s = h.state();
    let deck = Arc::clone(&s.host.session().unwrap().built().unwrap().deck);
    s.views[0].canvas.cache().fonts(&deck).any(|(_, fonts)| {
        fonts.installed.used.iter().any(|row| {
            row.requested
                .eq_ignore_ascii_case("Slideglance Test Mtx Sample")
        })
    })
}

fn drawn(h: &Harness<'static, Two>) -> [u64; 2] {
    h.state()
        .views
        .each_ref()
        .map(|v| v.canvas.cache().work().drawn)
}

#[test]
fn the_host_asks_for_the_hosted_file_once_text_names_its_family_and_draws_again_when_it_arrives() {
    let hosted = Arc::new(HostedFonts::new(entries()));
    let mut h = two(&hosted);
    assert_eq!(
        h.state().host.pending_faces(),
        vec![PendingFace::Hosted { file: FILE.into() }]
    );
    h.run();
    assert!(
        !drawn_in_hosted(&h),
        "the slide waits for the face, drawn in none"
    );

    hosted.supply(FILE, face_bytes());
    h.state_mut().host.follow_fonts();
    h.run();
    assert!(
        drawn_in_hosted(&h),
        "the arrival drew the slide in the hosted face"
    );
    assert!(h.state().host.pending_faces().is_empty());
}

#[test]
fn a_replaced_index_draws_again_only_the_views_whose_slide_names_a_family_it_touched() {
    let hosted = Arc::new(HostedFonts::new(entries()));
    hosted.supply(FILE, face_bytes());
    let mut h = two(&hosted);
    h.run();
    assert!(drawn_in_hosted(&h));
    let before = drawn(&h);
    assert!(before.iter().all(|&n| n > 0), "both views drew: {before:?}");

    // The index without the family: the first slide is drawn in another face, the third, which
    // names no text, is not drawn again.
    h.state_mut().host.set_hosted_fonts(Vec::new());
    h.run();
    let after = drawn(&h);
    assert!(after[0] > before[0], "{before:?} {after:?}");
    assert_eq!(after[1], before[1], "{before:?} {after:?}");
    assert!(
        !drawn_in_hosted(&h),
        "the slide is still drawn in the hosted face"
    );

    // The same index again changes nothing.
    h.state_mut().host.set_hosted_fonts(Vec::new());
    h.run();
    assert_eq!(drawn(&h), after);

    // The family back: the file supplied earlier is read without being asked for again.
    h.state_mut().host.set_hosted_fonts(entries());
    h.run();
    assert!(drawn_in_hosted(&h));
    assert!(h.state().host.pending_faces().is_empty());
}
