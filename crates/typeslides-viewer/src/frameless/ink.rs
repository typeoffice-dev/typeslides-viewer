//! The ink a frameless viewer tells its host (embedding.md 「잉크」): the tool that is on, each
//! stroke finished, and how the session answered the edit that kept it, as the host's own
//! interface and storage need them.

use super::{ArgValue, CallArgs, CallError, FrameEvent};
use crate::Viewer;
use crate::settings::EraserSize;
use typecore_model::ink::InkEffect;
use typeslides_panels::show::ink::kept::rgb_of;
use typeslides_panels::show::strokes::{InkColor, MAX_POINTS, Nib, Stroke, Tool, Width};
use typeslides_render::slide_size;

/// Where the strokes drawn go.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InkTarget {
    /// Into the presentation: each finished stroke is one edit the session writes.
    #[default]
    Deck,
    /// To the host: each finished stroke is an event and the viewer keeps it for display, the
    /// presentation stays as it was.
    Host,
}

impl InkTarget {
    /// The target's name in a state and an option.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            InkTarget::Deck => "deck",
            InkTarget::Host => "host",
        }
    }
}

/// The ink tool that is on and what it draws with.
#[derive(Clone, Debug, PartialEq)]
pub struct InkState {
    /// `pen`, `highlighter`, `pencil`, `eraser`, `part-eraser`, `segment-eraser` or
    /// `ink-select`: the identifier of the command that turns it on.
    pub tool: &'static str,
    /// The colour of the pen or the highlighter.
    pub color: [u8; 3],
    /// `thin`, `medium` or `thick`.
    pub width: &'static str,
    /// Whether every stroke is held straight, as ⇧ does.
    pub straight_line: bool,
    /// Whether a stroke near a shape becomes that shape.
    pub shapes: bool,
    /// Whether a stroke held still at its end is made straight when it nearly is.
    pub hold_to_straighten: bool,
    /// Whether a highlighter stroke is laid on the words it passed over.
    pub snap_to_text: bool,
    /// Whether a finger draws.
    pub touch: bool,
    pub target: InkTarget,
    /// How many strokes are picked.
    pub selection: usize,
}

/// A stroke finished, in the host's terms.
#[derive(Clone, Debug, PartialEq)]
pub struct StrokeInfo {
    /// The slide it was drawn on, from 0.
    pub slide: usize,
    /// `pen`, `highlighter` or `pencil`.
    pub tool: &'static str,
    pub color: [u8; 3],
    /// `thin`, `medium` or `thick`.
    pub width: &'static str,
    /// The points as x and y in slide pixels, one after the other.
    pub points: Vec<f32>,
    /// The pressure at each point (0 to 1) where the pointer gave one, else `None`.
    pub pressure: Option<Vec<f32>>,
    /// When the stroke began, in milliseconds since the Unix epoch.
    pub at: Option<f64>,
}

fn width_name(width: Width) -> &'static str {
    match width {
        Width::Thin => "thin",
        Width::Medium => "medium",
        Width::Thick => "thick",
    }
}

/// The stroke a host gave back, in slide heights; `None` for one that cannot be drawn (fewer than
/// two coordinates, a coordinate that is not finite, a tool that is not a pen's). A stroke keeps
/// its first [`MAX_POINTS`] points, as a stroke drawn does.
fn stroke_of(info: &StrokeInfo, height: f32) -> Option<Stroke> {
    if info.points.len() < 2
        || !info.points.len().is_multiple_of(2)
        || !info.points.iter().all(|v| v.is_finite())
    {
        return None;
    }
    let nib = match info.tool {
        "pen" => Nib::Pen,
        "pencil" => Nib::Effect(InkEffect::Pencil),
        "highlighter" => Nib::Highlighter,
        _ => return None,
    };
    let width = match info.width {
        "thin" => Width::Thin,
        "thick" => Width::Thick,
        _ => Width::Medium,
    };
    let points: Vec<egui::Pos2> = info
        .points
        .as_chunks::<2>()
        .0
        .iter()
        .take(MAX_POINTS)
        .map(|p| egui::pos2(p[0] / height, p[1] / height))
        .collect();
    let force = info
        .pressure
        .as_ref()
        .filter(|f| f.len() == info.points.len() / 2 && f.iter().all(|v| v.is_finite()))
        .map(|f| f.iter().copied().take(points.len()).collect())
        .unwrap_or_default();
    let [r, g, b] = info.color;
    Some(Stroke {
        nib,
        color: InkColor::Rgb(r, g, b),
        width,
        points,
        force,
        at: info.at,
        times: Vec::new(),
    })
}

fn nib_name(nib: Nib) -> &'static str {
    match nib {
        Nib::Highlighter => "highlighter",
        Nib::Effect(InkEffect::Pencil) => "pencil",
        Nib::Pen | Nib::Effect(_) => "pen",
    }
}

