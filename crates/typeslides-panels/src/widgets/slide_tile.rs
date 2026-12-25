//! A slide's preview in the slide list and the sorter, with its marks (mockup `vwThumbs`), and
//! the hatched place of a slide whose picture is still being drawn.

use crate::tokens::slides;
use egui::text::{LayoutJob, TextWrapping};
use egui::{
    Align2, Color32, CornerRadius, FontFamily, FontId, Painter, Pos2, Rect, Response, Role, Sense,
    Stroke, StrokeKind, TextureId, Ui, Vec2, Widget, WidgetInfo, pos2, vec2,
};
use typecore_canvas::{UnshownMark, unshown};
use typecore_l10n::ScreenText;
use typecore_look::palette::colors;
use typecore_look::tokens::find::{BADGE_HEIGHT, BADGE_INSET, BADGE_PADDING, BADGE_TEXT};
use typecore_look::tokens::{AS_DRAWN, LINE_WIDTH};
use typecore_look::widgets::{hatch, stands_for_pane};
use typecore_look::{Icon, IconSize, Look};

/// Where a tile puts a slide's number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NumberPlace {
    /// In a column left of the preview, as the slide list does.
    Beside,
    /// In a column `column` wide left of the preview, the number's right edge `gap` from the
    /// preview: a list whose rows are not slides.
    BesideIn { column: f32, gap: f32 },
    /// Nowhere: the preview alone, for a row that has no number.
    Unnumbered,
    /// Under the preview, as the sorter does.
    Below,
    /// Under the preview in its middle, as the slide strip does (mockup `.vk-strip .th .n`).
    BelowCentred,
}

/// The height of a line of words under a preview, with the space above it.
const LINE_BELOW: f32 = slides::NUMBER_GAP + slides::NUMBER_TEXT * 1.5;

/// The width of the number column left of a slide list preview.
pub const NUMBER_COLUMN: f32 = 36.0;

/// The space between a slide list number and its preview.
const LIST_NUMBER_GAP: f32 = 16.0;

/// The side of the hidden mark's plate at the preview's lower right, its inset and the icon in
/// it (mockup `.vw-hidic`: 18 × 18 at 4, icon 13).
const HIDDEN_PLATE: f32 = 18.0;
const HIDDEN_RADIUS: u8 = 4;

/// A colour the app marks a slide with, a dot at its preview's lower right, and what it stands
/// for in the words screen readers say after the slide's number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileDot {
    pub color: Color32,
    pub means: ScreenText,
}

/// A slide's preview: the canvas's picture `size` points large with a 1 point border, the
/// accent border outside it when chosen, drawn at 45 % when the deck hides the slide (its
/// number struck through, an eye mark at its lower right), and its number beside or below it,
/// with a star for a slide with a transition or effects: under the number in a slide list, at the
/// other end of the number's line in the sorter, where the time the slide moves on after follows
/// it. A list slides are chosen from writes the slide's title under the preview, cut to its width.
/// Its marks: the number of find hits on the slide and 「방금 바뀜」 as badges at its top right,
/// the colour dots the app gives at its lower right, and the mark of a slide that could not be
/// drawn in place of its picture. The preview of a slide the app has drawn faint is at 35 %.
#[derive(Debug)]
pub struct SlideTile<'a> {
    look: Option<&'a Look>,
    picture: Option<TextureId>,
    size: Vec2,
    number: ScreenText,
    name: Option<ScreenText>,
    title: Option<String>,
    place: NumberPlace,
    chosen: bool,
    hidden: bool,
    motion: Option<&'a Look>,
    advances: Option<String>,
    faint: bool,
    pending: bool,
    failed: bool,
    no_font: bool,
    hits: Option<ScreenText>,
    changed: Option<ScreenText>,
    dots: Vec<TileDot>,
    states: Vec<ScreenText>,
    draggable: bool,
    unshown: Vec<Rect>,
    unshown_mark: Option<UnshownMark<'a>>,
}

impl<'a> SlideTile<'a> {
    /// The tile of the slide numbered `number`, its picture `size` points large; `picture` is
    /// the canvas's texture, `None` while it cannot be drawn.
    #[must_use]
    pub fn new(picture: Option<TextureId>, size: Vec2, number: ScreenText) -> Self {
        SlideTile {
            look: None,
            picture,
            size,
            number,
            name: None,
            title: None,
            place: NumberPlace::Beside,
            chosen: false,
            hidden: false,
            motion: None,
            advances: None,
            faint: false,
            pending: false,
            failed: false,
            no_font: false,
            hits: None,
            changed: None,
            dots: Vec::new(),
            states: Vec::new(),
            draggable: false,
            unshown: Vec::new(),
            unshown_mark: None,
        }
    }

