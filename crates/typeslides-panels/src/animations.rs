//! The animation pane's read functions (viewer.md 「애니메이션 창」): a slide's effects with the
//! shapes they target, the rows a pane lists for them, the order tags placed over the slide, and
//! the texts of the edit controls. The pane itself is each app's; both compose it from these and
//! the widgets of [`crate::widgets`].
//!
//! Everything is read from the slide's own `p:timing` (`effect_rows`) when it is asked for, so an
//! edit of the timing shows with the slide's next build; nothing is kept. One call reads the one
//! slide's timing tree and its shape tree: nothing grows with the deck.

use std::collections::BTreeSet;

use egui::{Pos2, Rect};
use typecore_canvas::PageTransform;
use typecore_draw::NodeKey;
use typecore_l10n::{Args, Key, Localizer, ScreenText};
use typecore_registry::Source;
use typeslides_model::deck::Slide;
use typeslides_model::effects::{EffectClass, EffectRow, EffectStart, effect_rows};
use typeslides_registry::effect_presets;

use crate::DeckView;
use crate::SlidesShownOf;
use crate::comments::element_found;
use crate::keys::{
    VIEWER_ANIMATIONS_ADD, VIEWER_ANIMATIONS_DELAY, VIEWER_ANIMATIONS_DELETE,
    VIEWER_ANIMATIONS_DURATION, VIEWER_ANIMATIONS_EARLIER, VIEWER_ANIMATIONS_EFFECT_APPEAR,
    VIEWER_ANIMATIONS_EFFECT_FADE, VIEWER_ANIMATIONS_EFFECT_FADEOUT,
    VIEWER_ANIMATIONS_EFFECT_FILLCOLOR, VIEWER_ANIMATIONS_EFFECT_FLOATIN,
    VIEWER_ANIMATIONS_EFFECT_FLYIN, VIEWER_ANIMATIONS_EFFECT_FONTCOLOR,
    VIEWER_ANIMATIONS_EFFECT_GROWSHRINK, VIEWER_ANIMATIONS_EFFECT_LINECOLOR,
    VIEWER_ANIMATIONS_EFFECT_MOTIONPATH, VIEWER_ANIMATIONS_EFFECT_SPIN,
    VIEWER_ANIMATIONS_EFFECT_SPLIT, VIEWER_ANIMATIONS_EFFECT_TRANSPARENCY,
    VIEWER_ANIMATIONS_EFFECT_WIPE, VIEWER_ANIMATIONS_EFFECT_ZOOM, VIEWER_ANIMATIONS_FROM,
    VIEWER_ANIMATIONS_LATER, VIEWER_ANIMATIONS_OPTIONS, VIEWER_ANIMATIONS_PRESERVED,
    VIEWER_ANIMATIONS_ROW, VIEWER_ANIMATIONS_ROW_LEFT_OUT, VIEWER_ANIMATIONS_SHAPE,
    VIEWER_ANIMATIONS_SIDE_BOTTOM, VIEWER_ANIMATIONS_SIDE_LEFT, VIEWER_ANIMATIONS_SIDE_RIGHT,
    VIEWER_ANIMATIONS_SIDE_TOP, VIEWER_ANIMATIONS_START, VIEWER_ANIMATIONS_START_AFTER,
    VIEWER_ANIMATIONS_START_CLICK, VIEWER_ANIMATIONS_START_WITH, VIEWER_ANIMATIONS_TAG,
    VIEWER_ANIMATIONS_TAG_AUTO, VIEWER_ANIMATIONS_TIMING,
};
use crate::widgets::{AnimationTag, EffectEditNames, EffectItem, tag_places};
use typecore_canvas::Answers;
use typecore_panels::shown::Shown;

/// An effect of a slide with the shape it targets.
#[derive(Clone, Debug)]
pub struct SlideEffect {
    pub row: EffectRow,
    /// The shape's key in the drawing, none for a target the slide does not hold.
    pub key: Option<NodeKey>,
    /// The shape's name as a pane shows it.
    pub name: String,
}

/// The effects of `slide`, in order, each with its shape. A shape is called by its words
/// (PowerPoint 16.114's pane), one with none by its name, and one with neither by its number.
#[must_use]
pub fn slide_effects(slide: &Slide, l10n: &Localizer) -> Vec<SlideEffect> {
    let Some(timing) = slide.slide.timing.as_deref() else {
        return Vec::new();
    };
    effect_rows(timing)
        .into_iter()
        .map(|row| {
            let found = row
                .spid
                .parse::<i64>()
                .ok()
                .and_then(|id| element_found(slide, id));
            let (key, name, text) = match found {
                Some((key, name, text)) => (Some(key), name, text),
                None => (None, None, None),
            };
            let name = match text.or_else(|| name.filter(|n| !n.is_empty())) {
                Some(name) => name,
                None => l10n
                    .text_with(
                        VIEWER_ANIMATIONS_SHAPE,
                        // A shape's number is an identifier, shown as the file has it.
                        &Args::new().text("number", &row.spid),
                    )
                    .as_str()
                    .to_owned(),
            };
            SlideEffect { row, key, name }
        })
        .collect()
}

