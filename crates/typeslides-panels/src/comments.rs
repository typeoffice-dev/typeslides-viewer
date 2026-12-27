//! The comments of a presentation (viewer.md 「메모 창」, D5, 「공용 패널」): the deck's comment
//! threads in slide order, read from its modern comments (`p188`, with their replies and status)
//! and its legacy comments, which a TSX deck and an imported PPTX alike carry; the element a
//! thread points at; and the comments pane over the shared panels' pane
//! ([`typecore_panels::comments`]), with the slide places of its cards. A thread pressed shows its
//! slide and outlines the element it points at for a moment.
//!
//! What one edit does through the pane: the build that carries it reads again only the threads of
//! the slides it changed (`CommentsPane::rebuilt` through [`DeckView::rebuilt`]), each found in
//! the slide key index the builds share; the other slides' threads are left as they stand.
//!
//! Bound: one thread for each comment of the build shown, read again when a build changes the
//! slides holding them; the outline is one box, released when its time passes.

use std::any::Any;
use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::sync::Arc;

use egui::{Context, Rect as Rect2, Theme, Ui};
use jiff::civil::DateTime as CivilDateTime;
use jiff::tz::TimeZone;
use typecore_canvas::{Highlight, PageTransform};
use typecore_draw::{NodeKey, Rect};
use typecore_l10n::{Args, DateTime, parse_date_time};
use typecore_look::tokens::window::COMMENTS_WIDTH;
use typecore_look::widgets::{Edge, Surface, WindowLayout};
use typecore_model::schema::a::NonVisualDrawingProps;
use typecore_render::units::EMU_PER_PX;
use typeslides_canvas::DrawnSlide;
use typeslides_doc::{SlideKeys, body_text};
use typeslides_model::deck::{Deck, Slide};
use typeslides_model::schema::{p, p188};

use crate::SlidesShownOf;
use crate::keys::{VIEWER_SLIDES_LOCATION, VIEWER_SLIDES_LOCATION_SLIDE};
use crate::widgets::CommentMarker;
use crate::{DeckView, Panel};
use typecore_canvas::Answers;
use typecore_panels::PanelEnv;
use typecore_panels::comments::{
    self, CommentDraft, CommentPlaces, CommentSource, CommentWriter, Note, Thread,
};
use typecore_panels::shown::Shown;
use typecore_panels::widgets::{CommentsAnswer, element_mark};
use typecore_registry::part::PartChanges;
use typecore_registry::part::PartKind;
use typeslides_registry::kinds::SLIDE;

/// The time zone the comments pane shows a modern comment's time in: the system's unless set
/// ([`DeckView::set_time_zone`]).
#[derive(Clone, Debug)]
pub struct ShownZone(pub TimeZone);

impl Default for ShownZone {
    fn default() -> Self {
        Self(TimeZone::system())
    }
}

/// A deck as the shared pane reads its comment threads: its slides, by their keys, each slide's
/// modern comments before its legacy ones, the times of the modern ones shown in `zone`.
pub struct DeckComments<'d> {
    pub deck: &'d Deck,
    /// The key index of the deck's slides, shared by the builds that keep every slide where it
    /// stands ([`SlidesShownOf::slide_keys`]).
    pub keys: &'d Arc<SlideKeys>,
    pub zone: &'d TimeZone,
    authors: Authors<'d>,
}

/// The deck's comment authors by their ids, of authors with one id the first, each list read at
/// the first comment that names one.
#[derive(Default)]
struct Authors<'d> {
    modern: OnceCell<BTreeMap<&'d str, &'d p188::Author>>,
    legacy: OnceCell<BTreeMap<i64, &'d p::CommentAuthor>>,
}

