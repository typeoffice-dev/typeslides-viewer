//! A file link of the show (viewer.md 「보기」 링크): a relative path is looked for beside the
//! presentation and asked about with its whole path before anything opens, the system's app for
//! its kind opens it once confirmed, a path that resolves elsewhere is asked about again with
//! the resolved path, and a file that is not there is told with the place that was looked in.

mod support;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use egui::{Event, Modifiers, PointerButton, Role, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use slideglance_viewer::opening::OpeningCore;
use slideglance_viewer::{LinkHost, View};
use support::link_deck::link_package;
use support::{Framed, framed, scratch, settle, viewer_in};
use typecore_l10n::Language;

/// What the system was asked to open.
#[derive(Default)]
struct Recording(Mutex<Vec<PathBuf>>);

impl LinkHost for Recording {
    fn open(&self, file: &Path) -> io::Result<()> {
        self.0.lock().unwrap().push(file.to_path_buf());
        Ok(())
    }
}

/// The show of a PPTX file in `dir` whose first slide links to `target` as a file, the link
/// pressed. Opens go to `host`.
fn pressed(dir: &Path, target: &str, host: &Arc<Recording>) -> Harness<'static, Framed> {
    let package = link_package(
        r#"r:id="rIdLink" action="ppaction://hlinkfile""#,
        Some(&format!(
            r#"<Relationship Id="rIdLink" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="{target}" TargetMode="External"/>"#
        )),
    );
    let file = dir.join("deck.pptx");
    std::fs::write(&file, package).unwrap();
    let mut viewer = viewer_in(dir);
    viewer.set_link_host(host.clone());
    viewer.open_path(&file);
    support::opened(&mut viewer);
    viewer.go_to(0);
    viewer.set_view(View::Show);
    let mut h = framed(viewer, Language::Korean, (1280.0, 800.0));
    settle(&mut h, |s| &s.viewer);
    let at = pos2(640.0, 400.0);
    h.event(Event::PointerMoved(at));
    h.step();
    for down in [true, false] {
        h.event(Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed: down,
            modifiers: Modifiers::NONE,
        });
        h.step();
    }
    h.run();
    h
}

fn folder(name: &str) -> PathBuf {
    std::fs::canonicalize(scratch(name)).unwrap()
}

/// A relative link is asked about with the whole path beside the presentation, nothing opens
/// before 「열기」, and 「열기」 opens that file in the system's app.
#[test]
fn a_relative_file_link_asks_with_its_whole_path_and_opens_on_confirmation() {
    let dir = folder("rules-links-relative");
    std::fs::create_dir_all(dir.join("data")).unwrap();
    std::fs::write(dir.join("data/report.pdf"), b"%PDF").unwrap();
    let host = Arc::new(Recording::default());
    let mut h = pressed(&dir, "data/report.pdf", &host);
    let whole = dir.join("data/report.pdf").display().to_string();
    h.get_by_role_and_label(Role::Dialog, "파일을 여시겠습니까?");
    h.get_by_label(&whole);
    assert!(
        host.0.lock().unwrap().is_empty(),
        "nothing opens before the answer"
    );
    h.get_by_label("열기").click();
    h.run();
    assert_eq!(*host.0.lock().unwrap(), vec![dir.join("data/report.pdf")]);
}

/// A link whose file resolves to another path (a symbolic link) is asked about again with the
/// resolved path, and opens only after that is confirmed.
#[cfg(unix)]
#[test]
fn a_link_that_resolves_elsewhere_asks_once_more_with_the_resolved_path() {
    let dir = folder("rules-links-resolved");
    std::fs::create_dir_all(dir.join("real")).unwrap();
    std::fs::write(dir.join("real/actual.pdf"), b"%PDF").unwrap();
    std::os::unix::fs::symlink(dir.join("real/actual.pdf"), dir.join("shortcut.pdf")).unwrap();
    let host = Arc::new(Recording::default());
    let mut h = pressed(&dir, "shortcut.pdf", &host);
    h.get_by_label(&dir.join("shortcut.pdf").display().to_string());
    h.get_by_label("열기").click();
    h.run();
    assert!(
        host.0.lock().unwrap().is_empty(),
        "the resolved path is asked about first"
    );
    h.get_by_label(&dir.join("real/actual.pdf").display().to_string());
    assert!(
        h.query_by_label(&dir.join("shortcut.pdf").display().to_string())
            .is_none(),
        "the second question names the resolved path"
    );
    h.get_by_label("열기").click();
    h.run();
    assert_eq!(*host.0.lock().unwrap(), vec![dir.join("real/actual.pdf")]);
}

/// A file that is not there is told after the question, with the place that was looked in.
#[test]
fn a_missing_file_is_told_with_the_place_that_was_looked_in() {
    let dir = folder("rules-links-missing");
    let host = Arc::new(Recording::default());
    let mut h = pressed(&dir, "gone.pdf", &host);
    h.get_by_label("열기").click();
    h.run();
    h.get_by_role_and_label(Role::Dialog, "파일을 찾을 수 없습니다");
    h.get_by_label(&dir.join("gone.pdf").display().to_string());
    assert!(host.0.lock().unwrap().is_empty());
}
