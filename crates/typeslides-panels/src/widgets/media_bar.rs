//! The media controls of the show (viewer.md 「보기」 미디어, 「치수」 슬라이드 쇼 · 미디어 컨트롤):
//! the bar under a playing or paused video or sound while the pointer stands over it or over the
//! media: 「재생」 or 「일시 중지」, 「뒤로」, 「앞으로」, the progress track with the bookmarks,
//! the time played, and 「음소거」 or 「음소거 해제」. A press on the track moves the media to
//! that point. A medium that waits for a press carries [`MediaMark`]. The captions of a video (desktop, where the system player draws none of the
//! deck's tracks) are drawn by [`CaptionLine`].

use egui::{
    Align2, Area, Context, CornerRadius, CursorIcon, FontFamily, FontId, Frame, Id, Order, Pos2,
    Rect, Response, Role, Sense, Stroke, Ui, Vec2, Widget, WidgetInfo, pos2, vec2,
};
use typecore_l10n::{SHOWN_PASSAGE, ScreenText, shown};

use crate::tokens::show;
use typecore_look::palette::colors;
use typecore_look::tokens::dark;
use typecore_look::tokens::{LINE_WIDTH, icon};
use typecore_look::{Icon, IconSize, Look};

/// The names the bar's buttons and track carry for the tooltip and the screen reader.
#[derive(Clone, Debug)]
pub struct MediaBarNames {
    pub play: ScreenText,
    pub pause: ScreenText,
    pub back: ScreenText,
    pub forward: ScreenText,
    pub mute: ScreenText,
    pub unmute: ScreenText,
    pub progress: ScreenText,
}

/// What a press on the bar asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MediaBarPress {
    /// 「재생」 or 「일시 중지」.
    PlayPause,
    /// 「뒤로」: back by [`show::MEDIA_STEP_MS`].
    Back,
    /// 「앞으로」.
    Forward,
    /// The track: to this point of the file, in ms.
    Seek(f64),
    /// 「음소거」 or 「음소거 해제」.
    Mute,
}

/// The bar for the media at `media` (screen points) on `screen`.
pub struct MediaBar<'a> {
    look: &'a Look,
    id: Id,
    media: Rect,
    screen: Rect,
    playing: bool,
    mute: bool,
    /// The point played and the span's bounds in the file, in ms.
    at: f64,
    span: (f64, Option<f64>),
    bookmarks: Vec<f64>,
    time: String,
    names: &'a MediaBarNames,
}

impl<'a> MediaBar<'a> {
    #[allow(clippy::too_many_arguments)]
    #[must_use]
    pub fn new(
        look: &'a Look,
        id: Id,
        media: Rect,
        screen: Rect,
        names: &'a MediaBarNames,
    ) -> Self {
        MediaBar {
            look,
            id,
            media,
            screen,
            playing: false,
            mute: false,
            at: 0.0,
            span: (0.0, None),
            bookmarks: Vec::new(),
            time: String::new(),
            names,
        }
    }

    /// Where the media stands: playing or paused, muted or not, the point played, the span and
    /// the bookmarks, in ms of the file, and the time the bar shows.
    #[must_use]
    pub fn state(
        mut self,
        playing: bool,
        mute: bool,
        at: f64,
        span: (f64, Option<f64>),
        bookmarks: Vec<f64>,
        time: String,
    ) -> Self {
        self.playing = playing;
        self.mute = mute;
        self.at = at;
        self.span = span;
        self.bookmarks = bookmarks;
        self.time = time;
        self
    }

    /// Where the bar stands: the media's width (at least the bar's least), under its place
    /// when the screen holds it there, else over its top when the screen holds it there (a video
    /// a browser plays over the canvas would cover a bar drawn on it), else over its lower edge.
    #[must_use]
    pub fn place(media: Rect, screen: Rect) -> Rect {
        let width = media
            .width()
            .max(show::MEDIA_BAR_MIN_WIDTH)
            .min(screen.width());
        let left = (media.center().x - width / 2.0)
            .max(screen.left())
            .min(screen.right() - width);
        let top = if media.bottom() + show::MEDIA_BAR_HEIGHT <= screen.bottom() {
            media.bottom()
        } else if media.top() - show::MEDIA_BAR_HEIGHT >= screen.top() {
            media.top() - show::MEDIA_BAR_HEIGHT
        } else {
            media.bottom() - show::MEDIA_BAR_HEIGHT
        };
        Rect::from_min_size(pos2(left, top), vec2(width, show::MEDIA_BAR_HEIGHT))
    }

