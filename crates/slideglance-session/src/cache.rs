//! The per-node applied-value cache.
//!
//! Applied values (`slideglance_model::resolve`) borrow from the deck, so the cache holds what
//! its user computes from them as an owned value `V`, per node of a slide. A node's applied
//! value depends on its own part and the parts it inherits from: its slide, the slide's layout,
//! the layout's master with its theme, and the presentation's default text style and table
//! styles. When a build changes any of those for a slide, every entry of that slide goes.
//!
//! Bound: entries are held only for the slides being shown or being laid out; a slide that
//! leaves both is released at once.

use std::collections::{BTreeMap, BTreeSet};

use slideglance_model::deck::Deck;
use slideglance_model::resolve::{ResolveError, Scope};
use slideglance_registry::kinds::SLIDE;
use slideglance_registry::part::PartChanges;

/// A node of a slide: the indices that lead to it from the slide's shape tree.
pub type NodePath = Vec<usize>;

/// Owned values computed from applied values, per node of the slides in use.
#[derive(Debug, Clone)]
pub struct AppliedCache<V> {
    entries: BTreeMap<String, BTreeMap<NodePath, V>>,
    shown: BTreeSet<String>,
    laid_out: BTreeSet<String>,
}

impl<V> Default for AppliedCache<V> {
    fn default() -> Self {
        AppliedCache {
            entries: BTreeMap::new(),
            shown: BTreeSet::new(),
            laid_out: BTreeSet::new(),
        }
    }
}

impl<V: Clone> AppliedCache<V> {
    /// The value of the node at `node` of the slide at `index` of `deck`: the cached one, or
    /// `compute` run on the slide's scope. The value is kept only while the slide is shown or
    /// being laid out.
    pub fn get(
        &mut self,
        deck: &Deck,
        index: usize,
        node: &[usize],
        compute: impl FnOnce(&Scope<'_>) -> V,
    ) -> Result<V, ResolveError> {
        let slide = deck.slides.get(index).ok_or(ResolveError::NoSlide(index))?;
        if let Some(v) = self.entries.get(&slide.key).and_then(|e| e.get(node)) {
            return Ok(v.clone());
        }
        let scope = Scope::slide(deck, index)?;
        let value = compute(&scope);
        if self.in_use(&slide.key) {
            self.entries
                .entry(slide.key.clone())
                .or_default()
                .insert(node.to_vec(), value.clone());
        }
        Ok(value)
    }
}

impl<V> AppliedCache<V> {
    /// Drops the entries of the slides a build changed.
    pub fn invalidate(&mut self, changes: &PartChanges) {
        if changes.all {
            self.entries.clear();
        } else {
            self.entries.retain(|key, _| !changes.contains(SLIDE, key));
        }
    }

    /// Sets the slides being shown, releasing the slides in use no longer.
    pub fn show(&mut self, slides: impl IntoIterator<Item = String>) {
        self.shown = slides.into_iter().collect();
        self.release();
    }

    /// Sets the slides being laid out, releasing the slides in use no longer.
    pub fn lay_out(&mut self, slides: impl IntoIterator<Item = String>) {
        self.laid_out = slides.into_iter().collect();
        self.release();
    }

    /// The entries held.
    pub fn len(&self) -> usize {
        self.entries.values().map(BTreeMap::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn in_use(&self, slide: &str) -> bool {
        self.shown.contains(slide) || self.laid_out.contains(slide)
    }

    fn release(&mut self) {
        let (shown, laid_out) = (&self.shown, &self.laid_out);
        self.entries
            .retain(|key, _| shown.contains(key) || laid_out.contains(key));
    }
}
