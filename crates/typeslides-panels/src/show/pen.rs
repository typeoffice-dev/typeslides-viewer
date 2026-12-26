//! The show's tools on the screen (viewer.md 「보기」 슬라이드 쇼, 「펜」): the buttons of the
//! show tools bar and their menus, the ink and the laser pointer over the slide, the slide
//! zoom, the black and white screens, the all-slides grid and the keys the show reads before
//! the command table: digits then Return, a key over a blank screen, Escape over a tool and
//! the arrows over a zoomed slide. The state is [`typeslides_panels::show::strokes`]'s.
//!
//! Live editing: a writer's edit redraws the slide as before; the ink is kept by slide key and
//! drawn again over the new picture, its cost the strokes of the slide shown; the grid asks the
//! canvas cache for the pictures it keeps, so an edit redraws only the changed slides' tiles.

use crate::tokens::touch as slides_touch;
use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

use crate::tokens::show::{ERASER_REACH, ERASER_REACHES, GRID_COLUMNS, INK_COLORS};
use egui::{
    Context, CursorIcon, Event, Key, Modifiers, MouseWheelUnit, Order, PointerButton, Popup, Pos2,
    Rect, Response, Sense, Ui, Vec2, pos2, vec2,
};
use typecore_canvas::Ahead;
use typecore_canvas::Need;
use typecore_draw::Rect as PageRect;
use typecore_l10n::{Args, Key as TextKey};
use typecore_look::pace::ask_next_frame;
use typecore_look::tokens::touch;
use typecore_look::widgets::MenuKind;
use typecore_model::ink::InkEffect;
use typeslides_canvas::SlideCache;
use typeslides_model::deck::Deck;
use typeslides_playback::ShowSettings;
use typeslides_render::slide_size;

use super::answers::{SavedInkEdit, ShowAnswer};
use super::cx::{Picked, ShowCx, ShowPrefs};
use super::ink::aids::{line_strokes, passed_words};
use super::ink::geometry::{PICK_REACH_PX, px_points, slide_height_emu};
use super::ink::path::Stretch;
use super::ink::ruler::{self as ink_ruler, Edge, Ruler};
use super::ink::select::{Dragging, HANDLE_REACH, Lasso, SelectDrag, start};
use super::prefs::{EraserSize, InkColour, LaserColour};
use super::rows::{Gesture, ShowSlot};
use super::state::View;
use super::strokes::{Blank, InkColor, Nib, ShowInk, SlideZoom, Stroke, Tool, Width};
use crate::ListMotion;
use crate::SlidesShownOf;
use crate::keys::{
    VIEWER_PRESENTER_INK_COLOR, VIEWER_PRESENTER_PEN_WIDTH, VIEWER_SHOW_ALL_HIDDEN,
    VIEWER_SHOW_ALL_TITLE, VIEWER_SHOW_COLOR_BLACK, VIEWER_SHOW_COLOR_BLUE,
    VIEWER_SHOW_COLOR_GREEN, VIEWER_SHOW_COLOR_RED, VIEWER_SHOW_COLOR_WHITE,
    VIEWER_SHOW_COLOR_YELLOW, VIEWER_SHOW_WIDTH_MEDIUM, VIEWER_SHOW_WIDTH_THICK,
    VIEWER_SHOW_WIDTH_THIN,
};
use crate::list::shown_in_show;
use crate::widgets::ShowToolButton;
use crate::widgets::{
    BlankScreen, GridKey, GridSlide, InkLayer, RulerView, ShowGrid, ShowMenuPressed, ShowMenuRow,
    show_menu, tool_menu,
};
use typecore_canvas::Answers;
use typecore_panels::shown::Shown;

/// The names of the pen's colours, in the order of `crate::tokens::show::INK_COLORS`.
const INK_COLOR_NAMES: [TextKey; 6] = [
    VIEWER_SHOW_COLOR_RED,
    VIEWER_SHOW_COLOR_BLUE,
    VIEWER_SHOW_COLOR_GREEN,
    VIEWER_SHOW_COLOR_YELLOW,
    VIEWER_SHOW_COLOR_BLACK,
    VIEWER_SHOW_COLOR_WHITE,
];

/// The names of the pen's widths, in the order of [`Width::ALL`].
const WIDTH_NAMES: [TextKey; 3] = [
    VIEWER_SHOW_WIDTH_THIN,
    VIEWER_SHOW_WIDTH_MEDIUM,
    VIEWER_SHOW_WIDTH_THICK,
];

/// The show tools bar's buttons after 「쇼 마침」 (with touch input) in their order (mockup
/// `vwCtl`).
pub const BAR: [ShowSlot; 7] = [
    ShowSlot::Previous,
    ShowSlot::Next,
    ShowSlot::Pen,
    ShowSlot::Laser,
    ShowSlot::SlideZoom,
    ShowSlot::AllSlides,
    ShowSlot::MoreOptions,
];

/// The rows of the 「기타 슬라이드 쇼 옵션」 menu, `None` a separator (viewer.md 「보기」 발표자
/// 보기, 「쇼 도구 막대와 잉크 도구 막대」): the two bars are checked while they are open.
const MORE: [Option<ShowSlot>; 10] = [
    Some(ShowSlot::BlackScreen),
    Some(ShowSlot::WhiteScreen),
    None,
    Some(ShowSlot::ToolsBar),
    Some(ShowSlot::InkBar),
    None,
    Some(ShowSlot::HidePresenter),
    Some(ShowSlot::SwapDisplays),
    None,
    Some(ShowSlot::EndShow),
];

/// The places of [`MORE`] holding the two bars' rows and the separator after them, which the
/// presenter view leaves out: it has neither bar.
const MORE_BARS: Range<usize> = 3..6;

/// `rows` without the separators that no longer divide two rows: none leads, none ends and no two
/// stand together.
fn without_empty_groups(rows: Vec<Option<ShowSlot>>) -> Vec<Option<ShowSlot>> {
    let mut out: Vec<Option<ShowSlot>> = Vec::with_capacity(rows.len());
    for row in rows {
        if row.is_none() && out.last().is_none_or(Option::is_none) {
            continue;
        }
        out.push(row);
    }
    if out.last().is_some_and(Option::is_none) {
        out.pop();
    }
    out
}

/// A rectangle of slide pixels as the screen's geometry holds it.
fn to_rect(r: PageRect) -> Rect {
    Rect::from_min_size(
        pos2(r.x as f32, r.y as f32),
        vec2(r.width as f32, r.height as f32),
    )
}

/// The tools a show of `deck` starts with from slide `index`: the deck's pen colour when it
/// states one (PowerPoint 16.114 starts its pen in `p:showPr/p:penClr`, measured), else the
/// settings' 「펜 색」 (the last colour picked); the laser pointer in 「레이저 포인터 색」
/// (PowerPoint 16.114 draws it red whatever `p14:laserClr` says, measured); the highlighter's
/// colour and the width last picked.
#[must_use]
pub fn starting_ink(deck: &Deck, index: usize, settings: &ShowPrefs) -> ShowInk {
    let chosen = InkColour::ALL
        .iter()
        .position(|c| *c == settings.pen_colour)
        .unwrap_or(0);
    let pen = ShowSettings::of(deck)
        .pen(deck, index)
        .and_then(Result::ok)
        .map_or(InkColor::Menu(chosen), |c| {
            InkColor::Rgb(c.rgb.r, c.rgb.g, c.rgb.b)
        });
    let laser = LaserColour::ALL
        .iter()
        .position(|c| *c == settings.laser_colour)
        .unwrap_or(0);
    let mut ink = ShowInk::new(pen, laser);
    if let Some(i) = settings
        .highlighter_colour
        .and_then(|h| InkColour::ALL.iter().position(|c| *c == h))
    {
        ink.highlighter = InkColor::Menu(i);
    }
    ink.width = settings.pen_width;
    ink
}

