//! Text on its own: a label in one of the look's tones, and the notice centred in an empty
//! area (viewer.md 「정보 쪽」 빈 상태와 오류 안내 문구).

use egui::text::LayoutJob;
use egui::{
    Align, Color32, CornerRadius, FontFamily, FontId, Label as EguiLabel, Rect, Response, RichText,
    Role, Sense, Ui, Widget, pos2, vec2,
};
use slideglance_l10n::ScreenText;

use super::{describe, name};
use crate::Look;
use crate::fonts::bold;
use crate::icons::{Icon, IconSize};
use crate::palette::{Palette, colors};
use crate::tokens::{NOTICE_GAP, NOTICE_WIDTH, progress, show, text};

/// How a label's text is drawn: its colour and size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    /// Body text, 12.5 points.
    #[default]
    Body,
    /// Secondary text, as a description or a count beside a field.
    Secondary,
    /// Faint text, as an excerpt or a hint.
    Faint,
    /// The status bar's text, 12 points.
    Status,
    /// An error, as 「결과 없음」 (viewer.md 「색」 오류 빨강).
    Error,
    /// Text on the dark surfaces of the presenter view and the show (viewer.md 「치수」 발표자
    /// 보기).
    Dark,
    /// Text in the show tools bar, as 「슬라이드 n/N」 (viewer.md 「치수」 쇼 도구 막대).
    Tools,
}

impl Tone {
    /// The colour of text in this tone.
    #[must_use]
    pub fn color(self, p: &Palette) -> Color32 {
        match self {
            Tone::Body => p.ink,
            Tone::Secondary | Tone::Status => p.ink_2,
            Tone::Faint => p.ink_3,
            Tone::Error => p.error,
            Tone::Dark => show::TEXT,
            Tone::Tools => show::TOOLS_INK,
        }
    }

    /// The size of text in this tone, in points.
    #[must_use]
    pub fn size(self) -> f32 {
        match self {
            Tone::Status => text::STATUS,
            Tone::Tools => show::TOOLS_TEXT,
            _ => text::BODY,
        }
    }
}

/// What a label shows: screen text the app provides, or text a user wrote.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Content {
    Screen(ScreenText),
    Written(String),
}

impl Content {
    fn as_str(&self) -> &str {
        match self {
            Content::Screen(t) => t.as_str(),
            Content::Written(t) => t,
        }
    }
}

/// A line of text in a [`Tone`], on one line unless it wraps. Screen readers read it as
/// text.
#[derive(Clone, Debug)]
pub struct Label {
    content: Content,
    tone: Tone,
    wrap: bool,
    /// The text's size and the height of its lines, in points, when not the tone's.
    size: Option<f32>,
    line_height: Option<f32>,
}

impl Label {
    /// The label `text`, in the body tone.
    #[must_use]
    pub fn new(text: ScreenText) -> Self {
        Label {
            content: Content::Screen(text),
            tone: Tone::Body,
            wrap: false,
            size: None,
            line_height: None,
        }
    }

    /// A label of what a user wrote, shown as written: a presentation's name, its notes, an
    /// excerpt of its text. Never the app's own words, which are [`ScreenText`].
    #[must_use]
    pub fn written(text: impl Into<String>) -> Self {
        Label {
            content: Content::Written(text.into()),
            tone: Tone::Body,
            wrap: false,
            size: None,
            line_height: None,
        }
    }

    /// Draws the label in `tone`.
    #[must_use]
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Wraps the text at the width it is given instead of keeping it on one line.
    #[must_use]
    pub fn wrap(mut self) -> Self {
        self.wrap = true;
        self
    }

    /// Draws the text `points` large instead of the tone's size, for a part whose text the
    /// mockup sets apart (the alt text pane's sentences).
    #[must_use]
    pub fn size(mut self, points: f32) -> Self {
        self.size = Some(points);
        self
    }

