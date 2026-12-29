//! The toolbar row of the web viewer's page, which has no 「발표자 보기」: the page widths at which
//! its narrow stages first show (viewer.md 「창 구성」 좁은 창), at which the mockup draws the
//! 「뷰어 웹 · 좁은 창 · …」 frames, and the widths between which a further button leaves the row for
//! 「더 보기」.
//!
//! The row is the command table's without the commands the web viewer lacks, in the widget the
//! viewer draws it with. The page itself is held to the frames by the end-to-end scenario
//! `web/narrow-stages`.

use crate::support;
use crate::tables::{expect, number, section};
use crate::viewer_md::viewer_md;

use egui::{Pos2, Rect, Role, Vec2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use support::{KITTEST_MARGIN, board, common};
use typecore_commands::CoreCommand;
use typecore_l10n::{Language, Localizer};
use typecore_look::Look;
use typecore_look::fit::{assert_fits, every_language};
use typecore_look::keys::LOOK_TOOLBAR_MORE;
use typecore_look::widgets::{FindField, Toolbar, ToolbarCommand, ToolbarItem, WindowLayout};
use typeslides_viewer::commands::{Command, Slot, TOOLBAR, ViewerCommands, pinned};
use typeslides_viewer::keys::VIEWER_COMMAND_FIND;
use typeslides_viewer::resources;

/// The page the narrowing starts from, the mockup's width less the window's margins, and the
/// step it goes down by (viewer.md 「창 구성」 좁은 창: every 10 points).
const WIDEST: f32 = 1584.0;
const STEP: f32 = 10.0;

/// The page the narrowing ends at: the row is past its last stage there.
const NARROWEST: f32 = 304.0;

/// The window a page `width` wide is drawn in.
fn window(width: f32) -> Vec2 {
    vec2(width + 2.0 * KITTEST_MARGIN, 120.0)
}

struct Page {
    look: Look,
    l10n: Localizer,
    query: String,
}

/// The items of the web viewer's row.
fn items<'a>(l10n: &Localizer, query: &'a mut String) -> Vec<ToolbarItem<'a, Command>> {
    let mut find = Some(FindField::new(query, l10n.text(VIEWER_COMMAND_FIND)));
    TOOLBAR
        .iter()
        .filter_map(|slot| match slot {
            Slot::Separator => Some(ToolbarItem::Separator),
            Slot::Find => find.take().map(ToolbarItem::Find),
            _ => {
                let (command, label) = slot.command()?;
                let spec = command.spec();
                let icon = command.icon().filter(|_| spec.on(true))?;
                let button =
                    ToolbarCommand::new(icon, l10n.text(label.unwrap_or(spec.label)), command);
                let button = match slot {
                    Slot::IconOnly(..) => button.icon_only(),
                    _ => button,
                };
                Some(ToolbarItem::Button(match pinned(command) {
                    true => button.pinned(),
                    false => button,
                }))
            }
        })
        .collect()
}

/// The row in a page of the widest width, in `language`.
fn page(language: Language) -> Harness<'static, Page> {
    let mut h = Harness::builder().with_size(window(WIDEST)).build_ui_state(
        |ui, s: &mut Page| {
            if s.look.fonts().is_none() {
                let language = s.l10n.language();
                s.look.set_fonts(ui.ctx(), &common::app_fonts(), language);
            }
            s.look.apply_once(ui.ctx());
            let items = items(&s.l10n, &mut s.query);
            WindowLayout::new(ui, "web page").toolbar(Toolbar::new(&s.look, &s.l10n, items));
        },
        Page {
            look: Look::new(),
            l10n: Localizer::new(language, &resources()),
            query: String::new(),
        },
    );
    h.run();
    h
}

/// What the row shows of the find field, 「더 보기」 and 「PDF로 내보내기」 in a page `width` wide.
#[derive(Debug, PartialEq)]
struct Row {
    /// How wide the find field is, where the row has it as a field.
    field: Option<f32>,
    find_button: bool,
    more: bool,
    export: bool,
}

