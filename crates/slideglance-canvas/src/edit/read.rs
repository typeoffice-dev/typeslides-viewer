//! Read mode ([`crate::Mode::Read`]): edit mode's selection used to read a slide, never to
//! change it. A press selects one element at a time, at the level edit mode selects it (a
//! group first, then its member); a press on drawn characters places a text anchor there and a
//! drag selects the words up to the pointer; a double click selects the word under the
//! pointer (`Placed::word_at`); ⌘A inside words selects all of them; Escape leaves the words,
//! then the selection. Nothing moves, resizes, turns or is typed, and no lock against editing
//! keeps words from being selected: reading is not editing.

use egui::{Event, Key, Modifiers};
use slideglance_draw::NodeKey;

use super::{Drag, EditState, Intent, Trigger, Words, inside_element, linked, point};
use crate::drawn::DrawnSlide;
use crate::hit::{Answers, Target};

impl EditState {
    /// A press at the slide point `at` in read mode, with `modifiers` held; `target` is the
    /// element it landed on. A secondary press (the one that opens a context menu) selects
    /// the element and keeps words already selected in it; a primary press inside the words
    /// selected places the anchor there (⇧ extends) and starts selecting.
    pub fn read_press(
        &mut self,
        slide: &dyn Answers,
        target: Option<Target>,
        at: (f64, f64),
        modifiers: Modifiers,
        secondary: bool,
    ) -> Vec<Intent> {
        let mut out = Vec::new();
        self.drag = None;
        if let Some(words) = &mut self.editing
            && inside_element(slide, &words.key, at)
        {
            if secondary {
                return out;
            }
            let cell = match &target {
                Some(t) if t.key == words.key && t.cell.is_some() => t.cell,
                _ => words.cell,
            };
            if let Some(body) = slide.body(&words.key, cell) {
                let pos = body.hit(point(at));
                out.extend(words.end(Trigger::Click));
                if cell == words.cell {
                    // A click inside linked text puts the caret at its nearer edge.
                    let spans = linked::spans_of(&self.linked, &words.key, cell);
                    words.place(linked::out_of(&spans, pos, None), modifiers.shift);
                } else {
                    *words = Words::at(words.key.clone(), cell, pos);
                    out.push(Intent::Text(Some(words.editing())));
                }
                self.drag = Some(Drag::Words);
            }
            return out;
        }
        if let Some(mut words) = self.editing.take() {
            out.extend(words.end(Trigger::LeaveWords));
            out.push(Intent::Text(None));
        }
        let before = self.selected.clone();
        match target.map(|t| self.level(slide.boxes(), t)) {
            Some((key, glyph, cell)) => {
                self.selected = vec![key.clone()];
                if glyph
                    && !secondary
                    && let Some(body) = slide.body(&key, cell)
                {
                    let words = Words::at(key, cell, body.hit(point(at)));
                    out.push(Intent::Text(Some(words.editing())));
                    self.editing = Some(words);
                    self.drag = Some(Drag::Words);
                }
            }
            None => self.selected.clear(),
        }
        if self.selected != before {
            out.insert(0, Intent::Select(self.selected.clone()));
        }
        out
    }

    /// The `clicks`-th press of a multiple click at the slide point `at` in read mode, in the
    /// words selected: a double click selects the word under it, a triple click (or more) its
    /// paragraph.
    pub fn read_word(&mut self, slide: &dyn Answers, at: (f64, f64), clicks: u32) {
        let Some(words) = &mut self.editing else {
            return;
        };
        let Some(body) = slide.body(&words.key, words.cell) else {
            return;
        };
        let pos = body.hit(point(at));
        let word = match clicks {
            2 => body.word_at(pos),
            _ => body.paragraph_at(pos),
        };
        words.anchor = word.start;
        words.place(word.end, true);
        self.drag = None;
    }

    /// One key in read mode: Escape leaves the words, then clears the selection; ⌘A inside
    /// words selects all of them. Every other event is left to the host.
    pub fn read_event(&mut self, event: &Event, slide: &dyn Answers) -> Option<Intent> {
        let Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } = event
        else {
            return None;
        };
        match key {
            Key::Escape => {
                self.drag = None;
                if self.editing.take().is_some() {
                    return Some(Intent::Text(None));
                }
                if self.selected.is_empty() {
                    return None;
                }
                self.selected.clear();
                Some(Intent::Select(Vec::new()))
            }
            Key::A if modifiers.command => {
                let words = self.editing.as_mut()?;
                let body = slide.body(&words.key, words.cell)?;
                words.anchor = body.body().start();
                words.place(body.body().end(), true);
                None
            }
            _ => None,
        }
    }

    /// The words selected, as the body laid out on the drawing gives them
    /// (`slideglance_text::editing::Placed::text`): paragraphs and line breaks as `\n`; `None`
    /// when no words are selected.
    #[must_use]
    pub fn selected_text(&self, drawn: &DrawnSlide) -> Option<String> {
        let words = self.editing.as_ref()?;
        let span = words.selection();
        if span.is_empty() {
            return None;
        }
        let body = Answers::body(drawn, &words.key, words.cell)?;
        Some(body.text(span))
    }

    /// The one element selected.
    #[must_use]
    pub fn selected_one(&self) -> Option<&NodeKey> {
        match self.selected.as_slice() {
            [key] => Some(key),
            _ => None,
        }
    }

    /// Drops the selection and the words: the slide shown changed.
    pub fn clear(&mut self) {
        *self = EditState::default();
    }
}