impl<'d> Authors<'d> {
    fn modern(&self, deck: &'d Deck, id: &str) -> Option<&'d p188::Author> {
        let read = || {
            let by_id = |a: &'d p188::Author| Some((a.id.as_deref()?, a));
            deck.authors.iter().rev().filter_map(by_id).collect()
        };
        self.modern.get_or_init(read).get(id).copied()
    }

    fn legacy(&self, deck: &'d Deck, id: i64) -> Option<&'d p::CommentAuthor> {
        let read = || {
            let by_id = |a: &'d p::CommentAuthor| Some((a.id?, a));
            deck.legacy_authors.iter().rev().filter_map(by_id).collect()
        };
        self.legacy.get_or_init(read).get(&id).copied()
    }
}

impl<'d> DeckComments<'d> {
    /// The comments of the deck `shown`, their times in `zone`; `None` while none was built.
    #[must_use]
    pub fn of(shown: &'d Shown, zone: &'d ShownZone) -> Option<Self> {
        Some(DeckComments {
            deck: &shown.built()?.deck,
            keys: shown.slide_keys(),
            zone: &zone.0,
            authors: Authors::default(),
        })
    }
}

impl CommentSource for DeckComments<'_> {
    fn kind(&self) -> PartKind {
        SLIDE
    }

    fn pages(&self) -> Option<Arc<dyn Any + Send + Sync>> {
        match self.keys.has_shared_keys() {
            true => None,
            false => Some(Arc::clone(self.keys) as Arc<dyn Any + Send + Sync>),
        }
    }

    fn page_of(&self, key: &str) -> Option<usize> {
        self.keys.index(key)
    }

    fn keys(&self) -> Vec<&str> {
        self.deck.slides.iter().map(|s| s.key.as_str()).collect()
    }

    fn threads_of(&self, page: usize) -> Vec<Thread> {
        slide_threads(self.deck, &self.authors, self.zone, page)
    }
}

/// The comment threads of the slide at `index`, its modern comments before its legacy ones.
fn slide_threads<'d>(
    deck: &'d Deck,
    authors: &Authors<'d>,
    zone: &TimeZone,
    index: usize,
) -> Vec<Thread> {
    let Some(slide) = deck.slides.get(index) else {
        return Vec::new();
    };
    let modern = slide
        .comments
        .iter()
        .map(|c| modern_thread(deck, authors, zone, index, c));
    let legacy = slide
        .legacy_comments
        .iter()
        .map(|c| legacy_thread(deck, authors, index, c));
    modern.chain(legacy).collect()
}

/// Whether the deck holds a comment.
#[must_use]
pub fn has_comments(deck: &Deck) -> bool {
    deck.slides
        .iter()
        .any(|s| !s.comments.is_empty() || !s.legacy_comments.is_empty())
}

/// A modern comment's thread.
fn modern_thread<'d>(
    deck: &'d Deck,
    authors: &Authors<'d>,
    zone: &TimeZone,
    slide: usize,
    c: &p188::Comment,
) -> Thread {
    let note = |author_id: Option<&String>, created: Option<&String>, body: Option<&_>| {
        let author = author_id.and_then(|id| authors.modern(deck, id));
        Note {
            author: author.and_then(|a| a.name.clone()),
            initials: author.and_then(|a| a.initials.clone()),
            date: created.and_then(|d| shown_date_time(d, zone)),
            text: body.map(body_text).unwrap_or_default(),
        }
    };
    let replies = c
        .reply_lst
        .iter()
        .flat_map(|l| &l.reply)
        .map(|r| {
            note(
                r.author_id.as_ref(),
                r.created.as_ref(),
                r.tx_body.as_deref(),
            )
        })
        .collect();
    Thread {
        page: slide,
        key: deck.slides[slide].key.clone(),
        comment: note(
            c.author_id.as_ref(),
            c.created.as_ref(),
            c.tx_body.as_deref(),
        ),
        replies,
        resolved: matches!(
            c.status,
            Some(p188::CommentStatus::Resolved | p188::CommentStatus::Closed)
        ),
        element: match &c.choice {
            Some(p188::CommentChoiceChoice::DeMkLst(list)) => {
                element_id(list.unknown.children.iter().map(|(_, c)| c.xml.as_str()))
            }
            _ => None,
        },
    }
}

