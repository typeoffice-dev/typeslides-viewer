//! The presenter view leaves out PowerPoint's live caption and camera buttons (viewer.md 「발표자
//! 보기」): every button of the window runs a command of the table, and the table holds none
//! for either.

use slideglance_l10n::{Language, Localizer};
use slideglance_viewer::commands::COMMANDS;
use slideglance_viewer::resources;

/// The words a live caption or a camera command would carry in an id or a name.
const FORBIDDEN: [&str; 5] = ["caption", "camera", "subtitle", "자막", "카메라"];

#[test]
fn the_command_table_holds_no_live_caption_or_camera_command() {
    let mut found = Vec::new();
    for language in [Language::Korean, Language::English] {
        let l10n = Localizer::new(language, &resources());
        for spec in COMMANDS {
            let name = l10n.text(spec.label).as_str().to_lowercase();
            let id = spec.id.to_lowercase();
            for word in FORBIDDEN {
                if name.contains(word) || id.contains(word) {
                    found.push((spec.id, language, word));
                }
            }
        }
    }
    assert!(found.is_empty(), "{found:?}");
}
