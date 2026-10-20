//! Text on its own: a label in one of the look's tones, and the notice centred in an empty
//! area (viewer.md 「정보 쪽」 빈 상태와 오류 안내 문구).

use egui::{
    Color32, FontFamily, FontId, Label as EguiLabel, Response, RichText, Role, Sense, Ui, Widget,
};
use slideglance_l10n::ScreenText;

use super::name;

use crate::tokens::{ERROR, INK, INK_2, INK_3, NOTICE_WIDTH, show, text};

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
}

impl Tone {
    /// The colour of text in this tone.
    #[must_use]
    pub fn color(self) -> Color32 {
        match self {
            Tone::Body => INK,
            Tone::Secondary | Tone::Status => INK_2,
            Tone::Faint => INK_3,
            Tone::Error => ERROR,
            Tone::Dark => show::TEXT,
        }
    }

    /// The size of text in this tone, in points.
    #[must_use]
    pub fn size(self) -> f32 {
        match self {
            Tone::Status => text::STATUS,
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
}

impl Label {
    /// The label `text`, in the body tone.
    #[must_use]
    pub fn new(text: ScreenText) -> Self {
        Label {
            content: Content::Screen(text),
            tone: Tone::Body,
            wrap: false,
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
}

impl Widget for Label {
    fn ui(self, ui: &mut Ui) -> Response {
        let rich = RichText::new(self.content.as_str())
            .size(self.tone.size())
            .family(FontFamily::Proportional)
            .color(self.tone.color());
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
/// 「슬라이드가 없습니다」), wrapped at [`NOTICE_WIDTH`].
#[derive(Clone, Debug)]
pub struct Notice {
    text: ScreenText,
    tone: Tone,
}

impl Notice {
    /// The notice `text`.
    #[must_use]
    pub fn new(text: ScreenText) -> Self {
        Notice {
            text,
            tone: Tone::Secondary,
        }
    }

    /// Draws the notice in `tone`, as [`Tone::Dark`] over the show.
    #[must_use]
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
}

impl Widget for Notice {
    fn ui(self, ui: &mut Ui) -> Response {
        let area = ui.available_rect_before_wrap();
        let color = self.tone.color();
        let galley = ui.painter().layout(
            self.text.as_str().to_owned(),
            FontId::new(self.tone.size(), FontFamily::Proportional),
            color,
            area.width().min(NOTICE_WIDTH),
        );
        let response = ui.allocate_rect(area, Sense::hover());
        let at = area.center() - galley.size() / 2.0;
        ui.painter().galley(at, galley, color);
        name(&response, Role::Label, true, &self.text);
        response
    }
}