/// The time a modern comment or reply records, in UTC, read in `zone`: what the pane shows
/// (PowerPoint 16.114에서 측정: 2026-10-01T09:00:00 shows as 오후 6:00 in Seoul). A time that is
/// no civil date and time is read as written.
fn shown_date_time(utc: &str, zone: &TimeZone) -> Option<DateTime> {
    let Ok(civil) = utc.trim().trim_end_matches('Z').parse::<CivilDateTime>() else {
        return parse_date_time(utc);
    };
    let local = civil
        .to_zoned_datetime(TimeZone::UTC)
        .ok()?
        .with_time_zone(zone.clone());
    parse_date_time(&local.datetime().strftime("%Y-%m-%dT%H:%M:%S").to_string())
}

/// A legacy comment's thread: no replies, never resolved, pointing at a place, not an element.
fn legacy_thread<'d>(
    deck: &'d Deck,
    authors: &Authors<'d>,
    slide: usize,
    c: &p::Comment,
) -> Thread {
    let author = c.author_id.and_then(|id| authors.legacy(deck, id));
    Thread {
        page: slide,
        key: deck.slides[slide].key.clone(),
        comment: Note {
            author: author.and_then(|a| a.name.clone()),
            initials: author.and_then(|a| a.initials.clone()),
            date: c.dt.as_deref().and_then(parse_date_time),
            text: c.text.clone().unwrap_or_default(),
        },
        replies: Vec::new(),
        resolved: false,
        element: None,
    }
}

/// The `id` of the drawing element a moniker list names (`ac:spMk`, `ac:picMk`, `ac:grpSpMk`,
/// `ac:cxnSpMk`, `ac:graphicFrameMk`): the last moniker in it other than the document's and
/// the slide's, which only say where the element stands.
fn element_id<'x>(fragments: impl Iterator<Item = &'x str>) -> Option<i64> {
    let mut found = None;
    for xml in fragments {
        let mut rest = xml;
        while let Some(at) = rest.find('<') {
            rest = &rest[at + 1..];
            let name_end = rest
                .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
                .unwrap_or(rest.len());
            let name = &rest[..name_end];
            let local = name.rsplit(':').next().unwrap_or(name);
            if local.ends_with("Mk") && local != "docMk" && local != "sldMk" {
                let tag = &rest[..rest.find('>').unwrap_or(rest.len())];
                if let Some(id) = attribute(tag, "id").and_then(|v| v.parse().ok()) {
                    found = Some(id);
                }
            }
        }
    }
    found
}

/// The value of the attribute `name` in the tag text `tag`.
fn attribute<'t>(tag: &'t str, name: &str) -> Option<&'t str> {
    let mut rest = tag;
    while let Some(at) = rest.find(name) {
        let before = rest[..at].chars().last();
        let after = &rest[at + name.len()..];
        if before.is_some_and(char::is_whitespace) && after.starts_with("=\"") {
            let value = &after[2..];
            return value.find('"').map(|end| &value[..end]);
        }
        rest = after;
    }
    None
}

/// The key the renderer gives the element of `slide` whose `p:cNvPr` id is `id`: the slide's
/// key, then the element's index in each group down to it (`typeslides_render`'s shape tree
/// keys), and its name.
pub fn element_key(slide: &Slide, id: i64) -> Option<(NodeKey, Option<String>)> {
    let (key, name, _) = element_found(slide, id)?;
    Some((key, name))
}

/// [`element_key`] with the first line of the element's own words, when it has any.
pub fn element_found(slide: &Slide, id: i64) -> Option<(NodeKey, Option<String>, Option<String>)> {
    let tree = slide.slide.c_sld.as_deref()?.sp_tree.as_deref()?;
    let (path, name, text) = find_element(tree, id)?;
    let key = format!("{}/{}", slide.key, path);
    Some((NodeKey::new(key.as_str()).ok()?, name, text))
}

