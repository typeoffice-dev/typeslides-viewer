//! What the canvas keeps of the pages it draws ([`PageCache`]): each page's drawing as the
//! product makes it ([`PageDrawing`]), with the answers read off it (element boxes, character
//! boxes and, for edit mode, each element's edit geometry and where each body's words are
//! placed), and the pictures of it uploaded to the screen.
//!
//! Bound: the drawings of at most [`DRAWN_LIMIT`] pages, the ones used last, and pictures up
//! to [`PICTURE_BUDGET`] bytes of pixels, the ones used last; a picture is released at once
//! past the budget, a drawing past the limit. A drawing made for edit mode also holds each
//! element's geometry and flattened outline, released with the drawing. A page a build changed
//! loses both at once ([`PageCache::invalidate`]). The size of every page drawn is kept beside
//! them (one pair of numbers a page), so a picture kept is found without drawing its page
//! again, and so is what its text was drawn in ([`DrawingFonts`], the families a face of another
//! family drew, a few rows a page): the font report reads it for every page drawn since the
//! page last changed ([`PageCache::fonts_by`]), whatever drawing was released since.
//!
//! Pictures are drawn ahead too, off the UI thread ([`crate::ahead`]): a screen asks for the
//! pictures it shows and the ones next to them ([`PageCache::picture_ahead_by`]), shows what it
//! has meanwhile, and [`PageCache::pump_by`] hands what it asked for to the drawing threads and
//! takes what they drew. Each page counts how often its drawings were dropped, so a picture
//! drawn before the page changed is not taken. A picture of a page a build changed stays,
//! marked out of date, to stand in for the new one until it lands; it counts toward the
//! budget like any other and goes when the new one lands. A page that could not be drawn
//! keeps why, one entry a page, until it is dropped again.
//!
//! A drawing made with edit geometry serves view mode too, since the geometry is recorded
//! beside the display list and changes none of it; a drawing made without it is drawn again
//! the first time edit mode asks for the page ([`DrawnFor::covers`]).
//!
//! The cache asks the product's [`PageDrawer`] to draw a page, and its [`Surface`] for what it
//! answers without drawing (a page's key and size).

use std::collections::{BTreeMap, BTreeSet};
use std::ops::DerefMut;
use std::sync::Arc;

use egui::{ColorImage, Context, TextureHandle, TextureId, TextureOptions};
use slideglance_font::DrawingFonts;
use slideglance_raster::ImageCache;
use typecore_render::RenderError;

#[cfg(not(target_arch = "wasm32"))]
use crate::ahead::DRAWERS;
use crate::ahead::{Drawers, Job, Landed, Request, Source, draw_job};
use typecore_canvas::error::CanvasError;
use typecore_canvas::host_pixels::{Answer, HostPixels, Pixels, Wanted, pixel_size};
use typecore_canvas::page::{DrawnFor, Need, PageDrawer, PageDrawing, PageSource};
use typecore_canvas::surface::{PageId, Surface};
use typecore_registry::part::PartChanges;

/// The most pages whose drawing the canvas keeps: the page a show shows, the ones a press on
/// and a press back move to, which it draws ahead, and the presenter view's next, with room for
/// one drawn again with its paragraphs apart.
pub const DRAWN_LIMIT: usize = 6;

/// The most bytes of pixels the canvas keeps uploaded to the screen: about four pages at
/// 3840 by 2160 pixels and a page list of small pictures.
pub const PICTURE_BUDGET: usize = 160 << 20;

/// The bytes of page pictures uploaded to the screen's memory in one frame at most, one picture
/// of a 4K show's size past it: a burst of large pictures landing together would otherwise
/// sit in the graphics memory at once with the staging copies of each.
#[cfg(not(target_arch = "wasm32"))]
const UPLOAD_PER_FRAME: usize = 40 << 20;

/// The drop marks the canvas keeps for pages it holds nothing of before it lets them go.
const DROP_MARKS_KEPT: usize = 256;

/// A picture of a page uploaded to the screen.
struct Picture {
    texture: TextureHandle,
    size: [usize; 2],
    bytes: usize,
    used: u64,
    /// Whether the page changed since it was drawn: it only stands in for the new picture.
    stale: bool,
}

/// What a screen has of a page's picture it asked to be drawn ahead
/// ([`PageCache::picture_ahead_by`]).
#[derive(Clone, Debug)]
pub enum Ahead {
    /// The picture at the size asked for.
    Drawn(TextureId),
    /// A picture of the page at another size, or from before it changed, shown until the
    /// one asked for lands.
    Standing(TextureId),
    /// Nothing of the page yet.
    Waiting,
    /// Why the page could not be drawn.
    Failed(CanvasError),
}