impl Viewer {
    /// The ink tool that is on, or `None` when none is.
    #[must_use]
    pub fn ink_state(&self) -> Option<InkState> {
        let tools = self.tools()?;
        let tool = match tools.tool {
            Tool::Arrow | Tool::Laser | Tool::Zoom => return None,
            Tool::Pen if tools.effect == Some(InkEffect::Pencil) => "pencil",
            Tool::Pen => "pen",
            Tool::Highlighter => "highlighter",
            Tool::Eraser => "eraser",
            Tool::PartEraser => "part-eraser",
            Tool::SegmentEraser => "segment-eraser",
            Tool::Select => "ink-select",
        };
        let color = match tools.tool {
            Tool::Highlighter => tools.highlighter,
            _ => tools.pen,
        };
        Some(InkState {
            tool,
            color: rgb_of(color),
            width: width_name(tools.width),
            straight_line: tools.straight,
            shapes: tools.ink.recognise,
            hold_to_straighten: !tools.ink.hold_not_straightened,
            snap_to_text: !tools.not_laid_on_words,
            touch: self.slides.settings.touch_draw,
            target: self.slides.ink_target,
            selection: self.slides.ink.picks.picked.len(),
        })
    }

    /// Tells a frameless viewer's host the strokes of the slide `key` (deck index `slide`) from
    /// the `before`th on: the ones a gesture just finished.
    pub(crate) fn tell_strokes(&mut self, slide: usize, key: &str, before: usize) {
        if !self.slides.frameless.on {
            return;
        }
        let Some(tools) = self.tools() else {
            return;
        };
        let strokes = tools.ink.strokes(key);
        let infos: Vec<StrokeInfo> = strokes[before.min(strokes.len())..]
            .iter()
            .filter_map(|s| self.stroke_info(slide, s))
            .collect();
        for info in infos {
            self.slides.frameless.push(FrameEvent::Ink(info));
        }
    }

    /// Tells the viewer the pressure of the pen touching the page (0 to 1), or `None` when none
    /// does, as a page that sees the browser's pointer events does ([`track_pen`]): the strokes
    /// drawn meanwhile take it as their pressure, and a pen draws whatever the setting for
    /// fingers says.
    ///
    /// [`track_pen`]: crate::web_page::input::track_pen
    pub fn set_pen(&mut self, pressure: Option<f32>) {
        self.slides.pen_pressure = pressure.filter(|p| p.is_finite());
    }

    /// The strokes the normal view holds for the host on the slide `slide` (`inkTarget` `host`),
    /// in the order they were drawn.
    #[must_use]
    pub fn held_strokes(&self, slide: usize) -> Vec<StrokeInfo> {
        let Some(key) = self
            .deck()
            .and_then(|d| d.slides.get(slide))
            .map(|s| s.key.clone())
        else {
            return Vec::new();
        };
        self.slides
            .drawing
            .ink
            .tools
            .ink
            .strokes(&key)
            .iter()
            .filter_map(|s| self.stroke_info(slide, s))
            .collect()
    }

    /// Gives the normal view the strokes a host kept to show on the slide `slide`, in place of
    /// the ones it holds there; they are shown and undone as strokes drawn. Says whether the
    /// slide exists.
    pub fn set_held_strokes(&mut self, slide: usize, strokes: &[StrokeInfo]) -> bool {
        let Some(deck) = self.deck() else {
            return false;
        };
        let Some(key) = deck.slides.get(slide).map(|s| s.key.clone()) else {
            return false;
        };
        let height = slide_size(deck).1 as f32;
        let made: Vec<Stroke> = strokes
            .iter()
            .filter_map(|s| stroke_of(s, height))
            .collect();
        self.slides.drawing.ink.tools.ink.load(&key, made);
        // What is loaded is not asked of the presentation.
        let held = self.slides.drawing.ink.tools.ink.strokes(&key).len();
        self.slides.drawing.sent.insert(key, held);
        true
    }

    /// The stroke `stroke` drawn on the slide `slide`, as a host reads it.
    pub(crate) fn stroke_info(&self, slide: usize, stroke: &Stroke) -> Option<StrokeInfo> {
        let height = slide_size(self.deck()?).1 as f32;
        Some(StrokeInfo {
            slide,
            tool: nib_name(stroke.nib),
            color: rgb_of(stroke.color),
            width: width_name(stroke.width),
            points: stroke
                .points
                .iter()
                .flat_map(|p| [p.x * height, p.y * height])
                .collect(),
            pressure: (!stroke.force.is_empty()).then(|| stroke.force.clone()),
            at: stroke.at,
        })
    }
}

