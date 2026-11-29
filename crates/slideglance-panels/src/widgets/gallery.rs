//! The gallery of the panels' own widgets: every widget of [`CATALOGUE`] drawn in its variants
//! and states with the look's UI fonts, a snapshot of each written to `tests/snapshots/`
//! (`UPDATE_SNAPSHOTS=1` writes them anew), and a widget this module defines but the catalogue
//! or the gallery lacks fails a test.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use egui::{Color32, ColorImage, Frame, Stroke, TextureHandle, TextureOptions, Theme, Ui, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use slideglance_canvas::Highlight;
use slideglance_draw::Rect as DrawRect;
use slideglance_font::AppFonts;
use slideglance_render::boxes::search::SearchExcerpt;
use typecore_l10n::{Args, Key, Language, Localizer};
use typecore_look::Icon;
use typecore_look::palette::colors;
use typecore_look::widgets::Surface;
use typecore_look::{Look, tokens};

use slideglance_model::effects::{EffectClass, EffectStart};

use super::{
    AnimationTag, BlankScreen, CATALOGUE, CommentWriting, CommentsAnswer, CommentsList, DraftCard,
    EffectAddList, EffectDetail, EffectItem, EffectItemRow, EffectSettings, EffectTools,
    FindResults, GridSlide, InkLayer, NotesView, NumberPlace, PendingSlide, ResultRow,
    SecondsField, ShowGrid, ShowMenuRow, SlideTile, ThreadCard, show_menu, test_app_fonts,
    test_resources,
};
use crate::effect_edit_names;
use crate::widgets::ShowToolButton;

/// Which snapshot draws which widget of the catalogue.
const GALLERY: &[(&str, &[&str])] = &[
    ("viewer_slide_tiles", &["SlideTile", "PendingSlide"]),
    ("viewer_find_results", &["FindResults"]),
    ("viewer_notes_view", &["NotesView"]),
    ("viewer_comments_list", &["CommentsList"]),
    ("viewer_show_ink", &["InkLayer"]),
    ("viewer_blank_screen", &["BlankScreen"]),
    ("viewer_show_grid", &["ShowGrid"]),
    ("viewer_show_menu", &["show_menu", "tool_menu"]),
    (
        "viewer_show_bars",
        &["ShowBar", "BarGrip", "InkDotButton", "BarRule"],
    ),
    ("viewer_ink_pick", &["InkPick"]),
    ("viewer_end_screen", &["EndScreen"]),
    ("viewer_trigger_spot", &["TriggerSpot"]),
    ("viewer_show_tools", &["ShowTools"]),
    (
        "viewer_presenter_parts",
        &[
            "PresenterTool",
            "PresenterButton",
            "PresenterText",
            "PresenterProgress",
            "PresenterLine",
            "NextEnd",
            "StripTile",
        ],
    ),
    (
        "viewer_media_parts",
        &["MediaBar", "CaptionLine", "ClickHighlight"],
    ),
    (
        "viewer_comments_writing",
        &["CommentsList", "CommentWriting", "DraftCard"],
    ),
    (
        "viewer_animation_parts",
        &[
            "AnimationTag",
            "EffectItemRow",
            "EffectTools",
            "EffectAddList",
            "EffectSettings",
            "SecondsField",
        ],
    ),
];

struct State {
    look: Look,
    l10n: Localizer,
    app: Arc<AppFonts>,
    picture: Option<TextureHandle>,
}

fn harness(
    width: f32,
    height: f32,
    mut draw: impl FnMut(&mut Ui, &mut State) + 'static,
) -> Harness<'static, State> {
    let state = State {
        look: Look::new(),
        l10n: Localizer::new(Language::Korean, &test_resources()),
        app: test_app_fonts(),
        picture: None,
    };
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(width, height))
        .build_ui_state(
            move |ui, s: &mut State| {
                if s.look.fonts().is_none() {
                    let app = Arc::clone(&s.app);
                    s.look.set_fonts(ui.ctx(), &app, Language::Korean);
                }
                s.look.apply_once(ui.ctx());
                draw(ui, s);
            },
            state,
        );
    h.run();
    h
}