/// The index path of the element whose `p:cNvPr` id is `id` in `group`, dot separated, and its
/// name.
fn find_element(
    group: &p::GroupShape,
    id: i64,
) -> Option<(String, Option<String>, Option<String>)> {
    for (index, child) in group.choice.iter().enumerate() {
        let props = drawing_props(child);
        if props.is_some_and(|p| p.id == Some(id)) {
            let name = props.and_then(|p| p.name.clone());
            return Some((index.to_string(), name, first_words(child)));
        }
        if let p::GroupShapeChoiceChoice::GrpSp(g) = child
            && let Some((path, name, text)) = find_element(g, id)
        {
            return Some((format!("{index}.{path}"), name, text));
        }
    }
    None
}

/// The number and the name of `child` (`p:cNvPr`); none for an element that has none.
pub(crate) fn drawing_props(child: &p::GroupShapeChoiceChoice) -> Option<&NonVisualDrawingProps> {
    match child {
        p::GroupShapeChoiceChoice::Sp(s) => s.nv_sp_pr.as_deref()?.c_nv_pr.as_deref(),
        p::GroupShapeChoiceChoice::GrpSp(g) => g.nv_grp_sp_pr.as_deref()?.c_nv_pr.as_deref(),
        p::GroupShapeChoiceChoice::GraphicFrame(f) => {
            f.nv_graphic_frame_pr.as_deref()?.c_nv_pr.as_deref()
        }
        p::GroupShapeChoiceChoice::CxnSp(c) => c.nv_cxn_sp_pr.as_deref()?.c_nv_pr.as_deref(),
        p::GroupShapeChoiceChoice::Pic(pic) => pic.nv_pic_pr.as_deref()?.c_nv_pr.as_deref(),
        p::GroupShapeChoiceChoice::ContentPart(_) | p::GroupShapeChoiceChoice::ContentPart14(_) => {
            None
        }
    }
}

/// The first line of the words of `child`, when it has any.
pub(crate) fn first_words(child: &p::GroupShapeChoiceChoice) -> Option<String> {
    let p::GroupShapeChoiceChoice::Sp(shape) = child else {
        return None;
    };
    let words = body_text(shape.tx_body.as_deref()?);
    let first = words.lines().next().filter(|line| !line.is_empty());
    first.map(str::to_owned)
}

/// A comment marker placed over the slide: the thread a press makes active, its screen box, and
/// whether it is the stack of the comments with no place.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedMarker {
    pub thread: usize,
    pub rect: Rect2,
    pub stacked: bool,
}

/// Page px in an eighth of a point, the unit of a legacy comment's place (PowerPoint 16.114,
/// measured: 760 of them move its marker 95 points).
const LEGACY_PER_PX: f64 = 8.0 * 72.0 / 96.0;

/// The markers of the comment threads of `slide`, the slide shown in `view`, placed by the
/// slide's screen transform `t`: one bubble for each thread at its comment's place, resolved ones
/// included, in the order the pane lists them; one stack for the modern comments with no place,
/// inside the slide's top right corner, which stands for the first of them. Read from the
/// slide's own comment records only, so a frame costs as many markers as the slide has threads
/// and an edit redraws the markers of its own slide.
/// None before the canvas has drawn the slide.
#[must_use]
pub fn comment_markers(view: &DeckView, slide: &Slide, t: &PageTransform) -> Vec<PlacedMarker> {
    let Some(drawn) = view.canvas.cache().kept(&slide.key, view.slide) else {
        return Vec::new();
    };
    // The threads stand in slide order: the slide's first is found without a walk over the deck.
    let threads = &view.comments.threads;
    let first = threads.partition_point(|th| th.page < view.slide);
    if threads.get(first).is_none_or(|th| th.page != view.slide) {
        return Vec::new();
    }
    let mut placed = place_markers(slide, first, t, drawn.size());
    placed.retain(|m| m.thread < view.comments.threads.len());
    placed
}

