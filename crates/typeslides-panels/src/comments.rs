//! The comments of a presentation (viewer.md 「메모 창」, D5, 「공용 패널」): the deck's comment
//! threads in slide order, read from its modern comments (`p188`, with their replies and status)
//! and its legacy comments, which a TSX deck and an imported PPTX alike carry; the element a
//! thread points at; and the comments pane over the shared panels' pane
//! ([`typecore_panels::comments`]), with the slide places of its cards. A thread pressed shows its
//! slide and outlines the element it points at for a moment.
//!
//! What one edit does through the pane: the build that carries it reads again only the threads of
//! the slides it changed (`CommentsPane::rebuilt` through [`DeckView::rebuilt`]); the other
//! slides' threads are kept and renumbered.
//!
//! Bound: one thread for each comment of the build shown, read again when a build changes the
//! slides holding them; the outline is one box, released when its time passes.

use std::sync::Arc;

use egui::{Context, Theme, Ui};
use jiff::civil::DateTime as CivilDateTime;
use jiff::tz::TimeZone;
use typecore_canvas::Highlight;
use typecore_draw::{NodeKey, Rect};
use typecore_l10n::{Args, DateTime, parse_date_time};
use typecore_look::tokens::window::COMMENTS_WIDTH;
use typecore_look::widgets::{Edge, Surface, WindowLayout};
use typeslides_canvas::DrawnSlide;
use typeslides_doc::body_text;
use typeslides_model::deck::{Deck, Slide};
use typeslides_model::schema::{p, p188};

use crate::SlidesShownOf;
use crate::keys::{VIEWER_SLIDES_LOCATION, VIEWER_SLIDES_LOCATION_SLIDE};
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

/// The deck's comment threads, slide by slide, each slide's modern comments before its legacy
/// ones, each in the order the slide holds them; the times of the modern ones in `zone`.
#[must_use]
pub fn threads(deck: &Deck, zone: &TimeZone) -> Vec<Thread> {
    comments::threads(&DeckComments { deck, zone })
}

/// The time zone the comments pane shows a modern comment's time in: the system's unless set
/// ([`DeckView::set_time_zone`]).
#[derive(Clone, Debug)]
pub struct ShownZone(pub TimeZone);

impl Default for ShownZone {
    fn default() -> Self {
        Self(TimeZone::system())
    }
}

/// A deck as the shared pane reads its comment threads: its slides, by their keys, the times of
/// their modern comments shown in `zone`.
pub struct DeckComments<'d> {
    pub deck: &'d Deck,
    pub zone: &'d TimeZone,
}

impl CommentSource for DeckComments<'_> {
    fn kind(&self) -> PartKind {
        SLIDE
    }

    fn keys(&self) -> Vec<&str> {
        self.deck.slides.iter().map(|s| s.key.as_str()).collect()
    }

    fn threads_of(&self, page: usize) -> Vec<Thread> {
        slide_threads(self.deck, self.zone, page)
    }
}

/// The comment threads of the slide at `index`, its modern comments before its legacy ones.
fn slide_threads(deck: &Deck, zone: &TimeZone, index: usize) -> Vec<Thread> {
    let Some(slide) = deck.slides.get(index) else {
        return Vec::new();
    };
    let modern = slide
        .comments
        .iter()
        .map(|c| modern_thread(deck, zone, index, c));
    let legacy = slide
        .legacy_comments
        .iter()
        .map(|c| legacy_thread(deck, index, c));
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
fn modern_thread(deck: &Deck, zone: &TimeZone, slide: usize, c: &p188::Comment) -> Thread {
    let note = |author_id: Option<&String>, created: Option<&String>, body: Option<&_>| {
        let author =
            author_id.and_then(|id| deck.authors.iter().find(|a| a.id.as_ref() == Some(id)));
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
        .to_zoned(TimeZone::UTC)
        .ok()?
        .with_time_zone(zone.clone());
    parse_date_time(&local.datetime().strftime("%Y-%m-%dT%H:%M:%S").to_string())
}

/// A legacy comment's thread: no replies, never resolved, pointing at a place, not an element.
fn legacy_thread(deck: &Deck, slide: usize, c: &p::Comment) -> Thread {
    let author = c
        .author_id
        .and_then(|id| deck.legacy_authors.iter().find(|a| a.id == Some(id)));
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
        let props = match child {
            p::GroupShapeChoiceChoice::Sp(s) => {
                s.nv_sp_pr.as_deref().and_then(|n| n.c_nv_pr.as_deref())
            }
            p::GroupShapeChoiceChoice::GrpSp(g) => {
                g.nv_grp_sp_pr.as_deref().and_then(|n| n.c_nv_pr.as_deref())
            }
            p::GroupShapeChoiceChoice::GraphicFrame(f) => f
                .nv_graphic_frame_pr
                .as_deref()
                .and_then(|n| n.c_nv_pr.as_deref()),
            p::GroupShapeChoiceChoice::CxnSp(c) => {
                c.nv_cxn_sp_pr.as_deref().and_then(|n| n.c_nv_pr.as_deref())
            }
            p::GroupShapeChoiceChoice::Pic(pic) => {
                pic.nv_pic_pr.as_deref().and_then(|n| n.c_nv_pr.as_deref())
            }
            p::GroupShapeChoiceChoice::ContentPart(_)
            | p::GroupShapeChoiceChoice::ContentPart14(_) => None,
        };
        if props.is_some_and(|p| p.id == Some(id)) {
            let text = match child {
                p::GroupShapeChoiceChoice::Sp(s) => s
                    .tx_body
                    .as_deref()
                    .map(body_text)
                    .and_then(|t| t.lines().next().map(str::to_owned))
                    .filter(|t| !t.is_empty()),
                _ => None,
            };
            return Some((index.to_string(), props.and_then(|p| p.name.clone()), text));
        }
        if let p::GroupShapeChoiceChoice::GrpSp(g) = child
            && let Some((path, name, text)) = find_element(g, id)
        {
            return Some((format!("{index}.{path}"), name, text));
        }
    }
    None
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
        let deck = shown.built().map(|b| b.deck.as_ref());
        let source = deck.map(|deck| DeckComments {
            deck,
            zone: &self.time_zone.0,
        });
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
