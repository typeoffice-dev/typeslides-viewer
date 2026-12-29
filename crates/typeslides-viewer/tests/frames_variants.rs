//! Document variants (viewer.md 「문서 변형」): a presentation with variants gets the variant bar
//! under the toolbar, a pick builds the whole presentation in the combination picked for this
//! window alone, and the PDF export says it exports the variant viewed. The frames are kept as
//! snapshots under `tests/snapshots/` (`UPDATE_SNAPSHOTS=1` writes them again):
//!
//! | Frame | Snapshot |
//! | --- | --- |
//! | 「뷰어 · 문서 변형 보기」 | `variants_open` |
//! | 「뷰어 · PDF로 내보내기 · 문서 변형」 | `variants_export` |
//!
//! The presentation is the canvas's test deck, or the frames' own where a frame is held, with a
//! size and a language axis in its config.

use crate::support;
use typecore_look::fit as pseudo;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use egui::{Context, Rect, Role, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use support::board::{self, Options};
use support::export::RecordingHost;
use support::{Framed, deck_in, frame_deck, framed, scratch, viewer_in};
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_app::keys::APP_REFRESH_UPDATED;
use typecore_app::opening::OpeningCore;
use typecore_commands::CoreCommand;
use typecore_l10n::{Language, Localizer};
use typecore_look::tokens::window::WINDOW_BUTTONS_WIDTH;
use typeslides_doc::{Axis, VariantSelection};
use typeslides_viewer::commands::Command;
use typeslides_viewer::{Viewer, resources};

const WINDOW: (f32, f32) = (1280.0, 800.0);

const CONFIG: &str = r#"{
  "variants": {
    "size": [
      { "id": "a4", "label": "A4 유인물", "width": "21cm", "height": "29.7cm" }
    ],
    "language": [
      { "id": "en", "label": "English", "lang": "en-US" },
      { "id": "ja", "label": "日本語", "lang": "ja-JP" }
    ]
  }
}
"#;

/// A viewer showing the test deck, with variants in its config when `variants`, opened from the
/// folder it copies into `name`'s scratch folder.
fn opened(name: &str, variants: bool) -> (Viewer, PathBuf) {
    let dir = scratch(name);
    let deck = deck_in(&dir, "분기 보고");
    if variants {
        offer_variants(&deck);
    }
    (viewer_of(&dir, &deck), deck)
}

/// States the variants of [`CONFIG`] in the config of `deck`.
fn offer_variants(deck: &Path) {
    std::fs::create_dir_all(deck.join(".typeslides")).unwrap();
    std::fs::write(deck.join(".typeslides/config.json"), CONFIG).unwrap();
}

/// A viewer showing `deck`, its app data in `dir`.
fn viewer_of(dir: &Path, deck: &Path) -> Viewer {
    let mut v = viewer_in(dir);
    v.set_export_host(RecordingHost::new(
        "분기 보고",
        Some(Path::new("/tmp/문서")),
    ));
    v.open_path(deck);
    support::opened(&mut v);
    v
}

/// Runs the viewer's logic until `done`, the session's thread answering.
fn until(ctx: &Context, v: &mut Viewer, done: impl Fn(&Viewer) -> bool) {
    let end = Instant::now() + Duration::from_secs(60);
    while !done(v) {
        assert!(Instant::now() < end, "the session never answered");
        std::thread::sleep(Duration::from_millis(5));
        v.logic(ctx);
    }
}

fn harness(v: Viewer, language: Language) -> Harness<'static, Framed> {
    let mut h = framed(v, language, WINDOW);
    support::settle(&mut h, |s| &s.viewer);
    h
}

/// The slide size of the deck shown, in EMU.
fn slide_size(v: &Viewer) -> (i64, i64) {
    let size = v
        .presentation()
        .unwrap()
        .presentation
        .sld_sz
        .clone()
        .unwrap();
    (size.cx.unwrap().0, size.cy.unwrap().0)
}

fn language(id: &str) -> VariantSelection {
    let mut selection = VariantSelection::default();
    selection.set(Axis::Language, Some(id.into()));
    selection
}

fn combo_boxes(h: &Harness<'static, Framed>) -> Vec<String> {
    h.query_all_by_role(Role::ComboBox)
        .filter_map(|n| n.accesskit_node().label())
        .collect()
}

#[test]
fn a_presentation_without_variants_has_no_bar() {
    let (v, _) = opened("variants-none", false);
    let h = harness(v, Language::Korean);
    assert!(combo_boxes(&h).is_empty(), "{:?}", combo_boxes(&h));
}

