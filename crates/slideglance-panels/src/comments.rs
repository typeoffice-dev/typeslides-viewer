//! The comments pane (viewer.md 「메모 창」, D5, 「공용 패널」): the deck's comment threads in slide
//! order, read only, with their authors, dates, anchored elements, text and replies. A thread pressed shows
//! its slide and outlines the element it points at for a moment. The threads are read from the
//! deck's modern comments (`p188`, with their replies and status) and its legacy comments, which
//! a TSX deck and an imported PPTX alike carry.
//!
//! What one edit does through the pane: the build that carries it reads again only the threads of
//! the slides it changed ([`CommentsPane::rebuilt`] through [`DeckView::rebuilt`]); the other
//! slides' threads are kept and renumbered.
//!
//! Bound: one thread for each comment of the build shown, read again when a build changes the
//! slides holding them; the outline is one box, released when its time passes.

use std::collections::BTreeMap;
use std::mem;
use std::sync::Arc;
use std::time::Duration;

use egui::{Context, Theme, Ui};
use slideglance_canvas::DrawnSlide;
use slideglance_doc::body_text;
use slideglance_draw::{NodeKey, Rect};
use slideglance_model::deck::{Deck, Slide};
use slideglance_model::schema::{p, p188};
use typecore_canvas::Highlight;
use typecore_l10n::{Args, DateTime, Localizer, parse_date_time};
use typecore_look::tokens::window::COMMENTS_WIDTH;
use typecore_look::widgets::{Edge, Surface, WindowLayout};

use crate::SlidesShownOf;
use crate::keys::{VIEWER_SLIDES_LOCATION, VIEWER_SLIDES_LOCATION_SLIDE};
use crate::{DeckView, Panel};
use slideglance_registry::kinds::SLIDE;
use typecore_canvas::Answers;
use typecore_panels::PanelEnv;
use typecore_panels::keys::{
    VIEWER_COMMENTS_AUTHOR_UNKNOWN, VIEWER_COMMENTS_CLOSE, VIEWER_COMMENTS_NEXT,
    VIEWER_COMMENTS_PANE_NAME, VIEWER_COMMENTS_PREVIOUS, VIEWER_COMMENTS_RESOLVED,
};
use typecore_panels::keys::{
    VIEWER_COMMENTS_CANCEL, VIEWER_COMMENTS_FIELD, VIEWER_COMMENTS_NEW, VIEWER_COMMENTS_POST,
};
use typecore_panels::shown::Shown;
use typecore_panels::widgets::{
    CommentWriting, CommentsAnswer, CommentsList, DraftCard, ThreadCard, element_mark,
};
use typecore_registry::part::PartChanges;

/// How long the element a thread points at stays outlined after the thread is pressed, in
/// seconds of egui's input time.
pub const FLASH_SECONDS: f64 = 1.5;

/// One comment or reply as the pane shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    /// Its author's name, `None` when the deck names no author for it.
    pub author: Option<String>,
    /// Its author's initials.
    pub initials: Option<String>,
    /// When it was written, as the deck writes it.
    pub date: Option<DateTime>,
    /// Its text.
    pub text: String,
}

/// One comment thread of a slide.
#[derive(Clone, Debug, PartialEq)]
pub struct Thread {
    /// The slide, from 0.
    pub slide: usize,
    /// The key of the slide, which a build keeps the thread by.
    pub key: String,
    /// The comment opening the thread.
    pub comment: Note,
    /// The replies, in the order written.
    pub replies: Vec<Note>,
    /// Whether the thread is resolved (or closed): folded and dimmed.
    pub resolved: bool,
    /// The `p:cNvPr` id of the element the comment points at, if it points at one.
    pub element: Option<i64>,
}

/// The deck's comment threads, slide by slide, each slide's modern comments before its legacy
/// ones, each in the order the slide holds them.
#[must_use]
pub fn threads(deck: &Deck) -> Vec<Thread> {
    (0..deck.slides.len())
        .flat_map(|index| slide_threads(deck, index))
        .collect()
}

