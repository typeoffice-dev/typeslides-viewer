//! The normal view: the bar (navigation, views, zoom, find, PDF export), the slide list and
//! the slide, and the find across the slides.

use std::fmt::Write as _;

use egui::{Key, Ui, vec2};
use slideglance_canvas::{Canvas, Zoom};
use slideglance_l10n::Args;
use slideglance_look::Icon;
use slideglance_look::widgets::{
    Edge, FindField, Label, ListSection, Notice, SectionedList, StatusSegment, StatusState,
    Surface, Tone, Toolbar, ToolbarCommand, ToolbarItem, WindowLayout,
};

use crate::components::{NUMBER_COLUMN, SlideTile};
use crate::keys::{
    VIEWER_EXPORT_PDF, VIEWER_FIND, VIEWER_FIND_COUNT, VIEWER_FIND_HIT, VIEWER_FIND_NONE,
    VIEWER_NEXT_SLIDE, VIEWER_PREVIOUS_SLIDE, VIEWER_SLIDE_POSITION, VIEWER_SLIDES_EMPTY_TITLE,
    VIEWER_SLIDES_EMPTY_TITLE__HINT, VIEWER_SLIDES_NO_DECK_TITLE, VIEWER_SLIDES_NOT_BUILT_TITLE,
    VIEWER_VIEW_NORMAL, VIEWER_VIEW_PRESENTER, VIEWER_VIEW_READING, VIEWER_VIEW_SHOW,
    VIEWER_VIEW_SORTER,
};
use crate::show::slide_failed;
use crate::{Hit, THUMBNAIL_WIDTH, View, Viewer, ZOOMS, shown_in_show};

/// What a toolbar button of the normal view and the sorter does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BarAction {
    Previous,
    Next,
    View(View),
    Pdf,
}

/// The space between two previews of the slide list.
const LIST_GAP: f32 = 20.0;

/// The space the slide list keeps right of its previews.
const LIST_MARGIN: f32 = 24.0;

impl Viewer {
    /// Finds `query` on every slide and shows the first hit at or after the slide shown.
    pub fn search(&mut self, query: &str) {
        self.query = query.to_string();
        self.hits.clear();
        self.hit = None;
        self.found_none = false;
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
        self.found_none = self.hits.is_empty();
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
        let mut layout = WindowLayout::new(ui, "normal");
        self.top_bar(&mut layout);
        // With nothing open the window body is the start page (「뷰어 · 프레젠테이션 없음」).
        #[cfg(not(target_arch = "wasm32"))]
        if self.session.is_none() {
            layout.body(Surface::Panel, |ui| self.start_page(ui));
            return;
        }
        layout.pane(
            Edge::Left,
            THUMBNAIL_WIDTH + NUMBER_COLUMN + LIST_MARGIN,
            Surface::Panel,
            |ui| self.slide_list(ui),
        );
        layout.body(Surface::Workspace, |ui| {
            self.slide_view(ui);
            self.show_bar(ui);
        });
    }

