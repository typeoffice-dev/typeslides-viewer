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

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use slideglance_doc::Built;
use slideglance_model::deck::{Deck, Layout, Master, RelTarget, Relationship};
use slideglance_model::resolve::{ResolveError, Scope};

/// A node of a slide: the indices that lead to it from the slide's shape tree.
pub type NodePath = Vec<usize>;

/// The slides whose applied values a build may have changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PartChanges {
    /// Every slide: a part all of them inherit from changed.
    pub all: bool,
    /// These slides, by key.
    pub slides: BTreeSet<String>,
}

impl PartChanges {
    /// Every slide.
    pub fn everything() -> Self {
        PartChanges {
            all: true,
            slides: BTreeSet::new(),
        }
    }

    /// The slides whose part, or a part they inherit from, differs between the builds `old`
    /// and `new`. A slide is found in `old` by its key and is the same part where the builds
    /// share it or its hash is the same ([`Built::slide_hashes`]); what it inherits is compared
    /// once per layout it names, so a build that changed one slide compares that slide alone.
    pub fn between(old: &Built, new: &Built) -> Self {
        Self::between_counting(old, new).0
    }

    /// [`Self::between`], with the slides whose parts it compared in depth.
    pub(crate) fn between_counting(old: &Built, new: &Built) -> (Self, usize) {
        let (old_deck, new_deck) = (&*old.deck, &*new.deck);
        if old_deck.presentation != new_deck.presentation
            || old_deck.table_styles != new_deck.table_styles
        {
            return (PartChanges::everything(), 0);
        }
        let before = Slides::of(old);
        let mut inherits = Inherits::default();
        let mut compared = 0;
        let slides = new_deck
            .slides
            .iter()
            .enumerate()
            .filter(|(index, slide)| {
                let Some(from) = before.index(&slide.key) else {
                    return true;
                };
                let same = Arc::ptr_eq(&old_deck.slides[from], slide)
                    || match (old.slide_hashes.get(from), new.slide_hashes.get(*index)) {
                        (Some(a), Some(b)) => a == b,
                        _ => {
                            compared += 1;
                            *old_deck.slides[from] == ***slide
                        }
                    };
                !same || inherits.changed(old_deck, new_deck, &slide.layout)
            })
            .map(|(_, s)| s.key.clone())
            .collect();
        (PartChanges { all: false, slides }, compared)
    }

    /// The slides whose drawing may differ between `old` and `new`: those `applied` names
    /// (what [`Self::between`] reports for the two builds), and those whose slide, layout or
    /// master relates a file whose bytes changed under the same path, or a chart, extended
    /// chart or diagram part that changed (with the files the chart parts relate). A drawing
    /// depends on all of these, applied values on the parts alone. Where a slide's hash is the
    /// same, the parts it relates are (the hash covers them by content) and only the files
    /// they relate are compared; a layout's and a master's relations are read once per layout.
    pub fn drawn_between(old: &Built, new: &Built, applied: &PartChanges) -> Self {
        let mut changes = applied.clone();
        if changes.all {
            return changes;
        }
        let (old_deck, new_deck) = (&*old.deck, &*new.deck);
        let before = Slides::of(old);
        let mut layouts: HashMap<&str, bool> = HashMap::new();
        for (index, slide) in new_deck.slides.iter().enumerate() {
            if changes.slides.contains(&slide.key) {
                continue;
            }
            let Some((master, layout)) = inherited(new_deck, &slide.layout) else {
                continue;
            };
            let hashed = before
                .index(&slide.key)
                .and_then(|from| old.slide_hashes.get(from))
                .is_some_and(|a| new.slide_hashes.get(index) == Some(a));
            let own = slide.rels.iter().any(|rel| {
                if hashed {
                    files_differ(old_deck, new_deck, &rel.target)
                } else {
                    target_differs(old_deck, new_deck, &rel.target)
                }
            });
            let inherited = *layouts.entry(slide.layout.as_str()).or_insert_with(|| {
                layout
                    .rels
                    .iter()
                    .chain(&master.rels)
                    .any(|rel| target_differs(old_deck, new_deck, &rel.target))
            });
            if own || inherited {
                changes.slides.insert(slide.key.clone());
            }
        }
        changes
    }

