//! SlideGlance slides embedded in another app's interface: one deck, any number of slide areas.
//!
//! The crate uses only the embedding API (`docs/design/embedding.md` in slideglance-builder):
//! the session (`slideglance_session`), the canvas (`slideglance_canvas`) and playback
//! (`slideglance_playback`). A [`Host`] owns the deck's [`Session`], the faces its slides are
//! drawn in ([`DeckFonts`]), the decoded pictures every slide area shares ([`ImageCache`]) and
//! the slides' timelines; each slide area is a [`SlideView`] with a [`CanvasState`] of its own,
//! drawn into whatever `egui::Ui` the app gives it. A view shows one slide at rest or as a show
//! plays it ([`ShowPlan`]), takes highlights ([`Highlight`]), and hands back what its input did
//! as [`ViewEvent`]s: the selection, the words being edited and edit mode's [`Intent`]s, which the
//! app turns into [`SourcePatch`]es for [`Host::edit`].
//!
//! In a browser (`wasm32`) the [`web`] module puts each view on a `<canvas>` element of the
//! page and gives the page a small JavaScript interface.
//!
//! One edit through [`Host::edit`] runs the session's fast path, which builds again only the
//! slides the patches reach; their keys are queued for every view, each of which drops those
//! slides' drawings at its next frame ([`CanvasState::invalidate`]) and draws only the slide it
//! shows again. Pictures are decoded once for all views, keyed by their bytes.

#![recursion_limit = "256"]

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use egui::Ui;
use slideglance_canvas::{
    Canvas, CanvasOutput, CanvasState, DeckFonts, Editing, Grid, Highlight, ImageCache, Intent,
    Mode, Playing, Zoom,
};
use slideglance_draw::NodeKey;
use slideglance_font::{AppFonts, HostedFace};
use slideglance_model::deck::Deck;
use slideglance_playback::{At, Input, NextChange, Position, ShowPlan, SlideTimeline, Timelines};
use slideglance_pptx::{PackageOrigin, ReadLimits};
use slideglance_session::{PartChanges, Session, SessionError, SourcePatch};

mod grid;

pub use grid::{GridOptions, GridView, Layout};

#[cfg(target_arch = "wasm32")]
pub mod web;

/// What one view's input did in a frame.
#[derive(Clone, Debug, PartialEq)]
pub enum ViewEvent {
    /// The elements now selected, in the order they were selected; empty for none.
    Selected(Vec<NodeKey>),
    /// The words now being edited, or none.
    Editing(Option<Editing>),
    /// A change edit mode asks for, which the app makes through [`Host::edit`].
    Intent(Intent),
    /// The element under the pointer changed.
    Hovered(Option<NodeKey>),
    /// The show moved to slide `slide` at step `step`, or ended (`None`).
    Show(Option<(usize, usize)>),
    /// The grid layout picked the slide at this index: a press, a tap, or Return or Space on it.
    Picked(usize),
    /// A key moved the grid layout's mark to the slide at this index, which is now the slide
    /// shown.
    Marked(usize),
    /// The preview under the pointer in the grid layout changed to the slide at this index, or
    /// to none.
    GridHovered(Option<usize>),
    /// The view now shows this layout.
    Layout(Layout),
}

/// An identifier of a view, for the slides a build changed that it has yet to drop.
type ViewId = u64;

/// A font file the deck's builds asked for that has not arrived: what the app fetches next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PendingFace {
    /// A file of the app font set, by the name the set lists it under.
    App {
        /// The file name.
        file: String,
    },
    /// A file of the hosted index, as the app named it (a URL in a browser): the app fetches
    /// only the files it named itself.
    Hosted {
        /// The file as the app's index names it.
        file: String,
    },
}

/// What a change of the hosted faces leaves a view to draw again.
#[derive(Default)]
enum FontChange {
    /// Nothing.
    #[default]
    Nothing,
    /// The slides whose text asked for one of these families, spelled as
    /// `slideglance_font::InstalledRecord::asked` spells them.
    Families(BTreeSet<String>),
    /// Every slide: any family may answer otherwise.
    Everything,
}

impl FontChange {
    /// Adds the change `families` names, `None` for every family.
    fn add(&mut self, families: Option<BTreeSet<String>>) {
        *self = match (std::mem::take(self), families) {
            (Self::Everything, _) | (_, None) => Self::Everything,
            (Self::Nothing, Some(now)) => Self::Families(now),
            (Self::Families(mut before), Some(now)) => {
                before.extend(now);
                Self::Families(before)
            }
        };
    }
}

