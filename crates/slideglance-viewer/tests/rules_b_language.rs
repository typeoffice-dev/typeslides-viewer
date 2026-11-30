//! The UI language reaches the screens and nothing else (viewer.md 「슬라이드에 UI 언어가 쓰이는
//! 곳」): the model a presentation is built to and the PPTX it exports are the same in every UI
//! language.

#[path = "../../slideglance-canvas/tests/common/mod.rs"]
mod common;

use slideglance_doc::ENTRY;
use slideglance_viewer::AppCore;
use slideglance_viewer::Viewer;
use slideglance_viewer::refusal::RefusalCore;
use typecore_l10n::Language;

fn package() -> Vec<u8> {
    let folder =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../slideglance-canvas/tests/deck");
    let files = slideglance_doc::read_folder(&folder).unwrap();
    slideglance_doc::export_pptx(&files, ENTRY, Some(&common::app_fonts())).unwrap()
}

/// The same package opened and exported in each UI language gives the same model and the same
/// bytes.
#[test]
fn the_model_and_the_exported_pptx_are_the_same_in_every_ui_language() {
    let bytes = package();
    let mut seen: Vec<(String, Vec<u8>)> = Vec::new();
    for language in [Language::English, Language::Korean, Language::Pseudo] {
        let mut v = Viewer::default();
        v.set_language(language);
        assert!(
            v.open_bytes("분기.pptx", bytes.clone(), Some(common::app_fonts())),
            "{language:?}"
        );
        let model = format!("{:?}", v.presentation().expect("the presentation"));
        let exported = v.export_pptx().expect("the package exports").bytes;
        seen.push((model, exported));
    }
    for (model, exported) in &seen[1..] {
        assert_eq!(model, &seen[0].0, "the model follows the UI language");
        assert_eq!(exported, &seen[0].1, "the PPTX follows the UI language");
    }
}