/// A slide picture standing in for the canvas's: a plain 16:9 image.
fn picture(ui: &Ui, s: &mut State) -> TextureHandle {
    s.picture
        .get_or_insert_with(|| {
            let image = ColorImage::new(
                [160, 90],
                vec![Color32::from_rgb(0xDD, 0xE6, 0xF3); 160 * 90],
            );
            ui.ctx()
                .load_texture("gallery slide", image, TextureOptions::LINEAR)
        })
        .clone()
}

#[test]
fn slide_tiles_snapshot() {
    let mut h = harness(1360.0, 340.0, |ui, s| {
        let texture = picture(ui, s).id();
        let number = |n: f64| s.l10n.number(n, Some(0));
        Frame::new()
            .fill(Surface::Panel.fill(colors(ui)))
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 24.0;
                    let size = vec2(160.0, 90.0);
                    ui.add(SlideTile::new(Some(texture), size, number(1.0)));
                    ui.add(SlideTile::new(Some(texture), size, number(2.0)).chosen(true));
                    ui.add(SlideTile::new(Some(texture), size, number(3.0)).hidden(true));
                    ui.add(
                        SlideTile::new(None, size, number(4.0)).number_place(NumberPlace::Below),
                    );
                    ui.add(SlideTile::new(None, size, number(5.0)).pending(true));
                    ui.add(SlideTile::new(None, size, number(6.0)).failed(Some(&s.look)));
                    ui.allocate_ui(size, |ui| ui.add(PendingSlide));
                });
                ui.add_space(24.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 24.0;
                    let size = vec2(160.0, 90.0);
                    let look = &s.look;
                    let hits = Some(s.l10n.number(3.0, Some(0)));
                    let changed = Some(s.l10n.text(Key::message("viewer-slides-state-changed")));
                    ui.add(
                        SlideTile::new(Some(texture), size, number(6.0))
                            .look(look)
                            .hits(hits.clone()),
                    );
                    ui.add(
                        SlideTile::new(Some(texture), size, number(7.0))
                            .look(look)
                            .changed(changed.clone()),
                    );
                    ui.add(
                        SlideTile::new(Some(texture), size, number(8.0))
                            .look(look)
                            .hits(hits)
                            .changed(changed),
                    );
                    ui.add(
                        SlideTile::new(Some(texture), size, number(9.0))
                            .look(look)
                            .hidden(true),
                    );
                    ui.add(SlideTile::new(None, size, number(10.0)).failed(Some(look)));
                });
            });
    });
    h.snapshot("viewer_slide_tiles");
}

fn excerpt(before: &str, matched: &str, after: &str) -> SearchExcerpt {
    SearchExcerpt {
        before: before.to_owned(),
        matched: matched.to_owned(),
        after: after.to_owned(),
        cut_before: false,
        cut_after: true,
    }
}

#[test]
fn find_results_snapshot() {
    let mut h = harness(420.0, 260.0, |ui, s| {
        let l10n = &s.l10n;
        let place = |key: &'static str, n: f64| {
            l10n.text_with(Key::message(key), &Args::new().number("number", n))
        };
        let rows = vec![
            ResultRow {
                place: place("viewer-find-result-slide", 2.0),
                excerpt: excerpt("", "매출", " 412억 원, 전년 같은 분기보다"),
            },
            ResultRow {
                place: place("viewer-find-result-slide", 3.0),
                excerpt: excerpt("3분기 ", "매출", "은 신규 계약"),
            },
            ResultRow {
                place: place("viewer-find-result-notes", 3.0),
                excerpt: excerpt("", "매출", "은 신규 계약 34건이"),
            },
        ];
        let title = l10n.text_with(
            Key::message("viewer-find-results-title"),
            &Args::new().text("name", "매출").number("count", 3.0),
        );
        let name = l10n.text(Key::message("viewer-find-results-name"));
        Frame::new()
            .fill(Surface::Workspace.fill(colors(ui)))
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                FindResults::new(&s.look, name, title, &rows, Some(1)).show(ui);
            });
    });
    h.snapshot("viewer_find_results");
}

