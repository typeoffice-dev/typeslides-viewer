//! The colour picker a colour menu's 「다른 색...」 opens (editor mockup `colorPicker`, `.cp`):
//! a square of saturation across and brightness up beside a strip of hues, the new colour
//! beside the one the picker opened at (「현재」, which a press returns to), the hexadecimal and
//! the red, green and blue fields, the recent colours, and 「취소」 and 「확인」, in a popover's
//! frame. It takes plain values and answers the colour as it changes, when it is committed and
//! when it is dropped; it knows no document and no app.
//!
//! **One drag frame.** The square and the strip are textures: the strip's is made once, the
//! square's once per hue ([`picker::SQUARE_PIXELS`] squared pixels, written again into the
//! same texture). A drag over the square changes no texture: the frame draws two images and
//! the markers. A drag along the strip writes the square's pixels once that frame.

use std::fmt;

use egui::{
    Align, Area, Color32, ColorImage, Context, CornerRadius, EventFilter, FontFamily, Id, Key,
    Layout, Order, Pos2, Rect, Response, RichText, Role, Sense, Stroke, StrokeKind, TextureHandle,
    TextureOptions, Ui, WidgetInfo, pos2, vec2,
};
use slideglance_l10n::{Args, Localizer, ScreenText};

use super::{Button, Label, Swatches, TextField, line, name, report_frame};
use crate::Look;
use crate::fonts::bold;
use crate::keys;
use crate::palette::{colors, colors_of};
use crate::tokens::picker::*;
use crate::tokens::{LINE_WIDTH, swatch, text};

/// What the picker answered this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickerAnswer {
    /// The colour changed to this one (a drag, a field, 「현재」 or a recent colour).
    Changed(Color32),
    /// 「확인」 or Return: this colour is the one chosen.
    Commit(Color32),
    /// 「취소」, Escape or a press outside the picker: nothing is chosen.
    Cancel,
}

/// What the picker holds between frames, which its owner keeps while it stands open: the
/// colour it opened at, the colour now as red, green and blue and as hue, saturation and
/// brightness (so a grey keeps the hue it was dragged from), the fields' text and the two
/// textures.
pub struct PickerState {
    start: Color32,
    rgb: [u8; 3],
    hue: f32,
    saturation: f32,
    value: f32,
    hex: String,
    red: String,
    green: String,
    blue: String,
    square: Option<(u16, TextureHandle)>,
    strip: Option<TextureHandle>,
}

impl fmt::Debug for PickerState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PickerState")
            .field("start", &self.start)
            .field("rgb", &self.rgb)
            .field("hue", &self.hue)
            .field("saturation", &self.saturation)
            .field("value", &self.value)
            .finish_non_exhaustive()
    }
}

impl PickerState {
    /// The picker opening at `start` (its alpha is not read).
    #[must_use]
    pub fn new(start: Color32) -> Self {
        let mut state = PickerState {
            start: opaque(start),
            rgb: [0, 0, 0],
            hue: 0.0,
            saturation: 0.0,
            value: 0.0,
            hex: String::new(),
            red: String::new(),
            green: String::new(),
            blue: String::new(),
            square: None,
            strip: None,
        };
        state.set_rgb(rgb_of(start));
        state.write_fields(None);
        state
    }

    /// The colour it opened at.
    #[must_use]
    pub fn start(&self) -> Color32 {
        self.start
    }

    /// The colour now.
    #[must_use]
    pub fn color(&self) -> Color32 {
        let [r, g, b] = self.rgb;
        Color32::from_rgb(r, g, b)
    }

    /// Takes `rgb` as the colour, keeping the hue of a grey and the hue and saturation of black.
    fn set_rgb(&mut self, rgb: [u8; 3]) {
        self.rgb = rgb;
        let (hue, saturation, value) = hsv_of(rgb);
        if value > 0.0 {
            if saturation > 0.0 {
                self.hue = hue;
            }
            self.saturation = saturation;
        }
        self.value = value;
    }