/// What a build changed that a view has yet to drop.
#[derive(Default)]
struct Queued {
    /// The slides whose drawing changed.
    slides: PartChanges,
    /// The families of the hosted faces that changed since the view last drew.
    fonts: FontChange,
}

/// The deck and what every view of it shares.
pub struct Host {
    session: Option<Session>,
    app_fonts: Option<Arc<AppFonts>>,
    deck_fonts: Option<DeckFonts>,
    images: Arc<ImageCache>,
    timelines: Timelines,
    plan: Option<ShowPlan>,
    /// What each view has yet to drop, by view.
    pending: BTreeMap<ViewId, Queued>,
    next_view: ViewId,
    /// The app font set's generation the deck was last built at.
    built_at: u64,
}

impl Host {
    /// A host with no deck yet, whose decks measure and draw their words with `app_fonts`.
    #[must_use]
    pub fn new(app_fonts: Option<Arc<AppFonts>>) -> Self {
        Host {
            session: None,
            app_fonts,
            deck_fonts: None,
            images: Arc::new(ImageCache::default()),
            timelines: Timelines::new(),
            plan: None,
            pending: BTreeMap::new(),
            next_view: 0,
            built_at: 0,
        }
    }

    /// Views the PPTX package `bytes` within `limits`, in place of the deck shown; answers how
    /// many slides it has.
    ///
    /// # Errors
    ///
    /// Why the package could not be imported, as the importer words it.
    pub fn open_pptx(&mut self, bytes: Vec<u8>, limits: &ReadLimits) -> Result<usize, String> {
        let session = Session::view_pptx(
            PackageOrigin::Memory(bytes.into()),
            limits,
            self.app_fonts.clone(),
        )
        .map_err(|e| e.to_string())?;
        Ok(self.open(session))
    }

    /// Shows the deck of `session`, opened however the app opens it (a folder, files in
    /// memory, a PPTX package to edit), in place of the deck shown; answers how many slides it
    /// has.
    pub fn open(&mut self, mut session: Session) -> usize {
        // Every slide is new to the views: what the session counted as changed so far is
        // part of that.
        session.take_drawn_changes();
        self.session = Some(session);
        self.timelines = Timelines::new();
        self.rebuilt(PartChanges::everything());
        self.slides()
    }

    /// The number of slides of the deck shown; 0 without one or a build.
    #[must_use]
    pub fn slides(&self) -> usize {
        self.session
            .as_ref()
            .and_then(Session::built)
            .map_or(0, |b| b.deck.slides.len())
    }

    /// The session of the deck shown.
    #[must_use]
    pub fn session(&self) -> Option<&Session> {
        self.session.as_ref()
    }

    /// The app font set the decks are drawn with.
    #[must_use]
    pub fn app_fonts(&self) -> Option<&Arc<AppFonts>> {
        self.app_fonts.as_ref()
    }

    /// Changes the deck by `patches` in one step of its history and builds it again through the
    /// fast path; every view drops the slides the build changed.
    ///
    /// # Errors
    ///
    /// The session refusing the change ([`Session::edit`]); a deck only viewed refuses every
    /// change.
    pub fn edit(&mut self, patches: &[SourcePatch]) -> Result<(), SessionError> {
        let Some(session) = &mut self.session else {
            return Ok(());
        };
        session.edit(patches)?;
        let changes = session.take_drawn_changes();
        self.rebuilt(changes);
        Ok(())
    }

    /// Builds the deck again when faces of the app font set arrived since it was last built
    /// (an app that fetches the set's files as the deck asks for them); every view drops the
    /// slides that build changed and draws again the ones that waited for a face.
    pub fn follow_fonts(&mut self) {
        let Some(generation) = self.app_fonts.as_ref().map(|f| f.generation()) else {
            return;
        };
        if generation == self.built_at {
            return;
        }
        let Some(session) = &mut self.session else {
            self.built_at = generation;
            return;
        };
        session.faces_arrived();
        let changes = session.take_drawn_changes();
        self.rebuilt(changes);
    }

    /// The font files the deck's builds asked for that have not arrived: the files of the app
    /// font set, then the files of the hosted index.
    #[must_use]
    pub fn pending_faces(&self) -> Vec<PendingFace> {
        let Some(fonts) = &self.app_fonts else {
            return Vec::new();
        };
        let app = fonts
            .pending()
            .into_iter()
            .map(|file| PendingFace::App { file });
        let hosted = fonts
            .pending_hosted()
            .into_iter()
            .map(|file| PendingFace::Hosted { file });
        app.chain(hosted).collect()
    }