    /// Draws the bar; the press made on it, and whether the pointer stands over it.
    pub fn show(self, ctx: &Context) -> (Option<MediaBarPress>, bool) {
        let place = Self::place(self.media, self.screen);
        let shown = Area::new(self.id)
            .fade_in(false)
            .order(Order::Foreground)
            .pivot(Align2::LEFT_TOP)
            .fixed_pos(place.min)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(show::TOOLS_FILL)
                    .stroke(Stroke::new(LINE_WIDTH, show::TOOLS_BORDER))
                    .corner_radius(CornerRadius::same(show::MEDIA_BAR_RADIUS))
                    .inner_margin(show::MEDIA_BAR_PADDING)
                    .show(ui, |ui| {
                        let inner = place.width() - 2.0 * show::MEDIA_BAR_PADDING;
                        ui.set_width(inner);
                        ui.spacing_mut().item_spacing = vec2(show::MEDIA_BAR_PADDING, 0.0);
                        ui.horizontal_centered(|ui| self.contents(ui)).inner
                    })
                    .inner
            });
        (shown.inner, shown.response.contains_pointer())
    }

    fn contents(&self, ui: &mut Ui) -> Option<MediaBarPress> {
        let mut press = None;
        let (play_icon, play_name) = match self.playing {
            true => (Icon::Pause, &self.names.pause),
            false => (Icon::Play, &self.names.play),
        };
        if ui
            .add(MediaButton::new(self.look, play_icon, play_name.clone()))
            .clicked()
        {
            press = Some(MediaBarPress::PlayPause);
        }
        if ui
            .add(MediaButton::new(
                self.look,
                Icon::ChevronLeft,
                self.names.back.clone(),
            ))
            .clicked()
        {
            press = Some(MediaBarPress::Back);
        }
        if ui
            .add(MediaButton::new(
                self.look,
                Icon::ChevronRight,
                self.names.forward.clone(),
            ))
            .clicked()
        {
            press = Some(MediaBarPress::Forward);
        }
        let font = FontId::new(show::MEDIA_TIME_TEXT, FontFamily::Proportional);
        let time = ui
            .painter()
            .layout_no_wrap(self.time.clone(), font, dark::TOOLS_INK);
        let left = ui.available_width()
            - time.size().x
            - show::MEDIA_TIME_GAP
            - show::MEDIA_BUTTON
            - 2.0 * show::MEDIA_BAR_PADDING;
        let track = MediaTrack {
            width: left.max(show::MEDIA_BUTTON),
            at: self.at,
            span: self.span,
            bookmarks: &self.bookmarks,
            name: self.names.progress.as_str().to_owned(),
        };
        if let Some(to) = track.show(ui) {
            press = Some(MediaBarPress::Seek(to));
        }
        ui.add_space(show::MEDIA_TIME_GAP - show::MEDIA_BAR_PADDING);
        let (rect, _) = ui.allocate_exact_size(time.size(), Sense::hover());
        ui.painter().galley(rect.min, time, dark::TOOLS_INK);
        let (mute_icon, mute_name) = match self.mute {
            true => (Icon::SpeakerMute, &self.names.unmute),
            false => (Icon::Speaker2, &self.names.mute),
        };
        if ui
            .add(MediaButton::new(self.look, mute_icon, mute_name.clone()))
            .clicked()
        {
            press = Some(MediaBarPress::Mute);
        }
        press
    }
}

/// A button of the media controls: a 20 point icon in a 28 point square.
struct MediaButton<'a> {
    look: &'a Look,
    icon: Icon,
    name: ScreenText,
}

impl<'a> MediaButton<'a> {
    fn new(look: &'a Look, icon: Icon, name: ScreenText) -> Self {
        MediaButton { look, icon, name }
    }
}

impl Widget for MediaButton<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let side = show::MEDIA_BUTTON;
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
        if response.hovered() {
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(show::TOOLS_HOVER_RADIUS),
                dark::TOOL_HOVER,
            );
        }
        let size = f32::from(icon::S20);
        let at = Rect::from_center_size(rect.center(), Vec2::splat(size));
        if let Some(texture) = self.look.icon(ui.ctx(), self.icon, IconSize::S20) {
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            ui.painter().image(texture.id(), at, uv, dark::TOOLS_INK);
        }
        let name = self.name.as_str().to_owned();
        response.widget_info(move || WidgetInfo::labeled(Role::Button, true, name.clone()));
        response.on_hover_text(self.name.as_str())
    }
}