#[test]
fn notes_view_snapshot() {
    let mut h = harness(640.0, 200.0, |ui, s| {
        let texture = picture(ui, s).id();
        let name = s.l10n.text(Key::message("viewer-notes-pane-name"));
        let empty = s.l10n.text(Key::message("viewer-notes-empty-message"));
        let select = colors(ui).select;
        let marks = vec![
            Highlight::boxed(
                DrawRect::new(20.0, 20.0, 60.0, 20.0),
                select.gamma_multiply(tokens::find::CURRENT_OPACITY),
            )
            .stroke(Stroke::new(tokens::find::CURRENT_OUTLINE, select)),
        ];
        ui.horizontal_top(|ui| {
            ui.allocate_ui(vec2(300.0, 160.0), |ui| {
                ui.add(NotesView::picture(
                    name.clone(),
                    texture,
                    vec2(160.0, 90.0),
                    0.75,
                    marks,
                ));
            });
            ui.allocate_ui(vec2(300.0, 160.0), |ui| {
                ui.add(NotesView::empty(name, empty))
            });
        });
    });
    h.snapshot("viewer_notes_view");
}

#[test]
fn comments_list_snapshot() {
    let mut h = harness(320.0, 420.0, |ui, s| {
        let l10n = &s.l10n;
        let text = |key: &'static str| l10n.text(Key::message(key));
        let place = l10n.text_with(
            Key::message("viewer-slides-location"),
            &Args::new().number("number", 3.0).text("name", "매출"),
        );
        let cards = vec![
            ThreadCard {
                author: "박서연".to_owned(),
                initials: None,
                when: Some(l10n.number(2026.0, Some(0))),
                place: place.clone(),
                text: "412억은 결산 확정치인가요?".to_owned(),
                replies: vec![("김민준".to_owned(), None, "확정치입니다.".to_owned())],
                resolved: false,
            },
            ThreadCard {
                author: "최도윤".to_owned(),
                initials: Some("CD".to_owned()),
                when: None,
                place,
                text: "요약을 고쳐 주세요.".to_owned(),
                replies: Vec::new(),
                resolved: true,
            },
        ];
        Frame::new()
            .fill(Surface::Pane.fill(colors(ui)))
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                CommentsList::new(
                    &s.look,
                    text("viewer-comments-pane-name"),
                    text("viewer-comments-close"),
                    [
                        text("viewer-comments-previous"),
                        text("viewer-comments-next"),
                    ],
                    &cards,
                    Some(0),
                )
                .show(ui);
            });
    });
    h.snapshot("viewer_comments_list");
}

/// The pane of an app that writes comments, with a comment being written: 「새 메모」 before the
/// steps, and the new comment's card above the threads holding the words typed so far.
fn writing_pane(ui: &mut Ui, s: &mut State, draft: &mut String, answers: &mut Vec<CommentsAnswer>) {
    let l10n = &s.l10n;
    let text = |key: &'static str| l10n.text(Key::message(key));
    let place = l10n.text_with(
        Key::message("viewer-slides-location-slide"),
        &Args::new().number("number", 3.0),
    );
    let cards = [ThreadCard {
        author: "최도윤".to_owned(),
        initials: Some("CD".to_owned()),
        when: None,
        place: place.clone(),
        text: "요약을 고쳐 주세요.".to_owned(),
        replies: Vec::new(),
        resolved: false,
    }];
    Frame::new()
        .fill(Surface::Pane.fill(colors(ui)))
        .show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            let list = CommentsList::new(
                &s.look,
                text("viewer-comments-pane-name"),
                text("viewer-comments-close"),
                [
                    text("viewer-comments-previous"),
                    text("viewer-comments-next"),
                ],
                &cards,
                None,
            )
            .headless()
            .writing(CommentWriting {
                new_comment: text("viewer-comments-new"),
                draft: Some(DraftCard {
                    author: "박서연".to_owned(),
                    initials: None,
                    place,
                    text: draft,
                    field: text("viewer-comments-field"),
                    post: text("viewer-comments-post"),
                    cancel: text("viewer-comments-cancel"),
                    focus: false,
                }),
            });
            answers.extend(list.show(ui));
        });
}