    /// What the screen reader calls the tile in place of its number: the name of a row that is
    /// not a slide.
    #[must_use]
    pub fn named(mut self, name: ScreenText) -> Self {
        self.name = Some(name);
        self
    }

    /// The slide's title, written under a preview whose number stands beside it, and read after
    /// the number.
    #[must_use]
    pub fn title(mut self, title: Option<String>) -> Self {
        self.title = title;
        self
    }

    /// Lets the tile be dragged as well as pressed: an app that reorders slides by dragging
    /// them (viewer.md 「공용 패널」 `Reorder`).
    #[must_use]
    pub fn draggable(mut self, yes: bool) -> Self {
        self.draggable = yes;
        self
    }

    /// The boxes of the pictures on the slide that cannot be shown, as shares of the preview
    /// (`PageCache::unshown_by`), marked with `mark` as the canvas marks them.
    #[must_use]
    pub fn unshown(mut self, frames: Vec<Rect>, mark: UnshownMark<'a>) -> Self {
        self.unshown = frames;
        self.unshown_mark = Some(mark);
        self
    }

    /// The look whose icons draw the hidden and failed marks; without it they are left out.
    #[must_use]
    pub fn look(mut self, look: &'a Look) -> Self {
        self.look = Some(look);
        self
    }

    /// Whether the slide's picture is still being drawn: the preview is hatched until it is.
    #[must_use]
    pub fn pending(mut self, pending: bool) -> Self {
        self.pending = pending;
        self
    }

    /// Puts the number at `place`.
    #[must_use]
    pub fn number_place(mut self, place: NumberPlace) -> Self {
        self.place = place;
        self
    }

    /// Whether the slide is the one chosen.
    #[must_use]
    pub fn chosen(mut self, chosen: bool) -> Self {
        self.chosen = chosen;
        self
    }

    /// Whether the deck hides the slide from the show.
    #[must_use]
    pub fn hidden(mut self, hidden: bool) -> Self {
        self.hidden = hidden;
        self
    }

    /// Marks a slide with a transition or effects with a star painted from `look`, or takes the
    /// mark off with `None`: under its number beside the preview, or at the right end of the
    /// number's line below it.
    #[must_use]
    pub fn motion(mut self, look: Option<&'a Look>) -> Self {
        self.motion = look;
        self
    }

    /// The time the slide moves on by itself after, at the right end of the number's line below
    /// the preview.
    #[must_use]
    pub fn advances(mut self, after: Option<String>) -> Self {
        self.advances = after;
        self
    }

    /// Draws the slide's preview and its number faint, for the others to stand out.
    #[must_use]
    pub fn faint(mut self, faint: bool) -> Self {
        self.faint = faint;
        self
    }

    /// Marks the preview of a slide that could not be drawn with the `image_off` icon, painted
    /// from `look`, or takes the mark off with `None`.
    #[must_use]
    pub fn failed(mut self, look: Option<&'a Look>) -> Self {
        self.failed = look.is_some();
        if look.is_some() {
            self.look = look;
        }
        self
    }

    /// Marks the preview of a slide not drawn because a font group it needs was not fetched
    /// with the `text_font` icon, painted from `look` (viewer.md 「글꼴」 글꼴 받기 확인).
    #[must_use]
    pub fn no_font(mut self, look: Option<&'a Look>) -> Self {
        self.no_font = look.is_some();
        if look.is_some() {
            self.look = look;
        }
        self
    }

    /// The number of find hits on the slide, written as the badge shows it.
    #[must_use]
    pub fn hits(mut self, count: Option<ScreenText>) -> Self {
        self.hits = count;
        self
    }

    /// 「방금 바뀜」 when the slide just changed from outside.
    #[must_use]
    pub fn changed(mut self, text: Option<ScreenText>) -> Self {
        self.changed = text;
        self
    }

    /// The colours the app marks the slide with, from left to right.
    #[must_use]
    pub fn dots(mut self, dots: Vec<TileDot>) -> Self {
        self.dots = dots;
        self
    }

    /// What the screen reader says of the tile after its number: its marks in words.
    #[must_use]
    pub fn states(mut self, states: Vec<ScreenText>) -> Self {
        self.states = states;
        self
    }

