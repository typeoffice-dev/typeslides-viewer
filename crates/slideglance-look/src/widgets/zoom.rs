//! The status bar's zoom control (viewer.md 「창 구성」 상태 표시줄: 확대/축소 막대와 배율, 「창에
//! 맞춤」; mockup `statusbar` `.zoom`): 「−」, the slider, 「+」, the percentage and the 「창에 맞춤」
//! button. The steps are the caller's (the canvas's `ZOOM_STEPS`); the control picks among them
//! and computes no scale of its own.

use egui::{
    Align2, CornerRadius, FontFamily, FontId, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui,
    WidgetInfo, pos2, vec2,
};
use slideglance_l10n::ScreenText;

use super::status::{StatusSegment, StatusState};
use super::{line, name};
use crate::Look;
use crate::form::Metrics;
use crate::icons::Icon;
use crate::palette::colors;
use crate::tokens::zoom::*;
use crate::tokens::{LINE_WIDTH, text};

/// The names the control gives screen readers and tooltips.
#[derive(Clone, Debug)]
pub struct ZoomNames {
    /// 「축소」.
    pub zoom_out: ScreenText,
    /// 「확대」.
    pub zoom_in: ScreenText,
    /// The slider's name (「확대/축소」).
    pub slider: ScreenText,
    /// 「창에 맞춤」.
    pub fit: ScreenText,
}

/// What the control's user asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ZoomAnswer {
    /// The step at this scale.
    Scale(f32),
    /// 「창에 맞춤」.
    Fit,
}

/// The zoom control over `steps` (ascending scales), showing `scale`, the scale the slide is
/// drawn at now (a fitted one included), as `percent`; before a slide is drawn the scale is not
/// known and reads as a dash (mockup `statusbar` zoom 「—」).
#[derive(Debug)]
pub struct ZoomSlider<'a> {
    look: &'a Look,
    steps: &'a [f32],
    scale: f32,
    percent: Option<ScreenText>,
    names: ZoomNames,
    fitted: bool,
    compact: bool,
}

impl<'a> ZoomSlider<'a> {
    /// The control over `steps` at `scale`, written `percent`, `None` while no slide is drawn.
    #[must_use]
    pub fn new(
        look: &'a Look,
        steps: &'a [f32],
        scale: f32,
        percent: Option<ScreenText>,
        names: ZoomNames,
    ) -> Self {
        ZoomSlider {
            look,
            steps,
            scale,
            percent,
            names,
            fitted: false,
            compact: false,
        }
    }

    /// Draws only the scale and 「창에 맞춤」, as the touch screens narrower than the wide class do,
    /// whose fingers change the scale (viewer.md 「너비 등급과 터치 배치」 상태 표시줄).
    #[must_use]
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    /// Whether the slide is fitted to the window now, which 「창에 맞춤」 shows on.
    #[must_use]
    pub fn fitted(mut self, fitted: bool) -> Self {
        self.fitted = fitted;
        self
    }

    /// The step after `scale` in `steps`, larger or smaller; the end step past the ends.
    fn step(&self, larger: bool) -> Option<f32> {
        let next = if larger {
            self.steps.iter().find(|s| **s > self.scale * 1.001)
        } else {
            self.steps.iter().rev().find(|s| **s < self.scale / 1.001)
        };
        next.or(if larger {
            self.steps.last()
        } else {
            self.steps.first()
        })
        .copied()
    }

    /// Where `scale` stands along the slider, 0 at the first step and 1 at the last, between
    /// two steps in proportion.
    fn position(&self, scale: f32) -> f32 {
        let n = self.steps.len();
        if n < 2 {
            return 0.0;
        }
        let last = (n - 1) as f32;
        match self.steps.iter().position(|s| *s >= scale) {
            None => 1.0,
            Some(0) => 0.0,
            Some(i) => {
                let (a, b) = (self.steps[i - 1], self.steps[i]);
                let within = if b > a { (scale - a) / (b - a) } else { 0.0 };
                ((i - 1) as f32 + within) / last
            }
        }
    }

    /// Draws the control in a row of `ui`; what was asked for.
    pub fn show(self, ui: &mut Ui) -> Option<ZoomAnswer> {
        let mut answer = None;
        ui.spacing_mut().item_spacing.x = GAP;
        if !self.compact {
            answer = self.signs_and_track(ui);
        }
        self.scale_and_fit(ui).or(answer)
    }