#[test]
fn comments_writing_snapshot() {
    let mut draft = "12%는 잠정치인가요?".to_owned();
    let mut h = harness(320.0, 420.0, move |ui, s| {
        writing_pane(ui, s, &mut draft, &mut Vec::new());
    });
    h.run();
    h.snapshot("viewer_comments_writing");
}

/// 「게시」 waits for words; with words it answers `Post`, and 「취소」 answers `Cancel`.
#[test]
fn the_comment_written_is_posted_once_it_holds_words() {
    let answers = Rc::new(RefCell::new(Vec::new()));
    let words = Rc::new(RefCell::new(String::new()));
    let (a, w) = (answers.clone(), words.clone());
    let mut h = harness(320.0, 420.0, move |ui, s| {
        let mut out = Vec::new();
        writing_pane(ui, s, &mut w.borrow_mut(), &mut out);
        a.borrow_mut().extend(out);
    });
    let post = h.state().l10n.text(Key::message("viewer-comments-post"));
    let cancel = h.state().l10n.text(Key::message("viewer-comments-cancel"));
    h.get_by_label(post.as_str()).click();
    h.run();
    assert!(
        answers.borrow().is_empty(),
        "an empty comment is not posted"
    );
    words.borrow_mut().push_str("확인했습니다");
    h.run();
    h.get_by_label(post.as_str()).click();
    h.run();
    assert_eq!(answers.borrow().as_slice(), [CommentsAnswer::Post]);
    h.get_by_label(cancel.as_str()).click();
    h.run();
    assert_eq!(
        answers.borrow().as_slice(),
        [CommentsAnswer::Post, CommentsAnswer::Cancel]
    );
}

/// Without its header the list keeps its steps and cards and draws no name and no close button
/// of its own: a host's header (the editor's right pane) names and closes it.
#[test]
fn the_comments_list_without_its_header_keeps_its_steps_and_cards() {
    for headless in [false, true] {
        let h = harness(320.0, 300.0, move |ui, s| {
            let text = |key: &'static str| s.l10n.text(Key::message(key));
            let cards = [ThreadCard {
                author: "김민준".to_owned(),
                initials: None,
                when: None,
                place: text("viewer-comments-pane-name"),
                text: "확정치입니다.".to_owned(),
                replies: Vec::new(),
                resolved: false,
            }];
            let list = CommentsList::new(
                &s.look,
                text("viewer-comments-pane-name"),
                text("viewer-comments-close"),
                [
                    text("viewer-comments-previous"),
                    text("viewer-comments-next"),
                ],
                &cards,
                None,
            );
            match headless {
                true => list.headless().show(ui),
                false => list.show(ui),
            };
        });
        let close = h.state().l10n.text(Key::message("viewer-comments-close"));
        let previous = h
            .state()
            .l10n
            .text(Key::message("viewer-comments-previous"));
        assert_eq!(
            h.query_by_label(close.as_str()).is_some(),
            !headless,
            "the close button stands only in the list's own header"
        );
        assert!(
            h.query_all_by_label_contains(previous.as_str())
                .next()
                .is_some()
        );
        assert!(
            h.query_all_by_label_contains("확정치입니다.")
                .next()
                .is_some()
        );
    }
}

