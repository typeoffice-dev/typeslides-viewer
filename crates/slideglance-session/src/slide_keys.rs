//! The slides of a build by key, and the slides two builds differ in read from the slides the
//! later build made fresh ([`slideglance_doc::Memo::fresh_slides`]) instead of from every slide.
//!
//! Bound: one key and one layout name per slide of the last build, made again only when the
//! slide count changes or a fresh slide carries another key or layout than the slide that stood
//! at its index; otherwise the index of the build before is shared.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use slideglance_doc::Built;
use slideglance_model::deck::Deck;

use crate::cache::{PartChanges, files_differ, inherited, same_master, target_differs};

/// The slides of one build by key and by the slide layout they name.
#[derive(Debug, Default)]
pub struct SlideKeys {
    /// The key and the slide layout of each slide, by index.
    slides: Vec<(String, String)>,
    /// The index of the first slide with each key.
    by_key: HashMap<String, usize>,
    /// The slides naming each slide layout, by index in order.
    by_layout: HashMap<String, Vec<usize>>,
    /// Whether a key names more than one slide.
    shared: bool,
}

impl SlideKeys {
    /// The index of the slides of `deck`.
    pub fn of(deck: &Deck) -> SlideKeys {
        let mut keys = SlideKeys::default();
        for (index, slide) in deck.slides.iter().enumerate() {
            keys.slides.push((slide.key.clone(), slide.layout.clone()));
            if keys.by_key.contains_key(&slide.key) {
                keys.shared = true;
            } else {
                keys.by_key.insert(slide.key.clone(), index);
            }
            keys.by_layout
                .entry(slide.layout.clone())
                .or_default()
                .push(index);
        }
        keys
    }

    /// The index of the first slide with `key`.
    pub fn index(&self, key: &str) -> Option<usize> {
        self.by_key.get(key).copied()
    }

    /// The number of slides.
    pub fn len(&self) -> usize {
        self.slides.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slides.is_empty()
    }

    /// The slides naming the slide layout `layout`, by index in order.
    pub fn naming_layout(&self, layout: &str) -> &[usize] {
        self.by_layout.get(layout).map_or(&[], Vec::as_slice)
    }

    /// Whether a key names more than one slide.
    pub fn has_shared_keys(&self) -> bool {
        self.shared
    }

    /// The index of `deck`, a build whose fresh slides are `fresh`, made from the build `this`
    /// indexes: `this` itself where the slide count holds and every fresh slide carries the key
    /// and layout of the slide that stood at its index (every other slide is that very slide).
    pub(crate) fn after(this: &Arc<SlideKeys>, deck: &Deck, fresh: &[usize]) -> Arc<SlideKeys> {
        let holds =
            deck.slides.len() == this.slides.len()
                && fresh.iter().all(|&i| {
                    deck.slides.get(i).zip(this.slides.get(i)).is_some_and(
                        |(slide, (key, layout))| slide.key == *key && slide.layout == *layout,
                    )
                });
        match holds {
            true => Arc::clone(this),
            false => Arc::new(SlideKeys::of(deck)),
        }
    }
}

/// What reading the changes of a build cost, counted over the session's life.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ChangeWork {
    /// Slides whose change a build's comparison read, one by one.
    pub slides_read: u64,
    /// Slides compared part against part, their hashes missing.
    pub slides_compared: u64,
    /// Builds compared slide by slide over the whole deck: the first build after a preview,
    /// a build of every file, and a deck where one key names two slides.
    pub whole_walks: u64,
}

/// The fresh slides of `new` against `old`, with both indexes: what the comparison reads.
pub(crate) struct Fresh<'b> {
    pub old: &'b Built,
    pub new: &'b Built,
    pub fresh: &'b [usize],
    pub old_keys: &'b SlideKeys,
    pub new_keys: &'b SlideKeys,
}