    /// Takes the hue, saturation and brightness as the colour.
    fn set_hsv(&mut self, hue: f32, saturation: f32, value: f32) {
        self.hue = hue.clamp(0.0, 360.0);
        self.saturation = saturation.clamp(0.0, 1.0);
        self.value = value.clamp(0.0, 1.0);
        self.rgb = rgb_from_hsv(self.hue, self.saturation, self.value);
    }

    /// Writes the colour into every field but `keep`, the one being typed in.
    fn write_fields(&mut self, keep: Option<Field>) {
        let [r, g, b] = self.rgb;
        if keep != Some(Field::Hex) {
            self.hex = format!("#{r:02X}{g:02X}{b:02X}");
        }
        for (field, text, channel) in [
            (Field::Red, &mut self.red, r),
            (Field::Green, &mut self.green, g),
            (Field::Blue, &mut self.blue, b),
        ] {
            if keep != Some(field) {
                *text = channel.to_string();
            }
        }
    }

    /// The square's texture for the hue now, made or written again when the hue changed.
    fn square_texture(&mut self, ctx: &Context) -> &TextureHandle {
        // The hue in tenths of a degree: what tells one texture's pixels from another's.
        let key = (self.hue * 10.0).round() as u16;
        let image = || square_image(self.hue);
        match &mut self.square {
            Some((made, texture)) => {
                if *made != key {
                    texture.set(image(), TextureOptions::LINEAR);
                    *made = key;
                }
            }
            None => {
                let texture = ctx.load_texture(
                    "slideglance_look::picker square",
                    image(),
                    TextureOptions::LINEAR,
                );
                self.square = Some((key, texture));
            }
        }
        match &self.square {
            Some((_, texture)) => texture,
            None => unreachable!("the square's texture was made above"),
        }
    }

    /// The strip's texture, made once.
    fn strip_texture(&mut self, ctx: &Context) -> &TextureHandle {
        self.strip.get_or_insert_with(|| {
            ctx.load_texture(
                "slideglance_look::picker strip",
                strip_image(),
                TextureOptions::LINEAR,
            )
        })
    }
}

/// A field of the picker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Hex,
    Red,
    Green,
    Blue,
}

/// The colour picker titled `title`, drawing and changing `state`, offering `recent` (each
/// named for a screen reader), its own words from `l10n`.
#[derive(Debug)]
pub struct ColorPicker<'a> {
    look: &'a Look,
    l10n: &'a Localizer,
    state: &'a mut PickerState,
    title: ScreenText,
    recent: &'a [(Color32, ScreenText)],
}

impl<'a> ColorPicker<'a> {
    #[must_use]
    pub fn new(
        look: &'a Look,
        l10n: &'a Localizer,
        state: &'a mut PickerState,
        title: ScreenText,
    ) -> Self {
        ColorPicker {
            look,
            l10n,
            state,
            title,
            recent: &[],
        }
    }

    /// The recent colours, newest first, drawn under the fields.
    #[must_use]
    pub fn recent(mut self, recent: &'a [(Color32, ScreenText)]) -> Self {
        self.recent = recent;
        self
    }

    /// Draws the picker over everything in `ctx`, its top left corner at `at` (moved to stay
    /// on the screen); what it answered this frame.
    pub fn show(self, ctx: &Context, at: Pos2) -> Option<PickerAnswer> {
        let before = self.state.color();
        let p = colors_of(ctx);
        let ColorPicker {
            look,
            l10n,
            state,
            title,
            recent,
        } = self;
        let shown = Area::new(Id::unique("slideglance-look color picker"))
            .order(Order::Foreground)
            .fixed_pos(at)
            .constrain(true)
            .accessible_name(title.as_str())
            .show(ctx, |ui| {
                report_frame(p)
                    .inner_margin(MARGIN)
                    .show(ui, |ui| {
                        ui.set_width(WIDTH);
                        body(ui, look, l10n, state, &title, recent)
                    })
                    .inner
            });
        let pressed = shown.inner;
        let (escape, enter, outside) = ctx.input(|i| {
            (
                i.key_pressed(Key::Escape),
                i.key_pressed(Key::Enter),
                i.pointer.any_pressed()
                    && i.pointer
                        .press_origin()
                        .is_some_and(|at| !shown.response.rect.contains(at)),
            )
        });
        let after = state.color();
        match pressed {
            Some(Pressed::Cancel) => Some(PickerAnswer::Cancel),
            Some(Pressed::Commit) => Some(PickerAnswer::Commit(after)),
            None if escape || outside => Some(PickerAnswer::Cancel),
            None if enter => Some(PickerAnswer::Commit(after)),
            None => (after != before).then_some(PickerAnswer::Changed(after)),
        }
    }
}

