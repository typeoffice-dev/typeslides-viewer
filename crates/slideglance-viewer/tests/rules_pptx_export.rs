//! 「PPTX로 내보내기」 (viewer.md): the command's icon, key and place in the phone's menu, the file
//! name's rules, and the bar that tells how an export ended.

#[path = "../../slideglance-canvas/tests/common/mod.rs"]
mod common;
mod drawn;

use drawn::texts;
use egui::{Context, Key, Rect, pos2, vec2};
use slideglance_pptx::Written;
use slideglance_session::SlidesError;
use slideglance_viewer::AppCore;
use slideglance_viewer::commands::{Command, Slot, TOOLBAR_PHONE};
use slideglance_viewer::commands::{ViewerCommand, ViewerCommands};
use slideglance_viewer::refusal::RefusalCore;
use slideglance_viewer::{PptxExportError, Viewer, pptx_download_notice, resources};
use typecore_commands::CoreCommand;
use typecore_commands::Input;
use typecore_l10n::{Language, Localizer};
use typecore_look::Icon;
use typecore_look::widgets::MessageKind;

/// The command is 「PPTX로 내보내기」 with the `arrow_export` icon and one chord, ⇧⌘S, and the
/// phone's 「더 보기」 menu lists it right after 「PDF로 내보내기」.
#[test]
fn the_command_has_its_icon_its_key_and_its_place_after_the_pdf_in_the_phones_menu() {
    let spec = Command::Product(ViewerCommand::ExportPptx).spec();
    assert_eq!(spec.command.icon(), Some(Icon::ArrowExport));
    let [Input::Chord(chord)] = spec.inputs else {
        panic!("the command has one chord");
    };
    assert!(chord.command && chord.shift && !chord.alt);
    assert_eq!(chord.key, Key::S);
    let menu: Vec<Command> = TOOLBAR_PHONE
        .iter()
        .filter_map(|slot| match slot {
            Slot::Menu(c) => Some(*c),
            _ => None,
        })
        .collect();
    let pdf = menu
        .iter()
        .position(|c| *c == Command::Core(CoreCommand::ExportPdf))
        .expect("the PDF is in the menu");
    assert_eq!(
        menu.get(pdf + 1),
        Some(&Command::Product(ViewerCommand::ExportPptx))
    );
}

/// The file is named after the presentation with no character a file name cannot hold, at most
/// 120 characters of the name, and `deck.pptx` when nothing is left.
#[test]
fn the_file_name_replaces_trims_cuts_and_falls_back() {
    let long = format!("{}.pptx", "가".repeat(130));
    let cut = format!("{}.pptx", "가".repeat(120));
    for (name, saved) in [
        ("a*b\"c<d>e|f.pptx", "a_b_c_d_e_f.pptx"),
        ("a\u{7}b.pptx", "a_b.pptx"),
        (" . 분기 . .pptx", "분기.pptx"),
        ("   .pptx", "deck.pptx"),
        (long.as_str(), cut.as_str()),
    ] {
        let mut v = Viewer::default();
        assert!(
            v.open_bytes(name, common_pptx(), Some(common::app_fonts())),
            "{name}"
        );
        assert_eq!(v.pptx_name(), saved, "{name}");
    }
}

fn common_pptx() -> Vec<u8> {
    let folder =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../slideglance-canvas/tests/deck");
    let files = slideglance_doc::read_folder(&folder).unwrap();
    slideglance_doc::export_pptx(&files, slideglance_doc::ENTRY, Some(&common::app_fonts()))
        .unwrap()
}

fn written(warnings: &[&str]) -> Written {
    Written {
        bytes: b"PK".to_vec(),
        warnings: warnings.iter().map(ToString::to_string).collect(),
    }
}

fn say(language: Language, notice: &(MessageKind, typecore_l10n::Message)) -> String {
    Localizer::new(language, &resources())
        .message(&notice.1)
        .to_string()
}

/// How an export ended is one bar: the file's name once it was downloaded, the signature warning
/// when the package lost one, the browser's refusal, and the cause when no package was made, in
/// both languages.
#[test]
fn an_export_ends_in_a_bar_that_names_the_file_the_lost_signature_or_the_cause() {
    let done = pptx_download_notice(&Ok(written(&[])), "분기.pptx", |_| true);
    assert_eq!(done.0, MessageKind::Info);
    assert_eq!(
        say(Language::Korean, &done),
        "「분기.pptx」 파일을 내려받았습니다."
    );
    assert_eq!(say(Language::English, &done), "“분기.pptx” was downloaded.");

    let signed = pptx_download_notice(&Ok(written(&["signature"])), "분기.pptx", |_| true);
    assert_eq!(signed.0, MessageKind::Warning);
    assert!(say(Language::Korean, &signed).contains("서명을 제거했습니다"));

    let refused = pptx_download_notice(&Ok(written(&[])), "분기.pptx", |_| false);
    assert_eq!(refused.0, MessageKind::Error);
    assert_eq!(
        say(Language::Korean, &refused),
        "PPTX 파일을 내려받지 못했습니다."
    );

    let mut asked = false;
    let failed = pptx_download_notice(&Err(PptxExportError::Random), "분기.pptx", |_| {
        asked = true;
        true
    });
    assert!(!asked, "no package, no download");
    assert_eq!(failed.0, MessageKind::Error);
    assert_eq!(
        say(Language::Korean, &failed),
        "프레젠테이션을 PPTX로 내보내지 못했습니다. 브라우저가 난수를 주지 않아 파일을 암호로 다시 보호하지 못했습니다."
    );
    let unverified = pptx_download_notice(
        &Err(PptxExportError::Session(SlidesError::Unverified.into())),
        "x.pptx",
        |_| true,
    );
    assert!(
        say(Language::English, &unverified)
            .starts_with("The presentation could not be exported as PPTX. ")
    );
}

/// The bar the viewer draws over the view carries the sentence and closes.
#[test]
fn the_bar_is_drawn_over_the_view() {
    let ctx = Context::default();
    let mut v = Viewer::default();
    assert!(v.open_bytes("분기.pptx", common_pptx(), Some(common::app_fonts())));
    let (kind, notice) = pptx_download_notice(&Ok(written(&[])), "분기.pptx", |_| true);
    v.tell_download(kind, notice.clone());
    let text = v.localizer().message(&notice).to_string();
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
            ..egui::RawInput::default()
        },
        |ui| v.show(ui),
    );
    output.textures_delta.clear();
    assert!(texts(&output).contains(&text), "{text}");
}