    /// Replaces the index of hosted faces with `faces` (an app whose installed fonts changed),
    /// and builds the deck again: it lays out again only the slides whose text asked for a
    /// family the new index answers otherwise, and every view draws again only the slides
    /// drawn in such a family. The files the app supplied before stay supplied. Nothing
    /// happens when the index is the one held, or when the host reads no hosted faces.
    pub fn set_hosted_fonts(&mut self, faces: Vec<HostedFace>) {
        let Some(fonts) = self.app_fonts.clone() else {
            return;
        };
        let Some(hosted) = fonts.hosted() else {
            return;
        };
        let before = fonts.installed_seen();
        if !hosted.set_faces(faces) {
            return;
        }
        let families = before.changed_families(&fonts.installed_seen());
        let changes = match &mut self.session {
            Some(session) => {
                session.faces_arrived();
                session.take_drawn_changes()
            }
            None => PartChanges::default(),
        };
        self.built_at = fonts.generation();
        for queued in self.pending.values_mut() {
            queued.fonts.add(families.clone());
        }
        // The chain the words are drawn through holds the index it was made with.
        self.remake(changes);
    }

    /// A new slide area of the deck, showing its first slide in view mode, drawing pictures
    /// through the host's shared cache.
    pub fn view(&mut self) -> SlideView {
        let id = self.next_view;
        self.next_view += 1;
        self.pending.insert(id, Queued::default());
        let mut canvas = CanvasState::default();
        canvas.share_images(Arc::clone(&self.images));
        SlideView {
            id,
            canvas,
            slide: 0,
            mode: Mode::View,
            show: None,
            label: None,
            hovered: None,
            layout: Layout::Slide,
            grid: GridView::default(),
            told: None,
        }
    }

    /// Forgets `view`: the host keeps nothing for it.
    pub fn drop_view(&mut self, view: &SlideView) {
        self.pending.remove(&view.id);
    }

    /// After a build: queues the slides it changed for every view, makes the deck's faces and
    /// show again and drops the changed slides' timelines.
    fn rebuilt(&mut self, changes: PartChanges) {
        self.built_at = self.app_fonts.as_ref().map_or(0, |f| f.generation());
        if changes.is_empty() {
            return;
        }
        self.remake(changes);
    }

    /// Queues the slides `changes` names for every view and makes the deck's faces and show
    /// again.
    fn remake(&mut self, changes: PartChanges) {
        for queued in self.pending.values_mut() {
            queued.slides.all |= changes.all;
            queued.slides.slides.extend(changes.slides.iter().cloned());
        }
        match changes.all {
            true => self.timelines = Timelines::new(),
            false => self
                .timelines
                .invalidate_where(|key| changes.slides.contains(key)),
        }
        let built = self.session.as_ref().and_then(Session::built);
        let files = self.session.as_ref().map(Session::files);
        self.deck_fonts = match (built, files) {
            (Some(built), Some(files)) => {
                DeckFonts::new(&built.deck, files, self.app_fonts.as_ref()).ok()
            }
            _ => None,
        };
        self.plan = built.map(|b| ShowPlan::new(&b.deck));
    }
}

/// One slide area of a [`Host`]'s deck.
pub struct SlideView {
    id: ViewId,
    /// The canvas's state: its zoom, edit mode's selection, its highlights, its overlay style.
    pub canvas: CanvasState,
    slide: usize,
    mode: Mode,
    /// Where the show stands, while one plays in this view.
    show: Option<Position>,
    label: Option<String>,
    hovered: Option<NodeKey>,
    layout: Layout,
    /// What the grid layout keeps; its settings stay while the slide layout shows.
    pub grid: GridView,
    /// The slide and step of the show last told in a [`ViewEvent::Show`].
    told: Option<(usize, usize)>,
}

impl SlideView {
    /// The slide shown, by its index in the deck.
    #[must_use]
    pub fn slide(&self) -> usize {
        self.slide
    }

    /// Shows the slide at `index` at rest, ending a show.
    pub fn go_to(&mut self, index: usize) {
        self.slide = index;
        self.show = None;
        self.told = None;
        self.grid.state.centre_on(index);
    }

    /// What the view shows.
    #[must_use]
    pub fn layout(&self) -> Layout {
        self.layout
    }

