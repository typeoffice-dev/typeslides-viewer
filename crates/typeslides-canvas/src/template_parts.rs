//! What a slide master's or a slide layout's picture is drawn from, and the pictures kept while
//! those parts stay the same ([`TemplatePictures`]): the galleries' layout pictures
//! ([`crate::LayoutPictures`]) and the pictures of the slide master view's list
//! ([`crate::MasterPageCache`]).
//!
//! A picture is held to the parts it was drawn from (its master's own part, theme and
//! relations, the layout for a layout's picture, the slide size, the contents of the files they
//! name), checked once per build the deck comes from: a build that changed a slide keeps every
//! picture, one that changed a layout drops that layout's pictures alone, one that changed a
//! master drops its own and its layouts'.

use std::collections::BTreeMap;
use std::sync::{Arc, Weak};

use egui::{ColorImage, Context, TextureHandle, TextureId, TextureOptions};
use typecore_canvas::drawn::{picture_scale, pixels};
use typecore_canvas::error::CanvasError;
use typecore_model::assets::AssetId;
use typecore_model::relationship::{RelTarget, Relationship};
use typecore_model::schema::a;
use typecore_raster::ImageCache;
use typecore_registry::part::PartId;
use typecore_render::error::RenderError;
use typeslides_model::deck::{Deck, Layout, Master};
use typeslides_model::schema::p;
use typeslides_registry::kinds::{MASTER, layout_id};
use typeslides_render::{Rendered, slide_size};

/// A master of a deck, alone or with one of its layouts: what a picture or a page is of.
#[derive(Clone, Copy)]
pub(crate) struct Template<'d> {
    pub deck: &'d Deck,
    pub master: &'d Master,
    pub layout: Option<&'d Layout>,
}

/// The parts of a [`Template`], borrowed: equal when a drawing of one is a drawing of the other.
#[derive(PartialEq)]
struct Parts<'d> {
    master: &'d p::SlideMaster,
    rels: &'d [Relationship],
    theme: &'d a::OfficeStyleSheet,
    theme_rels: &'d [Relationship],
    layout: Option<&'d Layout>,
    /// The presentation's default text style, which every text of the deck resolves through.
    text: Option<&'d a::TextListStyle>,
    size: (f64, f64),
    files: Vec<Option<AssetId>>,
}

impl<'d> Template<'d> {
    fn parts(self) -> Parts<'d> {
        Parts {
            master: &self.master.master,
            rels: &self.master.rels,
            theme: &self.master.theme,
            theme_rels: &self.master.theme_rels,
            layout: self.layout,
            text: self.deck.presentation.default_text_style.as_deref(),
            size: slide_size(self.deck),
            files: self.files(),
        }
    }

    /// The identities of the contents of the files the master, its theme and the layout name,
    /// in the order they name them: none for a name the deck holds no file at.
    fn files(self) -> Vec<Option<AssetId>> {
        contents(
            self.deck,
            self.master
                .rels
                .iter()
                .chain(&self.master.theme_rels)
                .chain(self.layout.iter().flat_map(|l| &l.rels)),
        )
    }

    /// Whether a drawing of `self` is a drawing of `other`: the same parts, the same slide
    /// size and the same contents of the files they name.
    pub(crate) fn same_as(self, other: Template<'_>) -> bool {
        self.parts() == other.parts()
    }
}

/// The identities of the contents of the files of `deck` that `rels` name, in their order: none
/// for a name the deck holds no file at.
pub(crate) fn contents<'d>(
    deck: &Deck,
    rels: impl Iterator<Item = &'d Relationship>,
) -> Vec<Option<AssetId>> {
    rels.filter_map(|r| match &r.target {
        RelTarget::Asset(path) => Some(deck.assets.id(path)),
        _ => None,
    })
    .collect()
}

/// The keys of the masters and the layouts of `old` whose pages `new` draws otherwise, or no
/// longer holds: a master whose own parts differ, with every layout of it, and a layout that
/// differs under a master that does not. Each master's parts are compared once.
pub(crate) fn changed_templates(old: &Deck, new: &Deck) -> Vec<String> {
    changed_pairs(old, new)
        .into_iter()
        .map(|(master, layout)| layout.unwrap_or(master).to_owned())
        .collect()
}

