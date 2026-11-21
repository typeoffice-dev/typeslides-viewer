//! An input method's composition in a text field, read by the rules the canvas reads its words
//! by (`slideglance_compose::Composer` and the ending table `Trigger::ending`): the composing
//! text is shown in the field and is no value until it is committed. The field's owner sees its
//! value change once, at the commit; Escape, Enter, a press in the field, keyboard focus leaving
//! it (a press elsewhere, another field taking the keyboard) and the owner changing the value
//! end a standing composition the way the table says, and the platform is then told to drop
//! its own copy of it. The input method's own commit of a text the field already kept that way
//! is dropped once, and a typed text that repeats the commit just before it in front of the
//! key's own text (macOS, a dead key followed by a letter it does not go on: ´, then ´x) is
//! written without it, as the canvas writes it (`Composer::typed_text`).
//!
//! egui's text edit shows the composition in its text, at its cursor range, in place of the
//! selection; the field keeps that text (`shown`) apart from the value it hands back, which is
//! `shown` less the composition, with the selection it stands over, while one stands. A
//! composition the input method takes back gives the selection back, selected. What a field
//! keeps is dropped when the field is not drawn for a frame (a pane or a dialog closed with a
//! composition standing writes nothing), and nothing is kept while no composition stands.

use egui::text::{CCursor, CCursorRange};
use egui::text_edit::TextEditState;
use egui::{Event, Id, ImeEvent, Rect, Ui};
use slideglance_compose::{Composer, Composition, Ended, Trigger, trigger_of};

/// What a field keeps of a composition between frames.
#[derive(Clone, Debug, Default)]
pub(crate) struct FieldComposition {
    composition: Option<Composition>,
    composer: Composer,
    /// The text the text edit holds: the value, with the composing text in it while one
    /// stands.
    shown: String,
    /// The value last handed to the owner.
    value: String,
    /// Where, in characters of `shown`, the composing text starts.
    at: usize,
    /// The selected text the composition stands in place of: still the value's until the
    /// composition is committed.
    replaced: Option<String>,
    /// This frame committed a composition (the input method's commit or an ending that keeps
    /// it): the text it stood over is replaced.
    committed: bool,
    /// The pass the field was last drawn in.
    drawn: u64,
}

impl FieldComposition {
    /// The field `id`'s composition as it stood after the last frame it was drawn in, if that
    /// was the frame before this one.
    pub(crate) fn load(ui: &Ui, id: Id) -> Self {
        let pass = ui.ctx().cumulative_pass_nr();
        let kept: Option<Self> = ui.data(|d| d.get_temp(id));
        let mut this = kept.filter(|k| k.drawn + 1 == pass).unwrap_or_default();
        this.drawn = pass;
        this.committed = false;
        this
    }

    /// Keeps it for the next frame while it holds anything.
    pub(crate) fn store(mut self, ui: &Ui, id: Id) {
        if self.composition.is_none() && self.replaced.is_none() {
            // The value is the owner's; nothing of it is copied between frames.
            self.shown.clear();
            self.value.clear();
            if self.composer == Composer::default() {
                ui.data_mut(|d| d.remove::<Self>(id));
                return;
            }
        }
        ui.data_mut(|d| d.insert_temp(id, self));
    }

    /// The text the text edit is to edit this frame.
    pub(crate) fn shown(&mut self) -> &mut String {
        &mut self.shown
    }

    /// Whether a composition stands.
    pub(crate) fn composing(&self) -> bool {
        self.composition.is_some()
    }