/// The progress track: the span's length across `width`, the part played filled.
struct MediaTrack<'a> {
    width: f32,
    at: f64,
    span: (f64, Option<f64>),
    bookmarks: &'a [f64],
    name: String,
}

impl MediaTrack<'_> {
    /// Draws the track; the point of the file a press on it moves to.
    fn show(self, ui: &mut Ui) -> Option<f64> {
        let (rect, response) = ui.allocate_exact_size(
            vec2(self.width, show::MEDIA_BUTTON),
            Sense::click_and_drag(),
        );
        let line =
            Rect::from_center_size(rect.center(), vec2(rect.width(), show::MEDIA_TRACK_HEIGHT));
        let painter = ui.painter();
        let radius = CornerRadius::same((show::MEDIA_TRACK_HEIGHT / 2.0) as u8);
        painter.rect_filled(line, radius, show::MEDIA_TRACK);
        let (start, end) = self.span;
        let share = |t: f64| match end {
            Some(end) if end > start => ((t - start) / (end - start)).clamp(0.0, 1.0) as f32,
            _ => 0.0,
        };
        let played = Rect::from_min_max(
            line.min,
            pos2(line.left() + line.width() * share(self.at), line.bottom()),
        );
        painter.rect_filled(played, radius, show::MEDIA_PLAYED);
        for &b in self.bookmarks {
            let x = line.left() + line.width() * share(b);
            painter.circle_filled(
                Pos2::new(x, line.center().y),
                show::MEDIA_BOOKMARK_DIAMETER / 2.0,
                show::MEDIA_BOOKMARK,
            );
        }
        let value = f64::from(share(self.at));
        let name = self.name;
        response.widget_info(move || {
            let mut info = WidgetInfo::labeled(Role::Slider, true, name.clone());
            info.value = Some(value);
            info
        });
        let pressed = response.clicked() || response.dragged();
        let pos = response.interact_pointer_pos()?;
        let end = end?;
        if !pressed || line.width() <= 0.0 {
            return None;
        }
        let x = ((pos.x - line.left()) / line.width()).clamp(0.0, 1.0);
        Some(start + (end - start) * f64::from(x))
    }
}

/// The caption shown at a video's lower edge: white text of a twentieth of the video's height
/// on a dark band.
pub struct CaptionLine {
    video: Rect,
    text: String,
}

impl CaptionLine {
    #[must_use]
    pub fn new(video: Rect, text: String) -> Self {
        let text = shown(&text, SHOWN_PASSAGE).to_owned();
        CaptionLine { video, text }
    }

    /// Draws the caption over the show.
    pub fn show(self, ctx: &Context, id: Id) {
        let size = (self.video.height() * show::CAPTION_SHARE).max(show::CAPTION_MIN_TEXT);
        Area::new(id)
            .fade_in(false)
            .order(Order::Foreground)
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(pos2(
                self.video.center().x,
                self.video.bottom() - show::CAPTION_BOTTOM,
            ))
            .interactable(false)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(show::CAPTION_FILL)
                    .inner_margin(show::CAPTION_PADDING)
                    .show(ui, |ui| {
                        ui.set_max_width(self.video.width());
                        let font = FontId::new(size, FontFamily::Proportional);
                        let galley = ui.painter().layout(
                            self.text.clone(),
                            font,
                            dark::TOOLS_INK,
                            self.video.width() - 2.0 * show::CAPTION_PADDING,
                        );
                        let (rect, response) =
                            ui.allocate_exact_size(galley.size(), Sense::hover());
                        ui.painter().galley(rect.min, galley, dark::TOOLS_INK);
                        let text = self.text.clone();
                        response.widget_info(move || {
                            WidgetInfo::labeled(Role::Label, true, text.clone())
                        });
                    });
            });
    }
}

/// The mark on a sound or a video that waits for a person's press before it plays: a disc with the
/// play mark in the middle of the place `media` (screen points) of the medium, no larger than the
/// medium but for the least size a press finds.
pub struct MediaMark<'a> {
    look: &'a Look,
    id: Id,
    media: Rect,
    name: ScreenText,
    takes: bool,
}

impl<'a> MediaMark<'a> {
    #[must_use]
    pub fn new(look: &'a Look, id: Id, media: Rect, name: ScreenText) -> Self {
        MediaMark {
            look,
            id,
            media,
            name,
            takes: true,
        }
    }

    /// Whether a press on the mark is the mark's; it is the pen's while one draws on the slide.
    #[must_use]
    pub fn takes_presses(mut self, takes: bool) -> Self {
        self.takes = takes;
        self
    }

