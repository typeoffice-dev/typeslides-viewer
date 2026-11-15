//! The secondary press in edit mode (the one that opens a shortcut menu): it selects what the
//! menu then acts on, as PowerPoint 16.114 does (measured, wt/menus-pane.notes.md): a press on an
//! element outside the selection selects that element alone, a press on an element already
//! selected keeps the selection as it is, a press inside the words being edited keeps them edited
//! with the caret where it was, and a press on the slide where no element is clears the
//! selection. A press on a member of a selected group keeps the group, which a primary press
//! would step into. It starts no drag, places no caret and changes nothing of the deck: the
//! intents it hands back are view state only.

use super::{EditState, Intent, Trigger, inside_element};
use crate::hit::{Answers, Target};

impl EditState {
    /// A secondary press at the slide point `at` in edit mode; `target` is the element it landed
    /// on. Hands back the selection it makes, if it changes one.
    pub fn context_press(
        &mut self,
        slide: &dyn Answers,
        target: Option<Target>,
        at: (f64, f64),
    ) -> Vec<Intent> {
        let mut out = Vec::new();
        self.drag = None;
        if let Some(words) = &mut self.editing {
            if inside_element(slide, &words.key, at) {
                return out;
            }
            out.extend(words.end(Trigger::LeaveWords));
            self.editing = None;
            out.push(Intent::Text(None));
        }
        let before = self.selected.clone();
        match target {
            // A press on a selected group keeps the group: the menu acts on it, not on the
            // member under the pointer a primary press would step into.
            Some(t) if self.selected.contains(&t.key) || self.selected.contains(&t.top) => {}
            Some(t) => {
                let (key, ..) = self.level(slide.boxes(), t);
                self.selected = vec![key];
            }
            None => self.selected.clear(),
        }
        if self.selected != before {
            out.insert(0, Intent::Select(self.selected.clone()));
        }
        self.queued(out)
    }
}
