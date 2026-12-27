//! What can start an effect of a slide besides its turn in the slide's own sequence (viewer.md
//! 「애니메이션 창」 「트리거」): a click on a shape of the slide, or a media of it reaching one of
//! its bookmarks; what each is called in the lists of the pane's section and of the ribbon's
//! menu, and how the slide's source names it.
//!
//! One call walks the shape tree and the sites of the one slide once.

use std::collections::{BTreeMap, BTreeSet};

use typecore_draw::NodeKey;
use typecore_l10n::{Args, Localizer, ScreenText};
use typecore_registry::Source;
use typecore_registry::sites::ShapeSite;
use typeslides_author::edit::{EffectValue, WrittenTrigger};
use typeslides_model::deck::Slide;
use typeslides_model::effects::Trigger;
use typeslides_model::schema::p;

use crate::animations::{EffectTarget, Named, effect_target};
use crate::comments::{drawing_props, element_found, first_words};
use crate::keys::{VIEWER_ANIMATIONS_TRIGGER_BOOKMARK, VIEWER_ANIMATIONS_TRIGGER_SHAPE};
use crate::shown::SlidesShownOf;
use crate::widgets::{EffectStarter, EffectTriggers};
use typecore_panels::shown::Shown;

/// One thing of a slide that can start an effect, and what the lists call it.
#[derive(Clone, Debug, PartialEq)]
pub struct OfferedTrigger {
    pub by: Trigger,
    /// Its shape's name alone, for the ribbon's menu.
    pub title: ScreenText,
    /// Its shape's name and words, for the pane's list.
    pub name: ScreenText,
}

/// What can start an effect of one slide: its shapes in the order they stand, a group as one
/// shape and a hidden shape among them, as PowerPoint 16.114 lists them (measured), and the
/// bookmarks of its media.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SlideTriggers {
    pub shapes: Vec<OfferedTrigger>,
    pub bookmarks: Vec<OfferedTrigger>,
}

impl SlideTriggers {
    /// What of slide `slide` of the build `shown` can start an effect. A shape the slide's source
    /// cannot name ([`effect_target`]) is not offered.
    #[must_use]
    pub fn of(shown: &Shown, slide: usize, l10n: &Localizer) -> Self {
        let mut out = SlideTriggers::default();
        let deck = shown.built().map(|built| &built.deck);
        let tree = deck
            .and_then(|deck| deck.slides.get(slide))
            .and_then(|slide| slide.slide.c_sld.as_deref()?.sp_tree.as_deref());
        if let Some(tree) = tree {
            out.offer(tree, &named_places(shown, slide), l10n);
        }
        out
    }

    fn offer(&mut self, tree: &p::GroupShape, named: &BTreeSet<&[usize]>, l10n: &Localizer) {
        for (index, child) in tree.choice.iter().enumerate() {
            let props = drawing_props(child).filter(|_| named.contains(&[index][..]));
            let Some((props, id)) = props.and_then(|p| Some((p, p.id?))) else {
                continue;
            };
            let spid = id.to_string();
            let shape = Named::called_so(props.name.clone(), first_words(child));
            let title = shape.titled(&spid, l10n);
            let shape = shape.in_full(&spid, l10n);
            let named_so = |name: &str| {
                l10n.text_with(
                    VIEWER_ANIMATIONS_TRIGGER_SHAPE,
                    &Args::new().text("name", name),
                )
            };
            self.shapes.push(OfferedTrigger {
                by: Trigger::Click(spid.clone()),
                title: named_so(&title),
                name: named_so(&shape),
            });
            let marked = |name: &str, bookmark: &str| {
                l10n.text_with(
                    VIEWER_ANIMATIONS_TRIGGER_BOOKMARK,
                    &Args::new().text("name", name).text("bookmark", bookmark),
                )
            };
            self.bookmarks
                .extend(bookmarks(child).map(|name| OfferedTrigger {
                    by: Trigger::Bookmark {
                        spid: spid.clone(),
                        name: name.to_owned(),
                    },
                    title: marked(&title, name),
                    name: marked(&shape, name),
                }));
        }
    }

    /// What the lists are for an effect `by` starts now; `written` says whether the slide's source
    /// writes what starts it as a value the pane can change.
    #[must_use]
    pub fn section(&self, by: Option<&Trigger>, written: bool) -> EffectTriggers {
        let names = |all: &[OfferedTrigger]| all.iter().map(|o| o.name.clone()).collect();
        EffectTriggers {
            shapes: names(&self.shapes),
            bookmarks: names(&self.bookmarks),
            now: written.then(|| self.starter(by)),
        }
    }