    /// Lays the wrapped lines `points` apart, baseline to baseline, instead of the font's own
    /// height.
    #[must_use]
    pub fn line_height(mut self, points: f32) -> Self {
        self.line_height = Some(points);
        self
    }

    fn points(&self) -> f32 {
        self.size.unwrap_or(self.tone.size())
    }
}

impl Label {
    /// The width the label takes on one line.
    pub(crate) fn measure(&self, ui: &Ui) -> f32 {
        ui.painter()
            .layout_no_wrap(
                self.content.as_str().to_owned(),
                FontId::new(self.points(), FontFamily::Proportional),
                self.tone.color(colors(ui)),
            )
            .size()
            .x
    }
}

impl Widget for Label {
    fn ui(self, ui: &mut Ui) -> Response {
        let rich = RichText::new(self.content.as_str())
            .size(self.points())
            .line_height(self.line_height)
            .family(FontFamily::Proportional)
            .color(self.tone.color(colors(ui)));
        let label = EguiLabel::new(rich).selectable(false);
        let label = if self.wrap {
            label.wrap()
        } else {
            label.extend()
        };
        ui.add(label)
    }
}

/// A notice centred in an empty area: why nothing is shown there (「열린 프레젠테이션이 없습니다」,
/// 「슬라이드가 없습니다」) as its title, and an optional hint sentence under it, both wrapped at
/// [`NOTICE_WIDTH`] (mockup `vwEmpty`: title 18, hint 14, 12 apart). Screen readers read the
/// title as the notice's name and the hint as its description.
#[derive(Clone, Debug)]
pub struct Notice<'a> {
    title: ScreenText,
    hint: Option<ScreenText>,
    dark: bool,
    progress: Option<Bar>,
    icon: Option<(&'a Look, Icon)>,
}

/// The bar under a notice's hint.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Bar {
    /// Filled to this much of its width (0 to 1).
    Done(f32),
    /// A segment sweeping along it: running, how far not known.
    Busy,
}

impl<'a> Notice<'a> {
    /// The notice titled `title`.
    #[must_use]
    pub fn new(title: ScreenText) -> Self {
        Notice {
            title,
            hint: None,
            dark: false,
            progress: None,
            icon: None,
        }
    }

    /// Draws `icon` above the title, [`IconSize::S48`] wide in the muted ink (mockup `vwEmpty`).
    #[must_use]
    pub fn icon(mut self, look: &'a Look, icon: Icon) -> Self {
        self.icon = Some((look, icon));
        self
    }

    /// Draws a progress bar under the hint, filled to `done` (0 to 1) of its width: how far
    /// what the notice waits for has come (「프레젠테이션을 여는 중입니다」 and the bytes read).
    #[must_use]
    pub fn progress(mut self, done: f32) -> Self {
        self.progress = Some(Bar::Done(done.clamp(0.0, 1.0)));
        self
    }

    /// Draws a bar under the hint with a segment sweeping along it: what the notice waits for
    /// is running and how far it has come is not known. The notice asks for frames at
    /// [`progress::BUSY_FRAME`] while it is drawn, and for none once it is not.
    #[must_use]
    pub fn busy(mut self) -> Self {
        self.progress = Some(Bar::Busy);
        self
    }

    /// Writes `hint` under the title.
    #[must_use]
    pub fn hint(mut self, hint: ScreenText) -> Self {
        self.hint = Some(hint);
        self
    }

    /// Draws the notice in `tone`: [`Tone::Dark`] over the show, the light colours otherwise.
    #[must_use]
    pub fn tone(mut self, tone: Tone) -> Self {
        self.dark = tone == Tone::Dark;
        self
    }
}

/// Where a busy bar's segment stands at `time` seconds, as the start and end of the track's
/// width (0 to 1): it enters at the left, crosses, and leaves at the right once each
/// [`progress::BUSY_PERIOD`].
fn busy_segment(time: f64) -> (f32, f32) {
    let period = progress::BUSY_PERIOD.as_secs_f64();
    let at = (time.rem_euclid(period) / period) as f32;
    let head = at * (1.0 + progress::BUSY_SEGMENT);
    (
        (head - progress::BUSY_SEGMENT).clamp(0.0, 1.0),
        head.clamp(0.0, 1.0),
    )
}

