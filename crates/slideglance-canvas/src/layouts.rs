//! The pictures of a deck's slide layouts, as the galleries of 「새 슬라이드」 and 「레이아웃」 show
//! them (`slideglance_render::render_layout`): drawn once per layout and size, and kept while the
//! parts they are drawn from stay the same.
//!
//! A picture is held to the parts it was drawn from (its master's own part, theme and relations,
//! the layout, the slide size, the contents of the files they name), checked once per build the
//! deck comes from: a build that changed a
//! slide keeps every picture, one that changed a layout or its master drops that layout's
//! pictures alone, so an edit of the deck redraws no layout it did not touch.

use std::collections::BTreeMap;
use std::sync::{Arc, Weak};

use egui::{ColorImage, Context, TextureHandle, TextureId, TextureOptions};
use slideglance_model::deck::{Deck, Layout, Master};
use slideglance_model::schema::p;
use slideglance_raster::ImageCache;
use slideglance_render::{RenderOptions, render_layout, slide_size};
use typecore_model::assets::AssetId;
use typecore_model::relationship::{RelTarget, Relationship};
use typecore_model::schema::a;

use crate::slide_error::SlideError;
use typecore_canvas::drawn::{picture_scale, pixels};
use typecore_canvas::error::CanvasError;

/// What a layout's picture is drawn from: its master's own parts, the layout and the contents
/// of the files they name (a picture replaced under the same name), as the build held them when
/// it was drawn.
#[derive(PartialEq)]
struct Drawn {
    master: p::SlideMaster,
    rels: Vec<Relationship>,
    theme: a::OfficeStyleSheet,
    theme_rels: Vec<Relationship>,
    layout: Layout,
    size: (f64, f64),
    files: Vec<Option<AssetId>>,
}

/// The identities of the contents of the files the master, its theme and the layout name, in
/// the order they name them: none for a name the deck holds no file at.
fn files(deck: &Deck, master: &Master, layout: &Layout) -> Vec<Option<AssetId>> {
    master
        .rels
        .iter()
        .chain(&master.theme_rels)
        .chain(&layout.rels)
        .filter_map(|r| match &r.target {
            RelTarget::Asset(path) => Some(deck.assets.id(path)),
            _ => None,
        })
        .collect()
}

impl Drawn {
    fn of(deck: &Deck, master: &Master, layout: &Layout) -> Self {
        Drawn {
            master: master.master.clone(),
            rels: master.rels.clone(),
            theme: master.theme.clone(),
            theme_rels: master.theme_rels.clone(),
            layout: layout.clone(),
            size: slide_size(deck),
            files: files(deck, master, layout),
        }
    }

    fn same_as(&self, deck: &Deck, master: &Master, layout: &Layout) -> bool {
        self.master == master.master
            && self.rels == master.rels
            && self.theme == master.theme
            && self.theme_rels == master.theme_rels
            && self.layout == *layout
            && self.size == slide_size(deck)
            && self.files == files(deck, master, layout)
    }
}

/// How many sizes of one layout's picture are kept: the gallery's own and the one it is moving
/// to while its window is resized. The size used longest ago goes first.
pub const LAYOUT_SIZES_KEPT: usize = 2;

/// One layout's pictures by size in pixels, each with when it was last shown, and what they
/// were drawn from.
struct Kept {
    drawn: Drawn,
    pictures: BTreeMap<[usize; 2], (TextureHandle, u64)>,
}

/// What [`LayoutPictures`] has done since it was made, counted: the layouts it drew.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LayoutWork {
    pub drawn: u64,
}

/// The pictures of slide layouts, by master and layout key.
#[derive(Default)]
pub struct LayoutPictures {
    kept: BTreeMap<(String, String), Kept>,
    /// The build the kept pictures were last held to.
    checked: Option<Weak<Deck>>,
    clock: u64,
    work: LayoutWork,
}