    /// Reads this frame's events before the text edit `edit` (drawn in `rect`) does, for the
    /// owner's value `value`: follows the composition, ends it on what ends it, and takes out
    /// of the frame the input method's commits the field already kept.
    pub(crate) fn before(&mut self, ui: &mut Ui, edit: Id, rect: Rect, value: &str) {
        if self.composition.is_none() {
            value.clone_into(&mut self.shown);
        } else if value != self.value {
            // The owner changed the value while a composition stood: the value is the owner's,
            // and a kept composing text stays where it stood in it.
            value.clone_into(&mut self.shown);
            let at = self.at.min(self.shown.chars().count());
            self.replaced = None;
            let after = match self.end(Trigger::OutsideEdit) {
                Some(Ended::Committed { text, .. }) => {
                    self.shown.insert_str(byte_of(&self.shown, at), &text);
                    at + text.chars().count()
                }
                _ => at,
            };
            collapse(ui, edit, after);
        }
        self.value = value.to_owned();
        if !ui.memory(|m| m.owns_ime_events(edit)) {
            return;
        }
        let pressed_here = ui.input(|i| {
            i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| rect.contains(p))
        });
        if pressed_here {
            self.end_in_place(ui, edit, Trigger::Click);
        }
        let events = ui.input(|i| i.events.clone());
        let mut dropped = Vec::new();
        // Typed texts that repeat the commit before them, with what is written of each.
        let mut rewritten: Vec<(usize, String)> = Vec::new();
        // Whether an event before this one changed the text edit's text or cursor this frame:
        // its stored selection is then no longer what a composition would stand over.
        let mut touched = false;
        for (n, event) in events.iter().enumerate() {
            if self.composition.is_some()
                && let Some(trigger) = trigger_of(event)
            {
                self.end_in_place(ui, edit, trigger);
            }
            match event {
                Event::Ime(ImeEvent::Preedit {
                    text,
                    active_range_chars,
                }) => {
                    if self.composition.is_none() && !text.is_empty() && !touched {
                        // The text edit puts the composition in place of the selection.
                        self.replaced = selected(ui, edit, &self.shown);
                    }
                    self.composer
                        .preedit(&mut self.composition, text, active_range_chars.as_ref());
                }
                Event::Ime(ImeEvent::Commit(text)) => {
                    let composing = self.composition.is_some();
                    let kept = self.composer.commit(&mut self.composition, text).is_some();
                    self.committed |= kept;
                    // A commit with nothing composing in the text edit is inserted by it as
                    // typed text: a duplicate of what the field kept is taken out.
                    if !kept && !text.is_empty() && !composing {
                        dropped.push(n);
                    }
                }
                Event::Text(text) => {
                    self.composer.typed();
                    // A dead key's accent the key's text repeats is written once.
                    let written = self.composer.typed_text(text);
                    if written.len() != text.len() {
                        rewritten.push((n, written.to_owned()));
                    }
                }
                Event::Paste(_) | Event::Key { pressed: true, .. } => {
                    self.composer.typed();
                }
                _ => {}
            }
            touched |= matches!(
                event,
                Event::Ime(_) | Event::Text(_) | Event::Paste(_) | Event::Key { pressed: true, .. }
            );
        }
        if !rewritten.is_empty() {
            ui.input_mut(|i| {
                for (n, text) in rewritten {
                    if let Some(event) = i.events.get_mut(n) {
                        *event = Event::Text(text);
                    }
                }
            });
        }
        if !dropped.is_empty() {
            ui.input_mut(|i| {
                let mut n = 0;
                i.events.retain(|_| {
                    let keep = !dropped.contains(&n);
                    n += 1;
                    keep
                });
            });
        }
    }

    /// Reads what the text edit left, `cursor` being its cursor range and `focused` whether it
    /// keeps the keyboard: answers the value to hand the owner.
    pub(crate) fn after(
        &mut self,
        ui: &Ui,
        edit: Id,
        focused: bool,
        cursor: Option<CCursorRange>,
    ) -> String {
        if let (Some(composition), Some(range)) = (&self.composition, cursor) {
            let (a, b): (usize, usize) = (range.primary.index.into(), range.secondary.index.into());
            let (start, end) = (a.min(b), a.max(b));
            let held: String = self.shown.chars().skip(start).take(end - start).collect();
            if held == composition.text {
                self.at = start;
            } else {
                // The text edit holds something else than the composition: what it shows is
                // the value from here on.
                self.end(Trigger::OutsideEdit);
                self.replaced = None;
            }
        }
        if !focused && let Some(composition) = &self.composition {
            let len = composition.text.chars().count();
            match self.end(Trigger::FocusLost) {
                Some(Ended::Cancelled) => {
                    self.drop_composing_text_of(len);
                    self.give_back(ui, edit);
                }
                _ => self.replaced = None,
            }
        }
        if self.composition.is_none() && self.replaced.is_some() {
            if self.committed {
                self.replaced = None;
            } else {
                // The input method took the composition back: the selection is as it was.
                self.give_back(ui, edit);
            }
        }
        if focused && self.composer.take_interrupt() {
            ui.ctx().output_mut(|o| {
                if let Some(ime) = o.ime.as_mut() {
                    ime.should_interrupt_composition = true;
                }
            });
        }
        let value = match &self.composition {
            Some(composition) => {
                let mut value = String::with_capacity(self.shown.len());
                let len = composition.text.chars().count();
                for (n, c) in self.shown.chars().enumerate() {
                    if n == self.at
                        && let Some(replaced) = &self.replaced
                    {
                        value.push_str(replaced);
                    }
                    if n < self.at || n >= self.at + len {
                        value.push(c);
                    }
                }
                if self.at >= self.shown.chars().count()
                    && let Some(replaced) = &self.replaced
                {
                    value.push_str(replaced);
                }
                value
            }
            None => self.shown.clone(),
        };
        self.value.clone_from(&value);
        value
    }

    /// Ends the composition the way `trigger` does while the text edit keeps the keyboard:
    /// a kept text stays where it is shown with the cursor after it, a dropped one is taken out.
    fn end_in_place(&mut self, ui: &Ui, edit: Id, trigger: Trigger) {
        let len = self
            .composition
            .as_ref()
            .map_or(0, |c| c.text.chars().count());
        match self.end(trigger) {
            Some(Ended::Committed { .. }) => {
                self.committed = true;
                self.replaced = None;
                collapse(ui, edit, self.at + len);
            }
            Some(Ended::Cancelled) => {
                self.drop_composing_text_of(len);
                self.give_back(ui, edit);
            }
            None => {}
        }
    }

    /// Puts the selection a composition stood over back where it was, selected.
    fn give_back(&mut self, ui: &Ui, edit: Id) {
        let at = self.at.min(self.shown.chars().count());
        match self.replaced.take() {
            Some(text) => {
                self.shown.insert_str(byte_of(&self.shown, at), &text);
                let end = at + text.chars().count();
                let mut state = TextEditState::load(ui.ctx(), edit).unwrap_or_default();
                state
                    .cursor
                    .set_char_range(Some(CCursorRange::two(CCursor::new(at), CCursor::new(end))));
                state.store(ui.ctx(), edit);
            }
            None => collapse(ui, edit, at),
        }
    }

    fn end(&mut self, trigger: Trigger) -> Option<Ended> {
        self.composer.end(&mut self.composition, trigger)
    }

    /// Takes the composing text of `len` characters out of what the text edit shows.
    fn drop_composing_text_of(&mut self, len: usize) {
        let from = byte_of(&self.shown, self.at);
        let to = byte_of(&self.shown, self.at + len);
        self.shown.replace_range(from..to, "");
    }
}

/// The text selected in the text edit `edit` over `shown`, if any.
fn selected(ui: &Ui, edit: Id, shown: &str) -> Option<String> {
    let range = TextEditState::load(ui.ctx(), edit)?.cursor.char_range()?;
    let (a, b): (usize, usize) = (range.primary.index.into(), range.secondary.index.into());
    let (start, end) = (a.min(b), a.max(b));
    (start < end).then(|| shown.chars().skip(start).take(end - start).collect())
}

/// The byte offset of character `n` of `text`, or its end.
fn byte_of(text: &str, n: usize) -> usize {
    text.char_indices().nth(n).map_or(text.len(), |(i, _)| i)
}

/// Puts the text edit `edit`'s cursor at character `at`, nothing selected: the text a
/// composition left is not selected, so what is typed next goes after it.
fn collapse(ui: &Ui, edit: Id, at: usize) {
    let mut state = TextEditState::load(ui.ctx(), edit).unwrap_or_default();
    state
        .cursor
        .set_char_range(Some(CCursorRange::one(CCursor::new(at))));
    state.store(ui.ctx(), edit);
}
