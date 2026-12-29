//! The frames of 「PDF로 내보내기」 in the mockup's 「뷰어」 group (viewer.md 「PDF로 내보내기」), each
//! drawn over the frames' presentation in the state the frame shows, and what the rows of the
//! dialog take of it; the dialog of a document variant is `frames_variants.rs`'s:
//!
//! | Frame | Snapshot |
//! | --- | --- |
//! | 「뷰어 · PDF로 내보내기」 | `export_dialog` |
//! | 「뷰어 · PDF 덮어쓰기 확인」 | `export_question` |

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use egui::{Rect, Role, pos2, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, Node};
use typecore_app::dispatch::DispatchCore;
use typecore_app::opening::OpeningCore;
use typecore_commands::CoreCommand;
use typecore_font::InstalledFonts;
use typecore_l10n::{Language, Localizer};
use typecore_look::fit::{self as pseudo, Cut};
use typecore_look::tokens::window::WINDOW_BUTTONS_WIDTH;
use typeslides_viewer::commands::Command;
use typeslides_viewer::keys::VIEWER_PDF_LOCATION;
use typeslides_viewer::resources;

use crate::support;
use crate::support::board::{self, Options, window};
use crate::support::export::RecordingHost;
use crate::support::faces::renamed;
use crate::support::{Framed, fonts_with, frame_deck, framed, scratch, settle, viewer_in};

/// The face the frame names: a family no app holds, installed on this computer alone.
const INSTALLED: &str = "Pretendard";

/// The frames' presentation at its third slide in the frames' window, the titles of its first and
/// its third slide holding letters of a face installed on this computer, and the folder it is
/// opened from and its PDF is saved in, named `folder`.
fn shown(name: &str, language: Language, folder: &str) -> (Harness<'static, Framed>, PathBuf) {
    let dir = scratch(name);
    let place = dir.join(folder);
    fs::create_dir_all(&place).unwrap();
    let deck = frame_deck(&place, "분기 보고");
    for slide in ["slide1", "slide3"] {
        let file = deck.join(format!("slides/{slide}.tsx"));
        let source = fs::read_to_string(&file).unwrap();
        let source = source
            .replace("Notes, P, Slide", "Notes, P, R, Slide")
            .replace(
                "</Title>",
                &format!("<R font={{{{ latin: \"{INSTALLED}\" }}}}> Q3</R></Title>"),
            );
        fs::write(&file, source).unwrap();
    }
    let faces = dir.join("installed");
    fs::create_dir_all(&faces).unwrap();
    let face = fs::read(deck.join("fonts/TypecoreTest-MtxSample.ttf")).unwrap();
    fs::write(faces.join("installed.ttf"), renamed(face, INSTALLED)).unwrap();

    let mut viewer = viewer_in(&dir);
    viewer.set_app_fonts(Some(fonts_with(Arc::new(InstalledFonts::in_directories(
        vec![faces],
    )))));
    viewer.set_export_host(RecordingHost::new("분기 보고", Some(&place)));
    viewer.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    viewer.open_path(&deck);
    support::opened(&mut viewer);
    viewer.go_to(2);
    let mut h = framed(viewer, language, window("뷰어 · PDF로 내보내기"));
    settle(&mut h, |s| &s.viewer);
    let report = h.state().viewer.font_report();
    assert_eq!(report.installed.len(), 1, "{report:?}");
    assert!(report.installed[0].pages.iter().eq([&0, &2]), "{report:?}");
    (h, place)
}

/// Opens the export's dialog.
fn ask(h: &mut Harness<'_, Framed>) {
    let ctx = h.ctx.clone();
    let export = Command::Core(CoreCommand::ExportPdf);
    assert!(h.state_mut().viewer.run(&ctx, export));
    h.run();
}

/// The field of the folder the file is saved in, which reads its name before the folder's.
fn location<'a>(h: &'a Harness<'_, Framed>, name: &str) -> Node<'a> {
    let start = format!("{name}: ");
    h.get_all_by_role(Role::Button)
        .find(|n| {
            n.accesskit_node()
                .label()
                .is_some_and(|label| label.starts_with(&start))
        })
        .expect("the field of the folder")
}