/// The masters and the layouts, each by its part, whose pages `new` draws otherwise than `old`
/// or no longer holds ([`changed_templates`]), and those `new` holds that `old` did not: the
/// pages of `new` a reader of the master view's pages reads again.
#[must_use]
pub fn changed_template_parts(old: &Deck, new: &Deck) -> Vec<PartId> {
    let mut parts: Vec<PartId> = changed_pairs(old, new)
        .into_iter()
        .map(|(master, layout)| match layout {
            Some(layout) => layout_id(master, layout),
            None => PartId::new(MASTER, master),
        })
        .collect();
    for master in &new.masters {
        let before = old.masters.iter().find(|m| m.key == master.key);
        if before.is_none() {
            parts.push(PartId::new(MASTER, &master.key));
        }
        for layout in &master.layouts {
            let held = before.is_some_and(|m| m.layouts.iter().any(|l| l.key == layout.key));
            if !held {
                parts.push(layout_id(&master.key, &layout.key));
            }
        }
    }
    parts
}

/// The masters of `old` whose pages `new` draws otherwise, each with every layout of it, and the
/// layouts of `old` that differ under a master that does not, as (master key, layout key).
fn changed_pairs<'d>(old: &'d Deck, new: &Deck) -> Vec<(&'d str, Option<&'d str>)> {
    let mut changed = Vec::new();
    for master in &old.masters {
        let same = new.masters.iter().find(|m| m.key == master.key);
        let own = |deck, master| Template {
            deck,
            master,
            layout: None,
        };
        let Some(now) = same.filter(|now| own(old, master).same_as(own(new, now))) else {
            changed.push((master.key.as_str(), None));
            changed.extend(
                master
                    .layouts
                    .iter()
                    .map(|l| (master.key.as_str(), Some(l.key.as_str()))),
            );
            continue;
        };
        let files = |deck: &Deck, layout: &Layout| -> Vec<Option<AssetId>> {
            layout
                .rels
                .iter()
                .filter_map(|r| match &r.target {
                    RelTarget::Asset(path) => Some(deck.assets.id(path)),
                    _ => None,
                })
                .collect()
        };
        for layout in &master.layouts {
            let kept = now
                .layouts
                .iter()
                .find(|l| l.key == layout.key)
                .is_some_and(|l| l == layout && files(new, l) == files(old, layout));
            if !kept {
                changed.push((master.key.as_str(), Some(layout.key.as_str())));
            }
        }
    }
    changed
}

/// The parts a picture was drawn from, as the build held them when it was drawn.
struct Drawn {
    master: p::SlideMaster,
    rels: Vec<Relationship>,
    theme: a::OfficeStyleSheet,
    theme_rels: Vec<Relationship>,
    layout: Option<Layout>,
    text: Option<a::TextListStyle>,
    size: (f64, f64),
    files: Vec<Option<AssetId>>,
}

impl Drawn {
    fn of(of: Template<'_>) -> Self {
        Drawn {
            master: of.master.master.clone(),
            rels: of.master.rels.clone(),
            theme: of.master.theme.clone(),
            theme_rels: of.master.theme_rels.clone(),
            layout: of.layout.cloned(),
            text: of.deck.presentation.default_text_style.as_deref().cloned(),
            size: slide_size(of.deck),
            files: of.files(),
        }
    }

    fn same_as(&self, of: Template<'_>) -> bool {
        let kept = Parts {
            master: &self.master,
            rels: &self.rels,
            theme: &self.theme,
            theme_rels: &self.theme_rels,
            layout: self.layout.as_ref(),
            text: self.text.as_ref(),
            size: self.size,
            files: self.files.clone(),
        };
        kept == of.parts()
    }
}

/// How many sizes of one picture are kept: the one shown and the one it is moving to while its
/// window is resized. The size used longest ago goes first.
pub(crate) const SIZES_KEPT: usize = 2;

/// One template's pictures by size in pixels, each with when it was last shown, and what they
/// were drawn from.
struct Kept {
    drawn: Drawn,
    pictures: BTreeMap<[usize; 2], (TextureHandle, u64)>,
}

/// The pictures of masters and layouts, by master key and layout key (none: the master's own).
#[derive(Default)]
pub(crate) struct TemplatePictures {
    kept: BTreeMap<(String, Option<String>), Kept>,
    /// The build the kept pictures were last held to.
    checked: Option<Weak<Deck>>,
    clock: u64,
    drawn: u64,
}

/// The scale a picture of a slide of `deck` `width` pixels wide is drawn at (at most as wide as
/// the screen's largest texture) and its size in pixels.
fn place(ctx: &Context, deck: &Deck, width: usize) -> (f64, [usize; 2]) {
    let (w, h) = slide_size(deck);
    let side = ctx.input(|i| i.max_texture_side) as f64;
    let scale = picture_scale((w, h), width as f64 / w, side);
    (scale, [pixels(w * scale), pixels(h * scale)])
}

