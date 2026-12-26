//! A presentation a link opens in a show (viewer.md 「연결된 프레젠테이션」): a file link or a
//! hyperlink to a `pptx` or `ppsx`, and a link to a slide of one, plays that presentation at once
//! as a show of its own, read by the viewer itself and handed to no other program; Escape or a
//! press past its end screen ends it, and the show that linked it is back on the linking slide.
//! A link inside a linked show is read beside the linked presentation; a presentation already
//! playing is not opened again; the depth is bounded; every failure is told by a dialog and
//! leaves the show as it stood.

use crate::support;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

use egui::{Event, Key, Modifiers, PointerButton, Role, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use support::link_deck::{link_package, rewrite};
use support::{Framed, common, encrypted, framed, scratch, settle, viewer_in};
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_app::opening::OpeningCore;
use typecore_app::refusal::RefusalCore;
use typecore_l10n::Language;
use typecore_panels::link_target::mounts;
use typeslides_doc::import_pptx;
use typeslides_viewer::commands::Command;
use typeslides_viewer::commands::ViewerCommand;
use typeslides_viewer::{LinkHost, View};

/// What the system was asked to open: nothing, for a presentation the show plays.
#[derive(Default)]
struct Recording(Mutex<Vec<PathBuf>>);

impl LinkHost for Recording {
    fn open(&self, file: &Path) -> io::Result<()> {
        self.0.lock().unwrap().push(file.to_path_buf());
        Ok(())
    }
}

/// The relationship of a link to `target`.
fn relationship(target: &str) -> String {
    format!(
        r#"<Relationship Id="rIdLink" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="{target}" TargetMode="External"/>"#
    )
}

/// A package whose first slide is covered by a file link to `target`.
fn file_link(target: &str) -> Vec<u8> {
    link_package(
        r#"r:id="rIdLink" action="ppaction://hlinkfile""#,
        Some(&relationship(target)),
    )
}

fn folder(name: &str) -> PathBuf {
    std::fs::canonicalize(scratch(name)).unwrap()
}

/// The show of `dir`/deck.pptx, written as `package`, on its first slide, in a window. Opens
/// go to `host`.
fn show_of(dir: &Path, package: Vec<u8>, host: &Arc<Recording>) -> Harness<'static, Framed> {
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
    h
}

/// Presses the middle of the slide, where the link covers it, and runs the window until it rests.
fn press_link(h: &mut Harness<'static, Framed>) {
    press_and_release(h);
    h.run();
}

/// The press of [`press_link`] alone, three frames.
fn press_and_release(h: &mut Harness<'static, Framed>) {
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
}

/// Steps the window until the presentation a link asked for is read and its show stands, or
/// its reading ended with a dialog.
fn until_read(h: &mut Harness<'static, Framed>) {
    let end = Instant::now() + Duration::from_secs(120);
    let ctx = h.ctx.clone();
    loop {
        h.state_mut().viewer.logic(&ctx);
        h.step();
        if !h.state().viewer.linked_reading() {
            break;
        }
        assert!(
            Instant::now() < end,
            "the linked presentation was never read"
        );
        sleep(Duration::from_millis(10));
    }
    settle(h, |s| &s.viewer);
}

fn key(h: &mut Harness<'static, Framed>, key: Key) {
    h.key_press(key);
    h.run();
}

/// A file link to a presentation plays it at once as a show of its own on its first slide, with
/// no question and nothing handed to the system; Escape ends it, and the show that linked it is
/// back on the linking slide.
#[test]
fn a_file_link_to_a_presentation_plays_it_and_escape_comes_back() {
    let dir = folder("rules-linked-file");
    std::fs::write(dir.join("other.pptx"), file_link("deck.pptx")).unwrap();
    let host = Arc::new(Recording::default());
    let mut h = show_of(&dir, file_link("other.pptx"), &host);
    press_link(&mut h);
    assert!(
        h.query_by_role(Role::Dialog).is_none(),
        "a presentation the show plays is not asked about"
    );
    until_read(&mut h);
    let viewer = &h.state().viewer;
    assert_eq!(viewer.linked_depth(), 1);
    assert_eq!(viewer.linked_name().as_deref(), Some("other.pptx"));
    assert_eq!(viewer.linked_showing(), Some(0), "its first slide");
    assert!(host.0.lock().unwrap().is_empty(), "no other program");
    key(&mut h, Key::Escape);
    let viewer = &h.state().viewer;
    assert_eq!(viewer.linked_depth(), 0, "Escape ends the linked show");
    assert_eq!(viewer.view(), View::Show, "the show that linked it goes on");
    assert_eq!(viewer.showing(), Some(0), "on the linking slide");
}