    /// The toolbar and the status bar the normal view and the sorter share.
    pub(crate) fn top_bar(&mut self, layout: &mut WindowLayout<'_>) {
        self.toolbar(layout);
        let ((), zoom) = layout.status_bar(|ui| self.status_left(ui), |ui| self.status_right(ui));
        if let Some(zoom) = zoom {
            self.canvas.zoom = zoom;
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

    fn toolbar(&mut self, layout: &mut WindowLayout<'_>) {
        let count = self.slide_count();
        let l10n = &self.l10n;
        let gated = |icon, key, action| {
            ToolbarItem::Button(
                ToolbarCommand::new(icon, l10n.text(key), action).enabled(count > 0),
            )
        };
        let view = |icon, key, view: View| {
            ToolbarItem::Button(
                ToolbarCommand::new(icon, l10n.text(key), BarAction::View(view))
                    .on(self.view == view && self.session.is_some())
                    .enabled(count > 0),
            )
        };
        #[cfg(not(target_arch = "wasm32"))]
        let exportable = self.pdf_export_available();
        #[cfg(target_arch = "wasm32")]
        let exportable = count > 0;
        let mut after = Vec::new();
        match (self.hits.len(), self.hit) {
            (0, _) if self.found_none => {
                after.push(Label::new(l10n.text(VIEWER_FIND_NONE)).tone(Tone::Error));
            }
            (0, _) => {}
            (n, Some(i)) => {
                let hit = l10n.text_with(
                    VIEWER_FIND_HIT,
                    &Args::new()
                        .number("index", i as f64 + 1.0)
                        .number("count", n as f64),
                );
                after.push(Label::new(hit).tone(Tone::Secondary));
            }
            (n, None) => {
                let found =
                    l10n.text_with(VIEWER_FIND_COUNT, &Args::new().number("count", n as f64));
                after.push(Label::new(found).tone(Tone::Secondary));
            }
        }
        let mut query = self.query.clone();
        let mut find = FindField::new(&mut query, l10n.text(VIEWER_FIND)).enabled(count > 0);
        for label in after {
            find = find.after(label);
        }
        let items = vec![
            gated(
                Icon::ChevronLeft,
                VIEWER_PREVIOUS_SLIDE,
                BarAction::Previous,
            ),
            gated(Icon::ChevronRight, VIEWER_NEXT_SLIDE, BarAction::Next),
            ToolbarItem::Separator,
            view(Icon::SlideText, VIEWER_VIEW_NORMAL, View::Normal),
            view(Icon::SlideGrid, VIEWER_VIEW_SORTER, View::Sorter),
            view(Icon::BookOpen, VIEWER_VIEW_READING, View::Reading),
            view(Icon::SlidePlay, VIEWER_VIEW_SHOW, View::Show),
            view(Icon::Presenter, VIEWER_VIEW_PRESENTER, View::Presenter),
            ToolbarItem::Separator,
            ToolbarItem::Button(
                ToolbarCommand::new(
                    Icon::ArrowExport,
                    l10n.text(VIEWER_EXPORT_PDF),
                    BarAction::Pdf,
                )
                .enabled(exportable),
            ),
            ToolbarItem::Separator,
            ToolbarItem::Find(find),
        ];
        let answer = layout.toolbar(Toolbar::new(&self.look, &self.l10n, items));
        match answer.pressed {
            Some(BarAction::Previous) => self.go_to(self.slide.saturating_sub(1)),
            Some(BarAction::Next) => self.go_to(self.slide + 1),
            Some(BarAction::View(view)) => self.set_view(view),
            #[cfg(not(target_arch = "wasm32"))]
            Some(BarAction::Pdf) => self.begin_pdf_export(),
            #[cfg(target_arch = "wasm32")]
            Some(BarAction::Pdf) => self.request_pdf(),
            None => {}
        }
        if let Some(field) = answer.find {
            let entered = field.lost_focus() && field.ctx.input(|i| i.key_pressed(Key::Enter));
            if entered {
                match query == self.query && !self.hits.is_empty() {
                    true => self.next_hit(!field.ctx.input(|i| i.modifiers.shift)),
                    false => self.search(&query),
                }
                field.request_focus();
            } else if query != self.query {
                self.query = query;
                self.found_none = false;
            }
        }
    }

    /// The status bar's left group: the slide's position, what the status line says and how
    /// far a PDF export has come.
    fn status_left(&self, ui: &mut Ui) {
        // The start page's status bar holds no slide position and no zoom.
        if self.session.is_none() {
            if let Some(text) = self.status() {
                ui.add(StatusSegment::new(&self.look, text));
            }
            return;
        }
        let count = self.slide_count();
        let shown = match count {
            0 => 0.0,
            _ => self.slide as f64 + 1.0,
        };
        let position = self.l10n.text_with(
            VIEWER_SLIDE_POSITION,
            &Args::new()
                .number("number", shown)
                .number("count", count as f64),
        );
        ui.add(StatusSegment::new(&self.look, position));
        if let Some(text) = self.status() {
            ui.add(StatusSegment::new(&self.look, text));
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(text) = self.export_progress() {
            ui.add(StatusSegment::new(&self.look, text));
        }
    }

    /// The status bar's right group: in the normal view, the zooms offered; the one pressed.
    fn status_right(&self, ui: &mut Ui) -> Option<Zoom> {
        if self.view != View::Normal || self.session.is_none() {
            return None;
        }
        let mut pressed = None;
        for zoom in ZOOMS {
            let state = match self.canvas.zoom == zoom {
                true => StatusState::On,
                false => StatusState::Plain,
            };
            let segment = StatusSegment::new(&self.look, self.zoom_label(zoom))
                .clickable(true)
                .state(state);
            if ui.add(segment).clicked() {
                pressed = Some(zoom);
            }
        }
        pressed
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
        let size = vec2(THUMBNAIL_WIDTH, height);
        let sections = [ListSection::rows(deck.slides.len())];
        let scale = f64::from(THUMBNAIL_WIDTH * ui.ctx().pixels_per_point()) / width.max(1.0);
        let (canvas, l10n, chosen) = (&mut self.canvas, &self.l10n, self.slide);
        let mut picked = None;
        SectionedList::new(&self.look, "slide list", &sections, height + LIST_GAP).show(
            ui,
            |ui, row| {
                let index = row.index;
                let picture = canvas
                    .cache_mut()
                    .picture(ui.ctx(), deck, index, &options, scale)
                    .ok()
                    .map(|(texture, _)| texture);
                let tile = SlideTile::new(picture, size, l10n.number(index as f64 + 1.0, Some(0)))
                    .chosen(index == chosen)
                    .hidden(!shown_in_show(deck, index));
                if ui.add(tile).clicked() {
                    picked = Some(index);
                }
            },
        );
        if let Some(index) = picked {
            self.go_to(index);
        }
    }

    fn slide_view(&mut self, ui: &mut Ui) {
        let (Some(session), Some(Ok(fonts))) = (&self.session, &self.fonts) else {
            let why = match &self.session {
                None => VIEWER_SLIDES_NO_DECK_TITLE,
                Some(_) => VIEWER_SLIDES_NOT_BUILT_TITLE,
            };
            ui.add(Notice::new(self.l10n.text(why)));
            return;
        };
        let Some(built) = session.built() else {
            return;
        };
        if built.deck.slides.is_empty() {
            let empty = Notice::new(self.l10n.text(VIEWER_SLIDES_EMPTY_TITLE))
                .hint(self.l10n.text(VIEWER_SLIDES_EMPTY_TITLE__HINT));
            ui.add(empty);
            return;
        }
        let options = fonts.options();
        let out = Canvas::new(&built.deck, self.slide, &options).show(ui, &mut self.canvas);
        if let Some(e) = out.error {
            self.message = Some(slide_failed(self.slide, &e));
        }
    }
}