/// The markers of `slide`'s threads, the first of them the pane's thread `first`, placed by `t`
/// on a slide `size` page px large.
fn place_markers(
    slide: &Slide,
    first: usize,
    t: &PageTransform,
    size: (f64, f64),
) -> Vec<PlacedMarker> {
    let mut placed = Vec::new();
    let mut unplaced = None;
    for (i, c) in slide.comments.iter().enumerate() {
        let at = c.pos.as_deref().and_then(|p| Some((p.x?.0, p.y?.0)));
        match at {
            Some((x, y)) => placed.push(PlacedMarker {
                thread: first + i,
                rect: CommentMarker::place(
                    t.to_screen(x as f64 / EMU_PER_PX, y as f64 / EMU_PER_PX),
                ),
                stacked: false,
            }),
            None => {
                unplaced.get_or_insert(first + i);
            }
        }
    }
    let modern = slide.comments.len();
    for (i, c) in slide.legacy_comments.iter().enumerate() {
        let Some((x, y)) = c.pos.as_deref().and_then(|p| Some((p.x?.0, p.y?.0))) else {
            continue;
        };
        placed.push(PlacedMarker {
            thread: first + modern + i,
            rect: CommentMarker::place(
                t.to_screen(x as f64 / LEGACY_PER_PX, y as f64 / LEGACY_PER_PX),
            ),
            stacked: false,
        });
    }
    if let Some(thread) = unplaced {
        let (w, h) = size;
        let page = Rect2::from_min_max(t.to_screen(0.0, 0.0), t.to_screen(w, h));
        placed.push(PlacedMarker {
            thread,
            rect: CommentMarker::stack_place(page),
            stacked: true,
        });
    }
    placed
}

/// The comments pane at the right of `layout`, when open and the deck has comments; what was
/// pressed in it. The app applies the answer: `Close`, `Previous`, `Next` and `Thread` through
/// the view state ([`DeckView::step_thread`], [`DeckView::show_thread`]).
pub fn comments_pane(
    layout: &mut WindowLayout<'_>,
    shown: &Shown,
    view: &mut DeckView,
    env: &PanelEnv<'_>,
) -> Option<CommentsAnswer> {
    if !view.comments.open || view.comments.threads.is_empty() {
        return None;
    }
    view.drew(Panel::Comments, shown);
    layout.pane(Edge::Right, COMMENTS_WIDTH, Surface::Pane, |ui| {
        comments_list(ui, shown, &mut *view, env, true, None, false)
    })
}

/// The comments pane's content without its header, drawn into `ui`, the area of a host whose
/// own header names the pane and closes it (the editor's right pane, where the pane is one tab
/// of several), when open and the deck has comments or one is being written; what was pressed in
/// it, applied as [`comments_pane`]'s answer is (a host's header answers the close). An app that
/// writes comments gives its `writer`: the pane then draws 「새 메모」 and the card of the comment
/// being written ([`DeckView::start_comment`]), and answers `NewComment`, `Post` and `Cancel`.
/// An app that edits comments (`edits`) gets the edit commands of the thread selected, which
/// answer `ResolveThread`, `ReopenThread`, `DeleteThread`, `DeleteReply` and `PostReply`; the
/// viewer, which reads comments only, passes none.
pub fn comments_body(
    ui: &mut Ui,
    shown: &Shown,
    view: &mut DeckView,
    env: &PanelEnv<'_>,
    writer: Option<CommentWriter<'_>>,
    edits: bool,
) -> Option<CommentsAnswer> {
    let writing = writer.is_some() && view.comments.draft.is_some();
    if !view.comments.open || (view.comments.threads.is_empty() && !writing) {
        return None;
    }
    view.drew(Panel::Comments, shown);
    comments_list(ui, shown, view, env, false, writer, edits)
}