#[test]
fn the_bar_offers_each_axis_and_a_pick_builds_the_presentation_in_it() {
    let (v, deck) = opened("variants-pick", true);
    let written = std::fs::read(deck.join("slides/words.tsx")).unwrap();
    let default = slide_size(&v);
    let mut h = harness(v, Language::Korean);
    // The axes with options, each at its default; the audience axis has none and is not shown.
    assert_eq!(combo_boxes(&h), ["크기: 기본", "언어: 기본"]);
    h.get_by_label("크기: 기본").click();
    h.run();
    h.get_by_label("A4 유인물").click();
    h.run();
    let ctx = h.ctx.clone();
    until(&ctx, &mut h.state_mut().viewer, |v| {
        v.presentation().is_some_and(|_| slide_size(v) != default)
    });
    h.run();
    // The window's own pick is no change from outside: no 「파일이 바뀌어」 bar.
    let updated = Localizer::new(Language::Korean, &resources()).text(APP_REFRESH_UPDATED);
    assert!(h.query_by_label_contains(updated.as_str()).is_none());
    let (cx, cy) = slide_size(&h.state().viewer);
    assert!(cy > cx, "the A4 size is portrait: {cx} x {cy}");
    assert_eq!(combo_boxes(&h), ["크기: A4 유인물", "언어: 기본"]);
    h.get_by_label_contains("A4 유인물");
    assert_eq!(
        std::fs::read(deck.join("slides/words.tsx")).unwrap(),
        written,
        "the presentation's files do not change"
    );
    // Back to the default: the presentation as written.
    h.get_by_label("크기: A4 유인물").click();
    h.run();
    // The list's 「기본」, not the toolbar's or the status bar's 「기본」 (the normal view).
    h.get_all_by_role(Role::MenuItemRadio)
        .find(|n| n.accesskit_node().label().as_deref() == Some("기본"))
        .unwrap()
        .click();
    h.run();
    until(&ctx, &mut h.state_mut().viewer, |v| {
        slide_size(v) == default
    });
}

#[test]
fn variants_open_snapshot() {
    let (v, _) = opened("variants-open-shot", true);
    let mut h = harness(v, Language::Korean);
    h.get_by_label("언어: 기본").click();
    h.run();
    h.get_by_label("English");
    h.snapshot("variants_open");
}

/// The frames' presentation, saved in the folder 「문서」 and looked at in English, about to be
/// exported.
#[test]
fn variants_export_snapshot() {
    let frame = "뷰어 · PDF로 내보내기 · 문서 변형";
    let ctx = Context::default();
    let dir = scratch("variants-export-shot");
    let folder = dir.join("문서");
    std::fs::create_dir_all(&folder).unwrap();
    let deck = frame_deck(&folder, "분기 보고");
    offer_variants(&deck);
    let mut v = viewer_of(&dir, &deck);
    v.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    v.set_variant(language("en"));
    until(&ctx, &mut v, |v| v.variant() == Some(&language("en")));
    v.go_to(2);
    assert!(v.run(&ctx, Command::Core(CoreCommand::ExportPdf)));
    let mut h = framed(v, Language::Korean, board::window(frame));
    support::settle(&mut h, |s| &s.viewer);
    board::hold(&mut h, frame, &Options::new());
    board::hold_dialog(&h, frame);
    h.snapshot("variants_export");
}

/// The bar, its open list and the export's line fit in the pseudo language, Korean and English.
#[test]
fn every_variants_frame_fits_in_every_language() {
    let ctx = Context::default();
    let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(WINDOW.0, WINDOW.1));
    pseudo::every_language(|lang| {
        let (mut v, _) = opened(&format!("variants-fits-{lang:?}"), true);
        v.set_variant(language("ja"));
        until(&ctx, &mut v, |v| v.variant() == Some(&language("ja")));
        let mut h = harness(v, lang);
        pseudo::assert_fits(h.output(), screen, &format!("variant bar, {lang:?}"));
        h.get_all_by_role(Role::ComboBox).nth(1).unwrap().click();
        h.run();
        pseudo::assert_fits(h.output(), screen, &format!("variant list, {lang:?}"));
        h.key_press(egui::Key::Escape);
        h.run();
        h.state_mut()
            .viewer
            .run(&ctx, Command::Core(CoreCommand::ExportPdf));
        h.run();
        pseudo::assert_fits(h.output(), screen, &format!("export dialog, {lang:?}"));
    });
}
