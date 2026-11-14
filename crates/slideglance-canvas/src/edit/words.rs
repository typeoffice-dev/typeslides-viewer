//! The words of the element being edited: where the caret is, what is selected and what an
//! input method is composing, and the edits a key, typed text or a composition asks for.
//!
//! Every place, move and range is answered by the body `slideglance-text` laid out
//! (`slideglance_text::editing::Placed`, read through `SlideText::body`): a press picks a place
//! with `hit`, an arrow key moves by the unit and the heading the body's writing gives it
//! (`Writing::arrow`), Backspace and Delete take the grapheme `move_caret` steps over. Edit
//! mode counts places only to put the caret after the text it asked to write, so the caret
//! stands there when the slide comes back built.
//!
//! A composition is committed with the texts it showed on its way ([`Steps`]): PowerPoint's
//! undo takes a Hangul composition back one of them at a time, and the owner of the deck
//! records one step of its history for each.

use std::ops::Range;

use egui::{Event, ImeEvent, Key, Modifiers};
use slideglance_draw::NodeKey;
use slideglance_font::is_hangul_codepoint;
use slideglance_text::editing::{
    Arrow, ArrowModifier, Cursor, Heading, Placed, TextPos, TextSpan, Unit,
};

use super::{Editing, Intent, linked};

/// What an input method is composing: the text it asks to show in place of the selection, and
/// the clause being converted (character offsets into `text`). The words themselves are not
/// changed: the composition is an overlay until it is committed.
#[derive(Clone, Debug, PartialEq)]
pub struct Composition {
    pub text: String,
    pub active: Option<Range<usize>>,
}

/// How an input method composed the text of an [`Intent::Replace`], for the step or steps the
/// owner of the deck records of it. A Hangul composition is taken back one text at a time, as
/// PowerPoint does (after 한글 and a space, undo gives 한글, 한그, 한ㄱ, 한, 하); the
/// composition of another script is one step (viewer.md 「입력기 조합」 「실행 취소 단위」).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Steps {
    /// The texts the composition showed before the committed one, oldest first, each a step
    /// of its own: those of a Hangul composition. Empty for a composition that is one step.
    pub texts: Vec<String>,
    /// The first text was made by the key that committed the composition before this one and
    /// started this one (한 and ㄱ: 한 is committed, ㄱ composes). Undo of the first step
    /// selects the syllable committed with it, or, after a split, takes both back as one step.
    pub joins: bool,
    /// The committed text is what such a key left of the composition (간 and ㅏ commit 가).
    pub splits: bool,
}

/// Whether `committed` is `before` with the final consonant of its last syllable taken off,
/// whole or in part (간 to 가, 닭 to 달): what a key that starts the next syllable with that
/// consonant leaves.
fn split_off(before: &str, committed: &str) -> bool {
    const FIRST: u32 = 0xAC00;
    const LAST: u32 = 0xD7A3;
    const FINALS: u32 = 28;
    let (mut b, mut c) = (before.chars(), committed.chars());
    let (Some(last_b), Some(last_c)) = (b.next_back(), c.next_back()) else {
        return false;
    };
    let (sb, sc) = (u32::from(last_b), u32::from(last_c));
    b.as_str() == c.as_str()
        && (FIRST..=LAST).contains(&sb)
        && (FIRST..=LAST).contains(&sc)
        && (sb - FIRST) / FINALS == (sc - FIRST) / FINALS
        && !(sb - FIRST).is_multiple_of(FINALS)
        && (sc - FIRST) % FINALS < (sb - FIRST) % FINALS
}

/// Whether `text` is Hangul alone: syllables and jamo, as an input method composes them.
fn hangul(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| is_hangul_codepoint(u32::from(c)))
}

/// Whether a composition that something other than the input method ends is kept or dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// The composing text is written as one replace.
    Commit,
    /// The composing text is dropped; nothing is written.
    Cancel,
}

/// What ends a composition without the input method's own `Commit` or empty `Preedit`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    Undo,
    Redo,
    AgentEdit,
    OutsideEdit,
    Click,
    SelectionChange,
    LeaveWords,
    Caret,
    Enter,
    Escape,
    FocusLost,
    InputSource,
}