/// Whether the shape `key` is among `selected`, or one of its members is.
#[must_use]
pub fn shape_selected(selected: &[NodeKey], key: &NodeKey) -> bool {
    selected.iter().any(|s| {
        s == key
            || s.as_str()
                .strip_prefix(key.as_str())
                .is_some_and(|rest| rest.starts_with('.'))
    })
}

/// The codes a row's text and a host read for how an effect starts and what it does: `click`,
/// `with` or `after`, and `entrance`, `emphasis`, `exit`, `path`, `media` or `other`.
#[must_use]
pub fn effect_codes(row: &EffectRow) -> (&'static str, &'static str) {
    let start = match row.start {
        EffectStart::Click => "click",
        EffectStart::With => "with",
        EffectStart::After => "after",
    };
    let class = match row.class {
        EffectClass::Entrance => "entrance",
        EffectClass::Emphasis => "emphasis",
        EffectClass::Exit => "exit",
        EffectClass::MotionPath => "path",
        EffectClass::Media => "media",
        EffectClass::Other => "other",
    };
    (start, class)
}

/// The rows of `effects`: a row is selected when its shape is among `selected` and lowered when
/// the `p:cNvPr` id of its shape is in `lowered`, which also says so to a screen reader.
#[must_use]
pub fn effect_items(
    effects: &[SlideEffect],
    selected: &[NodeKey],
    lowered: &BTreeSet<String>,
    l10n: &Localizer,
) -> Vec<EffectItem> {
    effects
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let (code, area) = effect_codes(&e.row);
            let name = l10n.text_with(
                VIEWER_ANIMATIONS_ROW,
                &Args::new()
                    .number("number", i as f64 + 1.0)
                    .text("code", code)
                    .text("area", area)
                    .text("name", &e.name),
            );
            let low = lowered.contains(&e.row.spid);
            let name = match low {
                true => l10n.text_with(
                    VIEWER_ANIMATIONS_ROW_LEFT_OUT,
                    &Args::new()
                        .text("name", name.as_str())
                        .text("code", "left-out"),
                ),
                false => name,
            };
            EffectItem {
                step: e.row.step,
                start: e.row.start,
                class: e.row.class,
                text: e.name.clone(),
                name,
                selected: e.key.as_ref().is_some_and(|k| shape_selected(selected, k)),
                lowered: low,
                preserved: None,
            }
        })
        .collect()
}

/// A shape's key, the screen place of its box's top left and its effects' steps and names.
type Tagged<'a> = (NodeKey, Pos2, Vec<(u32, &'a str)>);

/// An order tag placed over the slide: the shape it belongs to, its screen box and the tag.
#[derive(Debug)]
pub struct PlacedTag {
    pub key: NodeKey,
    pub rect: Rect,
    pub tag: AnimationTag,
}

/// The order tags of `effects`, the effects of `slide` shown in `view`, over the slide the
/// canvas drew, placed by the slide's screen transform `t`: each shape's tags stand one under
/// another at its box's top left, in the order of its effects, lit when the shape is selected
/// on the canvas. None before the canvas has drawn the slide.
#[must_use]
pub fn animation_tags(
    view: &DeckView,
    slide: &Slide,
    effects: &[SlideEffect],
    t: &PageTransform,
    l10n: &Localizer,
) -> Vec<PlacedTag> {
    let Some(drawn) = view.canvas.cache().kept(&slide.key, view.slide) else {
        return Vec::new();
    };
    let mut shapes: Vec<Tagged<'_>> = Vec::new();
    for e in effects {
        let Some(key) = &e.key else { continue };
        let Some(rect) = drawn.element_box(key).and_then(|b| b.rect) else {
            continue;
        };
        match shapes.iter_mut().find(|(k, _, _)| k == key) {
            Some((_, _, steps)) => steps.push((e.row.step, &e.name)),
            None => shapes.push((
                key.clone(),
                t.to_screen(rect.x, rect.y),
                vec![(e.row.step, &e.name)],
            )),
        }
    }
    let selected = &view.canvas.edit.selected;
    let mut placed = Vec::new();
    for (key, corner, steps) in shapes {
        let numbers: Vec<u32> = steps.iter().map(|(n, _)| *n).collect();
        let lit = shape_selected(selected, &key);
        for (rect, (step, name)) in tag_places(corner, &numbers).into_iter().zip(steps) {
            let text = match step {
                0 => l10n.text_with(VIEWER_ANIMATIONS_TAG_AUTO, &Args::new().text("name", name)),
                n => l10n.text_with(
                    VIEWER_ANIMATIONS_TAG,
                    &Args::new()
                        .number("number", f64::from(n))
                        .text("name", name),
                ),
            };
            placed.push(PlacedTag {
                key: key.clone(),
                rect,
                tag: AnimationTag::new(step, text).lit(lit),
            });
        }
    }
    placed
}