impl Widget for Notice<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let area = ui.available_rect_before_wrap();
        let width = area.width().min(NOTICE_WIDTH);
        let (title_color, hint_color) = if self.dark {
            (show::TEXT, show::TEXT)
        } else {
            (colors(ui).ink, colors(ui).ink_2)
        };
        let title = ui.painter().layout(
            self.title.as_str().to_owned(),
            FontId::new(text::NOTICE_TITLE, bold()),
            title_color,
            width,
        );
        // The hint's lines are centred, each on the notice's middle (mockup `.vw-empty`, `text-align: center`).
        let hint = self.hint.as_ref().map(|h| {
            let mut job = LayoutJob::simple(
                h.as_str().to_owned(),
                FontId::new(text::NOTICE_HINT, FontFamily::Proportional),
                hint_color,
                width,
            );
            job.halign = Align::Center;
            ui.painter().layout_job(job)
        });
        let bar = self
            .progress
            .map(|_| progress::GAP + progress::HEIGHT)
            .unwrap_or(0.0);
        let side = f32::from(IconSize::S48.points());
        let icon = self.icon.map_or(0.0, |_| side + NOTICE_GAP);
        let height =
            icon + title.size().y + hint.as_ref().map_or(0.0, |h| NOTICE_GAP + h.size().y) + bar;
        let response = ui.allocate_rect(area, Sense::hover());
        let mut y = area.center().y - height / 2.0;
        if let Some((look, glyph)) = self.icon {
            look.paint_icon(
                ui,
                glyph,
                IconSize::S48,
                pos2(area.center().x - side / 2.0, y),
                colors(ui).ink_3,
                true,
            );
            y += icon;
        }
        let title_height = title.size().y;
        ui.painter().galley(
            pos2(area.center().x - title.size().x / 2.0, y),
            title,
            title_color,
        );
        y += title_height + NOTICE_GAP;
        if let Some(h) = hint {
            let hint_height = h.size().y;
            ui.painter().galley(pos2(area.center().x, y), h, hint_color);
            y += hint_height;
        }
        if let Some(bar) = self.progress {
            let width = progress::WIDTH.min(area.width());
            let track = Rect::from_min_size(
                pos2(area.center().x - width / 2.0, y + progress::GAP),
                vec2(width, progress::HEIGHT),
            );
            let radius = CornerRadius::same(progress::RADIUS);
            ui.painter()
                .rect_filled(track, radius, colors(ui).progress_track);
            let (from, to) = match bar {
                Bar::Done(done) => (0.0, done),
                Bar::Busy => {
                    ui.ctx().request_repaint_after(progress::BUSY_FRAME);
                    busy_segment(ui.input(|i| i.time))
                }
            };
            let filled = Rect::from_min_max(
                pos2(track.min.x + width * from, track.min.y),
                pos2(track.min.x + width * to, track.max.y),
            );
            ui.painter()
                .rect_filled(filled, radius, colors(ui).progress_fill);
        }
        name(&response, Role::Label, true, &self.title);
        if let Some(h) = &self.hint {
            describe(&response, h);
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::busy_segment;

    /// A busy bar's segment enters at the left, crosses, and leaves at the right each period.
    #[test]
    fn the_busy_segment_crosses_the_track() {
        assert_eq!(busy_segment(0.0), (0.0, 0.0));
        let (from, to) = busy_segment(0.75);
        assert!(from > 0.0 && to < 1.0 && to > from, "{from} {to}");
        assert_eq!(busy_segment(1.5), (0.0, 0.0));
        let (from, to) = busy_segment(1.49);
        assert!(from > 0.95 && to == 1.0, "{from} {to}");
    }
}