#[test]
fn animation_parts_snapshot() {
    let mut h = harness(640.0, 420.0, |ui, s| {
        let names = effect_edit_names(&s.l10n);
        let text = |key: &'static str| s.l10n.text(Key::message(key));
        let item = |step, start, class, shape: &str, selected, lowered| EffectItem {
            step,
            start,
            class,
            text: shape.to_owned(),
            name: s.l10n.text(Key::message("viewer-animations-delete")),
            selected,
            lowered,
            preserved: None,
        };
        let items = [
            item(
                1,
                EffectStart::Click,
                EffectClass::Entrance,
                "제목 1",
                false,
                false,
            ),
            item(
                1,
                EffectStart::With,
                EffectClass::Emphasis,
                "매출 412억 원",
                true,
                false,
            ),
            item(
                1,
                EffectStart::After,
                EffectClass::Exit,
                "그림 3",
                false,
                false,
            ),
            item(
                2,
                EffectStart::Click,
                EffectClass::MotionPath,
                "화살표",
                false,
                true,
            ),
            EffectItem {
                preserved: Some(text("viewer-animations-preserved")),
                ..item(
                    2,
                    EffectStart::With,
                    EffectClass::Other,
                    "소용돌이 · 출처",
                    false,
                    false,
                )
            },
        ];
        let hint = text("viewer-animations-row-left-out");
        let presets = [
            text("viewer-animations-effect-fade"),
            text("viewer-animations-effect-flyin"),
        ];
        let detail = EffectDetail {
            index: 1,
            start: EffectStart::With,
            delay: 0.5,
            duration: Some(1.0),
            side: Some(1),
            editable: true,
        };
        Frame::new()
            .fill(Surface::Pane.fill(colors(ui)))
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(300.0);
                        ui.horizontal(|ui| {
                            ui.add(AnimationTag::new(0, text("viewer-animations-delete")));
                            ui.add(
                                AnimationTag::new(1, text("viewer-animations-delete")).lit(true),
                            );
                            ui.add(AnimationTag::new(12, text("viewer-animations-delete")));
                        });
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            EffectTools::new(&s.look, &names, true, false, true).show(ui);
                        });
                        ui.add_space(6.0);
                        EffectAddList::new(&s.look, &names.add, &presets).show(ui);
                        EffectAddList::new(&s.look, &names.add, &presets)
                            .enabled(false)
                            .show(ui);
                        ui.add_space(8.0);
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for item in &items {
                            ui.add(EffectItemRow::new(&s.look, item).hint(&hint));
                        }
                    });
                    ui.vertical(|ui| {
                        ui.set_width(300.0);
                        EffectSettings::new(&s.look, &names, &detail, true).show(ui);
                        ui.add_space(8.0);
                        SecondsField::new(&s.look, ui.scope_id().with("lone"), &names.delay, 0.0)
                            .show(ui);
                    });
                });
            });
    });
    h.snapshot("viewer_animation_parts");
}

/// A preserved effect's row says its mark to screen readers as its description; another row
/// carries none.
#[test]
fn a_preserved_effect_row_describes_its_mark() {
    let h = harness(320.0, 80.0, |ui, s| {
        let text = |key: &'static str| s.l10n.text(Key::message(key));
        let row = |name: &'static str, preserved| EffectItem {
            step: 1,
            start: EffectStart::Click,
            class: EffectClass::Emphasis,
            text: name.to_owned(),
            name: s.l10n.text(Key::message(name)),
            selected: false,
            lowered: false,
            preserved,
        };
        ui.spacing_mut().item_spacing.y = 0.0;
        let kept = row(
            "viewer-animations-delete",
            Some(text("viewer-animations-preserved")),
        );
        let written = row("viewer-animations-later", None);
        ui.add(EffectItemRow::new(&s.look, &kept));
        ui.add(EffectItemRow::new(&s.look, &written));
    });
    let mark = h
        .state()
        .l10n
        .text(Key::message("viewer-animations-preserved"));
    let kept = h
        .state()
        .l10n
        .text(Key::message("viewer-animations-delete"));
    let written = h.state().l10n.text(Key::message("viewer-animations-later"));
    let node = h.get_by_label(kept.as_str());
    assert_eq!(
        node.accesskit_node().description(),
        Some(mark.as_str().to_owned())
    );
    let node = h.get_by_label(written.as_str());
    assert_eq!(node.accesskit_node().description(), None);
}

