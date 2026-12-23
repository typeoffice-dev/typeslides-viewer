//! A font file entering the deck folder's `fonts/`, or leaving it, on the live-editing path
//! (viewer.md 「실시간 편집 경로」 글꼴 묶음을 받음, 설치된 글꼴이 바뀜, `fonts/`에 글꼴이 들어옴):
//! only the slides whose text named the font's family are laid out and drawn again, the others
//! keep their pictures, and the build the session made is the build a full read of the folder
//! makes. The slides of the sorter stand for every slide the window draws, so the count of slides
//! drawn after an edit is the canvas's redraw set.
#![cfg(not(target_arch = "wasm32"))]

use crate::support;

use std::path::{Path, PathBuf};

use support::live::{DECK_FACE, Live, font_deck};
use typecore_session::Session;
use typeslides_session::SlidesSession;
use typeslides_viewer::{View, Viewer};

/// How many times the font arrives and leaves.
const K: usize = 6;

/// The font file's place in the deck folder.
fn in_fonts(root: &Path) -> PathBuf {
    root.join("fonts").join("TypecoreTest-MtxSample.ttf")
}

/// Puts the font file `face` in the deck folder's `fonts/`.
fn arrive(root: &Path, face: &Path) {
    std::fs::create_dir_all(root.join("fonts")).unwrap();
    std::fs::copy(face, in_fonts(root)).unwrap();
}

/// Whether the slides drawn say a face of another family drew the deck's family.
fn drawn_in_another(viewer: &Viewer) -> bool {
    viewer
        .font_report()
        .substituted
        .iter()
        .any(|s| s.requested == DECK_FACE)
}

/// The folder read in full as the viewer reads it, to compare what the session built after the
/// edits with.
fn read_in_full(root: &Path) -> Session {
    Session::view(root, Some(support::common::app_fonts())).unwrap()
}

#[test]
fn a_font_arriving_in_the_fonts_folder_draws_again_only_the_slide_that_named_its_family() {
    let dir = support::scratch("rules-d-fonts-arrival");
    let (deck, face) = font_deck(&dir, "deck");
    let mut live = Live::over(deck, View::Sorter);
    assert!(
        drawn_in_another(&live.viewer),
        "the face is drawn in another"
    );

    let arrived = live.edit(|root| arrive(root, &face));
    assert!(
        !drawn_in_another(&live.viewer),
        "the deck's own face draws the slide now"
    );
    assert_eq!(
        arrived.drawn, 1,
        "only the slide that named the family is drawn again: {arrived:?}"
    );
    assert_eq!(arrived.builds, 1, "the folder builds once: {arrived:?}");
    assert_eq!(
        arrived.transforms, 0,
        "no module is read again: {arrived:?}"
    );
    assert_eq!(
        live.viewer.session().unwrap().built().unwrap(),
        read_in_full(&live.root).built().unwrap(),
        "the incremental build is the full build"
    );

    let left = live.edit(|root| std::fs::remove_file(in_fonts(root)).unwrap());
    assert!(
        drawn_in_another(&live.viewer),
        "the face is drawn in another again"
    );
    assert_eq!((left.drawn, left.builds), (1, 1), "{left:?}");
}

/// The font arriving and leaving K times costs one slide's drawing each time and keeps no more
/// pictures than before.
#[test]
fn a_font_arriving_and_leaving_k_times_costs_one_slide_each_and_holds_no_more() {
    let dir = support::scratch("rules-d-fonts-k");
    let (deck, face) = font_deck(&dir, "deck");
    let mut live = Live::over(deck, View::Sorter);
    let pictures = live.viewer.canvas().cache().pictures();
    for k in 0..K {
        let cost = if k % 2 == 0 {
            live.edit(|root| arrive(root, &face))
        } else {
            live.edit(|root| std::fs::remove_file(in_fonts(root)).unwrap())
        };
        assert_eq!((cost.drawn, cost.builds), (1, 1), "arrival {k}: {cost:?}");
        assert_eq!(
            live.viewer.canvas().cache().pictures(),
            pictures,
            "the pictures held after arrival {k}"
        );
        assert_eq!(drawn_in_another(&live.viewer), k % 2 == 1, "arrival {k}");
    }
}