    /// Shows `layout`; tells [`ViewEvent::Layout`] with the next frame's events when it differs.
    /// The grid layout opens with the slide shown in view. A show playing stands still while the
    /// grid shows, and a slide picked in it is the slide the show goes on from.
    pub fn set_layout(&mut self, layout: Layout) {
        if layout == self.layout {
            return;
        }
        self.layout = layout;
        match layout {
            Layout::Grid => {
                self.grid.state.restart();
                self.grid.state.centre_on(self.slide);
            }
            Layout::Slide => {
                if self.grid.hovered.take().is_some() {
                    self.grid.queued.push(ViewEvent::GridHovered(None));
                }
            }
        }
        self.grid.queued.push(ViewEvent::Layout(layout));
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
    }

    /// Marks `highlights` on the slide shown, in place of the ones marked.
    pub fn set_highlights(&mut self, highlights: Vec<Highlight>) {
        self.canvas.highlights = highlights;
    }

    /// Publishes the slide to assistive technology as an image named `label`, in the app's
    /// words.
    pub fn set_label(&mut self, label: Option<String>) {
        self.label = label;
    }

    /// Plays the show in this view from the slide shown, entering it as the show enters a
    /// slide (its transition, then its first step).
    pub fn start_show(&mut self, host: &Host) {
        self.set_layout(Layout::Slide);
        if let Some(plan) = &host.plan {
            self.show = Some(plan.next(&plan.start(), Input::Go(self.slide)));
        }
    }

    /// Moves the show a click forward, or back; a view not playing one starts it.
    pub fn step(&mut self, host: &Host, forward: bool) {
        let Some(plan) = &host.plan else {
            return;
        };
        self.set_layout(Layout::Slide);
        let at = self
            .show
            .clone()
            .unwrap_or_else(|| plan.next(&plan.start(), Input::Go(self.slide)));
        let input = match forward {
            true => Input::Click,
            false => Input::Back,
        };
        self.show = Some(plan.next(&at, input));
    }

    /// Shows the slide the show stands on at rest.
    pub fn stop_show(&mut self) {
        self.show = None;
        self.told = None;
    }

    /// Where the show stands in this view, while one plays.
    #[must_use]
    pub fn show_position(&self) -> Option<&Position> {
        self.show.as_ref()
    }

    /// Draws the view in all the space `ui` has left and takes this frame's input.
    pub fn ui(&mut self, ui: &mut Ui, host: &mut Host) -> Vec<ViewEvent> {
        let mut events = std::mem::take(&mut self.grid.queued);
        let queued = host
            .pending
            .get_mut(&self.id)
            .map(std::mem::take)
            .unwrap_or_default();
        if !queued.slides.is_empty() {
            self.canvas
                .invalidate(queued.slides.all, &queued.slides.slides);
        }
        let Some(built) = host.session.as_ref().and_then(Session::built) else {
            return events;
        };
        let deck = Arc::clone(&built.deck);
        self.drop_font_change(&deck, &queued.fonts);
        let Some(fonts) = &host.deck_fonts else {
            return events;
        };
        let options = fonts.options();
        if self.layout == Layout::Grid {
            events.extend(self.grid_ui(ui, &deck, fonts, host.plan.as_ref()));
            return events;
        }
        // The show moves by the time since the last frame.
        if let (Some(at), Some(plan)) = (&self.show, &host.plan) {
            let dt = ui.input(|i| (i.stable_dt * 1000.0).round() as u32);
            self.show = Some(plan.next(at, Input::Elapsed(dt)));
        }
        if matches!(self.show, Some(Position::End)) {
            self.show = None;
            self.told = None;
            events.push(ViewEvent::Show(None));
        }
        let drawn = self
            .show
            .as_ref()
            .and_then(|at| played(&deck, at, &mut host.timelines));
        if let Some(Drawn { slide, .. }) = &drawn {
            self.slide = *slide;
        }
        let mut canvas = Canvas::new(&deck, self.slide, &options).mode(self.mode);
        if let Some(label) = &self.label {
            canvas = canvas.label(label.as_str());
        }
        let out: CanvasOutput = match &drawn {
            Some(d) => canvas
                .zoom(Zoom::Fit)
                .playing(d.playing())
                .show(ui, &mut self.canvas),
            None => canvas.show(ui, &mut self.canvas),
        };
        if let (Some(d), Some(at), Some(plan)) = (&drawn, &self.show, &host.plan)
            && plan.wake(at, &d.timeline) != NextChange::Settled
        {
            ui.ctx().request_repaint();
        }
        let now = self.show_step();
        if self.show.is_some() && now != self.told {
            self.told = now;
            events.push(ViewEvent::Show(now));
        }
        if out.hovered != self.hovered {
            self.hovered = out.hovered.clone();
            events.push(ViewEvent::Hovered(out.hovered));
        }
        events.extend(out.intents.into_iter().map(|intent| match intent {
            Intent::Select(keys) => ViewEvent::Selected(keys),
            Intent::Text(words) => ViewEvent::Editing(words),
            other => ViewEvent::Intent(other),
        }));
        events
    }