#[test]
fn the_dialog_names_the_file_and_its_folder_in_two_fields() {
    let frame = "뷰어 · PDF로 내보내기";
    let (mut h, _) = shown("frames-export", Language::Korean, "문서");
    ask(&mut h);
    board::hold(&mut h, frame, &Options::new());
    board::hold_dialog(&h, frame);
    let dialog = h.get_by_role(Role::Dialog).rect();
    let field = location(&h, "위치").rect();
    fills_the_row(dialog, field, "위치");
    h.snapshot("export_dialog");
}

/// The names stand 20 inside the dialog in a column of 90; the field 10 behind it ends 20 before
/// the dialog's other side, as high as the dialog's text fields.
fn fills_the_row(dialog: Rect, field: Rect, what: &str) {
    assert!(
        (field.left() - (dialog.left() + 120.0)).abs() < 1.0
            && (field.right() - (dialog.right() - 20.0)).abs() < 1.0
            && (field.height() - 25.5).abs() < 0.1,
        "{what}: {field:?} in {dialog:?}"
    );
}

#[test]
fn a_file_of_that_name_is_asked_about() {
    let frame = "뷰어 · PDF 덮어쓰기 확인";
    let (mut h, folder) = shown("frames-export-exists", Language::Korean, "문서");
    fs::write(folder.join("분기 보고.pdf"), b"the file before").unwrap();
    ask(&mut h);
    h.get_by_role_and_label(Role::Button, "내보내기").click();
    h.run();
    board::hold(&mut h, frame, &Options::new());
    board::hold_dialog(&h, frame);
    h.snapshot("export_question");
}

/// A folder's name is as long as whoever made it wrote it: the dialog and the field keep their
/// places, the field ends the name in an ellipsis and a screen reader reads it whole.
#[test]
fn a_folder_with_a_long_name_leaves_the_dialog_as_it_is() {
    let folder = "2026년 3분기 실적 보고 최종 검토본과 부서별 첨부 자료를 모아 둔 공유 폴더";
    let (mut h, _) = shown("frames-export-long", Language::Korean, folder);
    ask(&mut h);
    let dialog = h.get_by_role(Role::Dialog).rect();
    assert!((dialog.width() - 500.0).abs() < 1.0, "{dialog:?}");
    let name = format!("위치: {folder}");
    let field = h.get_by_role_and_label(Role::Button, &name).rect();
    fills_the_row(dialog, field, folder);
    let (w, height) = window("뷰어 · PDF로 내보내기");
    let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(w, height));
    let cut: Vec<(String, Cut)> = pseudo::findings(h.output(), screen)
        .into_iter()
        .map(|f| (f.text, f.cut))
        .collect();
    assert_eq!(cut, [(folder.to_owned(), Cut::Elided)]);
}

/// Whatever language names the rows, both fields end at the same place inside the dialog and
/// begin behind the names.
#[test]
fn the_rows_stay_in_their_columns_in_every_language() {
    let (w, height) = window("뷰어 · PDF로 내보내기");
    pseudo::every_language(|language| {
        let (mut h, _) = shown(&format!("frames-export-fit-{language:?}"), language, "문서");
        ask(&mut h);
        let l10n = Localizer::new(language, &resources());
        let name = l10n.text(VIEWER_PDF_LOCATION);
        let label = h.get_by_role_and_label(Role::Label, name.as_str()).rect();
        let dialog = h.get_by_role(Role::Dialog).rect();
        let field = location(&h, name.as_str()).rect();
        assert!(
            field.left() >= label.right() + 9.0
                && field.left() >= dialog.left() + 119.0
                && (field.right() - (dialog.right() - 20.0)).abs() < 1.0,
            "{language:?}: {field:?} behind {label:?} in {dialog:?}"
        );
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(w, height));
        pseudo::assert_fits(
            h.output(),
            screen,
            &format!("the export dialog, {language:?}"),
        );
    });
}