/// The texts of the edit controls in the UI language.
#[must_use]
pub fn effect_edit_names(l: &Localizer) -> EffectEditNames {
    EffectEditNames {
        delete: l.text(VIEWER_ANIMATIONS_DELETE),
        earlier: l.text(VIEWER_ANIMATIONS_EARLIER),
        later: l.text(VIEWER_ANIMATIONS_LATER),
        add: l.text(VIEWER_ANIMATIONS_ADD),
        options: l.text(VIEWER_ANIMATIONS_OPTIONS),
        timing: l.text(VIEWER_ANIMATIONS_TIMING),
        start: l.text(VIEWER_ANIMATIONS_START),
        starts: [
            l.text(VIEWER_ANIMATIONS_START_CLICK),
            l.text(VIEWER_ANIMATIONS_START_WITH),
            l.text(VIEWER_ANIMATIONS_START_AFTER),
        ],
        delay: l.text(VIEWER_ANIMATIONS_DELAY),
        duration: l.text(VIEWER_ANIMATIONS_DURATION),
        from: l.text(VIEWER_ANIMATIONS_FROM),
        sides: [
            l.text(VIEWER_ANIMATIONS_SIDE_TOP),
            l.text(VIEWER_ANIMATIONS_SIDE_RIGHT),
            l.text(VIEWER_ANIMATIONS_SIDE_BOTTOM),
            l.text(VIEWER_ANIMATIONS_SIDE_LEFT),
        ],
        preserved: l.text(VIEWER_ANIMATIONS_PRESERVED),
    }
}

/// The key of the text that names the effect component `name`.
fn preset_key(name: &str) -> Option<Key> {
    Some(match name {
        "Appear" => VIEWER_ANIMATIONS_EFFECT_APPEAR,
        "Fade" => VIEWER_ANIMATIONS_EFFECT_FADE,
        "FlyIn" => VIEWER_ANIMATIONS_EFFECT_FLYIN,
        "Wipe" => VIEWER_ANIMATIONS_EFFECT_WIPE,
        "Zoom" => VIEWER_ANIMATIONS_EFFECT_ZOOM,
        "Split" => VIEWER_ANIMATIONS_EFFECT_SPLIT,
        "FloatIn" => VIEWER_ANIMATIONS_EFFECT_FLOATIN,
        "FillColor" => VIEWER_ANIMATIONS_EFFECT_FILLCOLOR,
        "FontColor" => VIEWER_ANIMATIONS_EFFECT_FONTCOLOR,
        "GrowShrink" => VIEWER_ANIMATIONS_EFFECT_GROWSHRINK,
        "LineColor" => VIEWER_ANIMATIONS_EFFECT_LINECOLOR,
        "Spin" => VIEWER_ANIMATIONS_EFFECT_SPIN,
        "Transparency" => VIEWER_ANIMATIONS_EFFECT_TRANSPARENCY,
        "FadeOut" => VIEWER_ANIMATIONS_EFFECT_FADEOUT,
        "MotionPath" => VIEWER_ANIMATIONS_EFFECT_MOTIONPATH,
        _ => return None,
    })
}

/// The effect components the add list offers, in the registry's order: each component's name in
/// a deck's source and its name in the UI language. A component without a text of its own is
/// not offered.
#[must_use]
pub fn effect_presets_named(l10n: &Localizer) -> Vec<(&'static str, ScreenText)> {
    effect_presets()
        .filter_map(|p| preset_key(p.name).map(|k| (p.name, l10n.text(k))))
        .collect()
}

/// How an effect added for a shape names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EffectTarget {
    /// By the `key` the slide's source gives the shape.
    Key(String),
    /// By the place of the shape's element in the slide's own source, for a shape written
    /// without a key: the edit writes the key first, in the same step.
    Written(Source),
}

/// How an effect added on slide `slide` of the build `shown` names the shape `selected` (a key
/// of the drawing); none when the shape is not the slide's, or is written where one edit of it
/// would change more than this shape: inside a function component the slide calls, or once for
/// several shapes (a `map`). Reads the slide's own sites only.
#[must_use]
pub fn effect_target(shown: &Shown, slide: usize, selected: &NodeKey) -> Option<EffectTarget> {
    let deck = &shown.built()?.deck;
    let key = &deck.slides.get(slide)?.key;
    let path = selected
        .as_str()
        .strip_prefix(key.as_str())?
        .strip_prefix('/')?;
    let location: Vec<usize> = path
        .split('.')
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let sites = shown.sites()?;
    let site = &sites.unit_shape_at(slide, &location)?.site;
    if let Some(key) = site.element.as_ref().and_then(|e| e.key.clone()) {
        return Some(EffectTarget::Key(key));
    }
    let source = site.source.as_ref()?;
    let slide_calls = &sites.units.get(slide)?.call_stack;
    let once = site.call_stack == *slide_calls
        && sites.unit_written_through(slide, source, &site.call_stack) == 1;
    once.then(|| EffectTarget::Written(source.clone()))
}
