//! Rules of opening and following a presentation (viewer.md 「상태와 문구」 열기, 바깥에서 바뀜).

#![cfg(not(target_arch = "wasm32"))]

mod support;
#[path = "../../typecore-look/tests/common/viewer_md.rs"]
mod viewer_md;

use std::time::{Duration, Instant};

use egui::{Context, RawInput, Rect, pos2, vec2};
use slideglance_session::PPTX_EXTENSIONS;
use slideglance_viewer::Viewer;
use support::{deck_in, scratch, viewer_in};
use typecore_app::AppCore;
use typecore_app::hosts::HostsCore;
use typecore_app::keys::VIEWER_REFRESH_UPDATED;
use typecore_app::opening::OpeningCore;

fn frame(ctx: &Context, v: &mut Viewer) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
        ..RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        v.logic(ui.ctx());
        v.show(ui);
    });
    output.textures_delta.clear();
}

fn frames_until(ctx: &Context, v: &mut Viewer, done: impl Fn(&Viewer) -> bool) {
    let end = Instant::now() + Duration::from_secs(60);
    while !done(v) {
        assert!(Instant::now() < end, "the change never came");
        frame(ctx, v);
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The notice that the file was changed and shown again stands for three seconds and is gone
/// after them, whatever the frames in between.
#[test]
fn the_notice_of_a_change_taken_stands_three_seconds() {
    let dir = scratch("rules-b-updated-for");
    let deck = deck_in(&dir, "quarterly");
    let ctx = Context::default();
    let mut v = viewer_in(&dir);
    v.open_path(&deck);
    frames_until(&ctx, &mut v, |v| !v.opening_pending());
    let file = deck.join("slides/words.tsx");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.replace("Quarterly report", "Annual report")).unwrap();
    frames_until(&ctx, &mut v, |v| v.refresh_updated());
    let bar = v.bar().expect("the information bar");
    assert_eq!(bar.message.key, VIEWER_REFRESH_UPDATED);
    let now = Instant::now();
    v.logic_at(&ctx, now + Duration::from_millis(2500));
    assert!(v.refresh_updated(), "still there before the three seconds");
    v.logic_at(&ctx, now + Duration::from_millis(3500));
    assert!(!v.refresh_updated(), "gone after them");
    assert!(
        v.bar()
            .is_none_or(|b| b.message.key != VIEWER_REFRESH_UPDATED),
        "and the bar goes with it"
    );
}

/// The open dialog offers a folder or a file of the presentation extensions viewer.md lists, and
/// nothing else: the dialog is given [`PPTX_EXTENSIONS`], which are those.
#[test]
fn the_open_dialog_is_given_the_extensions_viewer_md_lists() {
    let doc = viewer_md::viewer_md();
    let row = doc
        .lines()
        .find(|l| l.starts_with("| 여는 방법 |"))
        .expect("viewer.md's 여는 방법 row");
    let mut listed: Vec<String> = row
        .split('`')
        .filter_map(|c| c.strip_prefix('.'))
        .filter(|c| c.chars().all(|ch| ch.is_ascii_lowercase()))
        .map(str::to_owned)
        .collect();
    listed.sort();
    let mut given: Vec<String> = PPTX_EXTENSIONS.iter().map(|e| (*e).to_owned()).collect();
    given.sort();
    assert_eq!(given, listed);
}

mod repair {
    use std::path::{Path, PathBuf};

    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use slideglance_viewer::{keys, resources};
    use typecore_l10n::{Language, Localizer};

    use super::support::{self, Framed, damaged_pptx_in, framed, scratch, viewer_in};
    use typecore_app::opening::OpeningCore;

    const WINDOW: (f32, f32) = (1280.0, 800.0);

    /// A viewer asked to open a damaged file, run until it asks to repair it.
    fn asked(dir: &Path) -> (Harness<'static, Framed>, PathBuf) {
        let file = damaged_pptx_in(dir, "2026 사업계획.pptx");
        let mut viewer = viewer_in(dir);
        viewer.open_path(&file);
        support::opened(&mut viewer);
        (framed(viewer, Language::Korean, WINDOW), file)
    }

    fn press(h: &mut Harness<'static, Framed>, key: typecore_l10n::Key) {
        let label = Localizer::new(Language::Korean, &resources()).text(key);
        h.query_all_by_label(label.as_str())
            .last()
            .expect("the dialog's button")
            .click();
        h.run();
        support::opened(&mut h.state_mut().viewer);
        h.run();
    }

    /// 「취소」 and 「복구」 leave the file as it is.
    #[test]
    fn neither_answer_to_the_repair_question_changes_the_file() {
        let dir = scratch("rules-b-repair-again");
        let (mut h, file) = asked(&dir);
        let before = std::fs::read(&file).unwrap();
        press(&mut h, keys::VIEWER_REPAIR_CANCEL);
        assert_eq!(
            std::fs::read(&file).unwrap(),
            before,
            "cancelled: unchanged"
        );
        let (mut h, file) = asked(&scratch("rules-b-repair-again-2"));
        let before = std::fs::read(&file).unwrap();
        press(&mut h, keys::VIEWER_REPAIR_DO);
        assert_eq!(std::fs::read(&file).unwrap(), before, "repaired: unchanged");
        assert_eq!(support::slides(&h.state().viewer), 3);
    }
}

/// A slide taken out of the deck from outside while it is the one shown: the viewer moves to the
/// slide before it, and the slides left stay as they were.
#[test]
fn the_slide_shown_being_deleted_the_slide_before_it_is_shown() {
    let dir = scratch("rules-b-slide-deleted");
    let deck = deck_in(&dir, "quarterly");
    let ctx = Context::default();
    let mut v = viewer_in(&dir);
    v.open_path(&deck);
    frames_until(&ctx, &mut v, |v| !v.opening_pending());
    let slides = support::slides(&v);
    assert!(slides >= 3);
    v.go_to(1);
    let entry = deck.join("deck.tsx");
    let text = std::fs::read_to_string(&entry).unwrap();
    assert!(text.contains("<Columns />"));
    std::fs::write(
        &entry,
        text.replace("    <Columns />\n", "")
            .replace("import Columns from \"./slides/columns\";\n", ""),
    )
    .unwrap();
    frames_until(&ctx, &mut v, |v| support::slides(v) == slides - 1);
    assert_eq!(v.slide(), 0, "the slide before the one deleted is shown");
}
