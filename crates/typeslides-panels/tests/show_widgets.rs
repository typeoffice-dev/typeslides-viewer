//! The gallery of the presentation's show widgets, drawn with the look in the look's widget
//! gallery's harness: the show's end screen, tools and trigger places, a medium's controls and
//! the presenter view's parts. Each frame is compared with its snapshot in Korean and read for a
//! text that does not fit in every language the apps ship.
#![cfg(not(target_arch = "wasm32"))]
#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "the gallery draws the widgets with egui as the look's own gallery does"
)]

use crate::common;
use typecore_look::fit as pseudo;

use std::cell::Cell;
use std::sync::Arc;

use egui::{Color32, ColorImage, Id, Rect, TextureHandle, TextureOptions, Theme, Ui, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use typecore_font::AppFonts;
use typecore_l10n::{Args, Key, Language, Localizer};
use typecore_look::palette::colors;
use typecore_look::widgets::{CommandButton, Place, Surface};
use typecore_look::{Icon, Look};
use typeslides_panels::widgets::{
    CaptionLine, ClickHighlight, EndScreen, MediaBar, MediaBarNames, MediaMark, NextEnd,
    PresenterButton, PresenterLine, PresenterProgress, PresenterText, PresenterTool, ShowTools,
    StripTile, TriggerSpot,
};

use common::copy;

/// What a frame test does with the frame it drew.
#[derive(Clone, Copy)]
enum Mode {
    /// Compare it with its snapshot, drawn in Korean.
    Snapshot,
    /// Read it for a text that is cut, off screen or over another, drawn in the language.
    Fit(Language),
}

thread_local! {
    static MODE: Cell<Mode> = const { Cell::new(Mode::Snapshot) };
}

fn language() -> Language {
    match MODE.get() {
        Mode::Snapshot => Language::Korean,
        Mode::Fit(language) => language,
    }
}

/// Ends a frame test: the snapshot `name`, or the fit check of the frame in the language the
/// run draws in.
fn finish(h: &mut Harness<'static, State>, name: &str) {
    match MODE.get() {
        Mode::Snapshot => h.snapshot(name),
        Mode::Fit(language) => {
            let screen = h.ctx.content_rect();
            pseudo::assert_fits(h.output(), screen, &format!("{name}, {language:?}"));
        }
    }
}

struct State {
    look: Look,
    l10n: Localizer,
    app: Arc<AppFonts>,
    ready: bool,
}

fn harness(
    width: f32,
    height: f32,
    pixels_per_point: f32,
    mut draw: impl FnMut(&mut Ui, &mut State) + 'static,
) -> Harness<'static, State> {
    let state = State {
        look: Look::new(),
        l10n: common::localizer(language()),
        app: common::app_fonts(),
        ready: false,
    };
    let mut harness = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(width, height))
        .with_pixels_per_point(pixels_per_point)
        .build_ui_state(
            move |ui, s: &mut State| {
                if !s.ready {
                    let app = Arc::clone(&s.app);
                    s.look.set_fonts(ui.ctx(), &app, language());
                    s.look.apply(ui.ctx());
                    s.ready = true;
                }
                draw(ui, s);
            },
            state,
        );
    harness.run();
    harness
}

/// The show's black end screen with its sentence.
#[test]
fn end_screen_snapshot() {
    let mut h = harness(760.0, 240.0, 1.0, |ui, s| {
        ui.add(EndScreen::new(copy(&s.l10n, "w-show-ended")));
    });
    finish(&mut h, "viewer_end_screen");
}

/// The place of a trigger shape, focused, read by its name.
#[test]
fn trigger_spot_snapshot() {
    let mut h = harness(320.0, 200.0, 1.0, |ui, _| {
        let rect = Rect::from_min_size(ui.min_rect().min + vec2(40.0, 40.0), vec2(160.0, 90.0));
        let response = ui.add(TriggerSpot::new(rect, "Button".to_owned()));
        response.request_focus();
    });
    h.get_by_label("Button");
    finish(&mut h, "viewer_trigger_spot");
}

/// The show tools bar of a touch screen with 「쇼 마침」, 「이전」 and 「다음」.
#[test]
fn show_tools_snapshot() {
    let mut h = harness(420.0, 160.0, 1.0, |ui, s| {
        let screen = ui.max_rect();
        let ctx = ui.ctx().clone();
        ShowTools::new(screen).show(&ctx, |ui| {
            let end = copy(&s.l10n, "w-end-show");
            ui.add(
                CommandButton::new(&s.look, Place::Toolbar, Some(Icon::DismissCircle), end)
                    .dark(true),
            );
            for (icon, id) in [
                (Icon::ChevronLeft, "w-previous"),
                (Icon::ChevronRight, "w-next"),
            ] {
                let text = copy(&s.l10n, id);
                ui.add(
                    CommandButton::new(&s.look, Place::ToolbarIcon, Some(icon), text).dark(true),
                );
            }
        });
    });
    finish(&mut h, "viewer_show_tools");
}

