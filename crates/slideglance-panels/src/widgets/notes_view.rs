//! The notes of the slide shown, as the canvas drew them (mockup `vwNotes`, `.notes.ro`).

use egui::{
    Frame, Label as EguiLabel, Margin, Rect, Response, RichText, Role, ScrollArea, Sense,
    TextureId, Ui, Vec2, Widget, WidgetInfo, pos2, vec2,
};
use slideglance_canvas::Highlight;
use slideglance_l10n::ScreenText;
use slideglance_look::palette::colors;
use slideglance_look::tokens::window::NOTES_INSET;
use slideglance_look::tokens::{AS_DRAWN, text};

/// The notes of the slide shown in the notes pane: the canvas's picture of them at the pane's
/// width with the find's marks over it, scrolled when taller than the pane, or the line
/// saying the slide has none.
#[derive(Debug)]
pub struct NotesView {
    name: ScreenText,
    picture: Option<(TextureId, Vec2, f32, Vec<Highlight>)>,
    empty: Option<ScreenText>,
}

impl NotesView {
    /// The notes drawn as `texture`, shown `size` points large at `k` points a px of the
    /// drawing, with `marks` in px of the drawing; the pane named `name`.
    #[must_use]
    pub fn picture(
        name: ScreenText,
        texture: TextureId,
        size: Vec2,
        k: f32,
        marks: Vec<Highlight>,
    ) -> Self {
        NotesView {
            name,
            picture: Some((texture, size, k, marks)),
            empty: None,
        }
    }

    /// The pane named `name` saying `line`: the slide has no notes.
    #[must_use]
    pub fn empty(name: ScreenText, line: ScreenText) -> Self {
        NotesView {
            name,
            picture: None,
            empty: Some(line),
        }
    }
}

impl Widget for NotesView {
    fn ui(self, ui: &mut Ui) -> Response {
        let name = self.name.as_str().to_owned();
        let response = match self.picture {
            Some((texture, points, k, marks)) => {
                // A pane lower than egui's least scrolled height keeps its own height.
                let height = ui.available_height();
                ScrollArea::vertical()
                    .id_salt("slideglance-viewer notes")
                    .auto_shrink(false)
                    .max_height(height)
                    .min_scrolled_height(height)
                    .show(ui, |ui| {
                        let (rect, response) = ui.allocate_exact_size(points, Sense::hover());
                        let painter = ui.painter();
                        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                        painter.image(texture, rect, uv, AS_DRAWN);
                        for m in marks {
                            m.paint(painter, |x, y| rect.min + vec2(x as f32, y as f32) * k, k);
                        }
                        response
                    })
                    .inner
            }
            None => {
                let line = self
                    .empty
                    .map(|l| l.as_str().to_owned())
                    .unwrap_or_default();
                let rich = RichText::new(line)
                    .size(text::NOTES)
                    .color(colors(ui).ink_3);
                Frame::new()
                    .inner_margin(Margin::same(NOTES_INSET as i8))
                    .show(ui, |ui| {
                        ui.set_min_size(ui.available_size());
                        ui.add(EguiLabel::new(rich).selectable(false))
                    })
                    .inner
            }
        };
        response.widget_info(move || WidgetInfo::labeled(Role::Document, true, name.clone()));
        response
    }
}
