//! The part of the composed box a composition key changes: where two drawings of the slide
//! differ, and the items of a drawing that can draw there.
//!
//! The box's picture is rastered with its own transform from the box's top left corner. The
//! raster engine holds device coordinates as `f32` from its target's corner, so a part of the
//! box rastered through a transform moved to the part's corner is not the box's pixels there
//! (`docs/design/viewer.md`, 「입력기 조합」). A target of the box's width cut at the bottom of
//! the part, through the box's own transform, is: its rows are the box's rows, byte for byte.
//! So a key rasters the rows from the box's top to the bottom of what it changed, with only the
//! items that can draw in the changed rows, and lays those rows over the box's texture; the
//! rows above them are drawn by few items and thrown away.

use slideglance_draw::{Affine, DisplayList, Group, Item, Rect as SlideRect};

use crate::layer_pixels::item_reach;

/// How two drawings of a slide differ.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Change {
    /// They draw the same pixels.
    Same,
    /// They draw the same pixels outside this box, in slide px.
    Within(SlideRect),
    /// They may differ anywhere: an index of their face or image tables names another entry
    /// in each.
    Anywhere,
}

/// Where `after` draws other pixels than `before`. Items equal in both, in the same order, draw
/// the same pixels; a group whose own properties are equal and that composites its items pixel
/// by pixel (no filter or mask, which read pixels beyond each item) is compared item by item;
/// every other item that differs counts where it can draw, in both drawings.
pub(super) fn changed(before: &DisplayList, after: &DisplayList) -> Change {
    // An item names its face and image by index: equal items draw alike while every index both
    // tables hold names the same entry, as when one table extends the other.
    if !extends(before.faces(), after.faces()) || !extends(before.images(), after.images()) {
        return Change::Anywhere;
    }
    let mut out = None;
    differing(&before.items, &after.items, Affine::IDENTITY, &mut out);
    out.map_or(Change::Same, Change::Within)
}

/// Whether the shorter of `a` and `b` is the start of the longer.
fn extends<T: PartialEq>(a: &[T], b: &[T]) -> bool {
    let n = a.len().min(b.len());
    a[..n] == b[..n]
}

fn add(out: &mut Option<SlideRect>, item: &Item, at: Affine) {
    if let Some(r) = item_reach(item, at) {
        *out = Some(out.map_or(r, |o| o.union(r)));
    }
}

fn differing(a: &[Item], b: &[Item], at: Affine, out: &mut Option<SlideRect>) {
    let head = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let (a, b) = (&a[head..], &b[head..]);
    let tail = a
        .iter()
        .rev()
        .zip(b.iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (a, b) = (&a[..a.len() - tail], &b[..b.len() - tail]);
    if a.len() == b.len() {
        for (x, y) in a.iter().zip(b) {
            match (x, y) {
                (Item::Group(g), Item::Group(h)) if pixelwise(g) && same_but_items(g, h) => {
                    differing(&g.items, &h.items, at.then(g.transform), out);
                }
                _ if x == y => {}
                _ => {
                    add(out, x, at);
                    add(out, y, at);
                }
            }
        }
    } else {
        for item in a.iter().chain(b) {
            add(out, item, at);
        }
    }
}

/// Whether `g` draws each of its items' pixels on its own: no filter or mask reading the
/// pixels its items draw elsewhere. A clip and an opacity act on each pixel alone.
fn pixelwise(g: &Group) -> bool {
    g.filter.is_none() && g.mask.is_none()
}

fn same_but_items(g: &Group, h: &Group) -> bool {
    g.transform == h.transform
        && g.opacity == h.opacity
        && g.clip == h.clip
        && g.mask == h.mask
        && g.filter == h.filter
        && g.key == h.key
        && g.snap == h.snap
        && g.link == h.link
}

/// The items of `items` that can draw inside `r` (slide px), groups that composite pixel by
/// pixel cut to their own items that can: the rest draw nothing in `r`, so drawing these gives
/// the same pixels there.
pub(super) fn items_within(items: &[Item], r: SlideRect) -> Vec<Item> {
    within(items, r, Affine::IDENTITY)
}

fn within(items: &[Item], r: SlideRect, at: Affine) -> Vec<Item> {
    let mut out = Vec::new();
    for item in items {
        if !item_reach(item, at).is_some_and(|b| overlaps(b, r)) {
            continue;
        }
        match item {
            Item::Group(g) if pixelwise(g) => {
                let kept = within(&g.items, r, at.then(g.transform));
                if !kept.is_empty() {
                    out.push(Item::Group(Group {
                        transform: g.transform,
                        opacity: g.opacity,
                        clip: g.clip.clone(),
                        mask: None,
                        filter: None,
                        key: g.key.clone(),
                        snap: g.snap.clone(),
                        link: g.link.clone(),
                        items: kept,
                    }));
                }
            }
            _ => out.push(item.clone()),
        }
    }
    out
}

fn overlaps(a: SlideRect, b: SlideRect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}