/// A button of the picker pressed this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pressed {
    Commit,
    Cancel,
}

/// What the frame holds: the title, the square and the strip, the samples and the fields, the
/// recent colours and the buttons; the button pressed.
fn body(
    ui: &mut Ui,
    look: &Look,
    l10n: &Localizer,
    state: &mut PickerState,
    title: &ScreenText,
    recent: &[(Color32, ScreenText)],
) -> Option<Pressed> {
    ui.spacing_mut().item_spacing = vec2(GAP, ROW_GAP);
    let heading = ui.label(
        RichText::new(title.as_str())
            .size(text::BODY)
            .family(bold())
            .color(colors(ui).ink),
    );
    name(&heading, Role::Label, true, title);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        let square_place = ui.allocate_exact_size(SQUARE, Sense::click_and_drag());
        let strip_place =
            ui.allocate_exact_size(vec2(STRIP_WIDTH, SQUARE.y), Sense::click_and_drag());
        // The strip is read first, so a hue dragged this frame colours the square this frame.
        strip(ui, l10n, state, strip_place);
        square(ui, l10n, state, square_place);
    });
    let mut focused = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        samples(ui, l10n, state);
        ui.add_space(GAP * 2.0);
        ui.spacing_mut().item_spacing.x = GAP;
        ui.add(Label::new(l10n.text(keys::LOOK_PICKER_HEX)));
        let field = ui.add(TextField::new(
            look,
            &mut state.hex,
            l10n.text(keys::LOOK_PICKER_HEX),
            HEX_WIDTH,
        ));
        if field.changed()
            && let Some(rgb) = parse_hex(&state.hex)
        {
            state.set_rgb(rgb);
        }
        if field.has_focus() {
            focused = Some(Field::Hex);
        }
    });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        let channels = [
            (Field::Red, keys::LOOK_PICKER_RED),
            (Field::Green, keys::LOOK_PICKER_GREEN),
            (Field::Blue, keys::LOOK_PICKER_BLUE),
        ];
        for (field, key) in channels {
            ui.add(Label::new(l10n.text(key)));
            let text = match field {
                Field::Red => &mut state.red,
                Field::Green => &mut state.green,
                _ => &mut state.blue,
            };
            let response = ui.add(TextField::new(look, text, l10n.text(key), CHANNEL_WIDTH));
            if response.changed()
                && let (Ok(r), Ok(g), Ok(b)) = (
                    state.red.trim().parse::<u8>(),
                    state.green.trim().parse::<u8>(),
                    state.blue.trim().parse::<u8>(),
                )
            {
                state.set_rgb([r, g, b]);
            }
            if response.has_focus() {
                focused = Some(field);
            }
        }
    });
    // A field being typed in keeps its text; the others show the colour.
    state.write_fields(focused);
    if !recent.is_empty() {
        ui.add(Label::new(l10n.text(keys::LOOK_PICKER_RECENT)));
        if let Some(i) = Swatches::new(recent, None).show(ui)
            && let Some((color, _)) = recent.get(i)
        {
            state.set_rgb(rgb_of(*color));
            state.write_fields(None);
        }
    }
    let mut pressed = None;
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        if ui
            .add(Button::primary(look, l10n.text(keys::LOOK_PICKER_OK)))
            .clicked()
        {
            pressed = Some(Pressed::Commit);
        }
        if ui
            .add(Button::secondary(look, l10n.text(keys::LOOK_PICKER_CANCEL)))
            .clicked()
        {
            pressed = Some(Pressed::Cancel);
        }
    });
    pressed
}