fn key(of: Template<'_>) -> (String, Option<String>) {
    (of.master.key.clone(), of.layout.map(|l| l.key.clone()))
}

impl TemplatePictures {
    /// The picture of `of`, `width` pixels wide (and at most as wide as the screen's largest
    /// texture), uploaded to `ctx` under a name saying which master's or layout's it is, and
    /// its size in pixels: the kept one, or the drawing `render` makes now, rasterised with the
    /// pictures of `images`.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when `render` fails (the faces of its text still on the way among the
    /// failures) or its drawing cannot be rasterised.
    pub(crate) fn picture(
        &mut self,
        ctx: &Context,
        deck: &Arc<Deck>,
        of: Template<'_>,
        width: usize,
        images: &ImageCache,
        render: impl FnOnce() -> Result<Rendered, RenderError>,
    ) -> Result<(TextureId, [usize; 2]), CanvasError> {
        if let Some(kept) = self.kept_picture(ctx, deck, of, width) {
            return Ok(kept);
        }
        let (scale, size) = place(ctx, deck, width);
        let rendered = render().map_err(CanvasError::Render)?;
        self.drawn += 1;
        let raster = typecore_raster::render_cached(
            &rendered.list,
            rendered.faces.as_slice(),
            scale,
            Some(images),
        )
        .map_err(CanvasError::Raster)?;
        let drawn_size = [raster.width() as usize, raster.height() as usize];
        let image = ColorImage::from_rgba_premultiplied(drawn_size, raster.premultiplied());
        let (master, layout) = key(of);
        let [across, down] = drawn_size;
        let name = match &layout {
            Some(layout) => format!("layout {master} {layout} {across}x{down}"),
            None => format!("master {master} {across}x{down}"),
        };
        let texture = ctx.load_texture(name, image, TextureOptions::LINEAR);
        let id = texture.id();
        let kept = self.kept.entry((master, layout)).or_insert_with(|| Kept {
            drawn: Drawn::of(of),
            pictures: BTreeMap::new(),
        });
        kept.pictures.insert(size, (texture, self.clock));
        while kept.pictures.len() > SIZES_KEPT {
            let oldest = kept
                .pictures
                .iter()
                .min_by_key(|(_, (_, used))| *used)
                .map(|(size, _)| *size);
            if let Some(oldest) = oldest {
                kept.pictures.remove(&oldest);
            }
        }
        Ok((id, drawn_size))
    }

    /// The kept picture of `of`, `width` pixels wide, and its size in pixels, or none when it
    /// is not drawn at that size: never draws, so a caller can spread the drawing of many
    /// pictures over frames.
    pub(crate) fn kept_picture(
        &mut self,
        ctx: &Context,
        deck: &Arc<Deck>,
        of: Template<'_>,
        width: usize,
    ) -> Option<(TextureId, [usize; 2])> {
        self.hold_to(deck);
        let (_, size) = place(ctx, deck, width);
        self.clock += 1;
        let clock = self.clock;
        self.kept
            .get_mut(&key(of))
            .and_then(|k| k.pictures.get_mut(&size))
            .map(|(texture, used)| {
                *used = clock;
                (texture.id(), size)
            })
    }

    /// Holds the kept pictures to the build `deck`, once per build: a template whose parts
    /// changed, or that the build no longer holds, loses its pictures.
    fn hold_to(&mut self, deck: &Arc<Deck>) {
        if self
            .checked
            .as_ref()
            .is_some_and(|w| w.as_ptr() == Arc::as_ptr(deck))
        {
            return;
        }
        self.checked = Some(Arc::downgrade(deck));
        self.kept.retain(|(mk, lk), kept| {
            let Some(master) = deck.masters.iter().find(|m| m.key == *mk) else {
                return false;
            };
            let layout = match lk {
                Some(lk) => match master.layouts.iter().find(|l| l.key == *lk) {
                    Some(layout) => Some(layout),
                    None => return false,
                },
                None => None,
            };
            kept.drawn.same_as(Template {
                deck,
                master,
                layout,
            })
        });
    }

    /// Drops every picture: what showed them closed.
    pub(crate) fn release(&mut self) {
        self.kept.clear();
        self.checked = None;
    }

    /// How many pictures are kept.
    pub(crate) fn kept(&self) -> usize {
        self.kept.values().map(|k| k.pictures.len()).sum()
    }

    /// How many pictures it has drawn since it was made.
    pub(crate) fn drawn(&self) -> u64 {
        self.drawn
    }
}
