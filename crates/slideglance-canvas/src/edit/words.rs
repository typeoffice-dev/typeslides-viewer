//! The words of the element being edited: where the caret is, what is selected and what an
//! input method is composing, and the edits a key, typed text or a composition asks for.
//!
//! Every place, move and range is answered by the body `slideglance-text` laid out
//! (`slideglance_text::editing::Placed`, read through `SlideText::body`): a press picks a place
//! with `hit`, an arrow key moves by the unit and the heading the body's writing gives it
//! (`Writing::arrow`), Backspace and Delete take the grapheme `move_caret` steps over. Edit
//! mode counts places only to put the caret after the text it asked to write, so the caret
//! stands there when the slide comes back built.

use egui::{Event, ImeEvent, Key, Modifiers};
use slideglance_draw::NodeKey;
use slideglance_text::editing::{
    Arrow, ArrowModifier, Cursor, Heading, Placed, TextPos, TextSpan, Unit,
};

use super::{Editing, Intent};

/// What an input method is composing: the text asked to stand in the body, where it stands,
/// and the clause being converted.
#[derive(Clone, Debug, PartialEq)]
pub struct Composition {
    pub text: String,
    pub span: TextSpan,
    pub active: Option<TextSpan>,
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

    /// Selects the whole body.
    fn select_all(&mut self, body: &Placed<'_>) {
        self.anchor = body.body().start();
        self.cursor = Cursor::from(body.body().end());
    }

    /// One event while the words have the keyboard: the edit it asks for, if any. Arrow keys,
    /// Home and End move the caret (⇧ extends the selection, ⌥ moves by words, ⌘ to an
    /// edge); ⌘A selects every word; typed or pasted text, Enter (a new paragraph), ⇧Enter (a
    /// line break), Tab, Backspace and Delete replace what is selected; an input method's
    /// composition replaces it as it changes and is marked until it is committed.
    pub(crate) fn event(&mut self, event: &Event, body: &Placed<'_>) -> Option<Intent> {
        match event {
            Event::Text(text) | Event::Paste(text) if !text.is_empty() => {
                Some(self.replace(self.selection(), text))
            }
            Event::Ime(ime) => self.compose(ime, body),
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => self.key(*key, *modifiers, body),
            _ => None,
        }
    }

    fn key(&mut self, key: Key, modifiers: Modifiers, body: &Placed<'_>) -> Option<Intent> {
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
            self.step(unit, heading, modifiers.shift, body);
            return None;
        }
        match key {
            Key::Home => self.step(Unit::LineStart, Heading::Backward, modifiers.shift, body),
            Key::End => self.step(Unit::LineEnd, Heading::Forward, modifiers.shift, body),
            Key::A if modifiers.command => self.select_all(body),
            Key::Enter if modifiers.shift => return Some(self.replace(self.selection(), "\u{b}")),
            Key::Enter => return Some(self.replace(self.selection(), "\n")),
            Key::Tab => return Some(self.replace(self.selection(), "\t")),
            Key::Backspace | Key::Delete => {
                let mut range = self.selection();
                if range.is_empty() {
                    let heading = match key {
                        Key::Backspace => Heading::Backward,
                        _ => Heading::Forward,
                    };
                    let next =
                        body.move_caret(Cursor::from(self.cursor.pos), Unit::Grapheme, heading);
                    range = TextSpan::between(self.cursor.pos, next.pos);
                }
                if range.is_empty() {
                    return None;
                }
                return Some(self.replace(range, ""));
            }
            _ => {}
        }
        None
    }

    /// Moves the caret by `unit` toward `heading`. Without ⇧, a selection collapses to its
    /// edge on the heading's side instead of moving by a grapheme.
    fn step(&mut self, unit: Unit, heading: Heading, extend: bool, body: &Placed<'_>) {
        let selected = self.selection();
        if !extend && !selected.is_empty() && unit == Unit::Grapheme {
            let edge = match heading {
                Heading::Backward | Heading::Left => selected.start,
                Heading::Forward | Heading::Right => selected.end,
            };
            self.place(edge, false);
            return;
        }
        self.cursor = body.move_caret(self.cursor, unit, heading);
        if !extend {
            self.anchor = self.cursor.pos;
        }
    }

    fn compose(&mut self, ime: &ImeEvent, body: &Placed<'_>) -> Option<Intent> {
        match ime {
            ImeEvent::Preedit {
                text,
                active_range_chars,
            } => {
                let range = self
                    .composition
                    .as_ref()
                    .map_or(self.selection(), |c| c.span);
                if text.is_empty() {
                    self.composition = None;
                    return (!range.is_empty()).then(|| self.replace(range, ""));
                }
                let start = range.start;
                let intent = self.replace(range, text);
                let end = self.cursor.pos;
                let shifted = |chars: usize| TextPos::new(start.paragraph, start.offset + chars);
                self.composition = Some(Composition {
                    text: text.clone(),
                    span: TextSpan::between(start, end),
                    active: active_range_chars
                        .as_ref()
                        .map(|r| TextSpan::between(shifted(r.start), shifted(r.end))),
                });
                Some(intent)
            }
            ImeEvent::Commit(text) => match self.composition.take() {
                // The composed text already stands where it is committed.
                Some(c) if c.text == *text => {
                    self.place(c.span.end, false);
                    None
                }
                Some(c) => Some(self.replace(c.span, text)),
                None => (!text.is_empty()).then(|| self.replace(self.selection(), text)),
            },
            ImeEvent::DeleteSurrounding {
                before_chars,
                after_chars,
            } => {
                let range = body.surrounding(self.cursor.pos, *before_chars, *after_chars);
                (!range.is_empty()).then(|| self.replace(range, ""))
            }
            _ => None,
        }
    }

    /// The edit replacing `range` with `text`, the caret put after the text and nothing left
    /// selected.
    fn replace(&mut self, range: TextSpan, text: &str) -> Intent {
        let after = after(range.start, text);
        self.place(after, false);
        Intent::Replace {
            key: self.key.clone(),
            cell: self.cell,
            range,
            text: text.to_owned(),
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