/// The options a call to an ink tool carries (embedding.md 「잉크」): each is a change of the
/// tool's state, and a call that names none changes nothing but the tool.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct InkOptions {
    color: Option<[u8; 3]>,
    width: Option<Width>,
    eraser_size: Option<EraserSize>,
    straight_line: Option<bool>,
    shapes: Option<bool>,
    hold_to_straighten: Option<bool>,
    snap_to_text: Option<bool>,
    touch: Option<bool>,
    target: Option<InkTarget>,
}

/// `#rrggbb` as its three bytes.
fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let digits = text.strip_prefix('#')?;
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

impl InkOptions {
    /// The options `args` carries.
    ///
    /// # Errors
    ///
    /// [`CallError::BadArguments`] for an option of the wrong kind or a value it does not take.
    pub(crate) fn of(id: &str, args: &CallArgs) -> Result<Self, CallError> {
        let flag = |name: &'static str| match args.get(name) {
            None => Ok(None),
            Some(ArgValue::Bool(b)) => Ok(Some(*b)),
            Some(_) => Err(CallError::bad(id, name)),
        };
        let named = |name: &'static str| match args.get(name) {
            None => Ok(None),
            Some(ArgValue::Text(t)) => Ok(Some(t.as_str())),
            Some(_) => Err(CallError::bad(id, name)),
        };
        Ok(InkOptions {
            color: match named("color")? {
                None => None,
                Some(text) => Some(parse_hex(text).ok_or_else(|| CallError::bad(id, "color"))?),
            },
            width: match named("width")? {
                None => None,
                Some("thin") => Some(Width::Thin),
                Some("medium") => Some(Width::Medium),
                Some("thick") => Some(Width::Thick),
                Some(_) => return Err(CallError::bad(id, "width")),
            },
            eraser_size: match named("eraserSize")? {
                None => None,
                Some("small") => Some(EraserSize::Small),
                Some("medium") => Some(EraserSize::Medium),
                Some("large") => Some(EraserSize::Large),
                Some(_) => return Err(CallError::bad(id, "eraserSize")),
            },
            straight_line: flag("straightLine")?,
            shapes: flag("shapes")?,
            hold_to_straighten: flag("holdToStraighten")?,
            snap_to_text: flag("snapToText")?,
            touch: flag("touch")?,
            target: match named("inkTarget")? {
                None => None,
                Some("deck") => Some(InkTarget::Deck),
                Some("host") => Some(InkTarget::Host),
                Some(_) => return Err(CallError::bad(id, "inkTarget")),
            },
        })
    }

    /// Whether the call names no option.
    pub(crate) fn is_empty(&self) -> bool {
        *self == InkOptions::default()
    }
}

impl Viewer {
    /// Gives the tool that is on the options a call carried. The target, the eraser's size and
    /// 「터치로 그리기」 are the viewer's; the rest are the tool's state, the colour that of the
    /// highlighter for the highlighter and of the pen for every other tool.
    pub(crate) fn apply_ink_options(&mut self, options: &InkOptions) {
        if let Some(target) = options.target {
            self.slides.ink_target = target;
        }
        if let Some(size) = options.eraser_size {
            self.slides.settings.eraser_size = size;
        }
        if let Some(touch) = options.touch {
            self.slides.settings.touch_draw = touch;
        }
        let Some(tools) = self.tools_mut() else {
            return;
        };
        if let Some([r, g, b]) = options.color {
            let color = InkColor::Rgb(r, g, b);
            match tools.tool {
                Tool::Highlighter => tools.highlighter = color,
                _ => tools.pen = color,
            }
        }
        if let Some(width) = options.width {
            tools.width = width;
        }
        if let Some(straight) = options.straight_line {
            tools.straight = straight;
        }
        if let Some(shapes) = options.shapes {
            tools.ink.recognise = shapes;
        }
        if let Some(hold) = options.hold_to_straighten {
            tools.ink.hold_not_straightened = !hold;
        }
        if let Some(snap) = options.snap_to_text {
            tools.not_laid_on_words = !snap;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(points: usize) -> StrokeInfo {
        StrokeInfo {
            slide: 0,
            tool: "pen",
            color: [0, 0, 0],
            width: "medium",
            points: (0..points * 2).map(|i| i as f32).collect(),
            pressure: Some(vec![0.5; points]),
            at: None,
        }
    }

    #[test]
    fn a_stroke_a_host_gives_back_keeps_its_first_points_and_their_pressure_k_times() {
        for k in 1..=8 {
            let stroke = stroke_of(&info(MAX_POINTS * k), 720.0).unwrap();
            assert_eq!(stroke.points.len(), MAX_POINTS, "{k} times the bound");
            assert_eq!(stroke.force.len(), MAX_POINTS);
        }
        let short = stroke_of(&info(10), 720.0).unwrap();
        assert_eq!((short.points.len(), short.force.len()), (10, 10));
    }
}