    /// Where `by`, what starts an effect now, stands in the lists.
    #[must_use]
    pub fn starter(&self, by: Option<&Trigger>) -> EffectStarter {
        let place = |all: &[OfferedTrigger], by: &Trigger| all.iter().position(|o| o.by == *by);
        match by {
            None => EffectStarter::Own,
            Some(by @ Trigger::Click(_)) => EffectStarter::Shape(place(&self.shapes, by)),
            Some(by @ Trigger::Bookmark { .. }) => {
                EffectStarter::Bookmark(place(&self.bookmarks, by))
            }
        }
    }

    /// The trigger the lists hold at `starter`: `Some(None)` for the slide's own sequence, none
    /// for a place that holds nothing.
    #[must_use]
    pub fn trigger(&self, starter: EffectStarter) -> Option<Option<&Trigger>> {
        let (all, place) = match starter {
            EffectStarter::Own => return Some(None),
            EffectStarter::Shape(place) => (&self.shapes, place),
            EffectStarter::Bookmark(place) => (&self.bookmarks, place),
        };
        all.get(place?).map(|offered| Some(&offered.by))
    }
}

/// The bookmarks of the media `child` plays, by name, in the order the file lists them.
fn bookmarks(child: &p::GroupShapeChoiceChoice) -> impl Iterator<Item = &str> {
    let picture = match child {
        p::GroupShapeChoiceChoice::Pic(picture) => Some(picture),
        _ => None,
    };
    let stated = picture
        .and_then(|picture| picture.nv_pic_pr.as_deref()?.nv_pr.as_deref())
        .and_then(|stated| stated.ext_lst.as_deref());
    stated
        .into_iter()
        .flat_map(|list| &list.ext)
        .filter_map(|extension| extension.media.as_deref()?.bmk_lst.as_deref())
        .flat_map(|list| &list.bmk)
        .filter_map(|mark| mark.name.as_deref())
}

/// The name of the bookmark at `place` among the ones the media of the element of `slide` whose
/// `p:cNvPr` id is `id` lists.
#[must_use]
pub fn media_bookmark(slide: &Slide, id: i64, place: usize) -> Option<String> {
    let tree = slide.slide.c_sld.as_deref()?.sp_tree.as_deref()?;
    let of_id = |child: &&p::GroupShapeChoiceChoice| {
        drawing_props(child).is_some_and(|props| props.id == Some(id))
    };
    let mut marks = bookmarks(tree.choice.iter().find(of_id)?);
    marks.nth(place).map(str::to_owned)
}

/// The places in the shape tree of slide `slide` whose elements the slide's source can name
/// ([`effect_target`]): written with a key, or written once in the slide itself. One pass over
/// the slide's own sites.
fn named_places(shown: &Shown, slide: usize) -> BTreeSet<&[usize]> {
    let Some(sites) = shown.sites() else {
        return BTreeSet::new();
    };
    let calls = sites.units.get(slide).map(|site| &site.call_stack);
    let run = sites.unit_run(slide);
    let own = |s: &&ShapeSite| Some(&s.site.call_stack) == calls;
    let mut written: BTreeMap<&Source, usize> = BTreeMap::new();
    for source in run
        .iter()
        .filter(own)
        .filter_map(|s| s.site.source.as_ref())
    {
        *written.entry(source).or_default() += 1;
    }
    let keyed = |s: &ShapeSite| s.site.element.as_ref().is_some_and(|e| e.key.is_some());
    let once = |s: &ShapeSite| {
        let source = s.site.source.as_ref();
        own(&s) && source.is_some_and(|source| written.get(source) == Some(&1))
    };
    run.iter()
        .filter(|s| keyed(s) || once(s))
        .map(|s| s.location.as_slice())
        .collect()
}

/// How slide `slide` of the build `shown` names `by` in the `trigger` of one of its effects; none
/// where the shape cannot be named ([`effect_target`]).
#[must_use]
pub fn written_trigger(shown: &Shown, slide: usize, by: &Trigger) -> Option<WrittenTrigger> {
    let key = trigger_key(shown, slide, by)?;
    let bookmark = match by {
        Trigger::Click(_) => None,
        Trigger::Bookmark { name, .. } => Some(name.clone()),
    };
    Some(match effect_target(shown, slide, &key)? {
        EffectTarget::Key(key) => {
            WrittenTrigger::Value(EffectValue::trigger(&key, bookmark.as_deref()))
        }
        EffectTarget::Written(shape) => WrittenTrigger::ByShape { shape, bookmark },
    })
}

/// The element `by` names, as the canvas names it.
fn trigger_key(shown: &Shown, slide: usize, by: &Trigger) -> Option<NodeKey> {
    let slide = shown.built()?.deck.slides.get(slide)?;
    let (key, _, _) = element_found(slide, by.spid().parse().ok()?)?;
    Some(key)
}
