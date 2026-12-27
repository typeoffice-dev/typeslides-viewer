//! The app font set a session builds with, changed while the document is open (「컴퓨터에 설치된
//! 글꼴 사용」 turned on or off): one full build with the new set and no step of the history, and
//! every edit after it equal to the full build with that set.

use crate::common;

use std::path::PathBuf;
use std::sync::Arc;

use common::{Rng, compare_with, deck_files, next_step};
use typecore_font::env::FONTS;
use typecore_font::{AppFonts, DirectorySource};
use typecore_session::Session;
use typeslides_doc::ENTRY;
use typeslides_session::SlidesSession;

const STEPS: usize = 20;

fn fonts() -> Arc<AppFonts> {
    let dir = FONTS
        .get()
        .map(PathBuf::from)
        .expect("TYPECORE_FONTS names the app fonts");
    Arc::new(AppFonts::checked(DirectorySource::new(dir)).expect("the app fonts read a face"))
}

#[test]
fn a_font_set_given_later_builds_as_a_session_opened_with_it() {
    let fonts = fonts();
    let mut s = Session::from_files(deck_files(), ENTRY, None);
    let (builds, steps) = (s.work().builds, s.history().depth());
    s.set_fonts(Some(Arc::clone(&fonts)));
    let opened = Session::from_files(deck_files(), ENTRY, Some(Arc::clone(&fonts)));
    assert_eq!(s.built(), opened.built());
    assert_eq!(s.work().builds, builds + 1);
    assert_eq!(s.history().depth(), steps);

    // The set it holds already changes nothing.
    s.set_fonts(Some(fonts));
    assert_eq!(s.work().builds, builds + 1);
}

#[test]
fn every_edit_after_a_new_font_set_equals_the_full_build_with_it() {
    let fonts = fonts();
    let mut s = Session::from_files(deck_files(), ENTRY, None);
    s.set_fonts(Some(Arc::clone(&fonts)));
    let mut rng = Rng::new(7);
    for i in 0..STEPS {
        let step = next_step(&s.files().to_files().unwrap(), &mut rng, true);
        step.run(&mut s);
        if let Err(why) = compare_with(&s, Some(&fonts)) {
            panic!("step {i} {step:?}: {why}");
        }
    }
}