    /// The space the tile takes: the preview and its number.
    #[must_use]
    pub fn outer_size(size: Vec2, place: NumberPlace) -> Vec2 {
        match place {
            NumberPlace::Beside => vec2(NUMBER_COLUMN + size.x, size.y),
            NumberPlace::BesideIn { column, .. } => vec2(column + size.x, size.y),
            NumberPlace::Unnumbered => size,
            NumberPlace::Below | NumberPlace::BelowCentred => vec2(size.x, size.y + LINE_BELOW),
        }
    }

    /// The space a tile with its title takes: what its number takes at `place`, and the title's
    /// line.
    #[must_use]
    pub fn titled_size(size: Vec2, place: NumberPlace) -> Vec2 {
        SlideTile::outer_size(size, place) + vec2(0.0, LINE_BELOW)
    }

    /// Where the preview `size` large stands in a tile at `rect` that puts its number at
    /// `place`: what a caller marks the preview over.
    #[must_use]
    pub fn picture_in(rect: Rect, size: Vec2, place: NumberPlace) -> Rect {
        let left = match place {
            NumberPlace::Beside => NUMBER_COLUMN,
            NumberPlace::BesideIn { column, .. } => column,
            NumberPlace::Unnumbered | NumberPlace::Below | NumberPlace::BelowCentred => 0.0,
        };
        Rect::from_min_size(rect.min + vec2(left, 0.0), size)
    }

    /// The marks drawn over the picture.
    fn marks(&self, ui: &Ui, picture: Rect) {
        let painter = ui.painter();
        let p = colors(ui);
        if self.failed || self.no_font {
            painter.rect_filled(picture, CornerRadius::ZERO, AS_DRAWN);
            if let Some(look) = self.look {
                let side = f32::from(IconSize::S28.points());
                let at = picture.center() - vec2(side, side) / 2.0;
                let icon = match self.no_font {
                    true => Icon::TextFont,
                    false => Icon::ImageOff,
                };
                look.paint_icon(ui, icon, IconSize::S28, at, p.ink_3, true);
            }
        }
        let mut dots_end = picture.right() - slides::DOT_INSET;
        if self.hidden
            && let Some(look) = self.look
        {
            let plate = Rect::from_min_size(
                picture.right_bottom()
                    - vec2(BADGE_INSET + HIDDEN_PLATE, BADGE_INSET + HIDDEN_PLATE),
                vec2(HIDDEN_PLATE, HIDDEN_PLATE),
            );
            painter.rect_filled(
                plate,
                CornerRadius::same(HIDDEN_RADIUS),
                p.hidden_plate.gamma_multiply(slides::HIDDEN_PLATE_OPACITY),
            );
            let side = f32::from(IconSize::S12.points());
            let at = plate.center() - vec2(side, side) / 2.0;
            look.paint_icon(ui, Icon::EyeOff, IconSize::S12, at, p.ink_2, true);
            dots_end = plate.left() - slides::DOT_GAP;
        }
        let radius = slides::DOT_SIDE / 2.0;
        for dot in self.dots.iter().rev() {
            let center = pos2(
                dots_end - radius,
                picture.bottom() - slides::DOT_INSET - radius,
            );
            painter.circle_filled(center, radius + LINE_WIDTH, slides::DOT_EDGE);
            painter.circle_filled(center, radius, AS_DRAWN);
            painter.circle_filled(center, radius - slides::DOT_RING, dot.color);
            dots_end -= slides::DOT_SIDE + slides::DOT_GAP;
        }
        if self.place == NumberPlace::Beside {
            self.star(ui, picture.left_top() + slides::MOTION_MARK);
        }
        let mut right = picture.right() - BADGE_INSET;
        for (text, fill) in [(&self.hits, p.select), (&self.changed, p.accent)] {
            if let Some(text) = text {
                right = badge(painter, text, fill, p.on_accent, right, picture.top()) - BADGE_INSET;
            }
        }
    }

    /// The colour of the number and of what tells of the slide's motion.
    fn ink(&self, ui: &Ui) -> Color32 {
        let p = colors(ui);
        match self.faint {
            true => p.ink_3,
            false => p.page_label,
        }
    }

    /// The star of a slide with motion, its middle at `middle`.
    fn star(&self, ui: &Ui, middle: Pos2) {
        if let Some(look) = self.motion {
            let side = f32::from(IconSize::S16.points());
            let at = middle - vec2(side, side) / 2.0;
            look.paint_icon(
                ui,
                Icon::StarEmphasis,
                IconSize::S16,
                at,
                self.ink(ui),
                true,
            );
        }
    }