impl Fresh<'_> {
    /// [`PartChanges::between`] the two builds, reading the fresh slides and the slides of
    /// the slide layouts whose inherited parts changed.
    pub(crate) fn between(&self, work: &mut ChangeWork) -> PartChanges {
        let (old_deck, new_deck) = (&*self.old.deck, &*self.new.deck);
        if old_deck.presentation != new_deck.presentation
            || old_deck.table_styles != new_deck.table_styles
        {
            return PartChanges::everything();
        }
        let mut slides = BTreeSet::new();
        let mut layouts = inherited_changed(old_deck, new_deck);
        // A slide naming a slide layout neither deck has inherits nothing it can be said to
        // keep.
        layouts.extend(
            self.new_keys
                .by_layout
                .keys()
                .filter(|layout| inherited(new_deck, layout).is_none())
                .cloned(),
        );
        for layout in layouts {
            for &index in self.new_keys.naming_layout(&layout) {
                work.slides_read += 1;
                slides.insert(new_deck.slides[index].key.clone());
            }
        }
        for &index in self.fresh {
            let Some(slide) = new_deck.slides.get(index) else {
                continue;
            };
            work.slides_read += 1;
            let Some(from) = self.old_keys.index(&slide.key) else {
                slides.insert(slide.key.clone());
                continue;
            };
            let same = Arc::ptr_eq(&old_deck.slides[from], slide)
                || match (
                    self.old.slide_hashes.get(from),
                    self.new.slide_hashes.get(index),
                ) {
                    (Some(a), Some(b)) => a == b,
                    _ => {
                        work.slides_compared += 1;
                        *old_deck.slides[from] == **slide
                    }
                };
            if !same {
                slides.insert(slide.key.clone());
            }
        }
        PartChanges { all: false, slides }
    }

    /// [`PartChanges::drawn_between`] the two builds, `applied` being what
    /// [`Fresh::between`] found: the fresh slides whose related files or parts changed, and
    /// the slides of the slide layouts whose own or master's related files or parts changed.
    pub(crate) fn drawn_between(
        &self,
        applied: &PartChanges,
        work: &mut ChangeWork,
    ) -> PartChanges {
        let mut changes = applied.clone();
        if changes.all {
            return changes;
        }
        let (old_deck, new_deck) = (&*self.old.deck, &*self.new.deck);
        for &index in self.fresh {
            let Some(slide) = new_deck.slides.get(index) else {
                continue;
            };
            if changes.slides.contains(&slide.key) {
                continue;
            }
            let hashed = self
                .old_keys
                .index(&slide.key)
                .and_then(|from| self.old.slide_hashes.get(from))
                .is_some_and(|a| self.new.slide_hashes.get(index) == Some(a));
            let own = slide.rels.iter().any(|rel| match hashed {
                true => files_differ(old_deck, new_deck, &rel.target),
                false => target_differs(old_deck, new_deck, &rel.target),
            });
            if own {
                changes.slides.insert(slide.key.clone());
            }
        }
        for master in &new_deck.masters {
            let master_differs = master
                .rels
                .iter()
                .any(|rel| target_differs(old_deck, new_deck, &rel.target));
            for layout in &master.layouts {
                let differs = master_differs
                    || layout
                        .rels
                        .iter()
                        .any(|rel| target_differs(old_deck, new_deck, &rel.target));
                if !differs {
                    continue;
                }
                for &index in self.new_keys.naming_layout(&layout.key) {
                    work.slides_read += 1;
                    changes.slides.insert(new_deck.slides[index].key.clone());
                }
            }
        }
        changes
    }
}

/// The slide layouts, by key, whose part or master differs between `old` and `new`, with the
/// layouts `old` has and `new` does not; read once per slide layout of the two decks.
fn inherited_changed(old: &Deck, new: &Deck) -> BTreeSet<String> {
    let mut changed = BTreeSet::new();
    for master in &new.masters {
        for layout in &master.layouts {
            let same = inherited(old, &layout.key)
                .is_some_and(|(m, l)| l == layout && same_master(m, master));
            if !same {
                changed.insert(layout.key.clone());
            }
        }
    }
    for master in &old.masters {
        for layout in &master.layouts {
            if inherited(new, &layout.key).is_none() {
                changed.insert(layout.key.clone());
            }
        }
    }
    changed
}
