//! The show's tools on the screen (viewer.md 「보기」 슬라이드 쇼, 「펜」): the buttons of the
//! show tools bar and their menus, the ink and the laser pointer over the slide, the slide
//! zoom, the black and white screens, the all-slides grid and the keys the show reads before
//! the command table: digits then Return, a key over a blank screen, Escape over a tool and
//! the arrows over a zoomed slide. The state is [`crate::show_ink`]'s.
//!
//! Live editing: a writer's edit redraws the slide as before; the ink is kept by slide key and
//! drawn again over the new picture, its cost the strokes of the slide shown; the grid asks the
//! canvas cache for the pictures it keeps, so an edit redraws only the changed slides' tiles.

use std::sync::Arc;
use std::time::Duration;

use egui::{
    Context, CursorIcon, Event, Key, Modifiers, Popup, Pos2, Rect, Response, Ui, Vec2, vec2,
};
use slideglance_canvas::{Ahead, Need, SlideCache};
use slideglance_l10n::Args;
use slideglance_look::tokens::show::{ERASER_REACH, GRID_COLUMNS, INK_COLORS};
use slideglance_look::tokens::touch;
use slideglance_model::deck::Deck;
use slideglance_playback::ShowSettings;

use crate::commands::{Command, Gesture, Notation, gesture_command, shortcut_text};
use crate::components::{
    BlankScreen, GridKey, GridSlide, InkLayer, ShowGrid, ShowMenuPressed, ShowMenuRow,
    ShowToolButton, show_menu,
};
use crate::keys::{
    VIEWER_PRESENTER_INK_COLOR, VIEWER_SHOW_ALL_HIDDEN, VIEWER_SHOW_ALL_TITLE,
    VIEWER_SHOW_COLOR_BLACK, VIEWER_SHOW_COLOR_BLUE, VIEWER_SHOW_COLOR_GREEN,
    VIEWER_SHOW_COLOR_RED, VIEWER_SHOW_COLOR_WHITE, VIEWER_SHOW_COLOR_YELLOW,
};
use crate::normal::ListMotion;
use crate::settings::{InkColour, LaserColour};
use crate::show_ink::{Blank, InkColor, Nib, ShowInk, SlideZoom, Tool};
use crate::{View, Viewer, shown_in_show};

/// The names of the pen's colours, in the order of `slideglance_look::tokens::show::INK_COLORS`.
const INK_COLOR_NAMES: [slideglance_l10n::Key; 6] = [
    VIEWER_SHOW_COLOR_RED,
    VIEWER_SHOW_COLOR_BLUE,
    VIEWER_SHOW_COLOR_GREEN,
    VIEWER_SHOW_COLOR_YELLOW,
    VIEWER_SHOW_COLOR_BLACK,
    VIEWER_SHOW_COLOR_WHITE,
];

/// The show tools bar's buttons after 「쇼 마침」 (with touch input) in their order (mockup
/// `vwCtl`).
const BAR: [Command; 7] = [
    Command::Previous,
    Command::Next,
    Command::Pen,
    Command::Laser,
    Command::SlideZoom,
    Command::AllSlides,
    Command::MoreOptions,
];

/// The rows of the 「기타 슬라이드 쇼 옵션」 menu, `None` a separator (viewer.md 「보기」 발표자
/// 보기).
const MORE: [Option<Command>; 7] = [
    Some(Command::BlackScreen),
    Some(Command::WhiteScreen),
    None,
    Some(Command::HidePresenter),
    Some(Command::SwapDisplays),
    None,
    Some(Command::EndShow),
];