    /// Where the mark stands.
    #[must_use]
    pub fn place(media: Rect) -> Rect {
        let side = media
            .width()
            .min(media.height())
            .clamp(show::MEDIA_MARK_MIN, show::MEDIA_MARK);
        Rect::from_center_size(media.center(), Vec2::splat(side))
    }

    /// Draws the mark over the slide; whether it was pressed, by the pointer or by Space and
    /// Return while it has the keyboard.
    pub fn show(self, ctx: &Context) -> bool {
        let place = Self::place(self.media);
        Area::new(self.id)
            .fade_in(false)
            .order(Order::Middle)
            .pivot(Align2::LEFT_TOP)
            .fixed_pos(place.min)
            .interactable(self.takes)
            .show(ctx, |ui| {
                let sense = match self.takes {
                    true => Sense::click(),
                    false => Sense::hover(),
                };
                let (rect, response) = ui.allocate_exact_size(place.size(), sense);
                let radius = rect.width() / 2.0;
                let painter = ui.painter();
                painter.circle(
                    rect.center(),
                    radius - LINE_WIDTH / 2.0,
                    show::TOOLS_FILL,
                    Stroke::new(LINE_WIDTH, show::TOOLS_BORDER),
                );
                if response.hovered() && self.takes {
                    painter.circle_filled(rect.center(), radius - LINE_WIDTH, dark::TOOL_HOVER);
                }
                if response.has_focus() {
                    painter.circle_stroke(
                        rect.center(),
                        radius + LINE_WIDTH,
                        Stroke::new(LINE_WIDTH * 2.0, colors(ui).accent),
                    );
                }
                let icon = Rect::from_center_size(rect.center(), Vec2::splat(radius));
                if let Some(texture) = self.look.icon(ui.ctx(), Icon::Play, IconSize::S28) {
                    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                    painter.image(texture.id(), icon, uv, dark::TOOLS_INK);
                }
                let name = self.name.as_str().to_owned();
                let takes = self.takes;
                response.widget_info(move || WidgetInfo::labeled(Role::Button, takes, &name));
                response
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(self.name.as_str())
                    .clicked()
            })
            .inner
    }
}

/// The outline around a shape whose hyperlink highlights (`highlightClick`), while the shape is held
/// pressed or, for a link of the pointer, while the pointer is over it: its bounding box `rect`
/// (screen points) in dashes of two colours. Only the dashes inside the clip are drawn, so a shape
/// far larger than the screen costs no more.
pub struct ClickHighlight {
    rect: Rect,
}

impl ClickHighlight {
    #[must_use]
    pub fn new(rect: Rect) -> Self {
        ClickHighlight { rect }
    }
}

impl Widget for ClickHighlight {
    fn ui(self, ui: &mut Ui) -> Response {
        let painter = ui.painter();
        let clip = painter.clip_rect();
        let r = self.rect;
        let dash = show::CLICK_HIGHLIGHT_DASH;
        // Each edge from its left or top end: (start, along x, fixed coordinate, length).
        let edges = [
            (r.left(), true, r.top(), r.width()),
            (r.left(), true, r.bottom(), r.width()),
            (r.top(), false, r.left(), r.height()),
            (r.top(), false, r.right(), r.height()),
        ];
        for (start, horizontal, fixed, length) in edges {
            let (lo, hi, fixed_lo, fixed_hi) = match horizontal {
                true => (clip.left(), clip.right(), clip.top(), clip.bottom()),
                false => (clip.top(), clip.bottom(), clip.left(), clip.right()),
            };
            if length <= 0.0 || fixed < fixed_lo - dash || fixed > fixed_hi + dash {
                continue;
            }
            // The first dash the clip shows keeps its place in the edge's pattern.
            let first = ((lo - start) / dash).floor().max(0.0);
            let last = ((hi - start) / dash).ceil().min((length / dash).ceil());
            let mut k = first;
            while k < last {
                let from = start + k * dash;
                let to = (from + dash).min(start + length);
                let colour = show::CLICK_HIGHLIGHT_COLORS[(k as usize) % 2];
                let points = match horizontal {
                    true => [pos2(from, fixed), pos2(to, fixed)],
                    false => [pos2(fixed, from), pos2(fixed, to)],
                };
                painter.line_segment(points, Stroke::new(show::CLICK_HIGHLIGHT_WIDTH, colour));
                k += 1.0;
            }
        }
        ui.allocate_rect(Rect::NOTHING, Sense::hover())
    }
}