/// A slide picture standing in for the canvas's: a plain 16:9 image, made once per context.
fn picture(ui: &Ui) -> TextureHandle {
    let id = Id::unique("gallery slide");
    if let Some(texture) = ui.ctx().data(|d| d.get_temp::<TextureHandle>(id)) {
        return texture;
    }
    let image = ColorImage::new(
        [160, 90],
        vec![Color32::from_rgb(0xDD, 0xE6, 0xF3); 160 * 90],
    );
    let texture = ui
        .ctx()
        .load_texture("gallery slide", image, TextureOptions::LINEAR);
    ui.ctx().data_mut(|d| d.insert_temp(id, texture.clone()));
    texture
}

/// The presenter view's parts at the size the display they were read on gives them: the top
/// tools, the timer's text and buttons with 「일시 중지됨」, the time of day, the position with its
/// progress, 「이전」 off and 「다음」, a bottom tool on and off, the heading, notes and the line
/// for no notes, a separating line, the end of the show in the next slide's place, and strip
/// previews (the slide shown, a hidden one, one still drawn).
#[test]
fn presenter_parts_snapshot() {
    let mut h = harness(900.0, 420.0, 1.0, |ui, s| {
        let texture = picture(ui).id();
        let t = |id: &'static str| copy(&s.l10n, id);
        let look = &s.look;
        Surface::DarkPanel.frame(colors(ui)).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                ui.add(PresenterTool::new(
                    look,
                    Icon::DismissCircle,
                    t("w-end-show"),
                    1.0,
                ));
                ui.add(PresenterTool::new(
                    look,
                    Icon::Info,
                    s.l10n.text(Key::attribute("w-shortcuts", "tips")),
                    1.0,
                ));
                ui.add(
                    PresenterTool::new(look, Icon::ArrowSwap, t("w-swap-displays"), 1.0)
                        .enabled(false),
                );
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 18.0;
                // The elapsed time the show's clock writes for 482 seconds.
                ui.add(PresenterText::elapsed("08:02", 1.0));
                let icon = vec2(20.0, 20.0);
                ui.add(
                    PresenterButton::new(look, Icon::Play, t("w-resume-timer"), icon, 20.0)
                        .timer(),
                );
                ui.add(
                    PresenterButton::new(
                        look,
                        Icon::ArrowCounterclockwise,
                        t("w-restart-timer"),
                        icon,
                        20.0,
                    )
                    .timer(),
                );
                ui.add(PresenterText::paused(t("w-paused"), 1.0));
                ui.add(PresenterText::time_of_day(s.l10n.time_of_day(14, 40), 1.0));
            });
            ui.horizontal(|ui| {
                let tool = vec2(30.0, 35.0);
                ui.add(
                    PresenterButton::new(look, Icon::Pen, t("w-pen"), tool, 28.0)
                        .tool()
                        .on(true),
                );
                ui.add(PresenterButton::new(look, Icon::Cursor, t("w-laser"), tool, 28.0).tool());
                let step = vec2(19.0, 34.0);
                ui.add(
                    PresenterButton::new(look, Icon::ChevronLeft, t("w-previous"), step, 34.0)
                        .step()
                        .enabled(false),
                );
                ui.vertical(|ui| {
                    ui.add(PresenterText::position(
                        s.l10n.text_with(
                            Key::message("w-position"),
                            &Args::new().number("number", 3.0).number("count", 5.0),
                        ),
                        1.0,
                    ));
                    ui.allocate_ui(vec2(110.0, 7.5), |ui| ui.add(PresenterProgress::new(0.6)));
                });
                ui.add(
                    PresenterButton::new(look, Icon::ChevronRight, t("w-next"), step, 34.0).step(),
                );
                ui.add(
                    PresenterButton::new(
                        look,
                        Icon::FontIncrease,
                        t("w-notes-larger"),
                        vec2(20.0, 20.0),
                        20.0,
                    )
                    .notes_size(),
                );
            });
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(300.0);
                    ui.add(PresenterText::heading(t("w-next-heading"), 1.0));
                    ui.add(PresenterText::notes(
                        "매출은 신규 계약 34건이 이끌었다고 설명한다. 4분기 막대는 예상치이므로 회색으로 \
                         표시했다는 점을 말한다.",
                        22.0,
                    ));
                    ui.allocate_ui(vec2(300.0, 1.0), |ui| ui.add(PresenterLine));
                    ui.add(PresenterText::no_notes(t("w-notes-empty"), 22.0));
                });
                ui.allocate_ui(vec2(220.0, 124.0), |ui| {
                    ui.add(NextEnd::new(t("w-show-end-label"), 22.0))
                });
                let size = vec2(104.0, 58.5);
                let name = |n: &str| n.to_owned();
                let number = |n: f64| s.l10n.number(n, Some(0));
                ui.add(
                    StripTile::new(Some(texture), size, number(1.0), name("1"), 1.0).current(true),
                );
                ui.add(
                    StripTile::new(Some(texture), size, number(2.0), name("2"), 1.0).hidden(true),
                );
                ui.add(StripTile::new(None, size, number(3.0), name("3"), 1.0));
            });
        });
    });
    finish(&mut h, "viewer_presenter_parts");
}

