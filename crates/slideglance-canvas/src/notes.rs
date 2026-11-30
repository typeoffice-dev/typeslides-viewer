//! The speaker notes of a slide as the notes pane shows them: drawn by
//! `slideglance_render::render_notes_pane` at the pane's width, searched through the same
//! `SlideText` a slide is, and uploaded as a texture.
//!
//! Bound: the drawings of [`NOTES_LIMIT`] slides, the ones used last, and one picture, the one
//! the pane drew last. A slide a build changed loses both ([`NotesCache::invalidate`]).

use std::collections::BTreeMap;

use egui::{ColorImage, Context, TextureHandle, TextureId, TextureOptions};
use slideglance_model::deck::Deck;
use slideglance_render::{
    NotesPaneOptions, RenderOptions, Rendered, notes_text, render_notes_pane,
};
use typecore_render::boxes::text::SlideText;

use slideglance_registry::kinds::SLIDE;
use typecore_canvas::error::CanvasError;
use typecore_registry::part::PartChanges;

/// How many slides' notes drawings the cache keeps.
pub const NOTES_LIMIT: usize = 8;

/// A slide's notes drawn for the pane.
#[derive(Debug)]
pub struct DrawnNotes {
    /// The key of the slide the notes belong to.
    pub key: String,
    /// The notes drawn: a list as wide as the pane and as tall as the text.
    pub rendered: Rendered,
    /// Whether the slide has notes text.
    pub has_text: bool,
}

impl DrawnNotes {
    /// The size in px of the notes drawn.
    #[must_use]
    pub fn size(&self) -> (f64, f64) {
        let b = self.rendered.list.bounds();
        (b.width, b.height)
    }

    /// The notes' words, to search them.
    #[must_use]
    pub fn text(&self) -> SlideText<'_> {
        SlideText::new(&self.rendered.list, &self.rendered.text)
    }
}

/// One notes drawing kept, keyed by its slide's key, with the width it was set at.
struct Kept {
    index: usize,
    pane: NotesPaneOptions,
    drawn: DrawnNotes,
    used: u64,
}

/// The picture the pane drew last.
struct Picture {
    key: String,
    width: u64,
    scale: u64,
    /// How the notes were set, so a pane set otherwise (another ink after a theme change) is
    /// rasterised again.
    pane: NotesPaneOptions,
    texture: TextureHandle,
    size: [usize; 2],
}

/// What the notes pane keeps between frames: the notes drawn and the picture shown.
#[derive(Default)]
pub struct NotesCache {
    drawn: BTreeMap<String, Kept>,
    picture: Option<Picture>,
    clock: u64,
    work: u64,
}

impl NotesCache {
    /// The notes of the slide at `index` set as `pane` asks: the drawing kept, or a new one.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the slide is not in the deck or its notes cannot be drawn.
    pub fn drawn(
        &mut self,
        deck: &Deck,
        index: usize,
        pane: &NotesPaneOptions,
        options: &RenderOptions<'_>,
    ) -> Result<&DrawnNotes, CanvasError> {
        let slide = deck.slides.get(index).ok_or(CanvasError::NoSlide(index))?;
        self.clock += 1;
        let fresh = self
            .drawn
            .get(&slide.key)
            .is_some_and(|k| k.index == index && k.pane == *pane);
        if !fresh {
            let rendered =
                render_notes_pane(deck, index, pane, options).map_err(CanvasError::Render)?;
            self.work += 1;
            let has_text = slide
                .notes
                .as_ref()
                .and_then(|n| notes_text(&n.notes))
                .is_some_and(|t| !t.trim().is_empty());
            let drawn = DrawnNotes {
                key: slide.key.clone(),
                rendered,
                has_text,
            };
            self.drawn.insert(
                slide.key.clone(),
                Kept {
                    index,
                    pane: pane.clone(),
                    drawn,
                    used: self.clock,
                },
            );
            self.release();
        }
        let clock = self.clock;
        let kept = self
            .drawn
            .get_mut(&slide.key)
            .ok_or(CanvasError::NoSlide(index))?;
        kept.used = clock;
        Ok(&kept.drawn)
    }

    /// The notes of the slide at `index` rasterised at `scale` pixels a px and uploaded to
    /// `ctx`, with their size in pixels; the picture kept when the slide, the width and the
    /// scale are the same.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the notes cannot be drawn or rasterised.
    pub fn picture(
        &mut self,
        ctx: &Context,
        deck: &Deck,
        index: usize,
        pane: &NotesPaneOptions,
        options: &RenderOptions<'_>,
        scale: f64,
    ) -> Result<(TextureId, [usize; 2]), CanvasError> {
        let slide = deck.slides.get(index).ok_or(CanvasError::NoSlide(index))?;
        // The screen takes no texture with a side past its limit: past it the notes are drawn at
        // the largest scale it takes and shown stretched.
        let side = ctx.input(|i| i.max_texture_side) as f64;
        let (w, h) = self.drawn(deck, index, pane, options)?.size();
        let scale = scale.min(side / w.max(h).max(1.0));
        let (width, scale_bits) = (pane.width.to_bits(), scale.to_bits());
        if let Some(p) = &self.picture
            && p.key == slide.key
            && p.width == width
            && p.scale == scale_bits
            && p.pane == *pane
            && self
                .drawn
                .get(&slide.key)
                .is_some_and(|k| k.index == index && k.pane == *pane)
        {
            return Ok((p.texture.id(), p.size));
        }
        let drawn = self.drawn(deck, index, pane, options)?;
        let raster = slideglance_raster::render_cached(
            &drawn.rendered.list,
            drawn.rendered.faces.as_slice(),
            scale,
            None,
        )
        .map_err(CanvasError::Raster)?;
        let size = [raster.width() as usize, raster.height() as usize];
        let image = ColorImage::from_rgba_premultiplied(size, raster.premultiplied());
        let name = format!("notes {} {}x{}", slide.key, size[0], size[1]);
        let texture = ctx.load_texture(name, image, TextureOptions::LINEAR);
        let id = texture.id();
        self.picture = Some(Picture {
            key: slide.key.clone(),
            width,
            scale: scale_bits,
            pane: pane.clone(),
            texture,
            size,
        });
        Ok((id, size))
    }

    /// Drops the notes of the slides `changes` names, or of every slide.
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

    /// How many notes drawings the cache made since it was created.
    #[must_use]
    pub fn work(&self) -> u64 {
        self.work
    }

    /// How many notes drawings the cache keeps.
    #[must_use]
    pub fn drawn_count(&self) -> usize {
        self.drawn.len()
    }

    /// Releases the drawings used longest ago past [`NOTES_LIMIT`].
    fn release(&mut self) {
        while self.drawn.len() > NOTES_LIMIT {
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
