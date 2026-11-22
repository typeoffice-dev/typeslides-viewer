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
//! A composition is read by the [`Composer`] every text field of the apps reads it with, and
//! committed with the texts it showed on its way ([`Steps`]): PowerPoint's undo takes a Hangul
//! composition back one of them at a time, and the owner of the deck records one step of its
//! history for each.

use egui::{Event, ImeEvent, Key, Modifiers};
use slideglance_draw::NodeKey;
use slideglance_text::editing::{
    Arrow, ArrowModifier, Cursor, Heading, Placed, TextPos, TextSpan, Unit,
};

use super::{Editing, Intent, linked};
use slideglance_compose::{Composer, Composition, Ended, Steps, Trigger, trigger_of};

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
    /// Whether they are the words of a shape that states none yet: until the build of the first
    /// edit gives it a body, the canvas draws its empty one composed ([`crate::Composing`] with
    /// no edits) to answer places in it.
    pub bare: bool,
    /// What the words keep of the input method's work besides the composition.
    composer: Composer,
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
            bare: false,
            composer: Composer::default(),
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
        self.composer.typed();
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
    ///
    /// Words with no body drawn yet (`body` none: a bare shape's in the frame its first letter
    /// is typed) take typed text, a paste and an input method's composition and commit; a key
    /// that moves or deletes waits for the body.
    pub(crate) fn event(
        &mut self,
        event: &Event,
        body: Option<&Placed<'_>>,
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
            self.composer.typed();
        }
        out.extend(match event {
            Event::Text(text) => {
                let text = self.composer.typed_text(text);
                (!text.is_empty()).then(|| self.replace(self.selection(), text, None))
            }
            Event::Paste(text) if !text.is_empty() => {
                Some(self.replace(self.selection(), text, None))
            }
            Event::Ime(ime) => self.compose(ime, body),
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => body.and_then(|body| self.key(*key, *modifiers, body, linked)),
            _ => None,
        });
        out
    }

    /// Ends the composition the way `trigger` ends it: the composing text is written as one
    /// replace of the selection (the intent returned) or dropped, and the input method's own
    /// composition is interrupted in the next frame's output either way. Nothing without a
    /// composition.
    pub fn end(&mut self, trigger: Trigger) -> Option<Intent> {
        match self.composer.end(&mut self.composition, trigger)? {
            Ended::Cancelled => None,
            Ended::Committed { text, steps } => {
                Some(self.replace(self.selection(), &text, Some(steps)))
            }
        }
    }

    /// Puts the caret and the selection back to where they stand once `text` written over
    /// `range`, an edit already counted in them, is taken back.
    pub(crate) fn undo_edit(&mut self, range: TextSpan, text: &str) {
        self.cursor = Cursor::from(uncarried(self.cursor.pos, range, text));
        self.anchor = uncarried(self.anchor, range, text);
        self.composer.forget_commit();
    }

    /// Whether the input method's composition has to be interrupted, once.
    pub(crate) fn take_interrupt(&mut self) -> bool {
        self.composer.take_interrupt()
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

    /// An input method's event, read by the [`Composer`]: a `Preedit` changes what is
    /// composing and writes nothing, a `Commit` is the one edit, replacing the selection
    /// (which composing never moved) with the texts the composition showed ([`Steps`]).
    fn compose(&mut self, ime: &ImeEvent, body: Option<&Placed<'_>>) -> Option<Intent> {
        match ime {
            ImeEvent::Preedit {
                text,
                active_range_chars,
            } => {
                self.composer
                    .preedit(&mut self.composition, text, active_range_chars.as_ref());
                None
            }
            ImeEvent::Commit(text) => {
                let steps = self.composer.commit(&mut self.composition, text)?;
                // Text the input method passed through unchanged is a key's text.
                let steps = (!steps.typed).then_some(steps);
                Some(self.replace(self.selection(), text, steps))
            }
            ImeEvent::DeleteSurrounding {
                before_chars,
                after_chars,
            } => {
                let range = body?.surrounding(self.cursor.pos, *before_chars, *after_chars);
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