/// How far the part eraser of `size` reaches, in screen points.
#[must_use]
pub fn eraser_reach(size: EraserSize) -> f32 {
    let at = EraserSize::ALL.iter().position(|s| *s == size).unwrap_or(1);
    ERASER_REACHES[at]
}

/// The digit a key types, if it types one.
fn digit(key: Key) -> Option<u8> {
    let d = match key {
        Key::Num0 => 0,
        Key::Num1 => 1,
        Key::Num2 => 2,
        Key::Num3 => 3,
        Key::Num4 => 4,
        Key::Num5 => 5,
        Key::Num6 => 6,
        Key::Num7 => 7,
        Key::Num8 => 8,
        Key::Num9 => 9,
        _ => return None,
    };
    Some(d)
}

/// Which way an arrow moves a zoomed slide's view.
fn arrow(key: Key) -> Option<Vec2> {
    match key {
        Key::ArrowLeft => Some(vec2(-1.0, 0.0)),
        Key::ArrowRight => Some(vec2(1.0, 0.0)),
        Key::ArrowUp => Some(vec2(0.0, -1.0)),
        Key::ArrowDown => Some(vec2(0.0, 1.0)),
        _ => None,
    }
}

impl<R: Copy + PartialEq> ShowCx<'_, R> {
    /// Turns the ruler a step: a degree, or to the next multiple of 15° with ⇧ held, clockwise
    /// or not. Says whether there was a ruler.
    pub fn turn_ruler(&mut self, ctx: &Context, clockwise: bool) -> bool {
        let coarse = ctx.input(|i| i.modifiers.shift);
        let Some(tools) = self.tools_mut() else {
            return false;
        };
        let Some(ruler) = tools.ruler else {
            return false;
        };
        tools.ruler = Some(ruler.stepped(clockwise, coarse));
        true
    }

    /// Turns the ruler by this frame's wheel when the pointer is over its body, where the wheel
    /// turns the ruler and not the slides; says whether the pointer is over it.
    pub fn wheel_on_ruler(&mut self, ctx: &Context) -> bool {
        if !self.ruler_under_pointer(ctx) {
            return false;
        }
        let degrees: f32 = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    Event::MouseWheel { unit, delta, .. } => Some(
                        delta.y
                            * match unit {
                                MouseWheelUnit::Point => ink_ruler::WHEEL_POINT,
                                MouseWheelUnit::Line => ink_ruler::WHEEL_LINE,
                                MouseWheelUnit::Page => ink_ruler::WHEEL_PAGE,
                            },
                    ),
                    _ => None,
                })
                .sum()
        });
        if degrees != 0.0
            && let Some(tools) = self.tools_mut()
            && let Some(ruler) = tools.ruler
        {
            tools.ruler = Some(ruler.turned_by(degrees.to_radians()));
        }
        true
    }

    /// Where the slide of the show stood in the last frame of the window `ctx` runs.
    fn slide_in(&self, ctx: &Context) -> Option<Rect> {
        let show = self.show.as_ref()?;
        show.fitted.get(&ctx.viewport_id()).copied()
    }

    /// The ruler of the show or of the normal view with the pointer over its body, for the
    /// wheel that turns it instead of the slides.
    pub(crate) fn ruler_under_pointer(&self, ctx: &Context) -> bool {
        let place = match self.show.as_ref() {
            Some(_) => self.slide_in(ctx),
            None => self.normal.as_deref().and_then(|n| n.place),
        };
        let (Some(tools), Some(fitted)) = (self.tools(), place) else {
            return false;
        };
        let (Some(ruler), Some(p)) = (tools.ruler, ctx.input(|i| i.pointer.hover_pos())) else {
            return false;
        };
        ruler.contains(((p - fitted.min) / fitted.height().max(1.0)).to_pos2())
    }

    /// The key of the slide the show stands on.
    pub(crate) fn shown_key(&self) -> Option<String> {
        let index = self.ink_slide()?;
        Some(self.deck()?.slides.get(index)?.key.clone())
    }

    /// Whether the slide the show stands on holds ink.
    pub fn has_ink(&self) -> bool {
        let (Some(tools), Some(key)) = (self.tools(), self.shown_key()) else {
            return false;
        };
        tools.ink.has(&key)
            || (*self.view == View::Normal && self.saved.as_deref().is_some_and(|s| s.holds_ink()))
    }

    /// Whether the tool command `command` is on.
    pub fn tool_on(&self, command: ShowSlot) -> bool {
        self.tools().is_some_and(|tools| tools.slot_on(command))
    }

    /// The pressed state of the bar button of `command`: `Some` for a tool or a picker that is on
    /// or off, `None` for a button that only runs (the steps, the history, the end).
    pub fn tool_state(&self, command: ShowSlot) -> Option<bool> {
        matches!(
            command,
            ShowSlot::Pen
                | ShowSlot::Pencil
                | ShowSlot::Highlighter
                | ShowSlot::Eraser
                | ShowSlot::PartEraser
                | ShowSlot::SegmentEraser
                | ShowSlot::InkSelect
                | ShowSlot::StraightLine
                | ShowSlot::Ruler
                | ShowSlot::ShapeRecognition
                | ShowSlot::Laser
                | ShowSlot::SlideZoom
                | ShowSlot::AllSlides
                | ShowSlot::BlackScreen
                | ShowSlot::WhiteScreen
        )
        .then(|| self.tool_on(command))
    }

    /// Runs the show tool `command` and says whether it ran.
    pub fn run_show_tool(&mut self, command: ShowSlot) -> bool {
        let count = self.slide_count();
        let key = self.shown_key();
        // The slide's width over its height, which the ruler is laid out in.
        let ratio = 1.0 / self.slide_ratio_known().max(0.1);
        let Some(tools) = self.tools_mut() else {
            return false;
        };
        match command {
            ShowSlot::GoToNumber => {
                let Some(index) = tools.digits.take(count) else {
                    return false;
                };
                tools.blank = None;
                tools.grid = false;
                self.show_input_go(index);
            }
            ShowSlot::AllSlides => {
                tools.ink.finish();
                tools.grid = !tools.grid;
                tools.grid_chosen = None;
                tools.grid_keys.clear();
                tools.grid_motion = ListMotion::default();
            }
            ShowSlot::BlackScreen => tools.cover(Blank::Black),
            ShowSlot::WhiteScreen => tools.cover(Blank::White),
            ShowSlot::Pen => {
                tools.effect = None;
                tools.choose(Tool::Pen, false);
            }
            ShowSlot::Pencil => {
                tools.effect = Some(InkEffect::Pencil);
                tools.choose(Tool::Pen, false);
            }
            ShowSlot::Highlighter => tools.choose(Tool::Highlighter, false),
            ShowSlot::Eraser => tools.choose(Tool::Eraser, false),
            ShowSlot::PartEraser => tools.choose(Tool::PartEraser, false),
            ShowSlot::SegmentEraser => tools.choose(Tool::SegmentEraser, false),
            ShowSlot::InkSelect => tools.choose(Tool::Select, false),
            ShowSlot::StraightLine => tools.straight = !tools.straight,
            ShowSlot::Ruler => {
                tools.ruler = match tools.ruler {
                    Some(_) => None,
                    None => Some(Ruler::centred(ratio)),
                };
                tools.ruler_grab = None;
            }
            ShowSlot::ShapeRecognition => tools.ink.recognise = !tools.ink.recognise,
            ShowSlot::PenOff => tools.choose(Tool::Arrow, false),
            ShowSlot::Laser => tools.choose(Tool::Laser, true),
            ShowSlot::SlideZoom => {
                if tools.zoom.is_some() {
                    tools.choose(Tool::Arrow, false);
                } else {
                    tools.choose(Tool::Zoom, true);
                }
            }
            ShowSlot::ClearInk => {
                let Some(key) = key else {
                    return false;
                };
                tools.ink.clear(&key);
            }
            ShowSlot::MoreOptions => tools.more_asked = true,
            _ => return false,
        }
        true
    }

    /// The keys the show reads before the command table, which this frame's `events` give:
    /// over the grid only Escape and G, which close it; digits, and Return after them; any key
    /// over a blank screen, which only uncovers it; Escape over a tool, a zoom, a blank screen
    /// or the grid; the arrows over a zoomed slide. Answers the indices of the events taken.
    pub fn show_keys(&mut self, ctx: &Context, events: &[Event]) -> Vec<usize> {
        let mut taken = Vec::new();
        let screen = ctx.content_rect();
        for (i, event) in events.iter().enumerate() {
            let Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            else {
                continue;
            };
            let plain = *modifiers == Modifiers::NONE || *modifiers == Modifiers::SHIFT;
            let fitted = self.slide_in(ctx);
            let Some(tools) = self.tools_mut() else {
                return taken;
            };
            if tools.grid {
                let grid_key = match key {
                    Key::ArrowLeft => Some(GridKey::Left),
                    Key::ArrowRight => Some(GridKey::Right),
                    Key::ArrowUp => Some(GridKey::Up),
                    Key::ArrowDown => Some(GridKey::Down),
                    Key::PageUp => Some(GridKey::PageUp),
                    Key::PageDown => Some(GridKey::PageDown),
                    Key::Home => Some(GridKey::Home),
                    Key::End => Some(GridKey::End),
                    Key::Enter => Some(GridKey::Enter),
                    _ => None,
                };
                match grid_key {
                    Some(k) if plain => tools.grid_keys.push(k),
                    _ if *key == Key::Escape || (*key == Key::G && plain) => tools.grid = false,
                    _ => {}
                }
                taken.push(i);
                continue;
            }
            if plain && let Some(d) = digit(*key) {
                tools.digits.push(d);
                taken.push(i);
                continue;
            }
            if !tools.digits.is_empty() {
                match key {
                    Key::Enter if plain => {
                        self.press(ShowSlot::GoToNumber);
                        taken.push(i);
                        continue;
                    }
                    Key::Backspace => {
                        taken.push(i);
                        continue;
                    }
                    _ => tools.digits.clear(),
                }
            }
            if tools.blank.is_some() {
                tools.blank = None;
                taken.push(i);
                continue;
            }
            if *key == Key::Escape && tools.escape() {
                taken.push(i);
                continue;
            }
            if plain
                && let (Some(zoom), Some(toward), Some(fitted)) =
                    (tools.zoom.as_mut(), arrow(*key), fitted)
            {
                zoom.step(fitted, toward, screen.width());
                taken.push(i);
            }
        }
        taken
    }

    /// Draws the ink of the slide shown at `slide` (screen points, a zoomed slide's whole
    /// place) within `space` over the slide fitted at `fitted`, and reads the tool's presses
    /// and drags over it. The eraser, the part eraser and 「잉크 선택」 reach the presentation's
    /// own ink too, whose edits are asked of the session at once (viewer.md 「잉크 편집」).
    pub fn ink_over(&mut self, ui: &mut Ui, space: Rect, fitted: Rect, slide: Rect) {
        self.ink_over_slide(ui, space, fitted, slide, None);
    }

    /// [`ShowCx::ink_over`] while the slide `stays` is on the screen in place of the one the show
    /// stands on, which waits to be drawn: the strokes shown are its own, and the tool's presses
    /// go to the slide the show stands on.
    pub(crate) fn ink_over_slide(
        &mut self,
        ui: &mut Ui,
        space: Rect,
        fitted: Rect,
        slide: Rect,
        stays: Option<&str>,
    ) {
        let Some(key) = self.shown_key() else {
            return;
        };
        let (Some(index), Some(deck)) = (self.ink_slide(), self.deck_arc()) else {
            return;
        };
        if self.show.is_none()
            && let Some(normal) = self.normal.as_deref_mut()
        {
            normal.place = Some(slide);
        }
        // Slide pixels per screen point, and the slide's height in slide pixels.
        let slide_px = slide_size(&deck).1 as f32;
        let per_point = slide_px / slide.height().max(1.0);
        let picked = self.picked_screen_box(&deck, &key, slide);
        let dragging = self.picks.dragging.clone();
        let preview = match (&dragging, picked) {
            (Some(d), Some(r)) => Some(d.preview(r)),
            _ => picked,
        };
        let lasso: Vec<Pos2> = dragging
            .as_ref()
            .map_or_else(Vec::new, |d| d.lasso().to_vec());
        let ratio = 1.0 / self.slide_ratio_known().max(0.1);
        let ruler_name = self.rows.get(ShowSlot::Ruler).map_or_else(
            || self.l10n.text(VIEWER_SHOW_ALL_TITLE),
            |r| r.label.clone(),
        );
        // A recording's laser trace, played with the recorded times, where the pointer is not
        // the laser.
        let recorded_laser = self
            .show
            .as_ref()
            .and_then(|s| s.playback.recorded_laser(&deck))
            .map(|(x, y)| Pos2::new(x, y));
        let Some(tools) = self.tools() else {
            return;
        };
        let tool = tools.tool;
        let mm = (36_000.0 / slide_height_emu(&deck)) as f32;
        let view = tools.ruler.map(|ruler| RulerView {
            ruler,
            mm,
            name: ruler_name,
        });
        let response = ui.add(
            InkLayer::new(slide, tools.ink.strokes(stays.unwrap_or(&key)))
                .clip(space)
                .drawing(tools.ink.drawing(&key))
                .laser(tools.pointer.or(recorded_laser), tools.laser)
                .picked(preview)
                .lasso(&lasso)
                .ruler(view)
                .sense(tool.takes_presses()),
        );
        self.draw_replay(ui, index, slide, space);
        let Some(tools) = self.tools() else {
            return;
        };
        let tool = tools.tool;
        let to_slide = |p: Pos2| ((p - slide.min) / slide.height().max(1.0)).to_pos2();
        // Two fingers turned over the ruler turn it.
        let twist = ui
            .input(|i| i.multi_touch())
            .filter(|mt| {
                self.tools()
                    .and_then(|t| t.ruler)
                    .is_some_and(|r| r.contains(to_slide(mt.center_pos)))
            })
            .map(|mt| mt.rotation_delta)
            .filter(|d| *d != 0.0);
        if let Some(delta) = twist
            && let Some(tools) = self.tools_mut()
            && let Some(ruler) = tools.ruler
        {
            tools.ruler = Some(ruler.turned_by(delta));
        }
        let to_px = |p: Pos2| ((p - slide.min) * per_point).to_pos2();
        let (now, shift) = ui.input(|i| (i.time, i.modifiers.shift));
        // The pressure a pen or a finger gives this frame (viewer.md 「펜 보조 기능」); a mouse
        // gives none.
        let force = ui
            .input(|i| {
                i.events.iter().rev().find_map(|e| match e {
                    Event::Touch { force, .. } => *force,
                    _ => None,
                })
            })
            .or(self.pen_pressure);
        // The press of a drawing tool is read from the frame's events, not from the widget's drag
        // flags: a frame that holds a whole press, its moves and its release, or the press of one
        // frame and the moves and release of the next, reports no drag, and the path is the same
        // however the events fall into frames.
        let stretch = if matches!(
            tool,
            Tool::Pen
                | Tool::Highlighter
                | Tool::Eraser
                | Tool::PartEraser
                | Tool::SegmentEraser
                | Tool::Select
        ) {
            let layer = response.layer_id;
            let area = response.rect;
            let ctx = ui.ctx().clone();
            let events = ui.input(|i| i.events.clone());
            self.pointer.read(&events, |p| {
                area.contains(p) && ctx.layer_id_at(p) == Some(layer)
            })
        } else {
            self.pointer.drop_press();
            Stretch::default()
        };
        let reach = ERASER_REACH / slide.height().max(1.0);
        let part_reach = self.part_eraser_reach();
        let part = part_reach / slide.height().max(1.0);
        match tool {
            Tool::Arrow => {}
            Tool::Pen | Tool::Highlighter => {
                let Some(tools) = self.tools_mut() else {
                    return;
                };
                let nib = match tool {
                    Tool::Pen => tools.effect.map_or(Nib::Pen, Nib::Effect),
                    _ => Nib::Highlighter,
                };
                let straight = shift || tools.straight;
                let color = match nib {
                    Nib::Pen | Nib::Effect(_) => tools.pen,
                    Nib::Highlighter => tools.highlighter,
                };
                let rest: &[Pos2] = if stretch.began {
                    // A press on the ruler takes it; one beside its edge starts a stroke that
                    // follows the edge.
                    let pressed = to_slide(stretch.points[0]);
                    match tools.ruler.filter(|r| r.contains(pressed)) {
                        Some(ruler) => tools.ruler_grab = Some(pressed - ruler.center),
                        None => {
                            tools.ink.start_pressed(
                                &key,
                                (nib, color, tools.width),
                                pressed,
                                force,
                                now,
                            );
                            if let Some(edge) = tools.ruler.and_then(|r| Edge::at(&r, pressed)) {
                                tools.ink.follow_edge(edge);
                            }
                        }
                    }
                    &stretch.points[1..]
                } else {
                    &stretch.points
                };
                if let Some(grab) = tools.ruler_grab {
                    if let (Some(ruler), Some(p)) = (tools.ruler, rest.last()) {
                        tools.ruler = Some(ruler.placed(to_slide(*p) - grab, ratio));
                    }
                } else {
                    for p in rest {
                        tools.ink.extend_pressed(to_slide(*p), force, now, straight);
                    }
                }
                let before = tools.ink.strokes(&key).len();
                let ended = match stretch.ended {
                    true if tools.ruler_grab.take().is_some() => None,
                    true => tools.ink.end(now),
                    false => None,
                };
                if let Some((key, at)) = ended {
                    if nib == Nib::Highlighter && !self.tools().is_some_and(|t| t.not_laid_on_words)
                    {
                        self.lay_on_words(&key, index, at, slide_px);
                    }
                    if self.opts.frameless {
                        self.answers.push(ShowAnswer::Strokes {
                            slide: index,
                            key: key.clone(),
                            before,
                        });
                    }
                }
            }
            Tool::Eraser => {
                for p in stretch.swept() {
                    let erased = self
                        .tools_mut()
                        .is_some_and(|t| t.ink.erase(&key, to_slide(p), reach));
                    // The presentation's strokes the drag touches go together when it ends.
                    if !erased && let Some(saved) = self.saved.as_deref_mut() {
                        saved.erase_pick(&deck, index, to_px(p), ERASER_REACH * per_point);
                    }
                }
                if stretch.ended
                    && let Some(saved) = self.saved.as_deref_mut()
                {
                    let picks = saved.take_erase_picks();
                    self.answers
                        .push(ShowAnswer::SavedInk(SavedInkEdit::EraseStrokes {
                            slide: index,
                            picks,
                        }));
                }
            }
            Tool::PartEraser => {
                {
                    for p in stretch.swept() {
                        if let Some(t) = self.tools_mut() {
                            t.ink.erase_part(&key, to_slide(p), part);
                        }
                        if let Some(saved) = self.saved.as_deref_mut() {
                            saved.erase_along(to_px(p));
                        }
                    }
                }
                if stretch.ended
                    && let Some(saved) = self.saved.as_deref_mut()
                {
                    let path = saved.take_erase_path();
                    self.answers
                        .push(ShowAnswer::SavedInk(SavedInkEdit::ErasePart {
                            slide: index,
                            path,
                            reach: part_reach * per_point,
                        }));
                }
            }
            Tool::SegmentEraser => {
                {
                    for p in stretch.swept() {
                        if let Some(t) = self.tools_mut() {
                            t.ink.erase_segment(&key, to_slide(p), part);
                        }
                        if let Some(saved) = self.saved.as_deref_mut() {
                            saved.erase_along(to_px(p));
                        }
                    }
                }
                if stretch.ended
                    && let Some(saved) = self.saved.as_deref_mut()
                {
                    let path = saved.take_erase_path();
                    self.answers
                        .push(ShowAnswer::SavedInk(SavedInkEdit::EraseSegments {
                            slide: index,
                            path,
                            reach: part_reach * per_point,
                        }));
                }
            }
            Tool::Select => {
                self.select_ink(&response, &stretch, &deck, &key, index, slide);
            }
            Tool::Laser => {
                let Some(tools) = self.tools_mut() else {
                    return;
                };
                let pointer = response.hover_pos().map(to_slide);
                if response.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::None);
                }
                // The other screen draws the dot where this one's pointer stands; a screen the
                // pointer is not over leaves the dot to the one it is over.
                if tools.follow_laser(ui.ctx().viewport_id(), pointer) {
                    ui.ctx().request_repaint();
                }
            }
            Tool::Zoom => {
                let Some(tools) = self.tools_mut() else {
                    return;
                };
                if response.secondary_clicked() {
                    tools.zoom = None;
                } else if let Some(zoom) = tools.zoom.as_mut() {
                    if response.dragged() {
                        zoom.drag(fitted, response.drag_delta());
                    }
                } else if response.clicked()
                    && let Some(p) = response.interact_pointer_pos()
                {
                    tools.zoom = Some(SlideZoom::at(fitted, p));
                }
                if response.hovered() {
                    let icon = match tools.zoom {
                        Some(_) => CursorIcon::Grab,
                        None => CursorIcon::ZoomIn,
                    };
                    ui.ctx().set_cursor_icon(icon);
                }
            }
        }
    }

    /// The picked strokes' box on the screen, for the slide `key` standing at `slide`: the show's
    /// strokes and the presentation's on that slide.
    fn picked_screen_box(&mut self, deck: &Arc<Deck>, key: &str, slide: Rect) -> Option<Rect> {
        let h = slide.height().max(1.0);
        let mut boxes: Vec<Rect> = Vec::new();
        if let Some(tools) = self.tools() {
            for p in &self.picks.picked {
                if let Picked::Show { key: k, index } = p
                    && k == key
                    && let Some(stroke) = tools.ink.strokes(key).get(*index)
                {
                    let points: Vec<Pos2> = stroke
                        .points
                        .iter()
                        .map(|p| slide.min + p.to_vec2() * h)
                        .collect();
                    boxes.push(Rect::from_points(&points).expand(stroke.reach() * h));
                }
            }
        }
        let on_slide = self
            .picks
            .picked
            .iter()
            .find_map(|p| match p {
                Picked::Deck { slide, .. } => Some(*slide),
                Picked::Show { .. } => None,
            })
            .is_some_and(|s| Some(s) == self.ink_slide());
        let picked = self.picks.picked.clone();
        let saved_box = match (on_slide, self.saved.as_deref_mut()) {
            (true, Some(saved)) => saved.picked_box(deck, &picked),
            _ => None,
        };
        if let Some(px) = saved_box {
            let per = h / (slide_size(deck).1 as f32).max(1.0);
            boxes.push(Rect::from_min_max(
                slide.min + px.min.to_vec2() * per,
                slide.min + px.max.to_vec2() * per,
            ));
        }
        boxes.into_iter().reduce(|a, b| a.union(b))
    }

    /// The stroke at `at` (screen points) on the show's slide `key` (deck index `index`)
    /// standing at `slide`: the show's, the last drawn first, then the presentation's.
    fn stroke_under(
        &mut self,
        deck: &Arc<Deck>,
        key: &str,
        index: usize,
        slide: Rect,
        at: Pos2,
    ) -> Option<Picked> {
        let h = slide.height().max(1.0);
        let per_point = slide_size(deck).1 as f32 / h;
        let reach = ERASER_REACH / h;
        let shown = self.tools().and_then(|t| {
            t.ink
                .stroke_at(key, ((at - slide.min) / h).to_pos2(), reach)
        });
        match shown {
            Some(i) => Some(Picked::Show {
                key: key.to_owned(),
                index: i,
            }),
            None => self.saved.as_deref_mut().and_then(|saved| {
                saved.stroke_at(
                    deck,
                    index,
                    ((at - slide.min) * per_point).to_pos2(),
                    PICK_REACH_PX,
                )
            }),
        }
    }

    /// Picks the strokes the lasso `lasso` (screen points) holds on the show's slide `key` (deck
    /// index `index`) standing at `slide`.
    fn pick_lassoed(
        &mut self,
        deck: &Arc<Deck>,
        key: &str,
        index: usize,
        slide: Rect,
        lasso: &[Pos2],
    ) {
        let h = slide.height().max(1.0);
        let per = h / (slide_size(deck).1 as f32).max(1.0);
        let mut picked = Vec::new();
        let Some(lasso) = Lasso::new(lasso) else {
            self.picks.picked = picked;
            return;
        };
        if let Some(tools) = self.tools() {
            for (i, stroke) in tools.ink.strokes(key).iter().enumerate() {
                let points: Vec<Pos2> = stroke
                    .points
                    .iter()
                    .map(|p| slide.min + p.to_vec2() * h)
                    .collect();
                if lasso.holds(&points) {
                    picked.push(Picked::Show {
                        key: key.to_owned(),
                        index: i,
                    });
                }
            }
        }
        let parts = self
            .saved
            .as_deref_mut()
            .map(|saved| saved.parts(deck, index).to_vec())
            .unwrap_or_default();
        for part in parts {
            for (i, trace) in part.traces.iter().enumerate() {
                let points: Vec<Pos2> = px_points(trace)
                    .iter()
                    .map(|p| slide.min + p.to_vec2() * per)
                    .collect();
                if lasso.holds(&points) {
                    picked.push(Picked::Deck {
                        slide: index,
                        asset: part.asset.clone(),
                        trace: i,
                    });
                }
            }
        }
        self.picks.picked = picked;
    }

    /// The show's 「잉크 선택」 over the slide `key` (deck index `index`) standing at `slide`
    /// (viewer.md 「잉크 편집」): a press picks the stroke under it (with ⇧ adds or takes it out),
    /// a drag inside the picked box moves the strokes, from a corner sizes them, from where no
    /// stroke stands draws a lasso; the ink menu opens on a secondary press.
    fn select_ink(
        &mut self,
        response: &Response,
        stretch: &Stretch,
        deck: &Arc<Deck>,
        key: &str,
        index: usize,
        slide: Rect,
    ) {
        let shift = response.ctx.input(|i| i.modifiers.shift);
        let picked = self.picked_screen_box(deck, key, slide);
        let over = |r: Option<Rect>, p: Pos2| r.is_some_and(|r| r.expand(HANDLE_REACH).contains(p));
        // The press of a drag begins it at its first event, and the moves that follow, in this
        // frame or the next, carry it on.
        if stretch.began {
            let p = stretch.points[0];
            let mut boxed = picked;
            if !over(picked, p)
                && let Some(hit) = self.stroke_under(deck, key, index, slide, p)
            {
                self.picks.picked = vec![hit];
                boxed = self.picked_screen_box(deck, key, slide);
            }
            self.picks.dragging = start(p, boxed, true).map(|drag| Dragging { drag, to: p });
        }
        if let Some(d) = self.picks.dragging.as_mut() {
            // The press of the frame that began the drag is its start, not a move.
            for p in stretch.points.iter().skip(usize::from(stretch.began)) {
                d.to(*p);
            }
        }
        // A press that went nowhere is a click: the click's own rules take it.
        let finished = if stretch.ended {
            self.picks.dragging.take().filter(Dragging::travelled)
        } else {
            None
        };
        if let Some(d) = finished {
            match &d.drag {
                SelectDrag::Lasso(points) => {
                    let points = points.clone();
                    self.pick_lassoed(deck, key, index, slide, &points);
                }
                _ if d.moves() => {
                    let h = slide.height().max(1.0);
                    let per = h / (slide_size(deck).1 as f32).max(1.0);
                    self.answers
                        .push(ShowAnswer::SavedInk(SavedInkEdit::Transform {
                            slide_min: slide.min,
                            per,
                            drag: d.clone(),
                        }));
                }
                _ => {}
            }
        } else if (response.clicked() || response.secondary_clicked())
            && let Some(p) = response.interact_pointer_pos()
        {
            let hit = self.stroke_under(deck, key, index, slide, p);
            match (hit, shift && response.clicked()) {
                (Some(h), true) => match self.picks.picked.iter().position(|q| *q == h) {
                    Some(i) => {
                        self.picks.picked.remove(i);
                    }
                    None => self.picks.picked.push(h),
                },
                (Some(h), false) if !over(picked, p) => self.picks.picked = vec![h],
                (None, _) if response.clicked() && !over(picked, p) => self.picks.picked.clear(),
                _ => {}
            }
        }
        let clip = self.saved.as_deref().is_some_and(|s| s.has_clip());
        if !self.picks.picked.is_empty() || clip {
            self.ink_menu(response, self.menu_kind());
        }
    }

    /// Lays the highlighter stroke at `at` of the slide `key` (deck index `index`, `slide_px`
    /// slide pixels high) on the words it passed over: one straight stroke along each of
    /// their lines (viewer.md 「펜 보조 기능」). A stroke over no words stays as drawn.
    fn lay_on_words(&mut self, key: &str, index: usize, at: usize, slide_px: f32) {
        let Some(stroke) = self
            .tools()
            .and_then(|t| t.ink.strokes(key).get(at).cloned())
        else {
            return;
        };
        let Some(drawn) = self.canvas.cache().kept(key, index) else {
            return;
        };
        let text = drawn.text();
        let chars = text.char_boxes();
        let points: Vec<Pos2> = stroke.points.iter().map(|p| *p * slide_px).collect();
        let Some(passed) = passed_words(
            &points,
            chars.iter().map(|c| (c.key.as_str(), to_rect(c.rect))),
        ) else {
            return;
        };
        let lines: Vec<Rect> = text
            .range_boxes(&passed.key, passed.from, passed.to)
            .into_iter()
            .map(to_rect)
            .collect();
        let strokes: Vec<Stroke> = line_strokes(&lines)
            .into_iter()
            .map(|[a, b]| stroke.along(vec![a / slide_px, b / slide_px]))
            .collect();
        if strokes.is_empty() {
            return;
        }
        if let Some(t) = self.tools_mut() {
            t.ink.replace(key, at, strokes);
        }
    }

    /// Where the slide stands in `space` and where a zoom draws it: the slide fitted to the
    /// space, and the magnified place when the show is zoomed.
    pub(crate) fn zoomed_place(&self, space: Rect, ratio: f32) -> (Rect, Rect) {
        let height = (space.width() * ratio).min(space.height());
        let width = height / ratio.max(f32::EPSILON);
        let fitted = Rect::from_center_size(space.center(), vec2(width, height));
        let zoomed = self
            .tools()
            .and_then(|t| t.zoom)
            .map_or(fitted, |z| z.rect(fitted));
        (fitted, zoomed)
    }

    /// The black or white screen in place of the show when one covers it; a press uncovers
    /// it. Answers whether one was drawn.
    pub(crate) fn blank_screen(&mut self, ui: &mut Ui) -> bool {
        let Some(blank) = self.tools().and_then(|t| t.blank) else {
            return false;
        };
        let command = match blank {
            Blank::Black => ShowSlot::BlackScreen,
            Blank::White => ShowSlot::WhiteScreen,
        };
        let name = self.rows.get(command).map_or_else(
            || self.l10n.text(VIEWER_SHOW_ALL_TITLE),
            |r| r.label.clone(),
        );
        if ui
            .add(BlankScreen::new(blank == Blank::White, name))
            .clicked()
            && let Some(tools) = self.tools_mut()
        {
            tools.blank = None;
        }
        true
    }

    /// The all-slides grid over the show when it is open: a press goes to that slide, a
    /// hidden one too, and closes it. Answers whether it was drawn.
    pub(crate) fn slide_grid(&mut self, ui: &mut Ui) -> bool {
        if !self.tools().is_some_and(|t| t.grid) {
            return false;
        }
        let ratio = self.slide_ratio_known();
        let built = match (self.shown, self.shown.and_then(Shown::deck_fonts)) {
            (Some(session), Some(Ok(_))) => session.built(),
            _ => None,
        };
        let heading = self.l10n.text(VIEWER_SHOW_ALL_TITLE);
        let (Some(built), Some(Ok(fonts))) = (built, self.shown.and_then(Shown::deck_fonts)) else {
            ShowGrid::new(heading, ratio).show(ui);
            return true;
        };
        let deck = Arc::clone(&built.deck);
        let options = fonts.options();
        let width = ShowGrid::tile_width(ui.available_width());
        let ppp = ui.ctx().pixels_per_point();
        let current = self.showing();
        // The show's own field, borrowed beside the fonts the pictures are drawn with.
        let mut tools = self.show.as_mut().map(|s| &mut s.ink);
        let (chosen, keys) = match tools.as_deref_mut() {
            Some(tools) => (tools.grid_chosen, std::mem::take(&mut tools.grid_keys)),
            None => (None, Vec::new()),
        };
        let count = deck.slides.len();
        let (canvas, l10n) = (&mut self.canvas, &self.l10n);
        let scale_of =
            |cache: &mut SlideCache, index: usize| match cache.size(&deck, index, &options) {
                Ok((w, _)) => f64::from(width * ppp) / w.max(1.0),
                Err(_) => 1.0,
            };
        let ctx = ui.ctx().clone();
        let outcome = ShowGrid::new(heading, ratio)
            .slides(count, |index| {
                let scale = scale_of(canvas.cache_mut(), index);
                let picture = match canvas.cache_mut().picture_ahead(
                    &ctx,
                    &deck,
                    index,
                    scale,
                    Need::Shown,
                    false,
                ) {
                    Ahead::Drawn(t) | Ahead::Standing(t) => Some(t),
                    _ => None,
                };
                let hidden = !shown_in_show(&deck, index);
                let number = index as f64 + 1.0;
                let label = match hidden {
                    true => l10n.text_with(
                        VIEWER_SHOW_ALL_HIDDEN,
                        &Args::new().number("number", number),
                    ),
                    false => l10n.number(number, Some(0)),
                };
                GridSlide {
                    picture,
                    label,
                    hidden,
                }
            })
            .current(current)
            .chosen(chosen)
            .keys(&keys)
            .show(ui);
        // The rows a screenful past each end are drawn next, slide by slide.
        let rows = count.div_ceil(GRID_COLUMNS);
        let ahead = match tools {
            Some(tools) => {
                tools.grid_chosen = Some(outcome.chosen);
                tools
                    .grid_motion
                    .ahead(&outcome.shown, outcome.screenful, rows)
            }
            None => Vec::new(),
        };
        for row in ahead {
            for index in row * GRID_COLUMNS..((row + 1) * GRID_COLUMNS).min(count) {
                let scale = scale_of(self.canvas.cache_mut(), index);
                let _ = self.canvas.cache_mut().picture_ahead(
                    &ctx,
                    &deck,
                    index,
                    scale,
                    Need::Ahead,
                    false,
                );
            }
        }
        if let Some(index) = outcome.pressed {
            if let Some(tools) = self.tools_mut() {
                tools.grid = false;
            }
            self.show_input_go(index);
        }
        true
    }

    /// The show tools bar's buttons after 「쇼 마침」: the steps, the pen with its menu, the
    /// laser, the zoom, the grid and the 「기타 슬라이드 쇼 옵션」 menu; the command pressed.
    pub(crate) fn show_tool_buttons(&mut self, ui: &mut Ui) -> Option<ShowSlot> {
        let mut pressed = None;
        for command in BAR {
            let Some(row) = self.rows.get(command) else {
                continue;
            };
            let Some(icon) = row.icon else {
                continue;
            };
            let m = self.bar_metrics();
            let button = ShowToolButton::new(self.look, icon, row.label.clone())
                .metrics(m)
                .enabled(row.enabled)
                .toggled(self.tool_state(command));
            let response = ui.add(button);
            match command {
                ShowSlot::Pen => {
                    if let Some(c) = self.pen_menu(&response) {
                        pressed = Some(c);
                    }
                }
                ShowSlot::MoreOptions => {
                    if let Some(tools) = self.tools_mut() {
                        tools.more_drawn = true;
                    }
                    if self.tools().is_some_and(|t| t.more_asked) {
                        Popup::open_id(ui.ctx(), Popup::default_response_id(&response));
                        if let Some(tools) = self.tools_mut() {
                            tools.more_asked = false;
                        }
                    }
                    if let Some(c) = self.more_menu(&response) {
                        pressed = Some(c);
                    }
                }
                _ => {
                    if response.clicked() {
                        pressed = Some(command);
                    }
                }
            }
            // The phone held upright ends the first row after the steps.
            if command == ShowSlot::Next && self.show_tool_rows() {
                ui.end_row();
            }
        }
        pressed
    }

    /// Whether the show tools stand on two rows: a phone held upright.
    pub(crate) fn show_tool_rows(&self) -> bool {
        let form = self.form();
        form.phone && form.portrait()
    }

    /// A row of a show tools menu for `command`.
    fn menu_row(&self, command: ShowSlot, checks: bool) -> Option<ShowMenuRow> {
        let row = self.rows.get(command)?;
        Some(ShowMenuRow::Item {
            text: row.label.clone(),
            shortcut: row.keys.clone(),
            checked: checks.then_some(row.checked),
            enabled: row.enabled,
        })
    }

    /// The pen menu under the pen's button `response` (mockup `VW_PEN_MENU`): 「펜」 ·
    /// 「형광펜」 · 「지우개」 · 「부분 지우개」 · 「잉크 선택」 │ 「잉크 색」 · 「펜 굵기」 ·
    /// 「직선」 │ 「슬라이드의 모든 잉크 지우기」 · 「펜 끄기」. A colour or a width pressed
    /// becomes the pen's; the command of a row pressed is answered.
    pub(crate) fn pen_menu(&mut self, response: &Response) -> Option<ShowSlot> {
        let tools = [
            ShowSlot::Pen,
            ShowSlot::Highlighter,
            ShowSlot::Eraser,
            ShowSlot::PartEraser,
            ShowSlot::SegmentEraser,
            ShowSlot::InkSelect,
        ];
        let chosen = match self.tools().map(|t| t.pen) {
            Some(InkColor::Menu(i)) => i,
            _ => usize::MAX,
        };
        let width = self.tools().map_or(Width::Medium, |t| t.width);
        // Each row and the command it runs; the colours, the widths and the rules run none.
        let mut rows: Vec<ShowMenuRow> = Vec::new();
        let mut slots: Vec<Option<ShowSlot>> = Vec::new();
        for slot in tools {
            if let Some(row) = self.menu_row(slot, true) {
                rows.push(row);
                slots.push(Some(slot));
            }
        }
        rows.push(ShowMenuRow::Separator);
        slots.push(None);
        rows.push(self.colors_row(chosen));
        slots.push(None);
        rows.push(self.widths_row(width));
        slots.push(None);
        for slot in [ShowSlot::StraightLine, ShowSlot::Ruler] {
            if let Some(row) = self.menu_row(slot, true) {
                rows.push(row);
                slots.push(Some(slot));
            }
        }
        rows.push(ShowMenuRow::Separator);
        slots.push(None);
        for slot in [ShowSlot::ClearInk, ShowSlot::PenOff] {
            if let Some(row) = self.menu_row(slot, false) {
                rows.push(row);
                slots.push(Some(slot));
            }
        }
        match show_menu(self.look, response, &rows)? {
            ShowMenuPressed::Color(i) => {
                if let Some(tools) = self.tools_mut()
                    && i < INK_COLORS.len()
                {
                    tools.pen = InkColor::Menu(i);
                    // A colour chosen draws with the pen, as PowerPoint's does.
                    if tools.tool != Tool::Pen && tools.tool != Tool::Highlighter {
                        tools.choose(Tool::Pen, false);
                    }
                }
                None
            }
            ShowMenuPressed::Width(i) => {
                if let (Some(tools), Some(w)) = (self.tools_mut(), Width::ALL.get(i)) {
                    tools.width = *w;
                    if tools.tool != Tool::Pen && tools.tool != Tool::Highlighter {
                        tools.choose(Tool::Pen, false);
                    }
                }
                None
            }
            ShowMenuPressed::Row(i) => slots.get(i).copied().flatten(),
            ShowMenuPressed::Size(_) | ShowMenuPressed::Effect(_) => None,
        }
    }

    /// The colours row of the pen menu and the ink menu, `chosen` ringed.
    pub(crate) fn colors_row(&self, chosen: usize) -> ShowMenuRow {
        ShowMenuRow::Colors {
            text: self.l10n.text(VIEWER_PRESENTER_INK_COLOR),
            colors: INK_COLOR_NAMES.iter().map(|k| self.l10n.text(*k)).collect(),
            chosen,
        }
    }

    /// The widths row of the pen menu and the ink menu, `width` ringed.
    pub(crate) fn widths_row(&self, width: Width) -> ShowMenuRow {
        ShowMenuRow::Widths {
            text: self.l10n.text(VIEWER_PRESENTER_PEN_WIDTH),
            widths: WIDTH_NAMES.iter().map(|k| self.l10n.text(*k)).collect(),
            chosen: Width::ALL.iter().position(|w| *w == width).unwrap_or(1),
        }
    }

    /// The ink menu a secondary press on the picked strokes opens over `response` (viewer.md
    /// 「잉크 편집」): 「잉크 삭제」 · 「잉크 복사」 · 「잉크 붙여넣기」 │ 「잉크 색」 · 「펜 굵기」 │
    /// 「부분 지우개」.
    pub fn ink_menu(&mut self, response: &Response, kind: MenuKind) {
        let picked = !self.picks.picked.is_empty();
        let clip = self.saved.as_deref().is_some_and(|s| s.has_clip());
        let item = |cx: &Self, slot: ShowSlot, enabled: bool| match cx.rows.get(slot) {
            Some(row) => ShowMenuRow::Item {
                text: row.label.clone(),
                shortcut: row.keys.clone(),
                checked: None,
                enabled,
            },
            None => ShowMenuRow::Separator,
        };
        let part = self
            .menu_row(ShowSlot::PartEraser, true)
            .unwrap_or(ShowMenuRow::Separator);
        let rows = vec![
            item(self, ShowSlot::DeleteInk, picked),
            item(self, ShowSlot::CopyInk, picked),
            item(self, ShowSlot::PasteInk, clip),
            ShowMenuRow::Separator,
            self.colors_row(usize::MAX),
            self.widths_row(Width::Medium),
            ShowMenuRow::Separator,
            part,
        ];
        let Some(pressed) = tool_menu(self.look, response, kind, true, &rows) else {
            return;
        };
        let edit = match pressed {
            ShowMenuPressed::Row(0) => {
                self.press(ShowSlot::DeleteInk);
                None
            }
            ShowMenuPressed::Row(1) => Some(SavedInkEdit::Copy),
            ShowMenuPressed::Row(2) => Some(SavedInkEdit::Paste),
            ShowMenuPressed::Row(_) => {
                self.press(ShowSlot::PartEraser);
                None
            }
            ShowMenuPressed::Color(i) => Some(SavedInkEdit::Recolour(i)),
            ShowMenuPressed::Width(i) => Width::ALL.get(i).map(|w| SavedInkEdit::Rewidth(*w)),
            ShowMenuPressed::Size(_) | ShowMenuPressed::Effect(_) => None,
        };
        if let Some(edit) = edit {
            self.answers.push(ShowAnswer::SavedInk(edit));
        }
    }

    /// The 「기타 슬라이드 쇼 옵션」 menu under its button `response` (mockup `VW_MORE`):
    /// 「검은 화면」 · 「흰 화면」 │ 「발표자 보기 숨기기」 or 「발표자 보기 표시」 · 「화면 전환」 │
    /// 「쇼 마침」; the command pressed.
    pub(crate) fn more_menu(&mut self, response: &Response) -> Option<ShowSlot> {
        let bars = *self.view == View::Show;
        let commands: Vec<Option<ShowSlot>> = MORE
            .iter()
            .enumerate()
            .filter(|(i, _)| bars || !MORE_BARS.contains(i))
            .map(|(_, c)| match c {
                // A show whose presenter view is hidden offers it back.
                Some(ShowSlot::HidePresenter) if !self.rows.enabled(ShowSlot::HidePresenter) => {
                    Some(ShowSlot::ShowPresenter)
                }
                other => *other,
            })
            // A command the app does not offer (the web viewer has no second display and no
            // presenter view to hide or show) has no row.
            .filter(|c| c.is_none_or(|c| self.rows.get(c).is_some()))
            .collect();
        let commands = without_empty_groups(commands);
        let rows: Vec<ShowMenuRow> = commands
            .iter()
            .map(|c| match c {
                Some(c) => {
                    let checks = matches!(c, ShowSlot::ToolsBar | ShowSlot::InkBar);
                    self.menu_row(*c, checks).unwrap_or(ShowMenuRow::Separator)
                }
                None => ShowMenuRow::Separator,
            })
            .collect();
        match show_menu(self.look, response, &rows)? {
            ShowMenuPressed::Row(i) => commands.get(i).copied().flatten(),
            ShowMenuPressed::Color(_)
            | ShowMenuPressed::Width(_)
            | ShowMenuPressed::Size(_)
            | ShowMenuPressed::Effect(_) => None,
        }
    }

    /// The 「기타 슬라이드 쇼 옵션」 menu while the show tools bar's button is not on screen
    /// (viewer.md 「쇼 도구 막대와 잉크 도구 막대」): a secondary click on the show opens it at
    /// the pointer, as does the command when the bar is closed or hidden. The tools that read
    /// a secondary click themselves (the slide zoom, 「잉크 선택」) keep it. The command a row
    /// pressed.
    pub(crate) fn show_more_at_pointer(&mut self, ui: &mut Ui) -> Option<ShowSlot> {
        let ctx = ui.ctx().clone();
        let tools = self.show.as_mut().map(|s| &mut s.ink)?;
        if std::mem::take(&mut tools.more_drawn) {
            tools.more_at = None;
            return None;
        }
        let pointer = ctx.input(|i| i.pointer.latest_pos());
        let secondary = ctx.input(|i| i.pointer.button_clicked(PointerButton::Secondary));
        let reads_secondary = matches!(tools.tool, Tool::Zoom | Tool::Select);
        // The show's own layer, not a bar, a menu or a dialog over it.
        let free = pointer
            .and_then(|p| ctx.layer_id_at(p))
            .is_none_or(|layer| layer.order == Order::Background);
        if tools.more_at.is_none() && (tools.more_asked || (secondary && free && !reads_secondary))
        {
            tools.more_at = pointer.or_else(|| Some(ctx.content_rect().center()));
            tools.more_open = false;
        }
        tools.more_asked = false;
        let at = tools.more_at?;
        let anchor = ui.interact(
            Rect::from_min_size(at, Vec2::splat(1.0)),
            ui.scope_id().with("show more options"),
            Sense::hover(),
        );
        let id = Popup::default_response_id(&anchor);
        if !Popup::is_id_open(&ctx, id) {
            let tools = self.show.as_mut().map(|s| &mut s.ink)?;
            if std::mem::replace(&mut tools.more_open, true) {
                tools.more_at = None;
                tools.more_open = false;
                return None;
            }
            Popup::open_id(&ctx, id);
        }
        self.more_menu(&anchor)
    }

    /// How far the part eraser reaches at the size the settings keep, in screen points.
    pub fn part_eraser_reach(&self) -> f32 {
        eraser_reach(self.prefs.eraser_size)
    }

    /// Whether a press on the show's slide is the tool's rather than a step.
    pub fn tool_takes_presses(&self) -> bool {
        self.tools().is_some_and(|t| {
            t.tool.takes_presses() || t.zoom.is_some() || t.held_laser || t.swallow_press
        })
    }

    /// The touch gestures of the show (viewer.md 「터치 제스처」), read before the frame draws:
    /// two fingers drawn together open the grid, spread they zoom the slide about their middle,
    /// and one finger held still is the laser pointer while it stays down, its release no step.
    pub fn show_gestures(&mut self, ctx: &Context) {
        if !matches!(*self.view, View::Show | View::Presenter) {
            return;
        }
        // A gesture reaches the show only where the gesture table gives it its command and
        // the command table enables that command.
        let allowed = |cx: &Self, gesture: Gesture, slot: ShowSlot| {
            cx.rows.gesture(gesture).is_some()
                && cx.rows.gesture(gesture) == cx.rows.id(slot)
                && cx.rows.enabled(slot)
        };
        let zooms = allowed(self, Gesture::Spread, ShowSlot::SlideZoom);
        let lasers = allowed(self, Gesture::LongPress, ShowSlot::Laser);
        let fitted = self.slide_in(ctx);
        let (multi, held, down) = ctx.input(|i| {
            let p = &i.pointer;
            let still = p.primary_down() && !p.is_decidedly_dragging();
            let since = p.press_start_time().map(|t| i.time - t);
            let near = p
                .press_origin()
                .zip(p.interact_pos())
                .is_some_and(|(o, at)| o.distance(at) <= touch::LONG_PRESS_REACH);
            // A finger's hold, not a mouse button's.
            let long =
                still && near && i.any_touches() && since.is_some_and(|s| s >= touch::LONG_PRESS);
            (
                i.multi_touch(),
                long.then(|| p.interact_pos()).flatten(),
                p.primary_down(),
            )
        });
        let Some(tools) = self.tools_mut() else {
            return;
        };
        tools.swallow_press = false;
        // Over the all-slides grid a finger scrolls its rows: no pinch, spread or held laser
        // reaches the slide under it.
        if tools.grid {
            tools.pinch = None;
            return;
        }
        let mut command = None;
        match multi {
            Some(m) => {
                let pinch = tools.pinch.unwrap_or(1.0) * m.zoom_delta;
                tools.pinch = Some(pinch);
                if pinch <= slides_touch::PINCH_GRID && !tools.grid {
                    tools.pinch = Some(1.0);
                    command = Some(Gesture::Pinch);
                } else if pinch >= slides_touch::SPREAD_ZOOM && tools.zoom.is_none() && zooms {
                    tools.pinch = Some(1.0);
                    if let Some(fitted) = fitted {
                        tools.zoom = Some(SlideZoom::at(fitted, m.center_pos));
                    }
                }
            }
            None => tools.pinch = None,
        }
        match (held, fitted) {
            (Some(at), Some(fitted)) if tools.tool == Tool::Arrow && multi.is_none() && lasers => {
                tools.held_laser = true;
                tools.pointer = Some(((at - fitted.min) / fitted.height().max(1.0)).to_pos2());
                ask_next_frame(ctx);
            }
            _ if tools.held_laser && !down => {
                tools.held_laser = false;
                tools.pointer = None;
                tools.pointer_on = None;
                tools.swallow_press = true;
            }
            _ => {}
        }
        // A finger still down is asked about again once it has been held long enough.
        if down && !tools.held_laser {
            ctx.request_repaint_after(Duration::from_secs_f64(touch::LONG_PRESS));
        }
        if let Some(gesture) = command {
            self.gesture(gesture);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_separator_stays_only_between_two_rows() {
        let black = Some(ShowSlot::BlackScreen);
        let end = Some(ShowSlot::EndShow);
        let rows = vec![
            None,
            black,
            None,
            None,
            Some(ShowSlot::ToolsBar),
            None,
            end,
            None,
        ];
        assert_eq!(
            without_empty_groups(rows),
            vec![black, None, Some(ShowSlot::ToolsBar), None, end]
        );
        assert!(without_empty_groups(vec![None, None]).is_empty());
    }
}