/// The square at `rect`: saturation across, brightness up, at the hue now; a press or a drag
/// sets both, and the arrows move them while it has the focus.
fn square(
    ui: &mut Ui,
    l10n: &Localizer,
    state: &mut PickerState,
    (rect, response): (Rect, Response),
) {
    if response.is_pointer_button_down_on()
        && let Some(at) = response.interact_pointer_pos()
    {
        response.request_focus();
        state.set_hsv(
            state.hue,
            (at.x - rect.left()) / rect.width(),
            1.0 - (at.y - rect.top()) / rect.height(),
        );
        state.write_fields(None);
    }
    if let Some((across, up)) = arrows(ui, &response) {
        state.set_hsv(
            state.hue,
            state.saturation + across * KEY_STEP,
            state.value + up * KEY_STEP,
        );
        state.write_fields(None);
    }
    let texture = state.square_texture(ui.ctx()).id();
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.image(texture, rect, unit(), Color32::WHITE);
        painter.rect_stroke(
            rect,
            CornerRadius::same(RADIUS),
            Stroke::new(LINE_WIDTH, colors(ui).line_soft),
            StrokeKind::Inside,
        );
        let at = pos2(
            rect.left() + state.saturation * rect.width(),
            rect.top() + (1.0 - state.value) * rect.height(),
        );
        marker(ui, at, response.has_focus());
    }
    let value = l10n.text_with(
        keys::LOOK_PICKER_SQUARE_VALUE,
        &Args::new()
            .number("saturation", (state.saturation * 100.0).round())
            .number("brightness", (state.value * 100.0).round()),
    );
    let label = l10n.text(keys::LOOK_PICKER_SQUARE).as_str().to_owned();
    response.widget_info(move || {
        let mut info = WidgetInfo::labeled(Role::Slider, true, label.clone());
        info.current_text_value = Some(value.as_str().to_owned());
        info
    });
}

/// The strip of hues at `rect`, red at the top; a press or a drag sets the hue, and the arrows
/// move it while it has the focus.
fn strip(
    ui: &mut Ui,
    l10n: &Localizer,
    state: &mut PickerState,
    (rect, response): (Rect, Response),
) {
    if response.is_pointer_button_down_on()
        && let Some(at) = response.interact_pointer_pos()
    {
        response.request_focus();
        let hue = (at.y - rect.top()) / rect.height() * 360.0;
        state.set_hsv(hue, state.saturation, state.value);
        state.write_fields(None);
    }
    if let Some((across, up)) = arrows(ui, &response) {
        // Up moves the bar up, toward the strip's start.
        let hue = state.hue + (across - up) * HUE_STEP;
        state.set_hsv(hue, state.saturation, state.value);
        state.write_fields(None);
    }
    let texture = state.strip_texture(ui.ctx()).id();
    if ui.is_rect_visible(rect) {
        let p = colors(ui);
        let painter = ui.painter();
        painter.image(texture, rect, unit(), Color32::WHITE);
        painter.rect_stroke(
            rect,
            CornerRadius::same(RADIUS),
            Stroke::new(LINE_WIDTH, p.line_soft),
            StrokeKind::Inside,
        );
        let y = rect.top() + state.hue / 360.0 * rect.height();
        let bar = Rect::from_center_size(pos2(rect.center().x, y), vec2(rect.width() + 4.0, BAR));
        let ring = if response.has_focus() {
            p.accent
        } else {
            p.ink
        };
        painter.rect(
            bar,
            CornerRadius::same(1),
            Color32::WHITE,
            Stroke::new(LINE_WIDTH, ring),
            StrokeKind::Outside,
        );
    }
    let label = l10n.text(keys::LOOK_PICKER_HUE).as_str().to_owned();
    let hue = f64::from(state.hue.round());
    response.widget_info(move || WidgetInfo::slider(true, hue, label.clone()));
}

/// The arrows pressed this frame while `response` has the focus, as steps across (right
/// positive) and up (up positive); the focus stays on it while they are pressed.
fn arrows(ui: &Ui, response: &Response) -> Option<(f32, f32)> {
    if !response.has_focus() {
        return None;
    }
    ui.memory_mut(|m| {
        m.set_focus_lock_filter(
            response.id,
            EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                ..EventFilter::default()
            },
        );
    });
    let (across, up) = ui.input(|i| {
        let count = |key| f32::from(u8::from(i.key_pressed(key)));
        (
            count(Key::ArrowRight) - count(Key::ArrowLeft),
            count(Key::ArrowUp) - count(Key::ArrowDown),
        )
    });
    (across != 0.0 || up != 0.0).then_some((across, up))
}