/// A page's drawing and when it was used last.
struct Kept<D> {
    drawn: Arc<D>,
    used: u64,
}

/// The drawings and pictures of the pages the canvas shows, each drawing as the product makes
/// it (`D`).
pub struct PageCache<D> {
    drawn: BTreeMap<PageId, Kept<D>>,
    /// Each page's size in page px, with the index it was drawn at.
    sizes: BTreeMap<PageId, (usize, (f64, f64))>,
    /// What each page drawn since it last changed had its text drawn in, with the index it
    /// was drawn at.
    fonts: BTreeMap<PageId, (usize, DrawingFonts)>,
    /// Counts the changes to `fonts`, so a reader folds them again only when it moved.
    fonts_changes: u64,
    pictures: BTreeMap<(String, usize, [usize; 2]), Picture>,
    clock: u64,
    work: CacheWork,
    /// The drawing threads and what they draw.
    ahead: Drawers<D>,
    /// How many drops there have been, the last drop of every page and the last drop of
    /// each page dropped alone since: a picture asked for before its page's last drop is
    /// not taken.
    drops: u64,
    dropped_all: u64,
    dropped: BTreeMap<String, u64>,
    /// Why a page asked for ahead could not be drawn, by key and index, with its drop.
    failed: BTreeMap<(String, usize), (u64, CanvasError)>,
    /// What a host asked to be rastered for its own screen ([`PageCache::want_pixels_by`]).
    host: HostPixels,
}

impl<D> Default for PageCache<D> {
    fn default() -> Self {
        PageCache {
            drawn: BTreeMap::new(),
            sizes: BTreeMap::new(),
            fonts: BTreeMap::new(),
            fonts_changes: 0,
            pictures: BTreeMap::new(),
            clock: 0,
            work: CacheWork::default(),
            ahead: Drawers::default(),
            drops: 0,
            dropped_all: 0,
            dropped: BTreeMap::new(),
            failed: BTreeMap::new(),
            host: HostPixels::default(),
        }
    }
}

/// What a product keeps its pages' drawings in: the canvas's picture cache, read through
/// `Deref`, with whatever the product keeps beside it (a presentation's slide layout pictures).
pub trait PageStore: Default + DerefMut<Target = PageCache<Self::Drawing>> {
    /// The drawing a product makes of its pages.
    type Drawing: PageDrawing + 'static;
}

/// What a [`PageCache`] has done since it was made, counted rather than timed: the pages it
/// drew ([`PageDrawer::draw`], with their element boxes) and the pictures it rasterised and
/// uploaded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CacheWork {
    pub drawn: u64,
    pub rastered: u64,
}