/// The master and the layout at `at` of `deck`, the scale a picture `width` pixels wide is
/// drawn at (at most as wide as the screen's largest texture) and its size in pixels.
fn place<'d>(
    ctx: &Context,
    deck: &'d Deck,
    at: (usize, usize),
    width: usize,
) -> Result<(&'d Master, &'d Layout, f64, [usize; 2]), CanvasError> {
    let (master, layout) = at;
    let m = deck
        .masters
        .get(master)
        .ok_or(SlideError::NoLayout(master, layout))?;
    let l = m
        .layouts
        .get(layout)
        .ok_or(SlideError::NoLayout(master, layout))?;
    let (w, h) = slide_size(deck);
    let side = ctx.input(|i| i.max_texture_side) as f64;
    let scale = picture_scale((w, h), width as f64 / w, side);
    Ok((m, l, scale, [pixels(w * scale), pixels(h * scale)]))
}

impl LayoutPictures {
    /// The picture of the layout at `at.1` of the master at `at.0` of `deck`, `width`
    /// pixels wide (and at most as wide as the screen's largest texture), uploaded to `ctx`,
    /// and its size in pixels: the kept one, or drawn now with `options` and the pictures of
    /// `images`.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the master or the layout is not in the deck, or the layout cannot
    /// be drawn (its fonts still on the way among them) or rasterised.
    pub fn picture(
        &mut self,
        ctx: &Context,
        deck: &Arc<Deck>,
        at: (usize, usize),
        width: usize,
        options: &RenderOptions<'_>,
        images: &ImageCache,
    ) -> Result<(TextureId, [usize; 2]), CanvasError> {
        if let Some(kept) = self.kept_picture(ctx, deck, at, width)? {
            return Ok(kept);
        }
        let (master, layout) = at;
        let (m, l, scale, size) = place(ctx, deck, at, width)?;
        let key = (m.key.clone(), l.key.clone());
        let rendered = render_layout(deck, master, layout, options).map_err(CanvasError::Render)?;
        self.work.drawn += 1;
        let raster = slideglance_raster::render_cached(
            &rendered.list,
            rendered.faces.as_slice(),
            scale,
            Some(images),
        )
        .map_err(CanvasError::Raster)?;
        let drawn_size = [raster.width() as usize, raster.height() as usize];
        let image = ColorImage::from_rgba_premultiplied(drawn_size, raster.premultiplied());
        let name = format!(
            "layout {} {} {}x{}",
            m.key, l.key, drawn_size[0], drawn_size[1]
        );
        let texture = ctx.load_texture(name, image, TextureOptions::LINEAR);
        let id = texture.id();
        let kept = self.kept.entry(key).or_insert_with(|| Kept {
            drawn: Drawn::of(deck, m, l),
            pictures: BTreeMap::new(),
        });
        kept.pictures.insert(size, (texture, self.clock));
        while kept.pictures.len() > LAYOUT_SIZES_KEPT {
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

    /// The kept picture of the layout at `at.1` of the master at `at.0` of `deck`, `width`
    /// pixels wide, and its size in pixels, or none when it is not drawn at that size: never
    /// draws, so a caller can spread the drawing of many layouts over frames.
    ///
    /// # Errors
    ///
    /// [`SlideError::NoLayout`] when the master or the layout is not in the deck.
    pub fn kept_picture(
        &mut self,
        ctx: &Context,
        deck: &Arc<Deck>,
        at: (usize, usize),
        width: usize,
    ) -> Result<Option<(TextureId, [usize; 2])>, CanvasError> {
        self.hold_to(deck);
        let (m, l, _, size) = place(ctx, deck, at, width)?;
        self.clock += 1;
        let clock = self.clock;
        let key = (m.key.clone(), l.key.clone());
        Ok(self
            .kept
            .get_mut(&key)
            .and_then(|k| k.pictures.get_mut(&size))
            .map(|(texture, used)| {
                *used = clock;
                (texture.id(), size)
            }))
    }

    /// Holds the kept pictures to the build `deck`, once per build: a layout whose parts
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
            deck.masters
                .iter()
                .find(|m| m.key == *mk)
                .and_then(|m| m.layouts.iter().find(|l| l.key == *lk).map(|l| (m, l)))
                .is_some_and(|(m, l)| kept.drawn.same_as(deck, m, l))
        });
    }

    /// Drops every picture: the galleries showing them closed.
    pub fn release(&mut self) {
        self.kept.clear();
        self.checked = None;
    }

    /// How many pictures are kept.
    #[must_use]
    pub fn kept(&self) -> usize {
        self.kept.values().map(|k| k.pictures.len()).sum()
    }

    /// What it has drawn.
    #[must_use]
    pub fn work(&self) -> LayoutWork {
        self.work
    }
}
