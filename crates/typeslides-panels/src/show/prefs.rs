//! The show's settings values (viewer.md 「설정」 슬라이드 쇼, 「쇼 도구 막대와 잉크 도구 막대」): the
//! values an app keeps in its settings document and hands the show in [`super::ShowPrefs`], which
//! the show changes when a menu of the show sets one. Their serialized forms are the settings
//! document's.

use crate::widgets::BarScale;
use serde::{Deserialize, Serialize};

/// The display a slide show is shown on (설정 › 슬라이드 쇼 「쇼를 띄울 디스플레이」, desktop).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShowDisplay {
    /// A display that is not the main one, when there is one.
    #[default]
    Auto,
    /// The main display (「기본 모니터」, PowerPoint 16.114's 「쇼 설정」 lists it beside 「자동」,
    /// measured).
    Main,
    /// The display of this name, while it is connected; else as [`ShowDisplay::Auto`].
    Named(String),
}

/// When the slide show's tools bar shows with a pointer (설정 › 슬라이드 쇼 「쇼 도구 표시」).
/// Touch input shows it on every press whatever this says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToolsBar {
    /// For a while after the pointer moves.
    #[default]
    OnMove,
    /// Never.
    Never,
}

/// The laser pointer's colour (설정 › 슬라이드 쇼 「레이저 포인터 색」).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LaserColour {
    #[default]
    Red,
    Green,
    Blue,
}

/// The pen's ink colour a show starts with (설정 › 슬라이드 쇼 「펜 색」): the pen menu's six.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum InkColour {
    /// `#D13438`.
    #[default]
    Red,
    /// `#0063B1`.
    Blue,
    /// `#107C10`.
    Green,
    /// `#FFB900`.
    Yellow,
    /// `#000000`.
    Black,
    /// `#FFFFFF`.
    White,
}

impl InkColour {
    /// Every colour, in the pen menu's order.
    pub const ALL: [InkColour; 6] = [
        InkColour::Red,
        InkColour::Blue,
        InkColour::Green,
        InkColour::Yellow,
        InkColour::Black,
        InkColour::White,
    ];
}

/// How wide the pen and the highlighter draw: the pen menu's three widths, the middle one
/// PowerPoint's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PenWidth {
    Thin,
    #[default]
    Medium,
    Thick,
}

impl PenWidth {
    pub const ALL: [PenWidth; 3] = [PenWidth::Thin, PenWidth::Medium, PenWidth::Thick];

    /// How many times the middle width it is.
    #[must_use]
    pub fn factor(self) -> f32 {
        match self {
            PenWidth::Thin => 0.5,
            PenWidth::Medium => 1.0,
            PenWidth::Thick => 2.0,
        }
    }
}

/// How far the part eraser reaches: the picker's three sizes, the middle one the eraser's reach.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EraserSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl EraserSize {
    pub const ALL: [EraserSize; 3] = [EraserSize::Small, EraserSize::Medium, EraserSize::Large];
}

/// A screen edge a show toolbar stands along (viewer.md 「쇼 도구 막대와 잉크 도구 막대」): a bar
/// along the top or the bottom lies across, one along the left or the right stands upright.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

impl Edge {
    pub const ALL: [Edge; 4] = [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right];

    /// Whether a bar along it stands upright.
    #[must_use]
    pub fn upright(self) -> bool {
        matches!(self, Edge::Left | Edge::Right)
    }
}

/// Where a show toolbar stands and how it shows.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BarPlace {
    pub edge: Edge,
    /// Where along its edge the bar stands: 0 at the edge's start (left or top), 1 at its end,
    /// as a share of the room the bar leaves.
    pub along: f32,
    /// Whether it stays while the pointer stands still.
    pub pinned: bool,
    /// Whether only its grip shows.
    pub folded: bool,
    /// Whether it shows at all.
    pub open: bool,
}

impl BarPlace {
    /// Holds the place read from a document on its edge; one that is no number is the edge's
    /// start.
    pub fn bound(&mut self) {
        self.along = match self.along.is_finite() {
            true => self.along.clamp(0.0, 1.0),
            false => 0.0,
        };
    }
}

/// How large the show's two toolbars draw (설정 › 슬라이드 쇼 「도구 막대 크기」).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BarSize {
    Small,
    Medium,
    Large,
}

impl BarSize {
    pub const ALL: [BarSize; 3] = [BarSize::Small, BarSize::Medium, BarSize::Large];

    /// The size a device starts with: small with touch input, out of the slide's way; medium
    /// with a pointer.
    #[must_use]
    pub fn default_for(touch: bool) -> BarSize {
        match touch {
            true => BarSize::Small,
            false => BarSize::Medium,
        }
    }

    /// The size the look draws the toolbars at.
    #[must_use]
    pub fn scale(self) -> BarScale {
        match self {
            BarSize::Small => BarScale::Small,
            BarSize::Medium => BarScale::Medium,
            BarSize::Large => BarScale::Large,
        }
    }

    /// Its place among the sizes, smallest first.
    #[must_use]
    pub fn index(self) -> usize {
        match self {
            BarSize::Small => 0,
            BarSize::Medium => 1,
            BarSize::Large => 2,
        }
    }
}

/// The show's two toolbars.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShowBars {
    /// The show tools bar: the steps, the pen, the laser, the zoom, the grid and the options.
    pub controls: BarPlace,
    /// The ink tools bar.
    pub ink: BarPlace,
    /// How large both draw; `None` is the device's own size ([`BarSize::default_for`]).
    pub size: Option<BarSize>,
}

impl Default for ShowBars {
    fn default() -> Self {
        let bar = |edge, along| BarPlace {
            edge,
            along,
            pinned: false,
            folded: false,
            open: true,
        };
        ShowBars {
            controls: bar(Edge::Bottom, 0.0),
            ink: bar(Edge::Left, 0.5),
            size: None,
        }
    }
}

impl ShowBars {
    /// Holds both places read from a document on their edges.
    pub fn bound(&mut self) {
        self.controls.bound();
        self.ink.bound();
    }
}

/// The normal view's two toolbars (viewer.md 「기본 보기에서 그리기」): the ink tools bar and the
/// view tools bar, each closed until 「그리기」 or its command opens it. They share
/// [`ShowBars::size`] with the show's.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DrawBars {
    /// The ink tools bar.
    pub ink: BarPlace,
    /// The view tools bar: the slide steps, the zoom and the show.
    pub view: BarPlace,
}

impl Default for DrawBars {
    fn default() -> Self {
        let bar = |edge, along| BarPlace {
            edge,
            along,
            pinned: false,
            folded: false,
            open: false,
        };
        DrawBars {
            ink: bar(Edge::Left, 0.5),
            view: bar(Edge::Bottom, 0.0),
        }
    }
}

impl DrawBars {
    /// Holds both places read from a document on their edges.
    pub fn bound(&mut self) {
        self.ink.bound();
        self.view.bound();
    }
}

impl LaserColour {
    /// Every colour, in the settings' order.
    pub const ALL: [LaserColour; 3] = [LaserColour::Red, LaserColour::Green, LaserColour::Blue];
}