/// The pane's header (when `header`), its 「이전」 · 「다음」 and the threads' cards, each placed
/// on its slide and at the element it points at.
fn comments_list(
    ui: &mut Ui,
    shown: &Shown,
    view: &mut DeckView,
    env: &PanelEnv<'_>,
    header: bool,
    writer: Option<CommentWriter<'_>>,
    edits: bool,
) -> Option<CommentsAnswer> {
    let l10n = env.l10n;
    let deck = shown.built().map(|b| b.deck.as_ref());
    let thread = |t: &Thread| {
        let number = t.page as f64 + 1.0;
        let element = t.element.and_then(|id| {
            let slide = deck?.slides.get(t.page)?;
            element_key(slide, id).and_then(|(_, name)| name)
        });
        match element {
            Some(name) => l10n.text_with(
                VIEWER_SLIDES_LOCATION,
                &Args::new().number("number", number).text("name", name),
            ),
            None => l10n.text_with(
                VIEWER_SLIDES_LOCATION_SLIDE,
                &Args::new().number("number", number),
            ),
        }
    };
    let page = |slide: usize| {
        l10n.text_with(
            VIEWER_SLIDES_LOCATION_SLIDE,
            &Args::new().number("number", slide as f64 + 1.0),
        )
    };
    let places = CommentPlaces {
        thread: &thread,
        page: &page,
    };
    comments::comments_list(ui, &mut view.comments, env, header, writer, edits, &places)
}

impl DeckView {
    /// Starts writing a comment on the slide at `slide`: the comments pane opens with the new
    /// comment's card at its top, its field taking the keyboard. A comment already being written
    /// keeps its words and moves to `slide`.
    pub fn start_comment(&mut self, slide: usize) {
        self.comments.start(slide);
    }

    /// Shows the times of the modern comments of `shown` in `zone`: every thread is read again.
    pub fn set_time_zone(&mut self, shown: &Shown, zone: TimeZone) {
        self.time_zone = ShownZone(zone);
        let source = DeckComments::of(shown, &self.time_zone);
        self.comments.rebuilt(
            source.as_ref().map(|c| c as &dyn CommentSource),
            &PartChanges::everything(),
        );
    }

    /// Ends writing the comment (posted or dropped); the words written, if any.
    pub fn end_comment(&mut self) -> Option<CommentDraft> {
        self.comments.draft.take()
    }

    /// Steps to the next thread, or the previous one, and shows it.
    pub fn step_thread(&mut self, shown: &Shown, forward: bool) {
        if let Some(i) = self.comments.step(forward) {
            self.show_thread(shown, i);
        }
    }

    /// Makes the thread `i` the active one, as a press on its marker does: its card is lit and
    /// scrolled into view; the slide stays and nothing on it is outlined (PowerPoint 16.114,
    /// measured).
    pub fn activate_thread(&mut self, i: usize) {
        if i < self.comments.threads.len() {
            self.comments.current = Some(i);
            self.comments.reveal = true;
        }
    }

    /// No thread is active any more, as a press on the slide away from the markers leaves it.
    pub fn deactivate_thread(&mut self) {
        self.comments.current = None;
    }

    /// Shows the thread `i`: its slide, and the element it points at outlined for a moment.
    pub fn show_thread(&mut self, shown: &Shown, i: usize) {
        let Some(thread) = self.comments.threads.get(i).cloned() else {
            return;
        };
        self.comments.current = Some(i);
        self.slide = thread.page;
        self.comments.flash = thread
            .element
            .and_then(|id| self.element_box(shown, thread.page, id))
            .map(|r| (thread.page, r, None));
    }

    /// The box the element of the slide at `slide` whose `p:cNvPr` id is `id` covers.
    fn element_box(&mut self, shown: &Shown, slide: usize, id: i64) -> Option<Rect> {
        let deck = Arc::clone(&shown.built()?.deck);
        let (key, _) = element_key(deck.slides.get(slide)?, id)?;
        let Some(Ok(fonts)) = shown.deck_fonts() else {
            return None;
        };
        let options = fonts.options();
        let drawn: Arc<DrawnSlide> = self.canvas.cache_mut().drawn(&deck, slide, &options).ok()?;
        drawn.element_box(&key).and_then(|b| b.rect)
    }