impl<D: PageDrawing + 'static> PageCache<D> {
    /// Decodes every picture from now on into `images`, shared with the caches of the app's
    /// other windows, in place of the cache's own ([`IMAGE_BUDGET`] each).
    ///
    /// [`IMAGE_BUDGET`]: crate::IMAGE_BUDGET
    pub fn share_images(&mut self, images: Arc<ImageCache>) {
        self.ahead.share_images(images);
    }

    /// The drawing of page `index` that `drawer` makes recording what `asked` asks: the kept one
    /// when it was drawn at that index for at least that ([`DrawnFor::covers`]), or drawn now.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the page cannot be drawn.
    pub fn drawn_by<P: PageDrawer<Drawing = D>>(
        &mut self,
        drawer: &P,
        index: usize,
        asked: DrawnFor,
    ) -> Result<Arc<D>, CanvasError> {
        let key = drawer.page_key(index).ok_or(CanvasError::NoSlide(index))?;
        self.clock += 1;
        if let Some(kept) = self.drawn.get_mut(key)
            && kept.drawn.index() == index
            && kept.drawn.drawn_for().covers(asked)
        {
            kept.used = self.clock;
            return Ok(Arc::clone(&kept.drawn));
        }
        let drawn = Arc::new(drawer.draw(index, asked)?);
        self.work.drawn += 1;
        let id = PageId::from(key);
        self.sizes.insert(id.clone(), (index, drawn.size()));
        self.note_fonts(key, index, drawn.fonts());
        self.drawn.insert(
            id,
            Kept {
                drawn: Arc::clone(&drawn),
                used: self.clock,
            },
        );
        self.release_drawings();
        Ok(drawn)
    }

    /// The size in page px of page `index`: the one kept, or that of the drawing `drawer`
    /// makes recording what `asked` asks.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the page is not kept and cannot be drawn.
    pub fn size_by<P: PageDrawer<Drawing = D>>(
        &mut self,
        drawer: &P,
        index: usize,
        asked: DrawnFor,
    ) -> Result<(f64, f64), CanvasError> {
        let key = drawer.page_key(index).ok_or(CanvasError::NoSlide(index))?;
        let known = self
            .sizes
            .get(key)
            .filter(|(at, _)| *at == index)
            .map(|(_, size)| *size);
        match known {
            Some(size) => Ok(size),
            None => Ok(self.drawn_by(drawer, index, asked)?.size()),
        }
    }

    /// The picture of page `index` drawn at `scale` device pixels a page px
    /// (`slideglance_raster::render`), or at the largest scale whose picture fits the
    /// screen's largest texture, uploaded to `ctx`, and its size in pixels; the page drawn by
    /// `drawer` recording what `asked` asks when it is not kept.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the page cannot be drawn or rasterised.
    pub fn picture_by<P: PageDrawer<Drawing = D>>(
        &mut self,
        ctx: &Context,
        drawer: &P,
        index: usize,
        asked: DrawnFor,
        scale: f64,
    ) -> Result<(TextureId, [usize; 2]), CanvasError> {
        let page = drawer.page_key(index).ok_or(CanvasError::NoSlide(index))?;
        let (w, h) = self.size_by(drawer, index, asked)?;
        // The screen takes no texture with a side past its limit: past it the picture is
        // drawn at the largest scale it takes and shown stretched.
        let side = ctx.input(|i| i.max_texture_side) as f64;
        let scale = picture_scale((w, h), scale, side);
        let size = [pixels(w * scale), pixels(h * scale)];
        self.clock += 1;
        let key = (page.to_owned(), index, size);
        if let Some(p) = self.pictures.get_mut(&key)
            && !p.stale
        {
            p.used = self.clock;
            return Ok((p.texture.id(), p.size));
        }
        let drawn = self.drawn_by(drawer, index, asked)?;
        self.work.rastered += 1;
        let raster = slideglance_raster::render_cached(
            drawn.list(),
            drawn.faces(),
            scale,
            Some(&self.ahead.images),
        )
        .map_err(CanvasError::Raster)?;
        let drawn_size = [raster.width() as usize, raster.height() as usize];
        let image = ColorImage::from_rgba_premultiplied(drawn_size, raster.premultiplied());
        let name = format!("slide {} {}x{}", page, drawn_size[0], drawn_size[1]);
        let texture = ctx.load_texture(name, image, TextureOptions::LINEAR);
        let id = texture.id();
        self.pictures
            .retain(|(k, i, _), p| !(p.stale && *k == page && *i == index));
        self.pictures.insert(
            key,
            Picture {
                texture,
                size: drawn_size,
                bytes: drawn_size[0] * drawn_size[1] * 4,
                used: self.clock,
                stale: false,
            },
        );
        self.release_pictures();
        Ok((id, drawn_size))
    }

    /// The decoded pictures the cache draws with, which a drawing of its own reuses and an
    /// editor that made a picture's pixels seeds before the document draws it
    /// ([`ImageCache::seed`]), so the frame that shows it decodes nothing.
    pub fn images(&self) -> &ImageCache {
        &self.ahead.images
    }

    /// Drops what the canvas keeps of the pages `changes` names, or of every page.
    /// The pictures of those pages stay, out of date, to stand in for their new ones
    /// ([`PageCache::picture_ahead_by`]); none of them is shown as drawn again.
    pub fn invalidate(&mut self, changes: &PartChanges) {
        self.drops += 1;
        self.host.forget(D::KIND, changes);
        if changes.all {
            self.drawn.clear();
            self.sizes.clear();
            if !self.fonts.is_empty() {
                self.fonts.clear();
                self.fonts_changes += 1;
            }
            self.failed.clear();
            self.dropped.clear();
            self.dropped_all = self.drops;
            for p in self.pictures.values_mut() {
                p.stale = true;
            }
        } else {
            self.drawn
                .retain(|key, _| !changes.contains(D::KIND, &key.0));
            self.sizes
                .retain(|key, _| !changes.contains(D::KIND, &key.0));
            let before = self.fonts.len();
            self.fonts
                .retain(|key, _| !changes.contains(D::KIND, &key.0));
            if self.fonts.len() != before {
                self.fonts_changes += 1;
            }
            self.failed
                .retain(|(key, _), _| !changes.contains(D::KIND, key));
            for key in changes.keys(D::KIND) {
                self.dropped.insert(key.to_owned(), self.drops);
            }
            self.prune_dropped();
            for ((key, _, _), p) in &mut self.pictures {
                if changes.contains(D::KIND, key) {
                    p.stale = true;
                }
            }
        }
    }

    /// Lets go of the pictures larger than `bytes` but those of the page `keep`, which the next
    /// frame that needs one draws again.
    pub fn release_larger_than(&mut self, bytes: usize, keep: &str) {
        self.pictures
            .retain(|(key, _, _), p| p.bytes <= bytes || key == keep);
    }

    /// Lets go of the drop marks of pages the canvas holds nothing of, once there are more
    /// than [`DROP_MARKS_KEPT`]: a mark only stands against a drawing asked for before the drop,
    /// and such a drawing is held, in flight or waiting. A page edited under a key no later
    /// build uses leaves its mark behind otherwise.
    fn prune_dropped(&mut self) {
        if self.dropped.len() <= DROP_MARKS_KEPT {
            return;
        }
        let held: BTreeSet<&str> = self
            .drawn
            .keys()
            .map(|key| &*key.0)
            .chain(self.pictures.keys().map(|(key, _, _)| key.as_str()))
            .chain(self.failed.keys().map(|(key, _)| key.as_str()))
            .chain(self.ahead.in_flight.iter().map(|job| job.key.as_str()))
            .chain(self.ahead.wanted.iter().map(|request| request.key.as_str()))
            .collect();
        self.dropped.retain(|key, _| held.contains(key.as_str()));
    }

    /// The pages the canvas keeps a drop mark of ([`PageCache::invalidate`]).
    #[must_use]
    pub fn drop_marks(&self) -> usize {
        self.dropped.len()
    }

    /// Makes the drawing threads draw from `source` from now on, the pages of the build the
    /// screens show; `None` draws what is asked for in a still frame instead
    /// ([`PageCache::pump_by`]). Set once a build, after the build's drops
    /// ([`PageCache::invalidate`]). Where no thread runs (wasm32) no source is kept, so every
    /// reader of [`PageCache::source`] takes the still frames' path.
    pub fn set_source(&mut self, source: Option<Source<D>>) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.ahead.source = source;
        }
        #[cfg(target_arch = "wasm32")]
        drop(source);
    }

    /// The drawing threads, which also run a product's own tasks (a show's played layers).
    pub(crate) fn drawers(&mut self) -> &mut Drawers<D> {
        &mut self.ahead
    }

    /// The source the drawing threads draw from.
    #[must_use]
    pub fn source(&self) -> Option<&dyn PageSource<Drawing = D>> {
        self.ahead.source.as_deref()
    }

    /// The size in page px of page `index` of `pages` as kept, else as `pages` states it;
    /// draws nothing. `None` past the last page.
    #[must_use]
    pub fn size_ahead_by<S: Surface>(&self, pages: &S, index: usize) -> Option<(f64, f64)> {
        pages
            .page_key(index)
            .and_then(|key| self.sizes.get(key))
            .filter(|(at, _)| *at == index)
            .map(|(_, size)| *size)
            .or_else(|| pages.page_box(index).map(|b| (b.width, b.height)))
    }

    /// The picture of page `index` of `pages` at `scale` device pixels a page px, if it is
    /// drawn; else asks for it as `need` this frame and answers what stands in for it. `keep`
    /// keeps the page's drawing beside its picture when it lands, for a canvas that answers the
    /// pointer from it. Draws nothing: [`PageCache::pump_by`] does.
    pub fn picture_ahead_by<S: Surface>(
        &mut self,
        ctx: &Context,
        pages: &S,
        index: usize,
        scale: f64,
        need: Need,
        keep: bool,
    ) -> Ahead {
        let (Some(page), Some((w, h))) = (pages.page_key(index), self.size_ahead_by(pages, index))
        else {
            return Ahead::Failed(CanvasError::NoSlide(index));
        };
        let side = ctx.input(|i| i.max_texture_side) as f64;
        let scale = scale.min(side / w.max(h).max(1.0));
        let size = [pixels(w * scale), pixels(h * scale)];
        self.clock += 1;
        let key = (page.to_owned(), index, size);
        if let Some(p) = self.pictures.get_mut(&key)
            && !p.stale
        {
            p.used = self.clock;
            return Ahead::Drawn(p.texture.id());
        }
        let drop = self.drop_of(page);
        if let Some((at, e)) = self.failed.get(&(page.to_owned(), index))
            && *at == drop
        {
            return Ahead::Failed(e.clone());
        }
        self.ahead.want(Request {
            key: page.to_owned(),
            index,
            size,
            scale,
            epoch: drop,
            keep,
            need,
        });
        // The largest picture of the page kept stands in, an up-to-date one before any.
        let standing = self
            .pictures
            .iter_mut()
            .filter(|((k, i, _), _)| *k == page && *i == index)
            .max_by_key(|(_, p)| (!p.stale, p.bytes))
            .map(|(_, p)| {
                p.used = self.clock;
                p.texture.id()
            });
        standing.map_or(Ahead::Waiting, Ahead::Standing)
    }

    /// Hands what this frame asked for ([`PageCache::picture_ahead_by`]) to the drawing
    /// threads, as many as are free, most needed first, and uploads what they drew. Without a
    /// source ([`PageCache::set_source`]), or where no thread can run, draws the most needed one
    /// here with `drawer`, recording what `asked` asks, when `still` (nothing on the screen
    /// moves), so a frame that scrolls never draws. Asks `ctx` for another frame while
    /// requests wait.
    pub fn pump_by<P: PageDrawer<Drawing = D>>(
        &mut self,
        ctx: &Context,
        drawer: &P,
        asked: DrawnFor,
        still: bool,
    ) {
        #[cfg(not(target_arch = "wasm32"))]
        for landed in self.ahead.landed(UPLOAD_PER_FRAME) {
            self.land(ctx, landed);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.ahead.waiting_to_land() {
            // The pictures that did not fit this frame's upload go up in the next.
            ctx.request_repaint();
        }
        let drawn = &self.drawn;
        let kept = |key: &str, index: usize| {
            drawn
                .get(key)
                .filter(|k| k.drawn.index() == index)
                .map(|k| Arc::clone(&k.drawn))
        };
        let mut jobs = self.ahead.take_jobs(kept).into_iter();
        #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
        let mut refused = None;
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(source) = self.ahead.source.clone() {
            while self.ahead.in_flight.len() < DRAWERS {
                let Some(job) = jobs.next() else {
                    break;
                };
                if let Err(job) = self.ahead.send(ctx, Arc::clone(&source), job) {
                    // No thread runs here: what is asked for is drawn in still frames.
                    self.ahead.source = None;
                    refused = Some(job);
                    break;
                }
            }
            if refused.is_none() {
                self.ahead.asked = jobs.len();
                if self.ahead.asked == 0 && self.ahead.in_flight.is_empty() {
                    self.draw_pixels(ctx, drawer, asked, still);
                }
                return;
            }
        }
        let Some(job) = refused.or_else(|| jobs.next()) else {
            self.ahead.asked = 0;
            self.draw_pixels(ctx, drawer, asked, still);
            return;
        };
        self.ahead.asked = jobs.len() + 1;
        if still {
            let landed = draw_job(|index| drawer.draw(index, asked), &self.ahead.images, job);
            self.land(ctx, landed);
            self.ahead.asked -= 1;
        }
        // What waits is asked for again by the next frame's screen.
        ctx.request_repaint();
    }

    /// Takes a page drawn ahead and its pictures, unless the page was dropped since they
    /// were asked for.
    fn land(&mut self, ctx: &Context, landed: Landed<D>) {
        let Landed { job, drawn } = landed;
        if self.drop_of(&job.key) != job.epoch {
            return;
        }
        let (drawing, pictures) = match drawn {
            Ok(d) => d,
            Err(e) => {
                self.failed.insert((job.key, job.index), (job.epoch, e));
                return;
            }
        };
        // A job handed the kept drawing drew nothing.
        if !self
            .kept(&job.key, job.index)
            .is_some_and(|k| std::ptr::eq(k, &*drawing))
        {
            self.work.drawn += 1;
        }
        self.sizes
            .insert(PageId::from(job.key.as_str()), (job.index, drawing.size()));
        self.note_fonts(&job.key, job.index, drawing.fonts());
        self.clock += 1;
        if job.keep {
            self.drawn.insert(
                PageId::from(job.key.as_str()),
                Kept {
                    drawn: Arc::clone(&drawing),
                    used: self.clock,
                },
            );
            self.release_drawings();
        }
        // What stood in for this page goes once its new pictures are here.
        self.pictures
            .retain(|(k, i, _), p| !(p.stale && *k == job.key && *i == job.index));
        for (asked, image) in pictures {
            self.work.rastered += 1;
            let size = [image.size[0], image.size[1]];
            let name = format!("slide {} {}x{}", job.key, size[0], size[1]);
            let texture = ctx.load_texture(name, image, TextureOptions::LINEAR);
            self.pictures.insert(
                (job.key.clone(), job.index, asked),
                Picture {
                    texture,
                    size,
                    bytes: size[0] * size[1] * 4,
                    used: self.clock,
                    stale: false,
                },
            );
        }
        self.release_pictures();
    }

    /// Keeps what the page `key` at `index` had its text drawn in, counting a change only
    /// when it differs from what was kept.
    fn note_fonts(&mut self, key: &str, index: usize, fonts: &DrawingFonts) {
        let same = self
            .fonts
            .get(key)
            .is_some_and(|(at, kept)| *at == index && kept == fonts);
        if !same {
            self.fonts.insert(PageId::from(key), (index, fonts.clone()));
            self.fonts_changes += 1;
        }
    }

    /// What the text of each page of `pages` drawn since it last changed was drawn in, by the
    /// page's index, in key order. A page not drawn yet, or drawn at another index, is not
    /// among them.
    pub fn fonts_by<'a, S: Surface + 'a>(
        &'a self,
        pages: S,
    ) -> impl Iterator<Item = (usize, &'a DrawingFonts)> {
        self.fonts.iter().filter_map(move |(key, (index, fonts))| {
            (pages.page_key(*index) == Some(&*key.0)).then_some((*index, fonts))
        })
    }

    /// Drops what the canvas keeps of every page whose text asked the faces installed on the
    /// machine, or named the document's own faces, for one of `families` (spelled as
    /// `slideglance_font::InstalledRecord::asked` and `named` spell them), as
    /// [`PageCache::invalidate`] drops a page: an installed font added or removed, or a
    /// font file that arrived in the document's folder or left it, draws again only the pages
    /// that asked for its family. A page not drawn since it last changed has nothing kept to
    /// drop.
    pub fn invalidate_installed(&mut self, families: &BTreeSet<String>) {
        if families.is_empty() {
            return;
        }
        let touched = PartChanges::of(
            D::KIND,
            self.fonts
                .iter()
                .filter(|(_, (_, fonts))| {
                    fonts.installed.touches(families) || fonts.installed.names_any(families)
                })
                .map(|(key, _)| &*key.0),
        );
        if !touched.is_empty() {
            self.invalidate(&touched);
        }
    }

    /// The pages of `pages` that were not drawn because their text waits for groups of the app
    /// font set that have not arrived, by index, each with those groups (`RenderError::Waiting`).
    /// A page not asked for since it last changed, or retried since
    /// ([`PageCache::retry_failed`]), is not among them.
    pub fn waiting_by<'a, S: Surface + 'a>(
        &'a self,
        pages: S,
    ) -> impl Iterator<Item = (usize, &'a [String])> {
        self.failed
            .iter()
            .filter_map(move |((key, index), (_, error))| match error {
                CanvasError::Render(RenderError::Waiting(groups))
                    if pages.page_key(*index) == Some(key.as_str()) =>
                {
                    Some((*index, groups.as_slice()))
                }
                _ => None,
            })
    }

    /// How often [`PageCache::fonts_by`] changed: equal counts answer equal lists.
    #[must_use]
    pub fn fonts_changes(&self) -> u64 {
        self.fonts_changes
    }

    /// Forgets why pages asked for ahead could not be drawn, so they are drawn again when next
    /// asked for: after the faces a page waited for arrive. The pages being drawn now are
    /// drawn again too, since a thread may draw one without the faces that arrived: what it
    /// answers is thrown away when it lands, and the next frame asks for the page again.
    pub fn retry_failed(&mut self) {
        let mut again: BTreeSet<String> = self.failed.keys().map(|(key, _)| key.clone()).collect();
        again.extend(self.ahead.in_flight.iter().map(|job| job.key.clone()));
        self.failed.clear();
        if again.is_empty() {
            return;
        }
        self.drops += 1;
        for key in again {
            self.dropped.insert(key, self.drops);
        }
    }

    /// Whether the drawing of page `index` of `pages` recording what `asked` asks is kept, so
    /// [`PageCache::drawn_by`] answers it without laying the page out.
    #[must_use]
    pub fn holds_by<S: Surface>(&self, pages: &S, index: usize, asked: DrawnFor) -> bool {
        let Some(key) = pages.page_key(index) else {
            return false;
        };
        self.drawn
            .get(key)
            .is_some_and(|kept| kept.drawn.index() == index && kept.drawn.drawn_for().covers(asked))
    }

    /// The drawing kept of the page `key` at `index`, without drawing it.
    #[must_use]
    pub fn kept(&self, key: &str, index: usize) -> Option<&D> {
        self.drawn
            .get(key)
            .map(|k| k.drawn.as_ref())
            .filter(|d| d.index() == index)
    }

    /// The drop a picture of the page `key` asked for now is drawn after.
    fn drop_of(&self, key: &str) -> u64 {
        self.dropped
            .get(key)
            .copied()
            .unwrap_or(0)
            .max(self.dropped_all)
    }

    /// The pictures asked for ahead and not yet handed over, and the pages and tasks being
    /// drawn: before a frame's pump the pictures it asked for, after it the pages the last
    /// frame asked for that were neither drawn nor in flight.
    #[must_use]
    pub fn ahead_count(&self) -> (usize, usize) {
        let waiting = match self.ahead.wanted.is_empty() {
            true => self.ahead.asked,
            false => self.ahead.wanted.len(),
        };
        (
            waiting,
            self.ahead.in_flight.len() + self.ahead.tasks_in_flight.len(),
        )
    }

    /// What the cache has drawn and rasterised so far.
    #[must_use]
    pub fn work(&self) -> CacheWork {
        self.work
    }

    /// The pages whose drawing is kept.
    #[must_use]
    pub fn drawn_count(&self) -> usize {
        self.drawn.len()
    }

    /// Whether the drawing of the page `key` is kept.
    #[must_use]
    pub fn holds_drawing(&self, key: &str) -> bool {
        self.drawn.contains_key(key)
    }

    /// The pictures kept and the bytes of pixels they hold.
    #[must_use]
    pub fn pictures(&self) -> (usize, usize) {
        (
            self.pictures.len(),
            self.pictures.values().map(|p| p.bytes).sum(),
        )
    }

    /// Asks for the pixels of page `index` of `pages`, `width` pixels wide (its height
    /// follows the page's), for a host that draws them itself; `token` names the request in its
    /// answer ([`PageCache::take_pixels`]). The lower `priority` is drawn first, the older of
    /// two alike first; [`PageCache::pump_by`] draws one in a frame nothing else asks to draw.
    ///
    /// # Errors
    ///
    /// [`CanvasError::NoSlide`] when there is no such page, [`CanvasError::BadWidth`] for a
    /// width of 0 or past [`MAX_PIXELS_SIDE`], [`CanvasError::NoSize`] for a page with no
    /// finite size, [`CanvasError::Busy`] when the queue is full. A page whose shape would make
    /// the raster longer than [`MAX_PIXELS_SIDE`] or larger than [`crate::MAX_PIXELS_AREA`] is
    /// drawn at the largest scale that fits, its ratio kept: the answer's size says what was
    /// drawn.
    pub fn want_pixels_by<S: Surface>(
        &mut self,
        pages: &S,
        index: usize,
        width: usize,
        priority: i32,
        token: u64,
    ) -> Result<(), CanvasError> {
        let (Some(key), Some((w, h))) = (pages.page_key(index), self.size_ahead_by(pages, index))
        else {
            return Err(CanvasError::NoSlide(index));
        };
        let (size, scale) = pixel_size(w, h, width)?;
        self.clock += 1;
        self.host.want(
            Wanted {
                token,
                key: key.to_owned(),
                index,
                size,
                scale,
                priority,
                order: 0,
            },
            self.clock,
        )
    }

    /// Drops the request `token` that has not been answered; whether there was one.
    pub fn cancel_pixels(&mut self, token: u64) -> bool {
        self.host.cancel(token)
    }

    /// The pixels asked for and drawn since the last call, each with its request's token, and
    /// why a page could not be drawn.
    pub fn take_pixels(&mut self) -> Vec<(u64, Answer)> {
        self.host.take()
    }

    /// How many requests for pixels wait to be drawn.
    #[must_use]
    pub fn pixels_waiting(&self) -> usize {
        self.host.waiting()
    }

    /// The sets of pixels kept for a host and their bytes.
    #[must_use]
    pub fn pixels_kept(&self) -> (usize, usize) {
        (self.host.kept(), self.host.bytes())
    }

    /// Draws the request for pixels next in line, in a frame that is still, with `drawer`
    /// recording what `asked` asks, and asks for another frame while requests wait.
    fn draw_pixels<P: PageDrawer<Drawing = D>>(
        &mut self,
        ctx: &Context,
        drawer: &P,
        asked: DrawnFor,
        still: bool,
    ) {
        // A page that waits for faces that have not arrived is left until they do
        // ([`PageCache::retry_failed`]), as the screens' pictures of it are.
        let failed = &self.failed;
        let blocked = |w: &Wanted| failed.contains_key(&(w.key.clone(), w.index));
        let Some(next) = self.host.next(blocked).cloned() else {
            return;
        };
        ctx.request_repaint();
        if !still {
            return;
        }
        let kept = self
            .drawn
            .get(next.key.as_str())
            .filter(|k| k.drawn.index() == next.index)
            .map(|k| Arc::clone(&k.drawn));
        let drew = kept.is_none();
        let job = Job {
            key: next.key.clone(),
            index: next.index,
            epoch: self.drop_of(&next.key),
            keep: false,
            sizes: vec![(next.size, next.scale)],
            drawn: kept,
        };
        let Landed { job, drawn } =
            draw_job(|index| drawer.draw(index, asked), &self.ahead.images, job);
        self.clock += 1;
        let answer: Answer = drawn.and_then(|(drawing, mut pictures)| {
            if drew {
                self.work.drawn += 1;
            }
            self.sizes
                .insert(PageId::from(job.key.as_str()), (job.index, drawing.size()));
            self.note_fonts(&job.key, job.index, drawing.fonts());
            let (_, image) = pictures.pop().ok_or(CanvasError::Stopped)?;
            self.work.rastered += 1;
            Ok(Arc::new(Pixels::from_premultiplied(&image)))
        });
        if let Err(CanvasError::Render(RenderError::Waiting(_))) = &answer {
            // Kept in the queue: drawn again once the faces arrive.
            self.failed.insert(
                (next.key.clone(), next.index),
                (
                    self.drop_of(&next.key),
                    answer.clone().err().unwrap_or(CanvasError::Stopped),
                ),
            );
            return;
        }
        self.host
            .deliver(&next.key, next.index, next.size, answer, self.clock);
        self.release_pictures();
    }

    /// Releases the drawings used longest ago past [`DRAWN_LIMIT`].
    fn release_drawings(&mut self) {
        while self.drawn.len() > DRAWN_LIMIT {
            let Some(oldest) = oldest(self.drawn.iter().map(|(k, v)| (k, v.used))) else {
                break;
            };
            self.drawn.remove(&oldest);
        }
    }

    /// Releases the pictures and the pixels kept for a host used longest ago until the rest fit
    /// the budget. The one used last is kept whatever its size, since a screen is drawing it.
    fn release_pictures(&mut self) {
        let mut held: usize =
            self.pictures.values().map(|p| p.bytes).sum::<usize>() + self.host.bytes();
        while held > PICTURE_BUDGET && self.pictures.len() + self.host.kept() > 1 {
            let picture = oldest(self.pictures.iter().map(|(k, v)| (k, v.used)));
            let pixels = self.host.oldest();
            let older_pixels = match (&picture, &pixels) {
                (Some(key), Some((_, used))) => {
                    self.pictures.get(key).is_none_or(|p| *used < p.used)
                }
                (None, Some(_)) => true,
                _ => false,
            };
            if older_pixels {
                if let Some((key, _)) = pixels {
                    held -= self.host.release(&key);
                }
            } else if let Some(p) = picture.and_then(|key| self.pictures.remove(&key)) {
                held -= p.bytes;
            } else {
                break;
            }
        }
    }
}

/// The key used longest ago.
fn oldest<'k, K: Clone + 'k>(entries: impl Iterator<Item = (&'k K, u64)>) -> Option<K> {
    entries
        .min_by_key(|(_, used)| *used)
        .map(|(k, _)| k.clone())
}

/// The scale a page of `size` page px is drawn at for a picture asked at `scale` device
/// pixels a page px: that scale, or the largest whose picture fits a texture of `side`
/// pixels a side.
pub(crate) fn picture_scale(size: (f64, f64), scale: f64, side: f64) -> f64 {
    scale.min(side / size.0.max(size.1).max(1.0))
}

/// A length in device pixels as the raster backend rounds it: to the nearest, at least one.
pub(crate) fn pixels(v: f64) -> usize {
    v.round().max(1.0) as usize
}