/// A medium's parts over a video's place (mockup 「뷰어 · 슬라이드 쇼 · 미디어 컨트롤」,
/// 「온라인 미디어」, 「자막」, 「클릭 강조」): the controls of a video playing with two bookmarks and of one paused
/// and muted, the mark on two media that wait for a press, a caption at the video's lower edge, and the outline of a shape held pressed.
#[test]
fn media_parts_snapshot() {
    let mut h = harness(760.0, 420.0, 1.0, |ui, s| {
        let names = MediaBarNames {
            play: copy(&s.l10n, "w-media-play"),
            pause: copy(&s.l10n, "w-media-pause"),
            back: copy(&s.l10n, "w-media-back"),
            forward: copy(&s.l10n, "w-media-forward"),
            mute: copy(&s.l10n, "w-media-mute"),
            unmute: copy(&s.l10n, "w-media-unmute"),
            progress: copy(&s.l10n, "w-media-progress"),
        };
        let screen = ui.max_rect();
        let video =
            |x: f32, y: f32| Rect::from_min_size(screen.min + vec2(x, y), vec2(320.0, 180.0));
        let (playing, paused) = (video(20.0, 20.0), video(400.0, 20.0));
        for rect in [playing, paused] {
            ui.painter()
                .rect_filled(rect, 0.0, Color32::from_rgb(0x3B, 0x4A, 0x5A));
        }
        let ctx = ui.ctx().clone();
        let _ = MediaBar::new(&s.look, Id::unique("playing"), playing, screen, &names)
            .state(
                true,
                false,
                12_480.0,
                (0.0, Some(30_000.0)),
                vec![7_500.0, 21_000.0],
                "0:12.48".to_owned(),
            )
            .show(&ctx);
        let _ = MediaBar::new(&s.look, Id::unique("paused"), paused, screen, &names)
            .state(
                false,
                true,
                16_020.0,
                (0.0, Some(30_000.0)),
                Vec::new(),
                "0:16.02".to_owned(),
            )
            .show(&ctx);
        // A medium that waits for a press, and one as small as a sound's icon.
        let icon = Rect::from_min_size(screen.min + vec2(400.0, 300.0), vec2(20.0, 20.0));
        let online = copy(&s.l10n, "w-media-online");
        for (id, rect) in [("waiting", paused), ("icon", icon)] {
            let _ = MediaMark::new(&s.look, Id::unique(id), rect, online.clone()).show(&ctx);
        }
        CaptionLine::new(
            playing,
            "올해 분기 매출은 전년보다 12% 늘었습니다.".to_owned(),
        )
        .show(&ctx, Id::unique("caption"));
        let pressed = Rect::from_min_size(screen.min + vec2(120.0, 290.0), vec2(220.0, 90.0));
        ui.add(ClickHighlight::new(pressed));
    });
    finish(&mut h, "viewer_media_parts");
}

/// Every frame of this file fits in every language the apps ship.
#[test]
fn every_show_frame_fits_in_every_language() {
    let frames: &[(&str, fn())] = &[
        ("end_screen_snapshot", end_screen_snapshot),
        ("trigger_spot_snapshot", trigger_spot_snapshot),
        ("show_tools_snapshot", show_tools_snapshot),
        ("presenter_parts_snapshot", presenter_parts_snapshot),
        ("media_parts_snapshot", media_parts_snapshot),
    ];
    let mut failures = Vec::new();
    pseudo::every_language(|language| {
        MODE.set(Mode::Fit(language));
        for (name, frame) in frames {
            if std::panic::catch_unwind(frame).is_err() {
                failures.push(format!("{name} in {language:?}"));
            }
        }
    });
    MODE.set(Mode::Snapshot);
    assert!(
        failures.is_empty(),
        "frames with a text that does not fit: {failures:#?}"
    );
}