impl Trigger {
    /// Every trigger, so a test can walk the table.
    pub const ALL: [Trigger; 12] = [
        Trigger::Undo,
        Trigger::Redo,
        Trigger::AgentEdit,
        Trigger::OutsideEdit,
        Trigger::Click,
        Trigger::SelectionChange,
        Trigger::LeaveWords,
        Trigger::Caret,
        Trigger::Enter,
        Trigger::Escape,
        Trigger::FocusLost,
        Trigger::InputSource,
    ];

    /// What the trigger does to the composing text. This is the one place that decides it:
    /// composing letters are never lost unless PowerPoint's measured behaviour for the trigger
    /// is to drop them.
    #[must_use]
    pub const fn ending(self) -> Ending {
        match self {
            Trigger::Undo
            | Trigger::Redo
            | Trigger::AgentEdit
            | Trigger::OutsideEdit
            | Trigger::Click
            | Trigger::SelectionChange
            | Trigger::LeaveWords
            | Trigger::Caret
            | Trigger::Enter
            | Trigger::Escape
            | Trigger::FocusLost
            | Trigger::InputSource => Ending::Commit,
        }
    }
}

/// The words being edited.
#[derive(Clone, Debug, PartialEq)]
pub struct Words {
    /// The element whose words they are.
    pub key: NodeKey,
    /// The table cell (row, grid column) whose words they are; `None` for a shape's body.
    pub cell: Option<(usize, usize)>,
    /// The caret, with the place along the line it keeps while moving between lines.
    pub cursor: Cursor,
    /// The other end of the selection; the caret's place for none.
    pub anchor: TextPos,
    pub composition: Option<Composition>,
    /// The text the canvas itself committed when it ended the last composition: the input
    /// method's own `Commit` of the same text that follows is dropped, once.
    committed: Option<String>,
    /// The input method's composition has to be interrupted in the next frame's output.
    interrupt: bool,
    /// The texts the composition showed before the one it shows now, oldest first.
    shown: Vec<String>,
    /// Whether the composition's first text came from the key that committed the one before it.
    joins: bool,
    /// The composition the input method just emptied, as [`Words::shown`] with its last text
    /// and [`Words::joins`]: the `Commit` that follows an empty `Preedit` takes its steps
    /// from it.
    emptied: Option<(Vec<String>, bool)>,
    /// Whether the commit just made was ended by a key that starts the next composition (the
    /// syllable stood or a key split it, and nothing followed it): the composition that starts
    /// next, with nothing typed in between, joins it.
    split: bool,
}

impl Words {
    /// The words of `key`, or of its table cell `cell`, with the caret at `pos` and nothing
    /// selected.
    #[must_use]
    pub fn at(key: NodeKey, cell: Option<(usize, usize)>, pos: TextPos) -> Self {
        Words {
            key,
            cell,
            cursor: Cursor::from(pos),
            anchor: pos,
            composition: None,
            committed: None,
            interrupt: false,
            shown: Vec::new(),
            joins: false,
            emptied: None,
            split: false,
        }
    }

    /// Which words these are, as `Intent::Text` reports them.
    #[must_use]
    pub fn editing(&self) -> Editing {
        Editing {
            key: self.key.clone(),
            cell: self.cell,
        }
    }

    /// What is selected; empty for none.
    #[must_use]
    pub fn selection(&self) -> TextSpan {
        TextSpan::between(self.anchor, self.cursor.pos)
    }

    /// Puts the caret at `pos`, keeping the selection's other end when `extend`.
    pub(crate) fn place(&mut self, pos: TextPos, extend: bool) {
        self.cursor = Cursor::from(pos);
        if !extend {
            self.anchor = pos;
        }
    }

    /// Selects from `anchor` to `caret`, as the owner of the deck asks after a step of its
    /// history it took back or made again; a composition's split is no longer open.
    pub fn select(&mut self, anchor: TextPos, caret: TextPos) {
        self.anchor = anchor;
        self.cursor = Cursor::from(caret);
        self.split = false;
        self.emptied = None;
    }

    /// Selects the whole body.
    fn select_all(&mut self, body: &Placed<'_>) {
        self.anchor = body.body().start();
        self.cursor = Cursor::from(body.body().end());
    }

