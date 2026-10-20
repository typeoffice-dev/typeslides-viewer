//! The normal view: the bar (navigation, views, zoom, find, PDF export), the slide list and
//! the slide, and the find across the slides.

use std::fmt::Write as _;

use egui::{
    Align, CentralPanel, Color32, Key, Layout, Panel, RichText, ScrollArea, Sense, StrokeKind,
    TextEdit, Ui, pos2, vec2,
};
use slideglance_canvas::Canvas;
use slideglance_look::widgets::StatusSegment;

use slideglance_l10n::Args;
#[cfg(target_arch = "wasm32")]
use slideglance_l10n::ScreenText;

use crate::keys::{
    VIEWER_EXPORT_PDF, VIEWER_FIND, VIEWER_FIND_COUNT, VIEWER_FIND_HIT, VIEWER_FIND_NONE,
    VIEWER_NO_DECK, VIEWER_NO_SLIDES, VIEWER_NOT_BUILT, VIEWER_SLIDE_POSITION, VIEWER_VIEW_NORMAL,
    VIEWER_VIEW_PRESENTER, VIEWER_VIEW_READING, VIEWER_VIEW_SHOW, VIEWER_VIEW_SORTER,
};
use crate::show::slide_failed;
use crate::{Hit, THUMBNAIL_WIDTH, View, Viewer, ZOOMS, shown_in_show};

/// How the slide list and the sorter mark a slide the deck hides from the show.
pub(crate) const HIDDEN_VEIL: Color32 = Color32::from_rgba_premultiplied(0x80, 0x80, 0x80, 0x80);

impl Viewer {
    /// Finds `query` on every slide and shows the first hit at or after the slide shown.
    pub fn search(&mut self, query: &str) {
        self.query = query.to_string();
        self.hits.clear();
        self.hit = None;
        let (Some(session), Some(Ok(fonts))) = (&self.session, &self.fonts) else {
            return;
        };
        let Some(built) = session.built() else {
            return;
        };
        if query.is_empty() {
            self.mark_hits();
            return;
        }
        let options = fonts.options();
        for slide in 0..built.deck.slides.len() {
            let drawn = match self.canvas.cache_mut().drawn(&built.deck, slide, &options) {
                Ok(d) => d,
                Err(e) => {
                    self.message = Some(slide_failed(slide, &e));
                    continue;
                }
            };
            for found in drawn.text().search(query) {
                let e = &found.excerpt;
                let mut excerpt = String::new();
                let _ = write!(
                    excerpt,
                    "{}{}{}{}{}",
                    if e.cut_before { "..." } else { "" },
                    e.before,
                    e.matched,
                    e.after,
                    if e.cut_after { "..." } else { "" }
                );
                self.hits.push(Hit {
                    slide,
                    boxes: found.boxes,
                    excerpt,
                });
            }
        }
        self.hit = self
            .hits
            .iter()
            .position(|h| h.slide >= self.slide)
            .or(if self.hits.is_empty() { None } else { Some(0) });
        if let Some(i) = self.hit {
            self.slide = self.hits[i].slide;
        }
        self.mark_hits();
    }

    /// Shows the next hit, or the previous one.
    pub fn next_hit(&mut self, forward: bool) {
        let n = self.hits.len();
        if n == 0 {
            return;
        }
        let i = match (self.hit, forward) {
            (None, _) => 0,
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
        };
        self.hit = Some(i);
        self.slide = self.hits[i].slide;
        self.mark_hits();
    }

    /// Marks on the canvas the hits on the slide shown; a show marks none.
    pub(crate) fn mark_hits(&mut self) {
        self.canvas.highlights = match self.view.is_show() {
            true => Vec::new(),
            false => self
                .hits
                .iter()
                .filter(|h| h.slide == self.slide)
                .flat_map(|h| h.boxes.iter().copied())
                .collect(),
        };
    }