    /// What stands at the right end of the number's line, `middle` high: the star, then the time
    /// the slide moves on after.
    fn paint_motion(&self, ui: &Ui, right: f32, middle: f32) {
        let mut right = right;
        if let Some(after) = &self.advances {
            let font = FontId::new(slides::NUMBER_TEXT, FontFamily::Proportional);
            let ink = self.ink(ui);
            let galley = ui.painter().layout_no_wrap(after.clone(), font, ink);
            let at = pos2(right - galley.size().x, middle - galley.size().y / 2.0);
            right = at.x - slides::MOTION_GAP;
            ui.painter().galley(at, galley, ink);
        }
        let half = f32::from(IconSize::S16.points()) / 2.0;
        self.star(ui, pos2(right - half, middle));
    }

    /// The title under the preview, on one line cut to the preview's width; whether it was cut.
    fn paint_title(&self, ui: &Ui, picture: Rect) -> bool {
        let Some(title) = &self.title else {
            return false;
        };
        let font = FontId::new(slides::NUMBER_TEXT, FontFamily::Proportional);
        let ink = colors(ui).page_label;
        let mut job = LayoutJob::simple_singleline(title.clone(), font, ink);
        job.wrap = TextWrapping::truncate_at_width(picture.width());
        let galley = ui.painter().layout_job(job);
        let cut = galley.elided;
        let at = picture.left_bottom() + vec2(0.0, slides::NUMBER_GAP / 2.0);
        ui.painter().galley(at, galley, ink);
        cut
    }

    /// The number where the tile's place puts it, struck through for a hidden slide; nothing
    /// for a tile that has none.
    fn paint_number(&self, ui: &Ui, rect: Rect, picture: Rect) {
        let painter = ui.painter();
        let font = FontId::new(slides::NUMBER_TEXT, FontFamily::Proportional);
        let ink = self.ink(ui);
        let galley = painter.layout_no_wrap(self.number.as_str().to_owned(), font, ink);
        let at = match self.place {
            // Right-aligned in the column, 16 from the preview (PowerPoint 16.114, measured).
            NumberPlace::Beside => pos2(
                rect.left() + NUMBER_COLUMN - LIST_NUMBER_GAP - galley.size().x,
                rect.top(),
            ),
            NumberPlace::BesideIn { column, gap } => {
                pos2(rect.left() + column - gap - galley.size().x, rect.top())
            }
            NumberPlace::Below => pos2(picture.left(), picture.bottom() + slides::NUMBER_GAP / 2.0),
            NumberPlace::BelowCentred => pos2(
                picture.center().x - galley.size().x / 2.0,
                picture.bottom() + slides::NUMBER_GAP / 2.0,
            ),
            NumberPlace::Unnumbered => return,
        };
        let number_rect = Rect::from_min_size(at, galley.size());
        painter.galley(at, galley, ink);
        if self.place == NumberPlace::Below {
            self.paint_motion(ui, picture.right(), number_rect.center().y);
        }
        if self.hidden {
            painter.hline(
                number_rect.x_range(),
                number_rect.center().y,
                Stroke::new(LINE_WIDTH, ink),
            );
        }
    }
}

/// A badge with `text` on `fill`, its right edge at `right` and its top `BADGE_INSET` below
/// `top`; where its left edge stands.
fn badge(
    painter: &Painter,
    text: &ScreenText,
    fill: Color32,
    ink: Color32,
    right: f32,
    top: f32,
) -> f32 {
    let font = FontId::new(BADGE_TEXT, FontFamily::Proportional);
    let galley = painter.layout_no_wrap(text.as_str().to_owned(), font, ink);
    let width = (galley.size().x + 2.0 * BADGE_PADDING).max(BADGE_HEIGHT);
    let rect = Rect::from_min_size(
        pos2(right - width, top + BADGE_INSET),
        vec2(width, BADGE_HEIGHT),
    );
    painter.rect_filled(rect, CornerRadius::same((BADGE_HEIGHT / 2.0) as u8), fill);
    let at = Align2::CENTER_CENTER
        .align_size_within_rect(galley.size(), rect)
        .min;
    painter.galley(at, galley, ink);
    rect.left()
}