    /// One event while the words have the keyboard: the edits it asks for, in order. Arrow
    /// keys, Home and End move the caret (⇧ extends the selection, ⌥ moves by words, ⌘ to an
    /// edge); ⌘A selects every word; typed or pasted text, Enter (a new paragraph), ⇧Enter (a
    /// line break), Tab, Backspace and Delete replace what is selected. An input method's
    /// composition is an overlay: it asks for no edit until it is committed, and a key that
    /// reaches the words while it stands ends it first ([`Trigger::ending`]).
    ///
    /// `linked` are the runs of linked text of these words: a caret move steps over each as one
    /// piece, and a deletion that reaches into one takes it whole.
    pub(crate) fn event(
        &mut self,
        event: &Event,
        body: &Placed<'_>,
        linked: &[TextSpan],
    ) -> Vec<Intent> {
        let mut out = Vec::new();
        if self.composition.is_some()
            && let Some(trigger) = trigger_of(event)
        {
            out.extend(self.end(trigger));
        }
        // Anything typed that is not the input method's closes what its last commit left open.
        if matches!(
            event,
            Event::Text(_) | Event::Paste(_) | Event::Key { pressed: true, .. }
        ) {
            self.split = false;
            self.emptied = None;
        }
        out.extend(match event {
            Event::Text(text) | Event::Paste(text) if !text.is_empty() => {
                Some(self.replace(self.selection(), text, None))
            }
            Event::Ime(ime) => self.compose(ime, body),
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => self.key(*key, *modifiers, body, linked),
            _ => None,
        });
        out
    }

    /// Ends the composition the way `trigger` ends it: the composing text is written as one
    /// replace of the selection (the intent returned) or dropped, and the input method's own
    /// composition is interrupted in the next frame's output either way. Nothing without a
    /// composition.
    pub fn end(&mut self, trigger: Trigger) -> Option<Intent> {
        let composition = self.composition.take()?;
        self.interrupt = true;
        let (shown, joins) = (std::mem::take(&mut self.shown), self.joins);
        (self.split, self.emptied) = (false, None);
        match trigger.ending() {
            Ending::Cancel => None,
            Ending::Commit => {
                self.committed = Some(composition.text.clone());
                let steps = Steps {
                    texts: shown.into_iter().filter(|t| hangul(t)).collect(),
                    joins,
                    splits: false,
                };
                Some(self.replace(self.selection(), &composition.text, Some(steps)))
            }
        }
    }

    /// Puts the caret and the selection back to where they stand once `text` written over
    /// `range`, an edit already counted in them, is taken back.
    pub(crate) fn undo_edit(&mut self, range: TextSpan, text: &str) {
        self.cursor = Cursor::from(uncarried(self.cursor.pos, range, text));
        self.anchor = uncarried(self.anchor, range, text);
        self.committed = None;
    }

    /// Whether the input method's composition has to be interrupted, once.
    pub(crate) fn take_interrupt(&mut self) -> bool {
        std::mem::take(&mut self.interrupt)
    }

    fn key(
        &mut self,
        key: Key,
        modifiers: Modifiers,
        body: &Placed<'_>,
        linked: &[TextSpan],
    ) -> Option<Intent> {
        let arrow = match key {
            Key::ArrowLeft => Some(Arrow::Left),
            Key::ArrowRight => Some(Arrow::Right),
            Key::ArrowUp => Some(Arrow::Up),
            Key::ArrowDown => Some(Arrow::Down),
            _ => None,
        };
        if let Some(arrow) = arrow {
            let modifier = if modifiers.command {
                ArrowModifier::Edge
            } else if modifiers.alt {
                ArrowModifier::Word
            } else {
                ArrowModifier::None
            };
            let (unit, heading) = body.writing().arrow(arrow, modifier);
            self.step(unit, heading, modifiers.shift, body, linked);
            return None;
        }
        match key {
            Key::Home => {
                self.step(
                    Unit::LineStart,
                    Heading::Backward,
                    modifiers.shift,
                    body,
                    linked,
                );
            }
            Key::End => self.step(
                Unit::LineEnd,
                Heading::Forward,
                modifiers.shift,
                body,
                linked,
            ),
            Key::A if modifiers.command => self.select_all(body),
            Key::Enter if modifiers.shift => {
                return Some(self.replace(self.selection(), "\u{b}", None));
            }
            Key::Enter => return Some(self.replace(self.selection(), "\n", None)),
            Key::Tab => return Some(self.replace(self.selection(), "\t", None)),
            Key::Backspace | Key::Delete => {
                let mut range = self.selection();
                if range.is_empty() {
                    range = deleted(self.cursor.pos, key, modifiers, body)?;
                }
                let range = linked::widened(linked, range);
                if range.is_empty() {
                    return None;
                }
                return Some(self.replace(range, "", None));
            }
            _ => {}
        }
        None
    }