    /// 「−」, the track and 「+」; what was asked for.
    fn signs_and_track(&self, ui: &mut Ui) -> Option<ZoomAnswer> {
        let mut answer = None;
        if sign(ui, "\u{2212}", &self.names.zoom_out).clicked() {
            answer = self.step(false).map(ZoomAnswer::Scale);
        }
        let (rect, track) = ui.allocate_exact_size(
            vec2(TRACK_WIDTH, Metrics::of(ui).status_segment),
            Sense::drag(),
        );
        let bar = Rect::from_center_size(rect.center(), vec2(TRACK_WIDTH, TRACK_HEIGHT));
        if let Some(at) = track.interact_pointer_pos()
            && !self.steps.is_empty()
        {
            let fraction = ((at.x - bar.left()) / bar.width()).clamp(0.0, 1.0);
            let index = (fraction * (self.steps.len() - 1) as f32).round() as usize;
            let chosen = self.steps[index.min(self.steps.len() - 1)];
            if (chosen - self.scale).abs() > self.scale * 0.001 {
                answer = Some(ZoomAnswer::Scale(chosen));
            }
        }
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            painter.rect_filled(bar, CornerRadius::same(TRACK_RADIUS), colors(ui).zoom_track);
            let x = bar.left() + bar.width() * self.position(self.scale);
            let thumb = Rect::from_center_size(pos2(x, bar.center().y), vec2(THUMB, THUMB));
            painter.rect(
                thumb,
                CornerRadius::same(u8::MAX),
                colors(ui).panel,
                Stroke::new(LINE_WIDTH, colors(ui).zoom_thumb_border),
                StrokeKind::Inside,
            );
        }
        let (slider_name, percent) = (self.names.slider.as_str().to_owned(), self.percent.clone());
        track.widget_info(move || {
            let mut info = WidgetInfo::labeled(Role::Slider, true, slider_name.clone());
            info.current_text_value = percent.as_ref().map(|p| p.as_str().to_owned());
            info
        });
        if sign(ui, "+", &self.names.zoom_in).clicked() {
            answer = self.step(true).map(ZoomAnswer::Scale);
        }
        answer
    }

    /// The scale written and 「창에 맞춤」; whether it was pressed.
    fn scale_and_fit(&self, ui: &mut Ui) -> Option<ZoomAnswer> {
        let mut answer = None;
        match &self.percent {
            Some(percent) => {
                let galley = line(
                    ui,
                    percent,
                    text::STATUS,
                    FontFamily::Proportional,
                    colors(ui).ink_2,
                );
                let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
                ui.painter().galley(rect.min, galley, colors(ui).ink_2);
                name(&response, Role::Label, true, percent);
            }
            // A scale not known yet: the dash glyph the control draws, as it draws its signs.
            None => {
                let font = FontId::new(text::STATUS, FontFamily::Proportional);
                let galley =
                    ui.painter()
                        .layout_no_wrap("\u{2014}".to_owned(), font, colors(ui).ink_2);
                let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
                ui.painter().galley(rect.min, galley, colors(ui).ink_2);
                response.widget_info(|| WidgetInfo::labeled(Role::Label, true, "\u{2014}"));
            }
        }
        let state = if self.fitted {
            StatusState::On
        } else {
            StatusState::Plain
        };
        let fit = StatusSegment::icon_button(self.look, Icon::ZoomFit, self.names.fit.clone())
            .state(state);
        if ui.add(fit).clicked() {
            answer = Some(ZoomAnswer::Fit);
        }
        answer
    }
}

/// 「−」 or 「+」: the sign drawn as a button named `text`, as wide as its glyph (mockup
/// `statusbar` `.zoom`, where the signs are its text).
fn sign(ui: &mut Ui, glyph: &str, text: &ScreenText) -> Response {
    let font = FontId::new(text::STATUS, FontFamily::Proportional);
    let width = ui
        .painter()
        .layout_no_wrap(glyph.to_owned(), font.clone(), colors(ui).ink_2)
        .size()
        .x;
    let m = Metrics::of(ui);
    let (rect, response) = ui.allocate_exact_size(
        vec2(width.max(m.min_target), m.status_segment),
        Sense::click(),
    );
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(SIGN_RADIUS), colors(ui).hover);
    }
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        font,
        colors(ui).ink_2,
    );
    let response = response.on_hover_text(text.as_str());
    name(&response, Role::Button, true, text);
    response
}