/// The ring on the square at the colour: white inside a dark ring, the accent's while the
/// square has the focus.
fn marker(ui: &Ui, at: Pos2, focused: bool) {
    let p = colors(ui);
    let outer = if focused { p.accent } else { p.ink };
    ui.painter()
        .circle_stroke(at, MARKER, Stroke::new(LINE_WIDTH * 2.0, Color32::WHITE));
    ui.painter().circle_stroke(
        at,
        MARKER + LINE_WIDTH * 1.5,
        Stroke::new(LINE_WIDTH, outer),
    );
}

/// The new colour beside the current one; a press on the current one returns to it.
fn samples(ui: &mut Ui, l10n: &Localizer, state: &mut PickerState) {
    let p = colors(ui);
    let new_name = l10n.text(keys::LOOK_PICKER_NEW);
    let current_name = l10n.text(keys::LOOK_PICKER_CURRENT);
    let small =
        |ui: &Ui, text: &ScreenText| line(ui, text, text::SMALL, FontFamily::Proportional, p.ink_2);
    let (new_label, current_label) = (small(ui, &new_name), small(ui, &current_name));
    let width = SAMPLE.x.max(new_label.size().x).max(current_label.size().x);
    let label_height = new_label.size().y.max(current_label.size().y);
    // Each sample stands over its name, the two side by side.
    let (whole, _) = ui.allocate_exact_size(
        vec2(width * 2.0, SAMPLE.y + LABEL_GAP + label_height),
        Sense::hover(),
    );
    let sample = |left: f32| Rect::from_min_size(pos2(left, whole.top()), vec2(width, SAMPLE.y));
    let (new_rect, current_rect) = (sample(whole.left()), sample(whole.left() + width));
    let new = ui.interact(new_rect, ui.scope_id().with("picker new"), Sense::hover());
    let current = ui.interact(
        current_rect,
        ui.scope_id().with("picker current"),
        Sense::click(),
    );
    for (galley, under) in [(new_label, new_rect), (current_label, current_rect)] {
        let at = pos2(
            under.center().x - galley.size().x / 2.0,
            under.bottom() + LABEL_GAP,
        );
        ui.painter().galley(at, galley, p.ink_2);
    }
    let left = CornerRadius {
        nw: RADIUS,
        sw: RADIUS,
        ne: 0,
        se: 0,
    };
    let right = CornerRadius {
        nw: 0,
        sw: 0,
        ne: RADIUS,
        se: RADIUS,
    };
    ui.painter().rect_filled(new_rect, left, state.color());
    ui.painter().rect_filled(current_rect, right, state.start);
    ui.painter().rect_stroke(
        new_rect.union(current_rect),
        CornerRadius::same(RADIUS),
        Stroke::new(LINE_WIDTH, swatch::BORDER),
        StrokeKind::Inside,
    );
    if current.hovered() || current.has_focus() {
        ui.painter().rect_stroke(
            current_rect,
            right,
            Stroke::new(LINE_WIDTH * 2.0, p.accent),
            StrokeKind::Inside,
        );
    }
    let current = current.on_hover_text(current_name.as_str());
    name(&new, Role::Image, true, &new_name);
    name(&current, Role::Button, true, &current_name);
    if current.clicked() {
        state.set_rgb(rgb_of(state.start));
        state.write_fields(None);
    }
}

/// The whole of a texture.
fn unit() -> Rect {
    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))
}

/// `color` without its alpha.
fn opaque(color: Color32) -> Color32 {
    let [r, g, b] = rgb_of(color);
    Color32::from_rgb(r, g, b)
}

/// The red, green and blue of `color`, which is opaque.
fn rgb_of(color: Color32) -> [u8; 3] {
    [color.r(), color.g(), color.b()]
}