    /// Moves the caret by `unit` toward `heading`, out of the linked text it would stop inside.
    /// Without ⇧, a selection collapses to its edge on the heading's side instead of moving by a
    /// grapheme.
    fn step(
        &mut self,
        unit: Unit,
        heading: Heading,
        extend: bool,
        body: &Placed<'_>,
        linked: &[TextSpan],
    ) {
        let selected = self.selection();
        if !extend && !selected.is_empty() && unit == Unit::Grapheme {
            let edge = match heading {
                Heading::Backward | Heading::Left => selected.start,
                Heading::Forward | Heading::Right => selected.end,
            };
            self.place(edge, false);
            return;
        }
        let moved = body.move_caret(self.cursor, unit, heading);
        let forward = match (unit, heading) {
            (Unit::Line, _) => None,
            (_, Heading::Forward | Heading::Right) => Some(true),
            (_, Heading::Backward | Heading::Left) => Some(false),
        };
        let pos = linked::out_of(linked, moved.pos, forward);
        self.cursor = match pos == moved.pos {
            true => moved,
            false => Cursor::from(pos),
        };
        if !extend {
            self.anchor = self.cursor.pos;
        }
    }

    /// An input method's event. A `Preedit` changes what is composing and writes nothing; the
    /// empty one drops it (a composition committed arrives as the empty one followed by the
    /// `Commit`, and the commit replaces the selection, which composing never moved). A
    /// `Commit` is the one edit, handed back with the texts the composition showed
    /// ([`Steps`]).
    fn compose(&mut self, ime: &ImeEvent, body: &Placed<'_>) -> Option<Intent> {
        match ime {
            ImeEvent::Preedit {
                text,
                active_range_chars,
            } => {
                self.committed = None;
                if text.is_empty() {
                    // Dropped, or about to be committed: its texts wait for the `Commit`.
                    if let Some(composition) = self.composition.take() {
                        let mut shown = std::mem::take(&mut self.shown);
                        shown.push(composition.text);
                        self.emptied = Some((shown, self.joins));
                    }
                    return None;
                }
                self.emptied = None;
                match &mut self.composition {
                    Some(composition) => {
                        if composition.text != *text {
                            let before = std::mem::replace(&mut composition.text, text.clone());
                            self.shown.push(before);
                        }
                        composition.active.clone_from(active_range_chars);
                    }
                    None => {
                        self.shown.clear();
                        self.joins = std::mem::take(&mut self.split);
                        self.composition = Some(Composition {
                            text: text.clone(),
                            active: active_range_chars.clone(),
                        });
                    }
                }
                None
            }
            ImeEvent::Commit(text) => {
                // An empty commit (a composition reset by the page) carries nothing and is not
                // the duplicate of a commit the canvas made.
                if text.is_empty() {
                    return None;
                }
                let composed = match self.composition.take() {
                    Some(composition) => {
                        let mut shown = std::mem::take(&mut self.shown);
                        shown.push(composition.text);
                        Some((shown, self.joins))
                    }
                    None => self.emptied.take(),
                };
                self.emptied = None;
                if self.committed.take().as_deref() == Some(text.as_str()) {
                    return None;
                }
                let mut stood_commit = false;
                let steps = composed.map_or_else(Steps::default, |(mut shown, joins)| {
                    // The committed text is the last one shown, or one more (a conversion).
                    let stood = shown.last() == Some(text);
                    if stood {
                        shown.pop();
                    }
                    // A key that takes the syllable's final consonant to the next syllable
                    // shows the syllable without it and commits that at once (간 and ㅏ: 가).
                    let splits = stood && shown.last().is_some_and(|b| split_off(b, text));
                    // The key that committed a Hangul text may start the next composition; a
                    // text the key added (a space) ends it.
                    stood_commit = stood && hangul(text);
                    Steps {
                        texts: shown.into_iter().filter(|t| hangul(t)).collect(),
                        joins,
                        splits,
                    }
                });
                self.split = stood_commit;
                Some(self.replace(self.selection(), text, Some(steps)))
            }
            ImeEvent::DeleteSurrounding {
                before_chars,
                after_chars,
            } => {
                let range = body.surrounding(self.cursor.pos, *before_chars, *after_chars);
                (!range.is_empty()).then(|| self.replace(range, "", None))
            }
            _ => None,
        }
    }