    /// Adds the slides of `other`.
    pub fn merge(&mut self, other: PartChanges) {
        self.all |= other.all;
        if !self.all {
            self.slides.extend(other.slides);
        } else {
            self.slides.clear();
        }
    }

    pub fn is_empty(&self) -> bool {
        !self.all && self.slides.is_empty()
    }
}

/// The slides of a build by key.
struct Slides<'d>(HashMap<&'d str, usize>);

impl<'d> Slides<'d> {
    fn of(built: &'d Built) -> Self {
        let mut by_key = HashMap::new();
        for (i, slide) in built.deck.slides.iter().enumerate() {
            by_key.entry(slide.key.as_str()).or_insert(i);
        }
        Slides(by_key)
    }

    /// The index of the slide with `key`; the first such slide where two share it.
    fn index(&self, key: &str) -> Option<usize> {
        self.0.get(key).copied()
    }
}

/// Whether what the slides naming a layout inherit differs between two decks, by layout,
/// as far as asked.
#[derive(Default)]
struct Inherits(HashMap<String, bool>);

impl Inherits {
    fn changed(&mut self, old: &Deck, new: &Deck, layout: &str) -> bool {
        if let Some(changed) = self.0.get(layout) {
            return *changed;
        }
        let changed = match (inherited(old, layout), inherited(new, layout)) {
            (Some((m_old, l_old)), Some((m_new, l_new))) => {
                l_old != l_new || !same_master(m_old, m_new)
            }
            _ => true,
        };
        self.0.insert(layout.to_string(), changed);
        changed
    }
}

/// The master and layout a slide naming `layout` inherits from.
pub(crate) fn inherited<'d>(deck: &'d Deck, layout: &str) -> Option<(&'d Master, &'d Layout)> {
    deck.masters
        .iter()
        .find_map(|m| m.layouts.iter().find(|l| l.key == layout).map(|l| (m, l)))
}

/// Whether what `target` names differs between `old` and `new`, where both decks state the
/// relationship alike (the part holding it is equal in both).
pub(crate) fn target_differs(old: &Deck, new: &Deck, target: &RelTarget) -> bool {
    match target {
        RelTarget::Asset(path) => old.assets.id(path) != new.assets.id(path),
        RelTarget::Chart(i) => match (old.charts.get(*i), new.charts.get(*i)) {
            (Some(a), Some(b)) => a != b || rels_differ(old, new, &b.rels),
            (a, b) => a.is_some() != b.is_some(),
        },
        RelTarget::ExtendedChart(i) => {
            match (old.extended_charts.get(*i), new.extended_charts.get(*i)) {
                (Some(a), Some(b)) => a != b || rels_differ(old, new, &b.rels),
                (a, b) => a.is_some() != b.is_some(),
            }
        }
        RelTarget::Diagram(i) => old.diagrams.get(*i) != new.diagrams.get(*i),
        RelTarget::External(_)
        | RelTarget::Slide(_)
        | RelTarget::Workbook
        | RelTarget::Tags(_)
        | RelTarget::Internal(_) => false,
    }
}

/// Whether a file `target` names, or one the chart part it names relates, has other bytes in
/// `new` than in `old`, the parts themselves known to be alike.
pub(crate) fn files_differ(old: &Deck, new: &Deck, target: &RelTarget) -> bool {
    match target {
        RelTarget::Asset(path) => old.assets.id(path) != new.assets.id(path),
        RelTarget::Chart(i) => new
            .charts
            .get(*i)
            .is_some_and(|c| rels_differ(old, new, &c.rels)),
        RelTarget::ExtendedChart(i) => new
            .extended_charts
            .get(*i)
            .is_some_and(|c| rels_differ(old, new, &c.rels)),
        _ => false,
    }
}

