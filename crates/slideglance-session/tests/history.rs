//! Undo and redo walk one history back to the original source bytes and forward again.

mod common;

use common::{Rng, next_step, session};

#[test]
fn undoing_every_edit_gives_back_the_original_bytes_and_redoing_them_the_edited() {
    let mut s = session();
    let original = s.files().to_files().unwrap();
    let mut rng = Rng::new(3);
    for _ in 0..30 {
        next_step(&s.files().to_files().unwrap(), &mut rng, false).run(&mut s);
    }
    let edited = s.files().to_files().unwrap();
    assert_ne!(edited, original);
    let (steps, _) = s.history().depth();
    assert!(steps > 20, "{steps}: most generated steps change the files");

    let mut undone = 0;
    while s.undo().unwrap() {
        undone += 1;
    }
    assert_eq!(undone, steps);
    assert_eq!(
        s.files().to_files().unwrap(),
        original,
        "undo gives back the original bytes"
    );
    let first = s.built().cloned().unwrap();
    let fresh = session();
    assert_eq!(first.deck, fresh.built().unwrap().deck);

    while s.redo().unwrap() {}
    assert_eq!(
        s.files().to_files().unwrap(),
        edited,
        "redo gives back the edited bytes"
    );
    assert_eq!(s.history().depth(), (steps, 0));
}

#[test]
fn an_edit_is_recorded_as_the_smallest_patch() {
    let mut s = session();
    let one = String::from_utf8(s.files().read("slides/one.tsx").unwrap().to_vec()).unwrap();
    let new = one.replace("매출 증가", "매출 감소");
    s.set_file("slides/one.tsx", Some(new.into_bytes()))
        .unwrap();
    s.undo().unwrap();
    s.redo().unwrap();
    // The undo entry holds the two replaced letters, not the file.
    assert!(
        s.history().size() < 40,
        "{} bytes held for a two-letter edit",
        s.history().size()
    );
}