    /// The normal view.
    pub(crate) fn normal(&mut self, ui: &mut Ui) {
        self.normal_keys(ui);
        self.top_bar(ui);
        Panel::left("slideglance-viewer-slides")
            .resizable(false)
            .exact_size(THUMBNAIL_WIDTH + 24.0)
            .show(ui, |ui| self.slide_list(ui));
        CentralPanel::default().show(ui, |ui| self.slide_view(ui));
    }

    /// The bar and the status line the normal view and the sorter share.
    pub(crate) fn top_bar(&mut self, ui: &mut Ui) {
        Panel::top("slideglance-viewer-bar").show(ui, |ui| self.bar(ui));
        #[cfg(not(target_arch = "wasm32"))]
        self.show_export_bar(ui);
        #[cfg(not(target_arch = "wasm32"))]
        let progress = self.export_progress();
        #[cfg(target_arch = "wasm32")]
        let progress: Option<ScreenText> = None;
        let status = self.status();
        if status.is_some() || progress.is_some() {
            Panel::bottom("slideglance-viewer-status").show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some(text) = status {
                        ui.label(RichText::from(text).small());
                    }
                    if let Some(text) = progress {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add(StatusSegment::new(&self.look, text));
                        });
                    }
                });
            });
        }
    }

    fn normal_keys(&mut self, ui: &Ui) {
        if ui.ctx().memory(|m| m.focused().is_some()) {
            return;
        }
        let (next, previous, first, last) = ui.input(|i| {
            let any = |keys: &[Key]| keys.iter().any(|k| i.key_pressed(*k));
            (
                any(&[Key::ArrowRight, Key::ArrowDown, Key::PageDown, Key::Space]),
                any(&[Key::ArrowLeft, Key::ArrowUp, Key::PageUp]),
                i.key_pressed(Key::Home),
                i.key_pressed(Key::End),
            )
        });
        if next {
            self.go_to(self.slide + 1);
        } else if previous {
            self.go_to(self.slide.saturating_sub(1));
        } else if first {
            self.go_to(0);
        } else if last {
            self.go_to(usize::MAX);
        }
    }

    fn bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let count = self.slide_count();
            if ui.button("<").clicked() {
                self.go_to(self.slide.saturating_sub(1));
            }
            let shown = match count {
                0 => 0.0,
                _ => self.slide as f64 + 1.0,
            };
            ui.label(
                self.l10n.text_with(
                    VIEWER_SLIDE_POSITION,
                    &Args::new()
                        .number("number", shown)
                        .number("count", count as f64),
                ),
            );
            if ui.button(">").clicked() {
                self.go_to(self.slide + 1);
            }
            ui.separator();
            for (name, view) in [
                (VIEWER_VIEW_NORMAL, View::Normal),
                (VIEWER_VIEW_SORTER, View::Sorter),
            ] {
                if ui
                    .selectable_label(self.view == view, self.l10n.text(name))
                    .clicked()
                {
                    self.set_view(view);
                }
            }
            for (name, view) in [
                (VIEWER_VIEW_READING, View::Reading),
                (VIEWER_VIEW_SHOW, View::Show),
                (VIEWER_VIEW_PRESENTER, View::Presenter),
            ] {
                let button = egui::Button::new(self.l10n.text(name));
                if ui.add_enabled(count > 0, button).clicked() {
                    self.set_view(view);
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            let exportable = self.pdf_export_available();
            #[cfg(target_arch = "wasm32")]
            let exportable = count > 0;
            if ui
                .add_enabled(
                    exportable,
                    egui::Button::new(self.l10n.text(VIEWER_EXPORT_PDF)),
                )
                .clicked()
            {
                #[cfg(not(target_arch = "wasm32"))]
                self.begin_pdf_export();
                #[cfg(target_arch = "wasm32")]
                self.request_pdf();
            }
            if self.view == View::Normal {
                ui.separator();
                for zoom in ZOOMS {
                    let selected = self.canvas.zoom == zoom;
                    if ui
                        .selectable_label(selected, self.zoom_label(zoom))
                        .clicked()
                    {
                        self.canvas.zoom = zoom;
                    }
                }
            }
            ui.separator();
            self.find_field(ui);
        });
    }

    fn find_field(&mut self, ui: &mut Ui) {
        let mut query = self.query.clone();
        let field = ui.add(
            TextEdit::singleline(&mut query)
                .hint_text(self.l10n.text(VIEWER_FIND))
                .desired_width(180.0),
        );
        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        if entered {
            match query == self.query && !self.hits.is_empty() {
                true => self.next_hit(!ui.input(|i| i.modifiers.shift)),
                false => self.search(&query),
            }
            field.request_focus();
        } else {
            self.query = query;
        }
        match (self.hits.len(), self.hit) {
            (0, _) if !self.query.is_empty() && entered => {
                ui.label(self.l10n.text(VIEWER_FIND_NONE));
            }
            (0, _) => {}
            (n, Some(i)) => {
                ui.label(
                    self.l10n.text_with(
                        VIEWER_FIND_HIT,
                        &Args::new()
                            .number("index", i as f64 + 1.0)
                            .number("count", n as f64),
                    ),
                );
                ui.label(RichText::new(&self.hits[i].excerpt).weak());
            }
            (n, None) => {
                ui.label(
                    self.l10n
                        .text_with(VIEWER_FIND_COUNT, &Args::new().number("count", n as f64)),
                );
            }
        }
    }

    fn slide_list(&mut self, ui: &mut Ui) {
        let (Some(session), Some(Ok(fonts))) = (&self.session, &self.fonts) else {
            return;
        };
        let Some(built) = session.built() else {
            return;
        };
        let deck = &built.deck;
        let options = fonts.options();
        let Ok((width, slide_height)) = self.canvas.cache_mut().size(deck, 0, &options) else {
            return;
        };
        let height = match width > 0.0 {
            true => THUMBNAIL_WIDTH * (slide_height / width) as f32,
            false => THUMBNAIL_WIDTH * 0.75,
        };
        let mut picked = None;
        ScrollArea::vertical().show_rows(ui, height + 20.0, deck.slides.len(), |ui, rows| {
            for index in rows {
                ui.label(self.l10n.number(index as f64 + 1.0, Some(0)));
                let (rect, response) =
                    ui.allocate_exact_size(vec2(THUMBNAIL_WIDTH, height), Sense::click());
                let scale =
                    f64::from(THUMBNAIL_WIDTH * ui.ctx().pixels_per_point()) / width.max(1.0);
                if let Ok((texture, _)) =
                    self.canvas
                        .cache_mut()
                        .picture(ui.ctx(), deck, index, &options, scale)
                {
                    let uv = egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                    ui.painter().image(texture, rect, uv, Color32::WHITE);
                }
                if !shown_in_show(deck, index) {
                    ui.painter().rect_filled(rect, 0.0, HIDDEN_VEIL);
                }
                let stroke = match index == self.slide {
                    true => ui.visuals().selection.stroke,
                    false => ui.visuals().widgets.noninteractive.bg_stroke,
                };
                ui.painter()
                    .rect_stroke(rect, 0.0, stroke, StrokeKind::Outside);
                if response.clicked() {
                    picked = Some(index);
                }
            }
        });
        if let Some(index) = picked {
            self.go_to(index);
        }
    }

    fn slide_view(&mut self, ui: &mut Ui) {
        let (Some(session), Some(Ok(fonts))) = (&self.session, &self.fonts) else {
            ui.centered_and_justified(|ui| {
                ui.label(self.l10n.text(match &self.session {
                    None => VIEWER_NO_DECK,
                    Some(_) => VIEWER_NOT_BUILT,
                }));
            });
            return;
        };
        let Some(built) = session.built() else {
            return;
        };
        if built.deck.slides.is_empty() {
            ui.centered_and_justified(|ui| ui.label(self.l10n.text(VIEWER_NO_SLIDES)));
            return;
        }
        let options = fonts.options();
        let out = Canvas::new(&built.deck, self.slide, &options).show(ui, &mut self.canvas);
        if let Some(e) = out.error {
            self.message = Some(slide_failed(self.slide, &e));
        }
    }
}