/// A hyperlink with no action to a presentation, a show file and a path into a folder below are
/// played the same way.
#[test]
fn a_hyperlink_a_show_file_and_a_folder_below_play_too() {
    for (name, attributes, target) in [
        ("plain", r#"r:id="rIdLink""#, "other.pptx"),
        (
            "ppsx",
            r#"r:id="rIdLink" action="ppaction://hlinkfile""#,
            "other.ppsx",
        ),
        (
            "below",
            r#"r:id="rIdLink" action="ppaction://hlinkfile""#,
            "sub/other.pptx",
        ),
    ] {
        let dir = folder(&format!("rules-linked-{name}"));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        let other = file_link("deck.pptx");
        for path in ["other.pptx", "other.ppsx", "sub/other.pptx"] {
            std::fs::write(dir.join(path), &other).unwrap();
        }
        let host = Arc::new(Recording::default());
        let mut h = show_of(
            &dir,
            link_package(attributes, Some(&relationship(target))),
            &host,
        );
        press_link(&mut h);
        until_read(&mut h);
        assert_eq!(h.state().viewer.linked_depth(), 1, "{name}");
        assert!(host.0.lock().unwrap().is_empty(), "{name}");
    }
}

/// A link to a slide of another presentation, by `hlinkpres` or by a `#` fragment, starts its
/// show on that slide.
#[test]
fn a_link_to_a_slide_starts_on_that_slide() {
    for (name, attributes, target) in [
        (
            "pres",
            r#"r:id="rIdLink" action="ppaction://hlinkpres?slideindex=2&amp;slidetitle=""#,
            "other.pptx",
        ),
        (
            "fragment",
            r#"r:id="rIdLink" action="ppaction://hlinkfile""#,
            "other.pptx#256,2,Columns",
        ),
    ] {
        let dir = folder(&format!("rules-linked-slide-{name}"));
        std::fs::write(dir.join("other.pptx"), file_link("deck.pptx")).unwrap();
        let host = Arc::new(Recording::default());
        let mut h = show_of(
            &dir,
            link_package(attributes, Some(&relationship(target))),
            &host,
        );
        press_link(&mut h);
        until_read(&mut h);
        // The test deck's third slide is hidden in the show: both name the second.
        assert_eq!(h.state().viewer.linked_showing(), Some(1), "{name}");
    }
}

/// The linked show played past its end screen ends, and the show that linked it is back.
#[test]
fn the_linked_show_played_to_its_end_comes_back() {
    let dir = folder("rules-linked-end");
    std::fs::write(dir.join("other.pptx"), file_link("deck.pptx")).unwrap();
    let host = Arc::new(Recording::default());
    let mut h = show_of(&dir, file_link("other.pptx"), &host);
    press_link(&mut h);
    until_read(&mut h);
    assert_eq!(h.state().viewer.linked_depth(), 1, "the linked show runs");
    // Past its three slides (the second is hidden in the show) and its end screen.
    for _ in 0..6 {
        if h.state().viewer.linked_depth() == 0 {
            break;
        }
        key(&mut h, Key::ArrowRight);
    }
    assert_eq!(h.state().viewer.linked_depth(), 0, "the linked show ended");
    assert_eq!(h.state().viewer.showing(), Some(0), "the linking slide");
}

/// A link inside a linked show is read beside the linked presentation, opens the next one over
/// it, and a third level is refused with a dialog that says why.
#[test]
fn a_link_in_a_linked_show_is_read_beside_it_and_the_depth_is_bounded() {
    let dir = folder("rules-linked-depth");
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::write(dir.join("sub/other.pptx"), file_link("third.pptx")).unwrap();
    std::fs::write(dir.join("sub/third.pptx"), file_link("fourth.pptx")).unwrap();
    std::fs::write(dir.join("sub/fourth.pptx"), file_link("deck.pptx")).unwrap();
    let host = Arc::new(Recording::default());
    let mut h = show_of(&dir, file_link("sub/other.pptx"), &host);
    press_link(&mut h);
    until_read(&mut h);
    press_link(&mut h);
    until_read(&mut h);
    assert_eq!(
        h.state().viewer.linked_depth(),
        2,
        "third.pptx beside other.pptx"
    );
    assert_eq!(
        h.state().viewer.linked_name().as_deref(),
        Some("third.pptx")
    );
    press_link(&mut h);
    until_read(&mut h);
    h.get_by_role_and_label(Role::Dialog, "프레젠테이션을 더 열 수 없습니다");
    assert_eq!(h.state().viewer.linked_depth(), 2);
}

/// A link to the presentation whose show is on screen takes it to its first slide; nothing
/// opens again.
#[test]
fn a_link_to_the_presentation_playing_goes_to_its_first_slide() {
    let dir = folder("rules-linked-self");
    let host = Arc::new(Recording::default());
    let mut h = show_of(&dir, file_link("deck.pptx"), &host);
    press_link(&mut h);
    until_read(&mut h);
    assert_eq!(h.state().viewer.linked_depth(), 0, "nothing opens again");
    assert_eq!(h.state().viewer.showing(), Some(0));
    assert!(h.query_by_role(Role::Dialog).is_none());
}

/// A presentation that is not there is told with the place looked in; one that cannot be read
/// is told with a dialog; the show stands as it was.
#[test]
fn a_missing_or_unreadable_presentation_is_told() {
    let dir = folder("rules-linked-missing");
    let host = Arc::new(Recording::default());
    let mut h = show_of(&dir, file_link("gone.pptx"), &host);
    press_link(&mut h);
    h.get_by_role_and_label(Role::Dialog, "파일을 찾을 수 없습니다");
    h.get_by_label(&dir.join("gone.pptx").display().to_string());

    let dir = folder("rules-linked-unreadable");
    std::fs::write(dir.join("broken.pptx"), b"not a package").unwrap();
    let mut h = show_of(&dir, file_link("broken.pptx"), &host);
    press_link(&mut h);
    until_read(&mut h);
    h.get_by_role_and_label(Role::Dialog, "프레젠테이션을 열 수 없습니다");
    assert_eq!(h.state().viewer.linked_depth(), 0);
    assert_eq!(h.state().viewer.view(), View::Show);
    assert!(host.0.lock().unwrap().is_empty());
}

/// A linked presentation encrypted with a password asks for it with the 「열기 암호」 dialog, and
/// plays once it is given.
#[test]
fn a_linked_presentation_with_a_password_asks_for_it() {
    let dir = folder("rules-linked-password");
    std::fs::write(
        dir.join("locked.pptx"),
        encrypted(&file_link("deck.pptx"), "tika"),
    )
    .unwrap();
    let host = Arc::new(Recording::default());
    let mut h = show_of(&dir, file_link("locked.pptx"), &host);
    press_link(&mut h);
    until_read(&mut h);
    h.get_by_role_and_label(Role::Dialog, "열기 암호");
    h.get_by_role(Role::PasswordInput).type_text("tika");
    h.run();
    h.get_by_label("열기").click();
    h.run();
    until_read(&mut h);
    assert_eq!(h.state().viewer.linked_depth(), 1);
}

/// A presentation that can hold macros, and a template, keep the guard of every other file:
/// they are not played and not opened.
#[test]
fn a_macro_presentation_is_not_played() {
    for name in ["other.pptm", "other.ppsm"] {
        let dir = folder(&format!("rules-linked-kind-{}", name.replace('.', "-")));
        std::fs::write(dir.join(name), file_link("deck.pptx")).unwrap();
        let host = Arc::new(Recording::default());
        let mut h = show_of(&dir, file_link(name), &host);
        press_link(&mut h);
        h.get_by_role_and_label(Role::Dialog, "파일을 열지 않습니다");
        assert_eq!(h.state().viewer.linked_depth(), 0, "{name}");
        assert!(host.0.lock().unwrap().is_empty(), "{name}");
    }
}

/// The show's tools act on the linked show on screen, and what its pen draws stays there: the
/// show ends without asking to keep the ink, and the presentation shown takes none.
#[test]
fn the_tools_reach_the_linked_show_and_its_ink_stays_there() {
    let dir = folder("rules-linked-ink");
    std::fs::write(dir.join("other.pptx"), file_link("deck.pptx")).unwrap();
    let host = Arc::new(Recording::default());
    let mut h = show_of(&dir, file_link("other.pptx"), &host);
    press_link(&mut h);
    until_read(&mut h);
    let ctx = h.ctx.clone();
    assert!(
        h.state_mut()
            .viewer
            .run(&ctx, Command::Product(ViewerCommand::Pen)),
        "the pen"
    );
    h.run_steps(4);
    assert!(
        h.state()
            .viewer
            .checked(Command::Product(ViewerCommand::Pen)),
        "the pen is on in the linked show"
    );
    let (from, to) = (pos2(400.0, 300.0), pos2(800.0, 500.0));
    h.event(Event::PointerMoved(from));
    h.event(Event::PointerButton {
        pos: from,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    h.step();
    for i in 1..=10 {
        let t = i as f32 / 10.0;
        h.event(Event::PointerMoved(from + (to - from) * t));
        h.step();
    }
    h.event(Event::PointerButton {
        pos: to,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    h.run();
    // Escape puts the pen down first, then ends the linked show.
    for _ in 0..3 {
        if h.state().viewer.linked_depth() == 0 {
            break;
        }
        key(&mut h, Key::Escape);
        assert!(
            h.query_by_role(Role::Dialog).is_none(),
            "no question about keeping the linked show's ink"
        );
    }
    assert_eq!(h.state().viewer.linked_depth(), 0);
    assert_eq!(h.state().viewer.view(), View::Show);
}

/// A link pressed in the reading view plays the linked presentation there too.
#[test]
fn a_link_in_the_reading_view_plays_there() {
    let dir = folder("rules-linked-reading");
    std::fs::write(dir.join("other.pptx"), file_link("deck.pptx")).unwrap();
    let host = Arc::new(Recording::default());
    let mut h = show_of(&dir, file_link("other.pptx"), &host);
    key(&mut h, Key::Escape);
    h.state_mut().viewer.go_to(0);
    h.state_mut().viewer.set_view(View::Reading);
    settle(&mut h, |s| &s.viewer);
    press_link(&mut h);
    until_read(&mut h);
    assert_eq!(h.state().viewer.linked_depth(), 1);
    assert_eq!(h.state().viewer.linked_showing(), Some(0));
    assert_eq!(h.state().viewer.view(), View::Reading);
}

/// A linked presentation is read only and stays its own: the recent list, the window's title and
/// the presentation shown are as they were once its show ended.
#[test]
fn a_linked_presentation_reaches_nothing_of_the_one_shown() {
    let dir = folder("rules-linked-isolated");
    std::fs::write(dir.join("other.pptx"), file_link("deck.pptx")).unwrap();
    let host = Arc::new(Recording::default());
    let mut h = show_of(&dir, file_link("other.pptx"), &host);
    let rows = |h: &mut Harness<'static, Framed>| {
        h.state_mut()
            .viewer
            .recent_rows()
            .iter()
            .map(|r| format!("{r:?}"))
            .collect::<Vec<_>>()
    };
    let recent = rows(&mut h);
    let title = h.state().viewer.window_title();
    let other = std::fs::read(dir.join("other.pptx")).unwrap();
    press_link(&mut h);
    until_read(&mut h);
    assert_eq!(h.state().viewer.linked_depth(), 1);
    key(&mut h, Key::Escape);
    assert_eq!(rows(&mut h), recent, "the recent list");
    assert_eq!(h.state().viewer.window_title(), title, "the title");
    assert_eq!(
        std::fs::read(dir.join("other.pptx")).unwrap(),
        other,
        "the linked file is not written"
    );
    assert_eq!(h.state().viewer.showing(), Some(0));
}

/// A link inside a linked presentation to a file the show does not play keeps the question,
/// with the path read beside the linked presentation.
#[test]
fn a_file_link_inside_a_linked_presentation_is_asked_beside_it() {
    let dir = folder("rules-linked-inner-file");
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::write(dir.join("sub/other.pptx"), file_link("report.pdf")).unwrap();
    std::fs::write(dir.join("sub/report.pdf"), b"%PDF").unwrap();
    let host = Arc::new(Recording::default());
    let mut h = show_of(&dir, file_link("sub/other.pptx"), &host);
    press_link(&mut h);
    until_read(&mut h);
    press_link(&mut h);
    h.get_by_role_and_label(Role::Dialog, "파일을 여시겠습니까?");
    h.get_by_label(&dir.join("sub/report.pdf").display().to_string());
    assert!(host.0.lock().unwrap().is_empty(), "nothing opens unasked");
}

/// A link to a web address naming a presentation is no file of this computer: it is followed as
/// the web address it is, and nothing is read for the show.
#[test]
fn a_web_address_to_a_presentation_is_not_read_for_the_show() {
    let dir = folder("rules-linked-web");
    let host = Arc::new(Recording::default());
    let mut h = show_of(&dir, file_link("https://example.com/other.pptx"), &host);
    press_link(&mut h);
    assert!(!h.state().viewer.linked_reading(), "nothing is read");
    assert_eq!(h.state().viewer.linked_depth(), 0);
    assert!(host.0.lock().unwrap().is_empty());
}

/// A presentation on a mount that is not local (an automount point, a network share) is not
/// proven to lie on this computer's own disks: it is asked about with its path, and nothing of it
/// is read before the answer. The mount is one this computer's table lists; a computer that lists
/// none has nothing to show here.
#[test]
fn a_presentation_on_a_mount_that_is_not_local_is_asked_about() {
    let Some(mount) = mounts()
        .ok()
        .and_then(|table| table.into_iter().find(|m| !m.local))
    else {
        return;
    };
    let target = mount.on.join("typeslides-not-there").join("other.pptx");
    let dir = folder("rules-linked-not-local");
    let host = Arc::new(Recording::default());
    let link = format!("file://{}", target.display());
    let mut h = show_of(&dir, file_link(&link), &host);
    press_link(&mut h);
    h.get_by_role_and_label(Role::Dialog, "파일을 여시겠습니까?");
    h.get_by_label(&target.display().to_string());
    assert!(!h.state().viewer.linked_reading());
    assert_eq!(h.state().viewer.linked_depth(), 0);
}

/// A presentation given as files (a browser page's picked folder) plays a presentation of that
/// folder its link names, built between the frames, as a page does.
#[test]
fn a_folder_given_as_files_plays_a_presentation_of_the_folder() {
    let mut files = import_pptx(&file_link("talks/other.pptx"))
        .expect("imported")
        .files;
    files.insert("talks/other.pptx".to_owned(), file_link("third.pptx"));
    files.insert("talks/third.pptx".to_owned(), file_link("other.pptx"));
    let mut viewer = viewer_in(&folder("rules-linked-folder"));
    assert!(viewer.open_files("deck", files, Some(common::app_fonts())));
    viewer.go_to(0);
    viewer.set_view(View::Show);
    let mut h = framed(viewer, Language::Korean, (1280.0, 800.0));
    settle(&mut h, |s| &s.viewer);
    let build = |h: &mut Harness<'static, Framed>| {
        let end = Instant::now() + Duration::from_secs(120);
        let ctx = h.ctx.clone();
        while h.state().viewer.linked_building() {
            assert!(
                Instant::now() < end,
                "the linked presentation was never built"
            );
            h.state_mut().viewer.logic(&ctx);
            h.step();
        }
        settle(h, |s| &s.viewer);
    };
    press_link(&mut h);
    build(&mut h);
    assert_eq!(h.state().viewer.linked_depth(), 1);
    assert_eq!(
        h.state().viewer.linked_name().as_deref(),
        Some("other.pptx")
    );
    // Its link is read beside it, in the folder below.
    press_link(&mut h);
    build(&mut h);
    assert_eq!(
        h.state().viewer.linked_name().as_deref(),
        Some("third.pptx")
    );
    key(&mut h, Key::Escape);
    key(&mut h, Key::Escape);
    assert_eq!(h.state().viewer.linked_depth(), 0);
    assert_eq!(h.state().viewer.view(), View::Show);
}

/// The show under a linked show stops where it stands: the linking slide's own time does not
/// pass while it is covered, and goes on from there once the linked show ends, as PowerPoint
/// 16.114 took a timed linking slide up.
#[test]
fn the_linking_slides_time_does_not_pass_under_a_linked_show() {
    let dir = folder("rules-linked-timed");
    std::fs::write(dir.join("other.pptx"), file_link("deck.pptx")).unwrap();
    // The linking slide moves on by itself after 3 s.
    let package = rewrite(file_link("other.pptx"), |name, data| {
        if name != "ppt/slides/slide1.xml" {
            return data;
        }
        let text = String::from_utf8(data).expect("utf-8");
        let transition = r#"<p:transition advClick="1" advTm="3000"/>"#;
        match text.find("</p:clrMapOvr>") {
            Some(at) => {
                let at = at + "</p:clrMapOvr>".len();
                format!("{}{transition}{}", &text[..at], &text[at..])
            }
            None => text.replacen("</p:sld>", &format!("{transition}</p:sld>"), 1),
        }
        .into_bytes()
    });
    let host = Arc::new(Recording::default());
    // The show starts once the window is drawn, so the slide's own time starts at the press.
    let file = dir.join("deck.pptx");
    std::fs::write(&file, package).unwrap();
    let mut viewer = viewer_in(&dir);
    viewer.set_link_host(host.clone());
    viewer.open_path(&file);
    support::opened(&mut viewer);
    viewer.go_to(0);
    let mut h = framed(viewer, Language::Korean, (1280.0, 800.0));
    settle(&mut h, |s| &s.viewer);
    h.state_mut().viewer.set_view(View::Show);
    h.step();
    press_and_release(&mut h);
    assert!(
        h.state().viewer.linked_reading() || h.state().viewer.linked_depth() == 1,
        "the press reads the linked presentation"
    );
    // The window's clock stands until the linked show is open: reading the presentation takes a
    // moment on a computer and many frames of this harness, each a quarter of a second of the
    // linking slide's time.
    let ctx = h.ctx.clone();
    let end = Instant::now() + Duration::from_secs(120);
    while h.state().viewer.linked_reading() {
        assert!(
            Instant::now() < end,
            "the linked presentation was never read"
        );
        h.state_mut().viewer.logic(&ctx);
        sleep(Duration::from_millis(10));
    }
    h.step();
    assert_eq!(h.state().viewer.linked_depth(), 1);
    assert_eq!(
        h.state().viewer.showing(),
        Some(0),
        "the linking slide is covered"
    );
    // Five seconds under the linked show: more than the linking slide's time.
    for _ in 0..20 {
        h.step();
    }
    key(&mut h, Key::Escape);
    assert_eq!(h.state().viewer.linked_depth(), 0);
    h.step();
    assert_eq!(
        h.state().viewer.showing(),
        Some(0),
        "the covered time did not pass on the linking slide"
    );
    for _ in 0..32 {
        h.step();
    }
    assert_ne!(
        h.state().viewer.showing(),
        Some(0),
        "its own time went on once it was taken up"
    );
}

/// The system's table of mounts is read at most once a show: at the first link press that needs
/// it, kept for the presses after, and let go when the show ends.
#[test]
fn the_mount_table_is_read_once_a_show() {
    let dir = folder("rules-linked-mounts");
    std::fs::write(dir.join("other.pptx"), file_link("deck.pptx")).unwrap();
    let host = Arc::new(Recording::default());
    let mut h = show_of(&dir, file_link("other.pptx"), &host);
    assert!(!h.state().viewer.mount_table_read(), "not before a press");
    press_link(&mut h);
    until_read(&mut h);
    assert!(h.state().viewer.mount_table_read(), "read at the press");
    key(&mut h, Key::Escape);
    assert!(
        h.state().viewer.mount_table_read(),
        "kept while the show runs"
    );
    key(&mut h, Key::Escape);
    assert_eq!(h.state().viewer.view(), View::Normal);
    assert!(
        !h.state().viewer.mount_table_read(),
        "let go when the show ended"
    );
}