#[test]
fn show_bars_snapshot() {
    use super::{BarContent, BarGrip, BarRule, InkDotButton, ShowBar, bar_rect, bar_size};
    use crate::show::prefs::{BarPlace, BarSize, Edge};
    use crate::show::strokes::InkColor;
    use crate::widgets::{BarMetrics, ShowToolButton};
    let mut h = harness(640.0, 420.0, |ui, s| {
        let screen = ui.max_rect();
        let m = BarMetrics::of(BarSize::Large.scale(), false);
        let ctx = ui.ctx().clone();
        let content = BarContent {
            buttons: 4,
            rules: 1,
            extra: 0.0,
        };
        let place = |edge, along, folded| BarPlace {
            edge,
            along,
            pinned: false,
            folded,
            open: true,
        };
        let bars = [
            ("across", place(Edge::Bottom, 0.0, false)),
            ("upright", place(Edge::Left, 0.0, false)),
            ("folded", place(Edge::Right, 0.0, true)),
        ];
        for (id, p) in bars {
            let upright = p.edge.upright();
            let rect = bar_rect(screen, &p, bar_size(content, upright, m, p.folded), None);
            ShowBar::new(egui::Id::unique(id), rect, upright, m).show(&ctx, |ui| {
                let grip = s.l10n.text(Key::message("viewer-show-bar-grip"));
                ui.add(BarGrip::new(&s.look, upright, m, grip));
                if p.folded {
                    return;
                }
                for (icon, key) in [
                    (Icon::Pen, "viewer-command-pen"),
                    (Icon::Highlight, "viewer-command-highlighter"),
                ] {
                    let text = s.l10n.text(Key::message(key));
                    ui.add(ShowToolButton::new(&s.look, icon, text).on(icon == Icon::Pen));
                }
                ui.add(BarRule::new(upright, m.button));
                let dot = s.l10n.text(Key::message("viewer-show-color-width"));
                ui.add(InkDotButton::new(InkColor::Menu(0), 13.4, m, dot));
                let white = s.l10n.text(Key::message("viewer-show-color-width"));
                ui.add(InkDotButton::new(InkColor::Menu(5), 6.7, m, white).on(true));
            });
        }
    });
    h.snapshot("viewer_show_bars");
}

#[test]
fn ink_pick_snapshot() {
    use super::InkPick;
    let mut h = harness(320.0, 200.0, |ui, _| {
        let slide = ui.max_rect().shrink(10.0);
        let picked = egui::Rect::from_min_size(slide.min + vec2(60.0, 50.0), vec2(120.0, 60.0));
        ui.add(
            InkPick::new(slide)
                .picked(Some(picked))
                .eraser(Some((slide.min + vec2(240.0, 140.0), 12.0))),
        );
    });
    h.snapshot("viewer_ink_pick");
}