/// The tools a show of `deck` starts with from slide `index`: the deck's pen colour when it
/// states one (PowerPoint 16.114 starts its pen in `p:showPr/p:penClr`, measured), else `pen`,
/// 설정 › 슬라이드 쇼 「펜 색」; the laser pointer in `laser`, 「레이저 포인터 색」 (PowerPoint
/// 16.114 draws it red whatever `p14:laserClr` says, measured).
pub(crate) fn starting_ink(
    deck: &Deck,
    index: usize,
    pen: InkColour,
    laser: LaserColour,
) -> ShowInk {
    let chosen = InkColour::ALL.iter().position(|c| *c == pen).unwrap_or(0);
    let pen = ShowSettings::of(deck)
        .pen(deck, index)
        .and_then(Result::ok)
        .map_or(InkColor::Menu(chosen), |c| {
            InkColor::Rgb(c.rgb.r, c.rgb.g, c.rgb.b)
        });
    let laser = LaserColour::ALL
        .iter()
        .position(|c| *c == laser)
        .unwrap_or(0);
    ShowInk::new(pen, laser)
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

impl Viewer {
    /// The tools of the show; `None` with no show. The reading view reads only the digits
    /// typed: its commands turn no tool on.
    pub(crate) fn show_ink(&self) -> Option<&ShowInk> {
        self.show.as_ref().map(|s| &s.ink)
    }

    fn show_ink_mut(&mut self) -> Option<&mut ShowInk> {
        self.show.as_mut().map(|s| &mut s.ink)
    }

    /// The key of the slide the show stands on.
    fn shown_key(&self) -> Option<String> {
        let index = self.showing()?;
        Some(self.deck()?.slides.get(index)?.key.clone())
    }

    /// Whether the slide the show stands on holds ink.
    pub(crate) fn has_ink(&self) -> bool {
        let (Some(tools), Some(key)) = (self.show_ink(), self.shown_key()) else {
            return false;
        };
        tools.ink.has(&key)
    }

    /// Whether the tool command `command` is on.
    pub(crate) fn tool_on(&self, command: Command) -> bool {
        let Some(tools) = self.show_ink() else {
            return false;
        };
        match command {
            Command::Pen => tools.tool == Tool::Pen,
            Command::Highlighter => tools.tool == Tool::Highlighter,
            Command::Eraser => tools.tool == Tool::Eraser,
            Command::Laser => tools.tool == Tool::Laser,
            Command::SlideZoom => tools.tool == Tool::Zoom || tools.zoom.is_some(),
            Command::AllSlides => tools.grid,
            Command::BlackScreen => tools.blank == Some(Blank::Black),
            Command::WhiteScreen => tools.blank == Some(Blank::White),
            _ => false,
        }
    }

    /// Runs the show tool `command` and says whether it ran.
    pub(crate) fn run_show_tool(&mut self, command: Command) -> bool {
        let count = self.slide_count();
        let key = self.shown_key();
        let Some(tools) = self.show_ink_mut() else {
            return false;
        };
        match command {
            Command::GoToNumber => {
                let Some(index) = tools.digits.take(count) else {
                    return false;
                };
                tools.blank = None;
                tools.grid = false;
                self.show_input_go(index);
            }
            Command::AllSlides => {
                tools.ink.end();
                tools.grid = !tools.grid;
                tools.grid_chosen = None;
                tools.grid_keys.clear();
                tools.grid_motion = ListMotion::default();
            }
            Command::BlackScreen => tools.cover(Blank::Black),
            Command::WhiteScreen => tools.cover(Blank::White),
            Command::Pen => tools.choose(Tool::Pen, false),
            Command::Highlighter => tools.choose(Tool::Highlighter, false),
            Command::Eraser => tools.choose(Tool::Eraser, false),
            Command::PenOff => tools.choose(Tool::Arrow, false),
            Command::Laser => tools.choose(Tool::Laser, true),
            Command::SlideZoom => {
                if tools.zoom.is_some() {
                    tools.choose(Tool::Arrow, false);
                } else {
                    tools.choose(Tool::Zoom, true);
                }
            }
            Command::ClearInk => {
                let Some(key) = key else {
                    return false;
                };
                tools.ink.clear(&key);
            }
            Command::MoreOptions => tools.more_asked = true,
            _ => return false,
        }
        true
    }

    /// The keys the show reads before the command table, which this frame's `events` give:
    /// over the grid only Escape and G, which close it; digits, and Return after them; any key
    /// over a blank screen, which only uncovers it; Escape over a tool, a zoom, a blank screen
    /// or the grid; the arrows over a zoomed slide. Answers the indices of the events taken.
    pub(crate) fn show_keys(&mut self, ctx: &Context, events: &[Event]) -> Vec<usize> {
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
            let fitted = self.show.as_ref().and_then(|s| s.fitted);
            let Some(tools) = self.show_ink_mut() else {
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
                        self.run(ctx, Command::GoToNumber);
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
    /// and drags over it.
    pub(crate) fn ink_over(&mut self, ui: &mut Ui, space: Rect, fitted: Rect, slide: Rect) {
        let Some(key) = self.shown_key() else {
            return;
        };
        let Some(tools) = self.show_ink() else {
            return;
        };
        let tool = tools.tool;
        let response = ui.add(
            InkLayer::new(slide, tools.ink.strokes(&key))
                .clip(space)
                .drawing(tools.ink.drawing(&key))
                .laser(tools.pointer, tools.laser)
                .sense(tool.takes_presses()),
        );
        let to_slide = |p: Pos2| ((p - slide.min) / slide.height().max(1.0)).to_pos2();
        let Some(tools) = self.show_ink_mut() else {
            return;
        };
        match tool {
            Tool::Arrow => {}
            Tool::Pen | Tool::Highlighter => {
                let nib = match tool {
                    Tool::Pen => Nib::Pen,
                    _ => Nib::Highlighter,
                };
                if let Some(p) = response.interact_pointer_pos() {
                    if response.drag_started() || (response.clicked() && !response.dragged()) {
                        tools.ink.start(&key, nib, tools.pen, to_slide(p));
                    } else {
                        tools.ink.extend(to_slide(p));
                    }
                }
                if response.drag_stopped() || response.clicked() {
                    tools.ink.end();
                }
            }
            Tool::Eraser => {
                if response.is_pointer_button_down_on()
                    && let Some(p) = response.interact_pointer_pos()
                {
                    tools
                        .ink
                        .erase(&key, to_slide(p), ERASER_REACH / slide.height().max(1.0));
                }
            }
            Tool::Laser => {
                let pointer = response.hover_pos().map(to_slide);
                if response.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::None);
                }
                // The other screen draws the dot where this one's pointer stands.
                if tools.pointer != pointer {
                    tools.pointer = pointer;
                    ui.ctx().request_repaint();
                }
            }
            Tool::Zoom => {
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

    /// Where the slide stands in `space` and where a zoom draws it: the slide fitted to the
    /// space, and the magnified place when the show is zoomed.
    pub(crate) fn zoomed_place(&self, space: Rect, ratio: f32) -> (Rect, Rect) {
        let height = (space.width() * ratio).min(space.height());
        let width = height / ratio.max(f32::EPSILON);
        let fitted = Rect::from_center_size(space.center(), vec2(width, height));
        let zoomed = self
            .show_ink()
            .and_then(|t| t.zoom)
            .map_or(fitted, |z| z.rect(fitted));
        (fitted, zoomed)
    }

    /// The black or white screen in place of the show when one covers it; a press uncovers
    /// it. Answers whether one was drawn.
    pub(crate) fn blank_screen(&mut self, ui: &mut Ui) -> bool {
        let Some(blank) = self.show_ink().and_then(|t| t.blank) else {
            return false;
        };
        let command = match blank {
            Blank::Black => Command::BlackScreen,
            Blank::White => Command::WhiteScreen,
        };
        let name = self.l10n.text(command.spec().label);
        if ui
            .add(BlankScreen::new(blank == Blank::White, name))
            .clicked()
            && let Some(tools) = self.show_ink_mut()
        {
            tools.blank = None;
        }
        true
    }

    /// The all-slides grid over the show when it is open: a press goes to that slide, a
    /// hidden one too, and closes it. Answers whether it was drawn.
    pub(crate) fn slide_grid(&mut self, ui: &mut Ui) -> bool {
        if !self.show_ink().is_some_and(|t| t.grid) {
            return false;
        }
        let ratio = self.slide_ratio_known();
        let built = match (&self.shown, &self.fonts) {
            (Some(session), Some(Ok(_))) => session.built(),
            _ => None,
        };
        let heading = self.l10n.text(VIEWER_SHOW_ALL_TITLE);
        let (Some(built), Some(Ok(fonts))) = (built, &self.fonts) else {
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
            if let Some(tools) = self.show_ink_mut() {
                tools.grid = false;
            }
            self.show_input_go(index);
        }
        true
    }

    /// The show tools bar's buttons after 「쇼 마침」: the steps, the pen with its menu, the
    /// laser, the zoom, the grid and the 「기타 슬라이드 쇼 옵션」 menu; the command pressed.
    pub(crate) fn show_tool_buttons(&mut self, ui: &mut Ui) -> Option<Command> {
        let mut pressed = None;
        for command in BAR {
            let spec = command.spec();
            let Some(icon) = spec.icon else {
                continue;
            };
            let button = ShowToolButton::new(&self.look, icon, self.l10n.text(spec.label))
                .enabled(self.enabled(command))
                .on(self.tool_on(command));
            let response = ui.add(button);
            match command {
                Command::Pen => {
                    if let Some(c) = self.pen_menu(&response) {
                        pressed = Some(c);
                    }
                }
                Command::MoreOptions => {
                    if self.show_ink().is_some_and(|t| t.more_asked) {
                        Popup::open_id(ui.ctx(), Popup::default_response_id(&response));
                        if let Some(tools) = self.show_ink_mut() {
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
            if command == Command::Next && self.show_tool_rows() {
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
    fn menu_row(&self, ctx: &Context, command: Command, checks: bool) -> ShowMenuRow {
        ShowMenuRow::Item {
            text: self.l10n.text(command.spec().label),
            shortcut: shortcut_text(&self.l10n, command, Notation::of(ctx)),
            checked: checks.then(|| self.tool_on(command)),
            enabled: self.enabled(command),
        }
    }

    /// The pen menu under the pen's button `response` (mockup `VW_PEN_MENU`): 「펜」 ·
    /// 「형광펜」 · 「지우개」 │ 「잉크 색」 │ 「슬라이드의 모든 잉크 지우기」 · 「펜 끄기」. A colour
    /// pressed becomes the pen's; the command of a row pressed is answered.
    pub(crate) fn pen_menu(&mut self, response: &Response) -> Option<Command> {
        let ctx = response.ctx.clone();
        let tools = [Command::Pen, Command::Highlighter, Command::Eraser];
        let ends = [Command::ClearInk, Command::PenOff];
        let chosen = match self.show_ink().map(|t| t.pen) {
            Some(InkColor::Menu(i)) => i,
            _ => usize::MAX,
        };
        let mut rows: Vec<ShowMenuRow> = tools
            .iter()
            .map(|c| self.menu_row(&ctx, *c, true))
            .collect();
        rows.push(ShowMenuRow::Separator);
        rows.push(ShowMenuRow::Colors {
            text: self.l10n.text(VIEWER_PRESENTER_INK_COLOR),
            colors: INK_COLOR_NAMES.iter().map(|k| self.l10n.text(*k)).collect(),
            chosen,
        });
        rows.push(ShowMenuRow::Separator);
        rows.extend(ends.iter().map(|c| self.menu_row(&ctx, *c, false)));
        match show_menu(&self.look, response, &rows)? {
            ShowMenuPressed::Color(i) => {
                if let Some(tools) = self.show_ink_mut()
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
            ShowMenuPressed::Row(i) => match i {
                0..=2 => tools.get(i).copied(),
                6 | 7 => ends.get(i - 6).copied(),
                _ => None,
            },
        }
    }

    /// The 「기타 슬라이드 쇼 옵션」 menu under its button `response` (mockup `VW_MORE`):
    /// 「검은 화면」 · 「흰 화면」 │ 「발표자 보기 숨기기」 or 「발표자 보기 표시」 · 「화면 전환」 │
    /// 「쇼 마침」; the command pressed.
    pub(crate) fn more_menu(&mut self, response: &Response) -> Option<Command> {
        let ctx = response.ctx.clone();
        let commands: Vec<Option<Command>> = MORE
            .iter()
            .map(|c| match c {
                // A show whose presenter view is hidden offers it back.
                Some(Command::HidePresenter) if !self.enabled(Command::HidePresenter) => {
                    Some(Command::ShowPresenter)
                }
                other => *other,
            })
            .collect();
        let rows: Vec<ShowMenuRow> = commands
            .iter()
            .map(|c| match c {
                Some(c) => self.menu_row(&ctx, *c, false),
                None => ShowMenuRow::Separator,
            })
            .collect();
        match show_menu(&self.look, response, &rows)? {
            ShowMenuPressed::Row(i) => commands.get(i).copied().flatten(),
            ShowMenuPressed::Color(_) => None,
        }
    }

    /// Whether a press on the show's slide is the tool's rather than a step.
    pub(crate) fn tool_takes_presses(&self) -> bool {
        self.show_ink().is_some_and(|t| {
            t.tool.takes_presses() || t.zoom.is_some() || t.held_laser || t.swallow_press
        })
    }

    /// The touch gestures of the show (viewer.md 「터치 제스처」), read before the frame draws:
    /// two fingers drawn together open the grid, spread they zoom the slide about their middle,
    /// and one finger held still is the laser pointer while it stays down, its release no step.
    pub(crate) fn show_gestures(&mut self, ctx: &Context) {
        if !matches!(self.view, View::Show | View::Presenter) {
            return;
        }
        // A gesture reaches the show only where the gesture table gives it its command and
        // the command table enables that command.
        let allowed = |v: &Viewer, gesture: Gesture, command: Command| {
            gesture_command(v.view, gesture) == Some(command) && v.enabled(command)
        };
        let zooms = allowed(self, Gesture::Spread, Command::SlideZoom);
        let lasers = allowed(self, Gesture::LongPress, Command::Laser);
        let fitted = self.show.as_ref().and_then(|s| s.fitted);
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
        let Some(tools) = self.show_ink_mut() else {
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
                if pinch <= touch::PINCH_GRID && !tools.grid {
                    tools.pinch = Some(1.0);
                    command = Some(Gesture::Pinch);
                } else if pinch >= touch::SPREAD_ZOOM && tools.zoom.is_none() && zooms {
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
                ctx.request_repaint();
            }
            _ if tools.held_laser && !down => {
                tools.held_laser = false;
                tools.pointer = None;
                tools.swallow_press = true;
            }
            _ => {}
        }
        // A finger still down is asked about again once it has been held long enough.
        if down && !tools.held_laser {
            ctx.request_repaint_after(Duration::from_secs_f64(touch::LONG_PRESS));
        }
        if let Some(gesture) = command {
            self.gesture(ctx, gesture);
        }
    }
}