    /// The edit replacing `range` with `text`, the caret put after the text and nothing left
    /// selected; `steps` for the text of a composition.
    fn replace(&mut self, range: TextSpan, text: &str, steps: Option<Steps>) -> Intent {
        let after = after(range.start, text);
        self.place(after, false);
        Intent::Replace {
            key: self.key.clone(),
            cell: self.cell,
            range,
            text: text.to_owned(),
            steps,
        }
    }
}

/// The place after `text` written at `start`: each `\n` starts a paragraph.
fn after(start: TextPos, text: &str) -> TextPos {
    match text.rsplit_once('\n') {
        None => TextPos::new(start.paragraph, start.offset + text.chars().count()),
        Some((before, last)) => TextPos::new(
            start.paragraph + before.matches('\n').count() + 1,
            last.chars().count(),
        ),
    }
}

/// The characters a Backspace or a Delete with nothing selected takes from `pos` (PowerPoint
/// 16.114, measured, wt/text-format.notes.md 「Deletion」): one grapheme; with ⌥ or ⌘, Backspace
/// takes back to the start of the word (where ⌥← goes), ⌥ Delete forward to the word's end (where
/// ⌥→ goes) and, from a word's start, the white space after it too; ⌘ Delete takes nothing.
fn deleted(pos: TextPos, key: Key, modifiers: Modifiers, body: &Placed<'_>) -> Option<TextSpan> {
    let backward = key == Key::Backspace;
    let word = modifiers.alt || modifiers.command;
    if !backward && modifiers.command {
        return None;
    }
    let unit = match word {
        true => Unit::Word,
        false => Unit::Grapheme,
    };
    let heading = match backward {
        true => Heading::Backward,
        false => Heading::Forward,
    };
    let next = body.move_caret(Cursor::from(pos), unit, heading).pos;
    let mut range = TextSpan::between(pos, next);
    if word && !backward && range.end.paragraph == pos.paragraph && !range.is_empty() {
        // A whole word deleted from its start takes the white space after it.
        let line = body.text(body.paragraph_at(pos));
        let chars: Vec<char> = line.chars().collect();
        let at_start =
            pos.offset == 0 || chars.get(pos.offset - 1).is_some_and(|c| c.is_whitespace());
        let starts_word = chars.get(pos.offset).is_some_and(|c| !c.is_whitespace());
        if at_start && starts_word {
            let mut end = range.end.offset;
            while chars.get(end).is_some_and(|c| *c == ' ' || *c == '\t') {
                end += 1;
            }
            range.end = TextPos::new(pos.paragraph, end);
        }
    }
    Some(range)
}

/// What a key or text event ends a standing composition as, when it reaches the words.
fn trigger_of(event: &Event) -> Option<Trigger> {
    match event {
        Event::Text(_) | Event::Paste(_) => Some(Trigger::Caret),
        Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } => Some(match key {
            Key::Enter => Trigger::Enter,
            Key::A if modifiers.command => Trigger::SelectionChange,
            _ => Trigger::Caret,
        }),
        _ => None,
    }
}

/// Where the place `pos` of a body with `text` written over `range` stands once that edit is
/// taken back: a place before the text stays, a place inside it goes to the range's start, and
/// a place after it moves back by what the edit added.
pub(crate) fn uncarried(pos: TextPos, range: TextSpan, text: &str) -> TextPos {
    let key = |p: TextPos| (p.paragraph, p.offset);
    let start = range.start;
    let end = after(start, text);
    if key(pos) <= key(start) {
        return pos;
    }
    if key(pos) < key(end) {
        return TextPos::new(start.paragraph, start.offset);
    }
    if pos.paragraph == end.paragraph {
        TextPos::new(
            range.end.paragraph,
            range.end.offset + pos.offset - end.offset,
        )
    } else {
        TextPos::new(
            pos.paragraph - end.paragraph + range.end.paragraph,
            pos.offset,
        )
    }
}