    /// Drops what the canvas keeps of the slides drawn in a family of hosted faces that
    /// changed since it last drew, so they are drawn again through the faces read now.
    fn drop_font_change(&mut self, deck: &Deck, change: &FontChange) {
        match change {
            FontChange::Nothing => {}
            FontChange::Everything => self.canvas.invalidate(true, &BTreeSet::new()),
            FontChange::Families(families) => {
                let touched: BTreeSet<String> = self
                    .canvas
                    .cache()
                    .fonts(deck)
                    .filter(|(_, fonts)| fonts.installed.touches(families))
                    .filter_map(|(index, _)| deck.slides.get(index).map(|s| s.key.clone()))
                    .collect();
                if !touched.is_empty() {
                    self.canvas.invalidate(false, &touched);
                }
            }
        }
    }

    /// Draws the grid layout in all the space `ui` has left and takes this frame's input.
    fn grid_ui(
        &mut self,
        ui: &mut Ui,
        deck: &Deck,
        fonts: &DeckFonts,
        plan: Option<&ShowPlan>,
    ) -> Vec<ViewEvent> {
        let render = fonts.options();
        let GridView {
            size,
            style,
            options,
            labels,
            state,
            ..
        } = &mut self.grid;
        let out = Grid::new(deck, self.slide, &render)
            .size(*size)
            .style(*style)
            .labels(labels)
            .numbers(options.numbers)
            .show(ui, &mut self.canvas, state);
        let mut events = Vec::new();
        if let Some(marked) = out.marked {
            self.slide = marked;
            events.push(ViewEvent::Marked(marked));
        }
        if out.hovered != self.grid.hovered {
            self.grid.hovered = out.hovered;
            events.push(ViewEvent::GridHovered(out.hovered));
        }
        self.grid.cells = out.cells;
        if let Some(picked) = out.picked {
            self.slide = picked;
            // A show goes on from the slide picked, entering it as the show enters a slide.
            if let (Some(_), Some(plan)) = (&self.show, plan) {
                self.show = Some(plan.next(&plan.start(), Input::Go(picked)));
            }
            events.push(ViewEvent::Picked(picked));
            if self.grid.options.pick_returns_to_slide {
                self.set_layout(Layout::Slide);
                events.append(&mut self.grid.queued);
                ui.ctx().request_repaint();
            }
        }
        events
    }

    /// The slide and step the show stands on, while one plays.
    fn show_step(&self) -> Option<(usize, usize)> {
        match self.show.as_ref()? {
            Position::Step { slide, step, .. } => Some((*slide, *step)),
            Position::Transition { slide, .. } => Some((*slide, 0)),
            Position::End => None,
        }
    }
}

/// What a show's position draws: the slide, its timeline and how it is played.
struct Drawn {
    slide: usize,
    timeline: Arc<SlideTimeline>,
    from_timeline: Arc<SlideTimeline>,
    from: Option<usize>,
    at: Option<At>,
    t: u32,
}

impl Drawn {
    fn playing(&self) -> Playing<'_> {
        match &self.at {
            Some(at) => Playing::Step {
                timeline: &self.timeline,
                at,
            },
            None => Playing::Transition {
                from: self.from,
                from_timeline: &self.from_timeline,
                timeline: &self.timeline,
                t: self.t,
            },
        }
    }
}

/// What the show draws at `at`; `None` at its end or where a timeline cannot be read.
fn played(deck: &Deck, at: &Position, timelines: &mut Timelines) -> Option<Drawn> {
    match *at {
        Position::Step { slide, step, t, .. } => {
            let timeline = timelines.get(deck, slide).ok()?;
            Some(Drawn {
                slide,
                from_timeline: Arc::clone(&timeline),
                timeline,
                from: None,
                at: Some(At::step(step, t)),
                t,
            })
        }
        Position::Transition { slide, from, t } => {
            let timeline = timelines.get(deck, slide).ok()?;
            // Black has no effects: the slide's own timeline stands in for the outgoing one.
            let from_timeline = match from {
                Some(from) => timelines.get(deck, from).ok()?,
                None => Arc::clone(&timeline),
            };
            Some(Drawn {
                slide,
                timeline,
                from_timeline,
                from,
                at: None,
                t,
            })
        }
        Position::End => None,
    }
}