/// Draws the row in a page `width` wide, where every text of it fits, and reads it.
fn row(h: &mut Harness<'static, Page>, width: f32) -> Row {
    h.set_size(window(width));
    h.run();
    let l10n = &h.state().l10n;
    assert_fits(
        h.output(),
        Rect::from_min_size(Pos2::ZERO, window(width)),
        &format!("a page {width} wide, {:?}", l10n.language()),
    );
    let words = |key| l10n.text(key).as_str().to_owned();
    let find = words(VIEWER_COMMAND_FIND);
    let shown = |role: Role, name: &str| {
        h.query_all_by_label(name)
            .find(|n| n.accesskit_node().role() == role)
            .map(|n| n.rect().width())
    };
    let export = Command::Core(CoreCommand::ExportPdf).spec().label;
    Row {
        field: shown(Role::TextInput, &find),
        find_button: shown(Role::Button, &find).is_some(),
        more: shown(Role::Button, &words(LOOK_TOOLBAR_MORE)).is_some(),
        export: shown(Role::Button, &words(export)).is_some(),
    }
}

/// The widest pages, every [`STEP`] points down from [`WIDEST`], at which the row narrows the find
/// field, turns it into its button and first has 「더 보기」.
fn stages(language: Language) -> [f32; 3] {
    let mut h = page(language);
    let full = row(&mut h, WIDEST)
        .field
        .expect("the widest page has the find field");
    let holds: [fn(&Row, f32) -> bool; 3] = [
        |r, full| r.field.is_some_and(|w| w < full - 0.5),
        |r, _| r.find_button,
        |r, _| r.more,
    ];
    let mut width = WIDEST;
    holds.map(|holds| {
        while !holds(&row(&mut h, width), full) {
            width -= STEP;
            assert!(
                width >= NARROWEST,
                "{language:?}: the row never reaches the stage"
            );
        }
        width
    })
}

/// Each web frame is drawn at the widest page that shows its stage, and viewer.md states the three
/// widths, the same in Korean and in English: every button is its icon alone there.
#[test]
fn the_web_frames_stand_at_the_widths_of_their_stages() {
    let frames = [
        "뷰어 웹 · 좁은 창 · 찾기 칸 줄임",
        "뷰어 웹 · 좁은 창 · 찾기 단추",
        "뷰어 웹 · 좁은 창 · 더 보기",
    ]
    .map(|name| board::frame(name).size.0);
    for language in [Language::Korean, Language::English] {
        assert_eq!(stages(language), frames, "{language:?}");
    }
    let [narrow, button, more] = frames.map(number);
    let mut failures = Vec::new();
    expect(
        &mut failures,
        "「창 구성」 좁은 창",
        &section(&viewer_md(), "## 창 구성"),
        &[format!("페이지 너비 {narrow}, {button}, {more}")],
    );
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Whatever the width of the page, the row cuts none of its texts, in any language: a name that
/// does not fit is hidden whole.
#[test]
fn every_text_of_the_web_row_fits_at_every_width() {
    every_language(|language| {
        let mut h = page(language);
        let mut width = WIDEST;
        while width >= NARROWEST {
            row(&mut h, width);
            width -= STEP;
        }
    });
}

/// Past the first stage of 「더 보기」 the row holds 「PDF로 내보내기」 down to a page 400 wide: ten
/// icon buttons of 30, four separators of 7, the thirteen gaps of 4 between them and 10 at each
/// end. A page a point narrower has it in the menu.
#[test]
fn the_export_button_leaves_the_web_row_below_400() {
    let mut h = page(Language::Korean);
    let kept = Row {
        field: None,
        find_button: false,
        more: true,
        export: true,
    };
    assert_eq!(row(&mut h, 424.0), kept);
    assert_eq!(row(&mut h, 400.0), kept);
    assert_eq!(
        row(&mut h, 399.0),
        Row {
            export: false,
            ..kept
        }
    );
}
