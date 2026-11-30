//! The comments pane (viewer.md 「메모 창」, D5, 「공용 패널」): a document's comment threads in
//! page order, with their authors, dates, anchored elements, text and replies, and the comment
//! being written in an app that writes comments. The product reads the threads of a page from its
//! document ([`CommentSource`]); a thread pressed shows its page and outlines the element it
//! points at for a moment.
//!
//! What one edit does through the pane: the build that carries it reads again only the threads of
//! the parts it changed ([`CommentsPane::rebuilt`]); the other pages' threads are kept and
//! renumbered.
//!
//! Bound: one thread for each comment of the build shown, read again when a build changes the
//! parts holding them; the outline is one box, released when its time passes.

use std::collections::BTreeMap;
use std::mem;
use std::time::Duration;

use egui::{Context, Ui};
use slideglance_draw::Rect;
use typecore_l10n::{Args, DateTime, Localizer, ScreenText};
use typecore_registry::part::{PartChanges, PartKind};

use crate::PanelEnv;
use crate::keys::{
    VIEWER_COMMENTS_AUTHOR_UNKNOWN, VIEWER_COMMENTS_CANCEL, VIEWER_COMMENTS_CLOSE,
    VIEWER_COMMENTS_FIELD, VIEWER_COMMENTS_NEW, VIEWER_COMMENTS_NEXT, VIEWER_COMMENTS_PANE_NAME,
    VIEWER_COMMENTS_POST, VIEWER_COMMENTS_PREVIOUS, VIEWER_COMMENTS_RESOLVED,
};
use crate::widgets::{CommentWriting, CommentsAnswer, CommentsList, DraftCard, ThreadCard};

/// How long the element a thread points at stays outlined after the thread is pressed, in
/// seconds of egui's input time.
pub const FLASH_SECONDS: f64 = 1.5;

/// One comment or reply as the pane shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    /// Its author's name, `None` when the document names no author for it.
    pub author: Option<String>,
    /// Its author's initials.
    pub initials: Option<String>,
    /// When it was written, as the document writes it.
    pub date: Option<DateTime>,
    /// Its text.
    pub text: String,
}

/// One comment thread of a page.
#[derive(Clone, Debug, PartialEq)]
pub struct Thread {
    /// The page, from 0.
    pub page: usize,
    /// The key of the page's part, which a build keeps the thread by.
    pub key: String,
    /// The comment opening the thread.
    pub comment: Note,
    /// The replies, in the order written.
    pub replies: Vec<Note>,
    /// Whether the thread is resolved (or closed): folded and dimmed.
    pub resolved: bool,
    /// The document's id of the element the comment points at, if it points at one.
    pub element: Option<i64>,
}

/// Where the pane reads a document's comment threads: its pages, in order, by their parts' keys,
/// and the threads of each.
pub trait CommentSource {
    /// The kind of the parts the pages are built as.
    fn kind(&self) -> PartKind;

    /// The keys of the pages' parts, in page order.
    fn keys(&self) -> Vec<&str>;

    /// The comment threads of the page at `page`, in the order the document holds them.
    fn threads_of(&self, page: usize) -> Vec<Thread>;
}

/// The comment threads of every page of `source`, page by page.
#[must_use]
pub fn threads(source: &dyn CommentSource) -> Vec<Thread> {
    (0..source.keys().len())
        .flat_map(|page| source.threads_of(page))
        .collect()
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
    /// The element outlined on its page, and the input time it goes at.
    pub flash: Option<(usize, Rect, Option<f64>)>,
    /// The comment being written, in an app that writes comments.
    pub draft: Option<CommentDraft>,
}