/// The colour a typed or pasted text writes: `#RGB`, `#RRGGBB` or `RRGGBB`, spaces around it
/// ignored; none for anything else.
fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let text = text.trim();
    let (digits, hashed) = match text.strip_prefix('#') {
        Some(rest) => (rest, true),
        None => (text, false),
    };
    if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let value = |s: &str| u8::from_str_radix(s, 16).ok();
    match (digits.len(), hashed) {
        (3, true) => {
            let mut rgb = [0; 3];
            for (i, c) in digits.chars().enumerate() {
                let one = value(&c.to_string())?;
                rgb[i] = one * 17;
            }
            Some(rgb)
        }
        (6, _) => Some([
            value(&digits[0..2])?,
            value(&digits[2..4])?,
            value(&digits[4..6])?,
        ]),
        _ => None,
    }
}

/// Hue in degrees, saturation and brightness from 0 to 1, of `rgb`.
fn hsv_of([r, g, b]: [u8; 3]) -> (f32, f32, f32) {
    let (r, g, b) = (
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
    );
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let hue = if delta == 0.0 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / delta).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / delta + 2.0)
    } else {
        60.0 * ((r - g) / delta + 4.0)
    };
    let saturation = if max == 0.0 { 0.0 } else { delta / max };
    (hue, saturation, max)
}

/// The red, green and blue of a hue in degrees, a saturation and a brightness from 0 to 1.
fn rgb_from_hsv(hue: f32, saturation: f32, value: f32) -> [u8; 3] {
    let h = hue.rem_euclid(360.0) / 60.0;
    let c = value * saturation;
    let x = c * (1.0 - (h.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match h as u8 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = value - c;
    let byte = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    [byte(r), byte(g), byte(b)]
}

/// The square's pixels at `hue`: saturation across, brightness up.
fn square_image(hue: f32) -> ColorImage {
    let n = SQUARE_PIXELS;
    let last = (n - 1) as f32;
    let mut rgb = Vec::with_capacity(n * n * 3);
    for y in 0..n {
        let value = 1.0 - y as f32 / last;
        for x in 0..n {
            rgb.extend(rgb_from_hsv(hue, x as f32 / last, value));
        }
    }
    ColorImage::from_rgb([n, n], &rgb)
}

/// The strip's pixels: every hue from the top down, at full saturation and brightness.
fn strip_image() -> ColorImage {
    let n = STRIP_PIXELS;
    let last = (n - 1) as f32;
    let rgb: Vec<u8> = (0..n)
        .flat_map(|y| rgb_from_hsv(y as f32 / last * 360.0, 1.0, 1.0))
        .collect();
    ColorImage::from_rgb([1, n], &rgb)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fields_take_the_three_written_forms_and_nothing_else() {
        assert_eq!(parse_hex("#ABC"), Some([0xAA, 0xBB, 0xCC]));
        assert_eq!(parse_hex(" #12ab34 "), Some([0x12, 0xAB, 0x34]));
        assert_eq!(parse_hex("12AB34"), Some([0x12, 0xAB, 0x34]));
        for refused in ["ABC", "#12AB3", "#GGGGGG", "", "#", "12AB345", "#ABCD"] {
            assert_eq!(parse_hex(refused), None, "{refused}");
        }
    }

    #[test]
    fn every_byte_colour_returns_from_hue_saturation_and_brightness() {
        for r in (0..=255u8).step_by(15) {
            for g in (0..=255u8).step_by(17) {
                for b in (0..=255u8).step_by(5) {
                    let (h, s, v) = hsv_of([r, g, b]);
                    assert_eq!(rgb_from_hsv(h, s, v), [r, g, b]);
                }
            }
        }
    }

    #[test]
    fn a_grey_keeps_the_hue_it_was_dragged_from() {
        let mut state = PickerState::new(Color32::from_rgb(0xFF, 0x00, 0x00));
        state.set_hsv(200.0, 0.8, 0.5);
        state.set_rgb([0x80, 0x80, 0x80]);
        assert!((state.hue - 200.0).abs() < f32::EPSILON);
        state.set_rgb([0, 0, 0]);
        assert!((state.saturation - 0.0).abs() < f32::EPSILON);
        assert!((state.hue - 200.0).abs() < f32::EPSILON);
    }
}