/// The comment threads of the slide at `index`, its modern comments before its legacy ones.
fn slide_threads(deck: &Deck, index: usize) -> Vec<Thread> {
    let Some(slide) = deck.slides.get(index) else {
        return Vec::new();
    };
    let modern = slide.comments.iter().map(|c| modern_thread(deck, index, c));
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
fn modern_thread(deck: &Deck, slide: usize, c: &p188::Comment) -> Thread {
    let note = |author_id: Option<&String>, created: Option<&String>, body: Option<&_>| {
        let author =
            author_id.and_then(|id| deck.authors.iter().find(|a| a.id.as_ref() == Some(id)));
        Note {
            author: author.and_then(|a| a.name.clone()),
            initials: author.and_then(|a| a.initials.clone()),
            date: created.and_then(|d| parse_date_time(d)),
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
        slide,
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

/// A legacy comment's thread: no replies, never resolved, pointing at a place, not an element.
fn legacy_thread(deck: &Deck, slide: usize, c: &p::Comment) -> Thread {
    let author = c
        .author_id
        .and_then(|id| deck.legacy_authors.iter().find(|a| a.id == Some(id)));
    Thread {
        slide,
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
/// key, then the element's index in each group down to it (`slideglance_render`'s shape tree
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

/// What the comments pane keeps between frames.
#[derive(Debug, Default)]
pub struct CommentsPane {
    /// Whether the pane is open (the status bar's 「메모」 on).
    pub open: bool,
    /// The threads of the build shown.
    pub threads: Vec<Thread>,
    /// The thread last pressed or stepped to.
    pub current: Option<usize>,
    /// The element outlined on its slide, by the slide's key, until this input time.
    pub flash: Option<(usize, Rect, Option<f64>)>,
    /// The comment being written, in an app that writes comments.
    pub draft: Option<CommentDraft>,
}

/// A comment being written: the slide it goes on, its words so far, and whether its field takes
/// the keyboard at the next frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommentDraft {
    pub slide: usize,
    pub text: String,
    pub focus: bool,
}

/// Who writes the comments of an app that writes them: the author a new comment's card names.
#[derive(Clone, Copy, Debug)]
pub struct CommentWriter<'a> {
    pub author: &'a str,
    pub initials: Option<&'a str>,
}

impl CommentsPane {
    /// The box outlined on the slide at `slide`, if any.
    #[must_use]
    pub fn flash_on(&self, slide: usize) -> Option<Rect> {
        self.flash
            .as_ref()
            .filter(|(s, _, _)| *s == slide)
            .map(|(_, r, _)| *r)
    }

    /// After a build that changed `changes`: the threads of the slides it changed are read again
    /// from `deck`, the others kept, renumbered to where their slides stand now.
    pub fn rebuilt(&mut self, deck: Option<&Deck>, changes: &PartChanges) {
        let Some(deck) = deck else {
            *self = CommentsPane {
                open: self.open,
                draft: self.draft.take(),
                ..CommentsPane::default()
            };
            return;
        };
        if changes.all {
            self.threads = threads(deck);
        } else if !changes.is_empty() {
            let mut kept: BTreeMap<String, Vec<Thread>> = BTreeMap::new();
            for t in mem::take(&mut self.threads) {
                kept.entry(t.key.clone()).or_default().push(t);
            }
            for (index, slide) in deck.slides.iter().enumerate() {
                match changes.contains(SLIDE, &slide.key) {
                    true => self.threads.extend(slide_threads(deck, index)),
                    false => {
                        self.threads
                            .extend(kept.remove(&slide.key).into_iter().flatten().map(|mut t| {
                                t.slide = index;
                                t
                            }))
                    }
                }
            }
        } else {
            return;
        }
        self.current = self.current.filter(|i| *i < self.threads.len());
        self.flash = None;
    }
}

/// The name a note's author is shown by: as the deck writes it, or the line for an author the
/// deck does not name.
fn author_name(l10n: &Localizer, note: &Note) -> String {
    match &note.author {
        Some(name) => name.clone(),
        None => l10n
            .text(VIEWER_COMMENTS_AUTHOR_UNKNOWN)
            .as_str()
            .to_owned(),
    }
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
        comments_list(ui, shown, &mut *view, env, true, None)
    })
}

/// The comments pane's content without its header, drawn into `ui`, the area of a host whose
/// own header names the pane and closes it (the editor's right pane, where the pane is one tab
/// of several), when open and the deck has comments or one is being written; what was pressed in
/// it, applied as [`comments_pane`]'s answer is (a host's header answers the close). An app that
/// writes comments gives its `writer`: the pane then draws 「새 메모」 and the card of the comment
/// being written ([`DeckView::start_comment`]), and answers `NewComment`, `Post` and `Cancel`.
pub fn comments_body(
    ui: &mut Ui,
    shown: &Shown,
    view: &mut DeckView,
    env: &PanelEnv<'_>,
    writer: Option<CommentWriter<'_>>,
) -> Option<CommentsAnswer> {
    let writing = writer.is_some() && view.comments.draft.is_some();
    if !view.comments.open || (view.comments.threads.is_empty() && !writing) {
        return None;
    }
    view.drew(Panel::Comments, shown);
    comments_list(ui, shown, view, env, false, writer)
}

/// The pane's header (when `header`), its 「이전」 · 「다음」 and the threads' cards.
fn comments_list(
    ui: &mut Ui,
    shown: &Shown,
    view: &mut DeckView,
    env: &PanelEnv<'_>,
    header: bool,
    writer: Option<CommentWriter<'_>>,
) -> Option<CommentsAnswer> {
    let l10n = env.l10n;
    let deck = shown.built().map(|b| b.deck.as_ref());
    let cards: Vec<ThreadCard> = view
        .comments
        .threads
        .iter()
        .map(|t| {
            let number = t.slide as f64 + 1.0;
            let element = t.element.and_then(|id| {
                let slide = deck?.slides.get(t.slide)?;
                element_key(slide, id).and_then(|(_, name)| name)
            });
            let place = match element {
                Some(name) => l10n.text_with(
                    VIEWER_SLIDES_LOCATION,
                    &Args::new().number("number", number).text("name", name),
                ),
                None => l10n.text_with(
                    VIEWER_SLIDES_LOCATION_SLIDE,
                    &Args::new().number("number", number),
                ),
            };
            let date = |note: &Note| note.date.as_ref().map(|d| l10n.date_time(d));
            let mut when = date(&t.comment);
            if t.resolved {
                when = Some(l10n.text_with(
                    VIEWER_COMMENTS_RESOLVED,
                    &Args::new().text(
                        "date",
                        when.map(|w| w.as_str().to_owned()).unwrap_or_default(),
                    ),
                ));
            }
            ThreadCard {
                author: author_name(l10n, &t.comment),
                initials: t.comment.initials.clone(),
                when,
                place,
                text: t.comment.text.clone(),
                replies: t
                    .replies
                    .iter()
                    .map(|r| (author_name(l10n, r), date(r), r.text.clone()))
                    .collect(),
                resolved: t.resolved,
            }
        })
        .collect();
    let current = view.comments.current;
    let mut list = CommentsList::new(
        env.look,
        l10n.text(VIEWER_COMMENTS_PANE_NAME),
        l10n.text(VIEWER_COMMENTS_CLOSE),
        [
            l10n.text(VIEWER_COMMENTS_PREVIOUS),
            l10n.text(VIEWER_COMMENTS_NEXT),
        ],
        &cards,
        current,
    );
    if let Some(writer) = writer {
        let draft = view.comments.draft.as_mut().map(|d| DraftCard {
            author: writer.author.to_owned(),
            initials: writer.initials.map(str::to_owned),
            place: l10n.text_with(
                VIEWER_SLIDES_LOCATION_SLIDE,
                &Args::new().number("number", d.slide as f64 + 1.0),
            ),
            text: &mut d.text,
            field: l10n.text(VIEWER_COMMENTS_FIELD),
            post: l10n.text(VIEWER_COMMENTS_POST),
            cancel: l10n.text(VIEWER_COMMENTS_CANCEL),
            focus: mem::take(&mut d.focus),
        });
        list = list.writing(CommentWriting {
            new_comment: l10n.text(VIEWER_COMMENTS_NEW),
            draft,
        });
    }
    match header {
        true => list.show(ui),
        false => list.headless().show(ui),
    }
}

impl DeckView {
    /// Starts writing a comment on the slide at `slide`: the comments pane opens with the new
    /// comment's card at its top, its field taking the keyboard. A comment already being written
    /// keeps its words and moves to `slide`.
    pub fn start_comment(&mut self, slide: usize) {
        self.comments.open = true;
        let draft = self
            .comments
            .draft
            .get_or_insert_with(CommentDraft::default);
        draft.slide = slide;
        draft.focus = true;
    }

    /// Ends writing the comment (posted or dropped); the words written, if any.
    pub fn end_comment(&mut self) -> Option<CommentDraft> {
        self.comments.draft.take()
    }

    /// Steps to the next thread, or the previous one, and shows it.
    pub fn step_thread(&mut self, shown: &Shown, forward: bool) {
        let n = self.comments.threads.len();
        if n == 0 {
            return;
        }
        let i = match (self.comments.current, forward) {
            (None, _) => 0,
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
        };
        self.show_thread(shown, i);
    }

    /// Shows the thread `i`: its slide, and the element it points at outlined for a moment.
    pub fn show_thread(&mut self, shown: &Shown, i: usize) {
        let Some(thread) = self.comments.threads.get(i).cloned() else {
            return;
        };
        self.comments.current = Some(i);
        self.slide = thread.slide;
        self.comments.flash = thread
            .element
            .and_then(|id| self.element_box(shown, thread.slide, id))
            .map(|r| (thread.slide, r, None));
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
        let Some((_, _, until)) = &mut self.comments.flash else {
            return false;
        };
        let until = *until.get_or_insert(now + FLASH_SECONDS);
        if now >= until {
            self.comments.flash = None;
            true
        } else {
            ctx.request_repaint_after(Duration::from_secs_f64(until - now));
            false
        }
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