impl Widget for SlideTile<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let outer = match self.title {
            Some(_) => SlideTile::titled_size(self.size, self.place),
            None => SlideTile::outer_size(self.size, self.place),
        };
        let sense = match self.draggable {
            true => Sense::click_and_drag(),
            false => Sense::click(),
        };
        let (rect, response) = ui.allocate_exact_size(outer, sense);
        let mut title_cut = false;
        if ui.is_rect_visible(rect) {
            let picture = SlideTile::picture_in(rect, self.size, self.place);
            let painter = ui.painter();
            if self.pending {
                hatch(painter, picture);
            }
            if let Some(texture) = self.picture {
                let tint = match (self.faint, self.hidden) {
                    (true, _) => AS_DRAWN.gamma_multiply(slides::FAINT_OPACITY),
                    (false, true) => AS_DRAWN.gamma_multiply(slides::HIDDEN_OPACITY),
                    (false, false) => AS_DRAWN,
                };
                let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                painter.image(texture, picture, uv, tint);
                unshown::paint(painter, picture, &self.unshown, self.unshown_mark.as_ref());
            }
            self.marks(ui, picture);
            let painter = ui.painter();
            painter.rect_stroke(
                picture,
                CornerRadius::ZERO,
                Stroke::new(LINE_WIDTH, colors(ui).page_border),
                StrokeKind::Inside,
            );
            if self.chosen {
                painter.rect_stroke(
                    picture,
                    CornerRadius::ZERO,
                    Stroke::new(slides::CHOSEN_WIDTH, colors(ui).accent),
                    StrokeKind::Outside,
                );
            }
            self.paint_number(ui, rect, picture);
            title_cut = self.paint_title(ui, picture);
        }
        let mut name = self
            .name
            .as_ref()
            .unwrap_or(&self.number)
            .as_str()
            .to_owned();
        let title = self.title.as_deref().into_iter();
        let states = self.states.iter().map(ScreenText::as_str);
        let dots = self.dots.iter().map(|dot| dot.means.as_str());
        for part in title.chain(states).chain(dots) {
            name.push_str(", ");
            name.push_str(part);
        }
        let chosen = self.chosen;
        if chosen {
            stands_for_pane(ui.ctx(), response.id);
        }
        response
            .widget_info(move || WidgetInfo::selected(Role::ListItem, true, chosen, name.clone()));
        match self.title {
            Some(title) if title_cut => response.on_hover_text(title),
            _ => response,
        }
    }
}

/// The line that marks where slides dragged over the sorter drop (viewer.md 「치수」 여러
/// 슬라이드 · 끌어 놓을 자리): `rect` on the screen, filled in the accent colour, clipped to the
/// grid's visible part `clip`.
#[derive(Clone, Copy, Debug)]
pub struct DropMark {
    pub rect: Rect,
    pub clip: Rect,
}

impl DropMark {
    /// Draws the mark over what `ui` drew.
    pub fn paint(self, ui: &Ui) {
        ui.painter()
            .with_clip_rect(self.clip)
            .rect_filled(self.rect, 0.0, colors(ui).accent);
    }
}

/// The place of a slide whose picture is still being drawn, `rect` large: hatched as a
/// pending preview is (viewer.md 「상태와 문구」 빌드하는 중).
#[derive(Debug)]
pub struct PendingSlide;

impl Widget for PendingSlide {
    fn ui(self, ui: &mut Ui) -> Response {
        let rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(rect, Sense::hover());
        hatch(ui.painter(), rect);
        response
    }
}

/// The tallest and the widest a slide is against its width: `p:sldSz` holds each side between
/// 914400 and 51206400 EMU (ECMA-376 `ST_SlideSizeCoordinate`).
const SLIDE_ASPECT: (f64, f64) = (914_400.0 / 51_206_400.0, 51_206_400.0 / 914_400.0);

/// How tall a preview `preview_width` points wide stands for a slide `width` × `height`: the
/// slide's aspect within [`SLIDE_ASPECT`], or 3:4 when the size gives none.
#[must_use]
pub fn thumbnail_height(preview_width: f32, width: f64, height: f64) -> f32 {
    let aspect = height / width;
    let aspect = match aspect.is_finite() && aspect > 0.0 {
        true => aspect.clamp(SLIDE_ASPECT.0, SLIDE_ASPECT.1),
        false => 0.75,
    };
    preview_width * aspect as f32
}

#[cfg(test)]
#[path = "pending_tests.rs"]
mod pending_tests;

#[cfg(test)]
#[path = "slide_tile_tests.rs"]
mod slide_tile_tests;