/// A picked stroke's box is outlined in the selection colour and its four corners carry a
/// resize handle, which the middle of an edge does not.
#[test]
fn ink_pick_outlines_the_box_and_marks_the_four_corners() {
    use super::InkPick;
    use crate::tokens::show::{INK_HANDLE, INK_PICK};
    use typecore_look::palette::colors_of;
    let picked = egui::Rect::from_min_size(egui::pos2(100.0, 70.0), vec2(120.0, 60.0));
    let mut h = harness(320.0, 200.0, move |ui, _| {
        let slide = ui.max_rect().shrink(10.0);
        ui.add(InkPick::new(slide).picked(Some(picked)));
    });
    let select = colors_of(&h.ctx).select;
    let image = h.render().expect("the frame renders");
    let at = |x: f32, y: f32| image.get_pixel(x as u32, y as u32).0;
    let wanted = [select.r(), select.g(), select.b(), 255];
    // The outline runs along the middle of every edge, outside the box.
    for (x, y) in [
        (picked.center().x, picked.top() - INK_PICK / 2.0),
        (picked.center().x, picked.bottom() + INK_PICK / 2.0),
        (picked.left() - INK_PICK / 2.0, picked.center().y),
        (picked.right() + INK_PICK / 2.0, picked.center().y),
    ] {
        assert_eq!(at(x, y), wanted, "the outline at {x}, {y}");
    }
    assert_ne!(
        at(picked.center().x, picked.center().y),
        wanted,
        "the box is not filled"
    );
    // A handle's edge stands a half of its size outward from each corner of the outline, which
    // the middle of an edge has none of.
    let outer = picked.expand(INK_PICK);
    let reach = INK_HANDLE / 2.0 - 0.5;
    for corner in [
        outer.left_top(),
        outer.right_top(),
        outer.left_bottom(),
        outer.right_bottom(),
    ] {
        let sign = |c: f32, centre: f32| if c < centre { -1.0 } else { 1.0 };
        let x = corner.x + sign(corner.x, picked.center().x) * reach;
        assert_eq!(at(x, corner.y), wanted, "a handle at {corner:?}");
    }
    let middle = at(picked.center().x, outer.top() - reach);
    assert_ne!(middle, wanted, "no handle in the middle of an edge");
}

#[test]
fn show_ink_snapshot() {
    use crate::show::strokes::{InkColor, Nib, Stroke as InkStroke, Width};
    use egui::pos2;
    let strokes = vec![
        InkStroke {
            nib: Nib::Pen,
            color: InkColor::Menu(0),
            width: Width::Medium,
            points: vec![pos2(0.1, 0.3), pos2(0.5, 0.32), pos2(0.9, 0.3)],
            force: Vec::new(),
            at: None,
        },
        InkStroke {
            nib: Nib::Highlighter,
            color: crate::show::strokes::HIGHLIGHTER_YELLOW,
            width: Width::Medium,
            points: vec![pos2(0.2, 0.6), pos2(1.2, 0.6)],
            force: Vec::new(),
            at: None,
        },
        InkStroke {
            nib: Nib::Pen,
            color: InkColor::Rgb(0x00, 0xB0, 0x50),
            width: Width::Medium,
            points: vec![pos2(1.4, 0.2), pos2(1.5, 0.8)],
            force: Vec::new(),
            at: None,
        },
    ];
    let mut h = harness(480.0, 270.0, move |ui, _| {
        let slide = ui.max_rect();
        ui.add(InkLayer::new(slide, &strokes).laser(Some(pos2(1.2, 0.8)), 0));
    });
    h.snapshot("viewer_show_ink");
}

#[test]
fn blank_screen_snapshot() {
    let mut h = harness(320.0, 180.0, |ui, s| {
        let name = s.l10n.text(Key::message("viewer-command-white-screen"));
        ui.columns(2, |c| {
            c[0].add(BlankScreen::new(false, name.clone()));
            c[1].add(BlankScreen::new(true, name.clone()));
        });
    });
    h.snapshot("viewer_blank_screen");
}

#[test]
fn show_grid_snapshot() {
    let mut h = harness(1280.0, 720.0, |ui, s| {
        let texture = picture(ui, s).id();
        let heading = s.l10n.text(Key::message("viewer-show-all-title"));
        ShowGrid::new(heading, 0.5625)
            .slides(6, |i| {
                let n = i as u32 + 1;
                GridSlide {
                    picture: Some(texture),
                    label: match n == 4 {
                        true => s.l10n.text_with(
                            Key::message("viewer-show-all-hidden"),
                            &Args::new().number("number", f64::from(n)),
                        ),
                        false => s.l10n.number(f64::from(n), Some(0)),
                    },
                    hidden: n == 4,
                }
            })
            .current(Some(2))
            .show(ui);
    });
    h.get_by_label("3");
    h.snapshot("viewer_show_grid");
}