/// A comment being written: the page it goes on, its words so far, and whether its field takes
/// the keyboard at the next frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommentDraft {
    pub page: usize,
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
    /// The box outlined on the page at `page`, if any.
    #[must_use]
    pub fn flash_on(&self, page: usize) -> Option<Rect> {
        self.flash
            .as_ref()
            .filter(|(p, _, _)| *p == page)
            .map(|(_, r, _)| *r)
    }

    /// After a build that changed `changes`: the threads of the pages it changed are read again
    /// from `source`, the others kept, renumbered to where their pages stand now.
    pub fn rebuilt(&mut self, source: Option<&dyn CommentSource>, changes: &PartChanges) {
        let Some(source) = source else {
            *self = CommentsPane {
                open: self.open,
                draft: self.draft.take(),
                ..CommentsPane::default()
            };
            return;
        };
        if changes.all {
            self.threads = threads(source);
        } else if !changes.is_empty() {
            let kind = source.kind();
            let mut kept: BTreeMap<String, Vec<Thread>> = BTreeMap::new();
            for t in mem::take(&mut self.threads) {
                kept.entry(t.key.clone()).or_default().push(t);
            }
            for (page, key) in source.keys().into_iter().enumerate() {
                match changes.contains(kind, key) {
                    true => self.threads.extend(source.threads_of(page)),
                    false => self
                        .threads
                        .extend(kept.remove(key).into_iter().flatten().map(|mut t| {
                            t.page = page;
                            t
                        })),
                }
            }
        } else {
            return;
        }
        self.current = self.current.filter(|i| *i < self.threads.len());
        self.flash = None;
    }

    /// Starts writing a comment on the page at `page`: the pane opens with the new comment's
    /// card at its top, its field taking the keyboard. A comment already being written keeps its
    /// words and moves to `page`.
    pub fn start(&mut self, page: usize) {
        self.open = true;
        let draft = self.draft.get_or_insert_with(CommentDraft::default);
        draft.page = page;
        draft.focus = true;
    }

    /// The thread after the one last shown, or the one before it; `None` without threads.
    #[must_use]
    pub fn step(&self, forward: bool) -> Option<usize> {
        let n = self.threads.len();
        if n == 0 {
            return None;
        }
        Some(match (self.current, forward) {
            (None, _) => 0,
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
        })
    }

    /// Starts the outline's time on its first frame at `now` and lets it go when its time
    /// passes, asking `ctx` for the frame that does; whether it was let go.
    pub fn follow_flash(&mut self, now: f64, ctx: &Context) -> bool {
        let Some((_, _, until)) = &mut self.flash else {
            return false;
        };
        let until = *until.get_or_insert(now + FLASH_SECONDS);
        if now >= until {
            self.flash = None;
            true
        } else {
            ctx.request_repaint_after(Duration::from_secs_f64(until - now));
            false
        }
    }
}

/// The name a note's author is shown by: as the document writes it, or the line for an author
/// the document does not name.
fn author_name(l10n: &Localizer, note: &Note) -> String {
    match &note.author {
        Some(name) => name.clone(),
        None => l10n
            .text(VIEWER_COMMENTS_AUTHOR_UNKNOWN)
            .as_str()
            .to_owned(),
    }
}

/// Where the product says a thread and a comment being written stand, in its words.
pub struct CommentPlaces<'p> {
    /// Where a thread stands: its page and the element it points at.
    pub thread: &'p dyn Fn(&Thread) -> ScreenText,
    /// Where the comment being written on a page goes.
    pub page: &'p dyn Fn(usize) -> ScreenText,
}

/// The pane's header (when `header`), its 「이전」 · 「다음」 and the threads' cards, and, for an
/// app that writes comments (`writer`), 「새 메모」 and the card of the comment being written;
/// what was pressed.
pub fn comments_list(
    ui: &mut Ui,
    pane: &mut CommentsPane,
    env: &PanelEnv<'_>,
    header: bool,
    writer: Option<CommentWriter<'_>>,
    places: &CommentPlaces<'_>,
) -> Option<CommentsAnswer> {
    let l10n = env.l10n;
    let cards: Vec<ThreadCard> = pane
        .threads
        .iter()
        .map(|t| {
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
                place: (places.thread)(t),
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
    let mut list = CommentsList::new(
        env.look,
        l10n.text(VIEWER_COMMENTS_PANE_NAME),
        l10n.text(VIEWER_COMMENTS_CLOSE),
        [
            l10n.text(VIEWER_COMMENTS_PREVIOUS),
            l10n.text(VIEWER_COMMENTS_NEXT),
        ],
        &cards,
        pane.current,
    );
    if let Some(writer) = writer {
        let draft = pane.draft.as_mut().map(|d| DraftCard {
            author: writer.author.to_owned(),
            initials: writer.initials.map(str::to_owned),
            place: (places.page)(d.page),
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
