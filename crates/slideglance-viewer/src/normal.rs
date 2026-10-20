//! The normal view: the bar (navigation, views, zoom, find, PDF export), the slide list and
//! the slide, and the find across the slides.

use std::fmt::Write as _;

use egui::{Key, Ui, vec2};
use slideglance_canvas::Canvas;
use slideglance_l10n::Args;
use slideglance_look::Icon;
use slideglance_look::tokens::field::FIND_WIDTH;
use slideglance_look::widgets::{
    Edge, Label, ListSection, Notice, SectionedList, StatusSegment, StatusState, Surface,
    TextField, Tone, ToolbarButton, WindowLayout, toolbar_separator,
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
        layout.toolbar(|ui| self.toolbar(ui));
        layout.status_bar(|ui| self.status_segments(ui));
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

    fn toolbar(&mut self, ui: &mut Ui) {
        let count = self.slide_count();
        let look = &self.look;
        let previous = ToolbarButton::icon_only(
            look,
            Icon::ChevronLeft,
            self.l10n.text(VIEWER_PREVIOUS_SLIDE),
        );
        if ui.add(previous.enabled(count > 0)).clicked() {
            self.go_to(self.slide.saturating_sub(1));
        }
        let look = &self.look;
        let next =
            ToolbarButton::icon_only(look, Icon::ChevronRight, self.l10n.text(VIEWER_NEXT_SLIDE));
        if ui.add(next.enabled(count > 0)).clicked() {
            self.go_to(self.slide + 1);
        }
        toolbar_separator(ui);
        for (name, icon, view) in [
            (VIEWER_VIEW_NORMAL, Icon::SlideText, View::Normal),
            (VIEWER_VIEW_SORTER, Icon::SlideGrid, View::Sorter),
        ] {
            let button = ToolbarButton::new(&self.look, icon, self.l10n.text(name))
                .on(self.view == view && self.session.is_some())
                .enabled(count > 0);
            if ui.add(button).clicked() {
                self.set_view(view);
            }
        }
        for (name, icon, view) in [
            (VIEWER_VIEW_READING, Icon::BookOpen, View::Reading),
            (VIEWER_VIEW_SHOW, Icon::SlidePlay, View::Show),
            (VIEWER_VIEW_PRESENTER, Icon::Presenter, View::Presenter),
        ] {
            let button =
                ToolbarButton::new(&self.look, icon, self.l10n.text(name)).enabled(count > 0);
            if ui.add(button).clicked() {
                self.set_view(view);
            }
        }
        toolbar_separator(ui);
        let export = ToolbarButton::new(
            &self.look,
            Icon::ArrowExport,
            self.l10n.text(VIEWER_EXPORT_PDF),
        )
        .enabled(count > 0);
        if ui.add(export).clicked() {
            self.request_pdf();
        }
        toolbar_separator(ui);
        self.find_field(ui);
    }

    /// The status bar: the slide's position, what the status line says, and in the normal view
    /// the zooms offered.
    fn status_segments(&mut self, ui: &mut Ui) {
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
        if self.view == View::Normal {
            for zoom in ZOOMS {
                let state = match self.canvas.zoom == zoom {
                    true => StatusState::On,
                    false => StatusState::Plain,
                };
                let segment = StatusSegment::new(&self.look, self.zoom_label(zoom))
                    .clickable(true)
                    .state(state);
                if ui.add(segment).clicked() {
                    self.canvas.zoom = zoom;
                }
            }
        }
    }

    fn find_field(&mut self, ui: &mut Ui) {
        let mut query = self.query.clone();
        let field = ui.add(
            TextField::new(
                &self.look,
                &mut query,
                self.l10n.text(VIEWER_FIND),
                FIND_WIDTH,
            )
            .icon(Icon::Search)
            .hint(self.l10n.text(VIEWER_FIND))
            .enabled(self.session.is_some()),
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
                ui.add(Label::new(self.l10n.text(VIEWER_FIND_NONE)).tone(Tone::Error));
            }
            (0, _) => {}
            (n, Some(i)) => {
                let hit = self.l10n.text_with(
                    VIEWER_FIND_HIT,
                    &Args::new()
                        .number("index", i as f64 + 1.0)
                        .number("count", n as f64),
                );
                ui.add(Label::new(hit).tone(Tone::Secondary));
                ui.add(Label::written(&self.hits[i].excerpt).tone(Tone::Faint));
            }
            (n, None) => {
                let found = self
                    .l10n
                    .text_with(VIEWER_FIND_COUNT, &Args::new().number("count", n as f64));
                ui.add(Label::new(found).tone(Tone::Secondary));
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