#[test]
fn show_menu_snapshot() {
    let mut h = harness(520.0, 520.0, |ui, s| {
        let pen = s.l10n.text(Key::message("viewer-command-pen"));
        let response = ui.add(ShowToolButton::new(&s.look, Icon::Pen, pen));
        // The viewer's rows: each command's name and its keys in the macOS notation.
        let keys = |keys: &str| {
            Some(s.l10n.text_with(
                Key::message("viewer-shortcut"),
                &Args::new().text("keys", keys),
            ))
        };
        let item = |id: &'static str, shortcut, checked: Option<bool>| ShowMenuRow::Item {
            text: s.l10n.text(Key::message(id)),
            shortcut,
            checked,
            enabled: true,
        };
        let rows = vec![
            item("viewer-command-pen", keys("⌘P"), Some(true)),
            item("viewer-command-highlighter", None, Some(false)),
            item("viewer-command-eraser", None, Some(false)),
            ShowMenuRow::Separator,
            ShowMenuRow::Colors {
                text: s.l10n.text(Key::message("viewer-presenter-ink-color")),
                colors: [
                    "viewer-show-color-red",
                    "viewer-show-color-blue",
                    "viewer-show-color-green",
                    "viewer-show-color-yellow",
                    "viewer-show-color-black",
                    "viewer-show-color-white",
                ]
                .iter()
                .map(|k| s.l10n.text(Key::message(k)))
                .collect(),
                chosen: 0,
            },
            ShowMenuRow::Separator,
            item("viewer-command-clear-ink", keys("E"), None),
            item("viewer-command-pen-off", keys("⌘A"), None),
        ];
        show_menu(&s.look, &response, &rows);
    });
    h.get_by_label("펜").click();
    h.run();
    h.snapshot("viewer_show_menu");
}

#[test]
fn every_panel_widget_is_catalogued_and_in_the_gallery() {
    let snapshots = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots");
    let drawn: Vec<&str> = GALLERY
        .iter()
        .flat_map(|(_, w)| w.iter().copied())
        .collect();
    for entry in CATALOGUE {
        assert!(
            drawn.contains(&entry.widget),
            "{} is in no gallery snapshot",
            entry.widget
        );
    }
    for (name, _) in GALLERY {
        assert!(
            snapshots.join(format!("{name}.png")).is_file(),
            "the gallery names {name}, which no snapshot wrote"
        );
    }
    let source = [
        include_str!("mod.rs"),
        include_str!("slide_tile.rs"),
        include_str!("find_results.rs"),
        include_str!("notes_view.rs"),
        include_str!("comments_list.rs"),
        include_str!("animation_parts.rs"),
        include_str!("show_bar.rs"),
        include_str!("show_layers.rs"),
        include_str!("show_parts.rs"),
        include_str!("presenter_parts.rs"),
        include_str!("presenter.rs"),
        include_str!("media_bar.rs"),
    ]
    .concat();
    let defined: Vec<&str> = source
        .lines()
        .filter_map(|l| {
            let rest = l
                .strip_prefix("pub struct ")
                .or_else(|| l.strip_prefix("pub enum "))?;
            rest.split(|c: char| !c.is_alphanumeric() && c != '_')
                .next()
        })
        // The catalogue's own type, and the presenter view's layout, which places its parts and
        // draws none of them.
        .filter(|name| !["PanelWidget", "PresenterLayout"].contains(name))
        .collect();
    for name in defined {
        assert!(
            CATALOGUE
                .iter()
                .any(|e| e.widget == name || e.parts.contains(&name)),
            "{name} is defined in the widget module but not in its CATALOGUE"
        );
    }
}