    /// Starts the outline's time on its first frame at `now` and lets it go when its time
    /// passes, asking `ctx` for the frame that does; whether it was let go, which takes its mark
    /// off the slide ([`DeckView::mark`]).
    pub fn follow_flash(&mut self, now: f64, ctx: &Context) -> bool {
        self.comments.follow_flash(now, ctx)
    }

    /// Marks on the canvas, in the selection colour of `theme`, the find's hits on the slide
    /// shown, the current one outlined, and the element a comment points at; a show (`show`)
    /// marks none.
    pub fn mark(&mut self, theme: Theme, show: bool) {
        let mut marks: Vec<Highlight> = Vec::new();
        if !show {
            marks = self.slide_marks(theme);
            if let Some(flash) = self.comments.flash_on(self.slide) {
                marks.push(element_mark(theme, flash));
            }
        }
        self.canvas.highlights = marks;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_decks::{deck, least};
    use typecore_model::schema::a;
    use typecore_ooxml::Emu;

    /// A deck whose slide holds a modern and a legacy comment of each of `count` authors, the
    /// last author's first; each id has a second author, and one comment names none there is.
    fn commented(count: i64) -> Deck {
        let mut deck = deck(r#"    <Slide layout="l" key="a" />"#);
        for name in ["first", "second"] {
            deck.authors.extend((0..count).map(|id| p188::Author {
                id: Some(format!("{{{id}}}")),
                name: Some(format!("{name} {id}")),
                ..Default::default()
            }));
            let legacy = (0..count).map(|id| p::CommentAuthor {
                id: Some(id),
                name: Some(format!("{name} {id}")),
                ..Default::default()
            });
            deck.legacy_authors.extend(legacy);
        }
        let slide = Arc::make_mut(&mut deck.slides[0]);
        slide.comments = (0..=count)
            .rev()
            .map(|id| p188::Comment {
                author_id: Some(format!("{{{id}}}")),
                ..Default::default()
            })
            .collect();
        slide.legacy_comments = (0..=count)
            .rev()
            .map(|id| p::Comment {
                author_id: Some(id),
                ..Default::default()
            })
            .collect();
        deck
    }

    #[test]
    fn a_comment_names_the_first_author_of_its_id() {
        let deck = commented(12);
        let threads = slide_threads(&deck, &Authors::default(), &TimeZone::UTC, 0);
        let named: Vec<Option<String>> = threads.into_iter().map(|t| t.comment.author).collect();
        let each = [None]
            .into_iter()
            .chain((0..12).rev().map(|id| Some(format!("first {id}"))));
        assert_eq!(named, each.clone().chain(each).collect::<Vec<_>>());
    }

    /// The times of a slide's threads read, for 1, 4 and 16 times as many comments and authors:
    /// the last takes 16 times the first where each comment costs the same, and 256 times where
    /// each looks at every author.
    #[test]
    fn the_threads_of_a_slide_cost_in_proportion_to_its_comments() {
        let times = [250, 1_000, 4_000].map(|count| {
            let deck = commented(count);
            least(5, || {
                let threads = slide_threads(&deck, &Authors::default(), &TimeZone::UTC, 0);
                assert!(threads.len() > 500);
            })
        });
        let grown = times[2].as_secs_f64() / times[0].as_secs_f64();
        assert!(grown < 64.0, "{grown:.0} times, {times:?}");
    }

    #[test]
    fn a_modern_comments_time_in_utc_is_shown_in_the_zone() {
        let seoul = TimeZone::fixed(jiff::tz::offset(9));
        let expected = parse_date_time("2026-10-01T18:00:00");
        assert!(expected.is_some());
        for written in [
            "2026-10-01T09:00:00",
            "2026-10-01T09:00:00.000",
            "2026-10-01T09:00:00Z",
        ] {
            assert_eq!(shown_date_time(written, &seoul), expected, "{written}");
        }
        assert_eq!(
            shown_date_time("2026-10-01T09:00:00", &TimeZone::UTC),
            parse_date_time("2026-10-01T09:00:00")
        );
        assert_eq!(shown_date_time("어제", &seoul), None);
    }

    fn point(x: i64, y: i64) -> Option<Box<a::Point2D>> {
        Some(Box::new(a::Point2D {
            x: Some(Emu(x)),
            y: Some(Emu(y)),
            ..Default::default()
        }))
    }

    /// A slide with a modern comment at (1 in, 1 in), a legacy one at (40, 40) in eighths of a
    /// point, and two modern comments with no place.
    fn slide() -> Slide {
        Slide {
            comments: vec![
                p188::Comment::default(),
                p188::Comment {
                    pos: point(914_400, 914_400),
                    ..Default::default()
                },
                p188::Comment::default(),
            ],
            legacy_comments: vec![p::Comment {
                pos: point(40, 40),
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn a_marker_stands_by_its_comments_place_at_the_same_screen_size_at_every_zoom() {
        let first = 4;
        for scale in [0.5, 1.0, 2.0] {
            let t = PageTransform {
                origin: egui::pos2(100.0, 50.0),
                scale,
            };
            let placed = place_markers(&slide(), first, &t, (1280.0, 720.0));
            let modern = placed.iter().find(|m| m.thread == first + 1);
            let at = t.to_screen(96.0, 96.0);
            assert_eq!(
                modern.map(|m| m.rect),
                Some(CommentMarker::place(at)),
                "{scale}"
            );
            let legacy = placed.iter().find(|m| m.thread == first + 3);
            // 40 eighths of a point are 5 points, 6.67 page px.
            let at = t.to_screen(40.0 / LEGACY_PER_PX, 40.0 / LEGACY_PER_PX);
            assert_eq!(legacy.map(|m| m.rect), Some(CommentMarker::place(at)));
            assert_eq!(
                legacy.map(|m| m.rect.size()),
                Some(CommentMarker::size(false))
            );
            let stack: Vec<_> = placed.iter().filter(|m| m.stacked).collect();
            assert_eq!(stack.len(), 1, "one stack for the comments with no place");
            assert_eq!(
                stack[0].thread, first,
                "the stack stands for the first of them"
            );
            let page = egui::Rect::from_min_max(t.to_screen(0.0, 0.0), t.to_screen(1280.0, 720.0));
            assert_eq!(stack[0].rect, CommentMarker::stack_place(page));
            assert_eq!(placed.len(), 3);
        }
    }

    #[test]
    fn a_marker_box_is_left_of_its_place_and_its_tip_below_it() {
        let r = CommentMarker::place(egui::pos2(200.0, 100.0));
        assert_eq!(r.min.x, 200.0 - crate::tokens::comments::PLACE_LEFT);
        assert_eq!(r.max.y, 100.0 + crate::tokens::comments::PLACE_BELOW);
        let s = CommentMarker::stack_place(egui::Rect::from_min_max(
            egui::pos2(0.0, 0.0),
            egui::pos2(960.0, 540.0),
        ));
        assert_eq!(s.max.x, 960.0 - crate::tokens::comments::STACK_INSET);
        assert_eq!(s.min.y, 0.0);
    }

    #[test]
    fn a_moniker_list_names_the_element_after_the_document_and_the_slide() {
        let list = [
            r#"<pc:docMk xmlns:pc="urn:pc"/>"#,
            r#"<pc:sldMk xmlns:pc="urn:pc" cId="0" sldId="256"/>"#,
            r#"<ac:spMk xmlns:ac="urn:ac" id="7" creationId="{A1}"/>"#,
        ];
        assert_eq!(element_id(list.into_iter()), Some(7));
        assert_eq!(element_id([list[0], list[1]].into_iter()), None);
        assert_eq!(attribute(r#"ac:spMk cId="3" id="12""#, "id"), Some("12"));
    }
}