/// Whether a file a chart part relates has other bytes in `new` than in `old`.
fn rels_differ(old: &Deck, new: &Deck, rels: &[Relationship]) -> bool {
    rels.iter().any(|rel| match &rel.target {
        RelTarget::Asset(path) => old.assets.id(path) != new.assets.id(path),
        _ => false,
    })
}

/// Whether two masters give their slides the same values: the master part and its theme.
/// Its other layouts are not inherited by a slide.
pub(crate) fn same_master(a: &Master, b: &Master) -> bool {
    a.key == b.key && a.master == b.master && a.rels == b.rels && a.theme == b.theme
}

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
            self.entries.retain(|key, _| !changes.slides.contains(key));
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    use slideglance_doc::{Changed, ENTRY, Files, Memo, read_folder};

    use super::*;

    /// The test deck's master with `count` slides, each in its own module.
    fn deck(count: usize) -> Files {
        let base = read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/deck"))
            .expect("the test deck reads");
        let mut files: Files = base
            .into_iter()
            .filter(|(path, _)| !path.starts_with("slides/") && path != ENTRY)
            .collect();
        let (mut imports, mut calls) = (String::new(), String::new());
        for i in 0..count {
            imports.push_str(&format!("import S{i} from \"./slides/s{i}\";\n"));
            calls.push_str(&format!("    <S{i} />\n"));
            files.insert(format!("slides/s{i}.tsx"), slide(i, "text").into_bytes());
        }
        files.insert(
            ENTRY.into(),
            format!(
                "import {{ Presentation }} from \"@slideglance/components\";\n\
                 import {{ CorporateMaster }} from \"./masters/corporate\";\n{imports}\n\
                 export default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    <CorporateMaster />\n{calls}  </Presentation>\n);\n"
            )
            .into_bytes(),
        );
        files
    }

    fn slide(i: usize, word: &str) -> String {
        format!(
            "import {{ P, Slide, TextBox, Title }} from \"@slideglance/components\";\n\n\
             export default function S{i}() {{\n  return (\n    <Slide layout=\"title-content\" key=\"s{i}\">\n      <Title>Slide {i}</Title>\n      <TextBox key=\"box\" frame={{{{ x: \"3cm\", y: \"6cm\", width: \"12cm\", height: \"6cm\" }}}}>\n        <P>{word}</P>\n      </TextBox>\n    </Slide>\n  );\n}}\n"
        )
    }

    /// The changes one slide's edit makes in a deck of `count` slides, with the slides
    /// compared in depth.
    fn one_edit(count: usize) -> (PartChanges, PartChanges, usize) {
        let mut files = deck(count);
        let mut memo = Memo::default();
        let old = memo
            .build(&files, ENTRY, None, &Changed::All)
            .expect("the deck builds");
        let path = format!("slides/s{}.tsx", count / 2);
        files.insert(path.clone(), slide(count / 2, "edited").into_bytes());
        let new = memo
            .build(&files, ENTRY, None, &Changed::Files(BTreeSet::from([path])))
            .expect("the edit builds");
        let (applied, compared) = PartChanges::between_counting(&old, &new);
        let drawn = PartChanges::drawn_between(&old, &new, &applied);
        (applied, drawn, compared)
    }

    #[test]
    fn one_edit_compares_no_slide_in_depth_in_a_deck_ten_times_larger() {
        for count in [10, 100] {
            let (applied, drawn, compared) = one_edit(count);
            let edited = BTreeSet::from([format!("s{}", count / 2)]);
            assert_eq!(applied.slides, edited);
            assert!(!applied.all);
            assert_eq!(drawn, applied);
            assert_eq!(compared, 0, "{count} slides");
        }
    }
}
