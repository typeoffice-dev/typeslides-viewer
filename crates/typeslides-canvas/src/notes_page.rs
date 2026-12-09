//! A slide's notes page as the notes page view shows it: drawn by
//! `typeslides_render::render_notes_view`, one page with the whole note, and uploaded as a
//! texture at the scale the view shows it.
//!
//! Bound: the drawings of [`NOTES_PAGE_LIMIT`] slides, the ones used last, and one picture,
//! the one the view drew last. A slide a build changed loses both
//! ([`NotesPageCache::invalidate`]); a notes master other than the one the drawings were made
//! under drops every drawing when the view next draws, which costs one comparison of the
//! master, whatever the deck's length.

use std::collections::BTreeMap;

use egui::{ColorImage, Context, TextureHandle, TextureId, TextureOptions};
use typeslides_model::deck::{Deck, NotesMaster};
use typeslides_render::{RenderOptions, Rendered, render_notes_view};

use typecore_canvas::error::CanvasError;
use typecore_registry::part::PartChanges;
use typeslides_registry::kinds::SLIDE;

/// How many slides' notes pages the cache keeps.
pub const NOTES_PAGE_LIMIT: usize = 4;

/// One notes page kept, keyed by its slide's key.
struct Kept {
    index: usize,
    rendered: Rendered,
    used: u64,
}

/// The picture the view drew last.
struct Picture {
    key: String,
    scale: u64,
    texture: TextureHandle,
    size: [usize; 2],
}

/// What the notes page view keeps between frames: the pages drawn and the picture shown.
#[derive(Default)]
pub struct NotesPageCache {
    drawn: BTreeMap<String, Kept>,
    picture: Option<Picture>,
    /// The notes master the drawings were made under.
    master: Option<NotesMaster>,
    clock: u64,
    work: u64,
}

impl NotesPageCache {
    /// The notes page of the slide at `index`: the drawing kept, or a new one.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the slide is not in the deck or its page cannot be drawn.
    pub fn drawn(
        &mut self,
        deck: &Deck,
        index: usize,
        options: &RenderOptions<'_>,
    ) -> Result<&Rendered, CanvasError> {
        let slide = deck.slides.get(index).ok_or(CanvasError::NoPage(index))?;
        if self.master != deck.notes_master {
            self.drawn.clear();
            self.picture = None;
            self.master.clone_from(&deck.notes_master);
        }
        self.clock += 1;
        let fresh = self.drawn.get(&slide.key).is_some_and(|k| k.index == index);
        if !fresh {
            let rendered = render_notes_view(deck, index, options).map_err(CanvasError::Render)?;
            self.work += 1;
            self.drawn.insert(
                slide.key.clone(),
                Kept {
                    index,
                    rendered,
                    used: self.clock,
                },
            );
            if self.picture.as_ref().is_some_and(|p| p.key == slide.key) {
                self.picture = None;
            }
            self.release();
        }
        let clock = self.clock;
        let kept = self
            .drawn
            .get_mut(&slide.key)
            .ok_or(CanvasError::NoPage(index))?;
        kept.used = clock;
        Ok(&kept.rendered)
    }

    /// The notes page of the slide at `index` rasterised at `scale` pixels a px and uploaded
    /// to `ctx`, with its size in pixels; the picture kept when the slide and the scale are the
    /// same.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the page cannot be drawn or rasterised.
    pub fn picture(
        &mut self,
        ctx: &Context,
        deck: &Deck,
        index: usize,
        options: &RenderOptions<'_>,
        scale: f64,
    ) -> Result<(TextureId, [usize; 2]), CanvasError> {
        let key = deck
            .slides
            .get(index)
            .ok_or(CanvasError::NoPage(index))?
            .key
            .clone();
        // The screen takes no texture with a side past its limit: past it the page is drawn at
        // the largest scale it takes and shown stretched.
        let side = ctx.input(|i| i.max_texture_side) as f64;
        let bounds = self.drawn(deck, index, options)?.list.bounds();
        let scale = scale.min(side / bounds.width.max(bounds.height).max(1.0));
        let scale_bits = scale.to_bits();
        if let Some(p) = &self.picture
            && p.key == key
            && p.scale == scale_bits
        {
            return Ok((p.texture.id(), p.size));
        }
        let rendered = self.drawn(deck, index, options)?;
        let raster =
            typecore_raster::render_cached(&rendered.list, rendered.faces.as_slice(), scale, None)
                .map_err(CanvasError::Raster)?;
        let size = [raster.width() as usize, raster.height() as usize];
        let image = ColorImage::from_rgba_premultiplied(size, raster.premultiplied());
        let name = format!("notes page {key} {}x{}", size[0], size[1]);
        let texture = ctx.load_texture(name, image, TextureOptions::LINEAR);
        let id = texture.id();
        self.picture = Some(Picture {
            key,
            scale: scale_bits,
            texture,
            size,
        });
        Ok((id, size))
    }

    /// Drops the pages of the slides `changes` names, or of every slide.
    pub fn invalidate(&mut self, changes: &PartChanges) {
        if changes.all {
            self.drawn.clear();
            self.picture = None;
            return;
        }
        self.drawn.retain(|key, _| !changes.contains(SLIDE, key));
        if self
            .picture
            .as_ref()
            .is_some_and(|p| changes.contains(SLIDE, &p.key))
        {
            self.picture = None;
        }
    }

    /// How many notes pages the cache drew since it was created.
    #[must_use]
    pub fn work(&self) -> u64 {
        self.work
    }

    /// Releases the pages used longest ago past [`NOTES_PAGE_LIMIT`].
    fn release(&mut self) {
        while self.drawn.len() > NOTES_PAGE_LIMIT {
            let Some(oldest) = self
                .drawn
                .iter()
                .min_by_key(|(_, k)| k.used)
                .map(|(key, _)| key.clone())
            else {
                break;
            };
            self.drawn.remove(&oldest);
        }
    }
}
