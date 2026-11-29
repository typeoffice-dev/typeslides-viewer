//! Slides rastered for a host that draws them itself: the pixels of a slide at a width a host
//! asked for ([`SlideCache::want_pixels`]), in place of a texture on the screen.
//!
//! A request waits until a frame with nothing else to draw ([`SlideCache::pump`]) takes the one
//! with the lowest priority number, oldest first, draws the slide the way the screens'
//! pictures are drawn (`crate::ahead::draw_job`, the same raster call and decoded pictures) and
//! answers every request for that slide at that width. The pixels are kept for the next request
//! for the same slide at the same width, within [`PICTURE_BUDGET`] together with the pictures
//! (the one used longest ago goes first), and are dropped with the slide when a build changes
//! it ([`SlideCache::invalidate`]); a request that waits then is drawn from the new build.
//!
//! Bound: the requests not yet answered, and the pixels kept, whose bytes count toward the
//! picture budget.
//!
//! [`PICTURE_BUDGET`]: crate::PICTURE_BUDGET
//! [`SlideCache::want_pixels`]: crate::SlideCache::want_pixels
//! [`SlideCache::pump`]: crate::SlideCache::pump
//! [`SlideCache::invalidate`]: crate::SlideCache::invalidate

use std::collections::BTreeMap;
use std::sync::Arc;

use egui::ColorImage;

use crate::drawn::CanvasError;
use typecore_registry::part::{PartChanges, PartKind};

/// The longest side of a raster made for a host, in pixels.
pub const MAX_PIXELS_SIDE: usize = 4096;
/// The most pixels of a raster made for a host: a square of [`MAX_PIXELS_SIDE`].
pub const MAX_PIXELS_AREA: usize = MAX_PIXELS_SIDE * MAX_PIXELS_SIDE;
/// The most requests of a host that wait to be drawn, together with the answers it has not taken.
pub const MAX_PIXEL_REQUESTS: usize = 1024;
/// The most bytes the requests that wait would make, summed: what a host can ask for at once.
pub const MAX_PENDING_PIXEL_BYTES: usize = 1 << 30;

/// The size in pixels and the scale to raster a slide `slide_width` by `slide_height` at for a
/// host that asked for `width` pixels across. Each side stays within [`MAX_PIXELS_SIDE`] and the
/// area within [`MAX_PIXELS_AREA`]: a slide whose shape would pass them is drawn at the largest
/// scale that fits, its ratio kept.
///
/// # Errors
///
/// [`CanvasError::BadWidth`] for a width of 0 or past [`MAX_PIXELS_SIDE`];
/// [`CanvasError::NoSize`] for a slide with no size or one that is not finite.
pub(crate) fn pixel_size(
    slide_width: f64,
    slide_height: f64,
    width: usize,
) -> Result<([usize; 2], f64), CanvasError> {
    if width == 0 || width > MAX_PIXELS_SIDE {
        return Err(CanvasError::BadWidth(width));
    }
    let finite = slide_width.is_finite() && slide_height.is_finite();
    if !(finite && slide_width > 0.0 && slide_height > 0.0) {
        return Err(CanvasError::NoSize);
    }
    let side = MAX_PIXELS_SIDE as f64;
    let longest = slide_width.max(slide_height);
    let by_area = (MAX_PIXELS_AREA as f64 / (slide_width * slide_height)).sqrt();
    let scale = (width as f64 / slide_width)
        .min(side / longest)
        .min(by_area);
    if !(scale.is_finite() && scale > 0.0) {
        return Err(CanvasError::NoSize);
    }
    let round = |v: f64| (v.round().max(1.0) as usize).min(MAX_PIXELS_SIDE);
    Ok((
        [round(slide_width * scale), round(slide_height * scale)],
        scale,
    ))
}

/// A slide's raster as a host reads it: straight (not multiplied by the alpha) RGBA, one byte a
/// channel, row by row from the top left.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pixels {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

impl Pixels {
    /// The pixels of `image`, whose colours the alpha has multiplied.
    #[must_use]
    pub(crate) fn from_premultiplied(image: &ColorImage) -> Self {
        let mut rgba = Vec::with_capacity(image.pixels.len() * 4);
        for pixel in &image.pixels {
            rgba.extend_from_slice(&pixel.to_srgba_unmultiplied());
        }
        Pixels {
            width: image.size[0],
            height: image.size[1],
            rgba,
        }
    }

    /// The bytes the pixels hold.
    #[must_use]
    pub fn bytes(&self) -> usize {
        self.rgba.len()
    }
}

/// What a request for pixels is answered with.
pub type Answer = Result<Arc<Pixels>, CanvasError>;

/// A request waiting to be drawn.
#[derive(Clone, Debug)]
pub(crate) struct Wanted {
    pub token: u64,
    pub key: String,
    pub index: usize,
    /// The size of the raster in pixels and the scale it is drawn at.
    pub size: [usize; 2],
    pub scale: f64,
    pub priority: i32,
    /// When it was asked, among the requests: set by [`HostPixels::want`].
    pub order: u64,
}

/// The identity of pixels held: the page's key, its index and the size.
pub(crate) type HeldKey = (String, usize, [usize; 2]);

struct Held {
    pixels: Arc<Pixels>,
    used: u64,
}

/// The requests of a host, and the pixels kept for them.
#[derive(Default)]
pub(crate) struct HostPixels {
    requests: Vec<Wanted>,
    ready: Vec<(u64, Answer)>,
    held: BTreeMap<HeldKey, Held>,
    order: u64,
}

impl HostPixels {
    /// Asks for the pixels `ask` names: answered at once from the pixels kept, else when a
    /// frame draws them.
    ///
    /// # Errors
    ///
    /// [`CanvasError::Busy`] when the requests that wait and the answers the host has not taken
    /// are [`MAX_PIXEL_REQUESTS`] or the requests that wait would make
    /// [`MAX_PENDING_PIXEL_BYTES`] with this one.
    pub(crate) fn want(&mut self, mut ask: Wanted, clock: u64) -> Result<(), CanvasError> {
        // An answer not taken holds its pixels: a host that asks and takes nothing is told to wait.
        if self.requests.len().saturating_add(self.ready.len()) >= MAX_PIXEL_REQUESTS {
            return Err(CanvasError::Busy);
        }
        if let Some(held) = self.held.get_mut(&(ask.key.clone(), ask.index, ask.size)) {
            held.used = clock;
            self.ready.push((ask.token, Ok(Arc::clone(&held.pixels))));
            return Ok(());
        }
        let pending: usize = self
            .requests
            .iter()
            .map(|r| r.size[0].saturating_mul(r.size[1]).saturating_mul(4))
            .fold(0, usize::saturating_add);
        let bytes = ask.size[0].saturating_mul(ask.size[1]).saturating_mul(4);
        if pending.saturating_add(bytes) > MAX_PENDING_PIXEL_BYTES {
            return Err(CanvasError::Busy);
        }
        self.order += 1;
        ask.order = self.order;
        self.requests.push(ask);
        Ok(())
    }

    /// Drops the request `token` that is not answered yet; whether there was one.
    pub(crate) fn cancel(&mut self, token: u64) -> bool {
        let before = self.requests.len();
        self.requests.retain(|r| r.token != token);
        self.requests.len() != before
    }

    /// The answers made since the last call, with the token of the request each answers.
    pub(crate) fn take(&mut self) -> Vec<(u64, Answer)> {
        std::mem::take(&mut self.ready)
    }

    /// The request to draw next: the lowest priority number, the oldest of them, leaving out the
    /// ones `blocked` names.
    pub(crate) fn next(&self, blocked: impl Fn(&Wanted) -> bool) -> Option<&Wanted> {
        self.requests
            .iter()
            .filter(|r| !blocked(r))
            .min_by_key(|r| (r.priority, r.order))
    }

    /// How many requests wait.
    pub(crate) fn waiting(&self) -> usize {
        self.requests.len()
    }

    /// Answers every request for the slide `key` at `index` and `size` with `answer`, and keeps
    /// the pixels of a good one.
    pub(crate) fn deliver(
        &mut self,
        key: &str,
        index: usize,
        size: [usize; 2],
        answer: Answer,
        clock: u64,
    ) {
        let (answered, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.requests)
            .into_iter()
            .partition(|r| r.key == key && r.index == index && r.size == size);
        self.requests = waiting;
        if let Ok(pixels) = &answer {
            self.held.insert(
                (key.to_owned(), index, size),
                Held {
                    pixels: Arc::clone(pixels),
                    used: clock,
                },
            );
        }
        for request in answered {
            self.ready.push((request.token, answer.clone()));
        }
    }

    /// Forgets the pixels of the pages `changes` names among the parts of `kind` the pages
    /// are, or of every page.
    pub(crate) fn forget(&mut self, kind: PartKind, changes: &PartChanges) {
        match changes.all {
            true => self.held.clear(),
            false => self
                .held
                .retain(|(key, _, _), _| !changes.contains(kind, key)),
        }
    }

    /// The bytes of the pixels kept.
    pub(crate) fn bytes(&self) -> usize {
        self.held.values().map(|h| h.pixels.bytes()).sum()
    }

    /// How many pixel sets are kept.
    pub(crate) fn kept(&self) -> usize {
        self.held.len()
    }

    /// The pixels used longest ago and when.
    pub(crate) fn oldest(&self) -> Option<(HeldKey, u64)> {
        self.held
            .iter()
            .min_by_key(|(_, h)| h.used)
            .map(|(k, h)| (k.clone(), h.used))
    }

    /// Releases the pixels of `key`; their bytes.
    pub(crate) fn release(&mut self, key: &HeldKey) -> usize {
        self.held.remove(key).map_or(0, |h| h.pixels.bytes())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use egui::{Color32, ColorImage};
    use typecore_registry::part::{PartChanges, PartKind};

    use super::{HostPixels, Pixels, Wanted};

    /// The kind of part the pages of these tests are.
    const PAGE: PartKind = PartKind("page");

    fn ask(token: u64, key: &str, index: usize, size: [usize; 2], priority: i32) -> Wanted {
        Wanted {
            token,
            key: key.to_owned(),
            index,
            size,
            scale: 1.0,
            priority,
            order: 0,
        }
    }

    fn pixels() -> Arc<Pixels> {
        Arc::new(Pixels {
            width: 1,
            height: 1,
            rgba: vec![1, 2, 3, 4],
        })
    }

    #[test]
    fn a_size_is_bounded_whatever_the_slide_and_the_width() {
        use super::{MAX_PIXELS_AREA, MAX_PIXELS_SIDE, pixel_size};
        let fits = |size: [usize; 2]| {
            size[0] >= 1
                && size[1] >= 1
                && size[0] <= MAX_PIXELS_SIDE
                && size[1] <= MAX_PIXELS_SIDE
                && size[0] * size[1] <= MAX_PIXELS_AREA
        };
        // The width a host gives: 0, past the side, and the largest number a call can carry.
        for width in [0, MAX_PIXELS_SIDE + 1, u32::MAX as usize, usize::MAX] {
            assert!(pixel_size(1280.0, 720.0, width).is_err(), "width {width}");
        }
        // The slides: none, not finite, and ones of every shape.
        for (w, h) in [
            (0.0, 720.0),
            (1280.0, 0.0),
            (-1.0, 5.0),
            (f64::NAN, 5.0),
            (5.0, f64::INFINITY),
        ] {
            assert!(pixel_size(w, h, 100).is_err(), "slide {w} by {h}");
        }
        for (w, h) in [
            (1280.0, 720.0),
            (1.0, 1e9),
            (1e9, 1.0),
            (1e9, 1e9),
            (1e-9, 1e-9),
            (1.0, 1.0),
            (51_206_400.0, 914_400.0),
            (914_400.0, 51_206_400.0),
        ] {
            for width in [1, 2, 200, 4095, MAX_PIXELS_SIDE] {
                let (size, scale) = pixel_size(w, h, width).unwrap();
                assert!(fits(size), "slide {w} by {h} at {width}: {size:?}");
                assert!(scale.is_finite() && scale > 0.0);
            }
        }
        // An ordinary slide is drawn at the width asked, its ratio kept.
        let (size, scale) = pixel_size(1280.0, 720.0, 320).unwrap();
        assert_eq!(size, [320, 180]);
        assert!((scale - 0.25).abs() < 1e-12);
        // A tall slide is brought down to the side, its ratio kept.
        let (size, _) = pixel_size(1.0, 1e9, 200).unwrap();
        assert_eq!(size[1], MAX_PIXELS_SIDE);
        let (size, _) = pixel_size(1000.0, 4000.0, 4096).unwrap();
        assert_eq!(size, [1024, 4096]);
    }

    #[test]
    fn requests_that_wait_are_bounded_in_number_and_in_bytes() {
        use super::{MAX_PENDING_PIXEL_BYTES, MAX_PIXEL_REQUESTS};
        use crate::drawn::CanvasError;
        let mut host = HostPixels::default();
        for token in 0..MAX_PIXEL_REQUESTS as u64 {
            host.want(ask(token, "a", token as usize, [10, 5], 0), 1)
                .unwrap();
        }
        assert!(matches!(
            host.want(ask(9999, "a", 9999, [10, 5], 0), 1),
            Err(CanvasError::Busy)
        ));
        assert_eq!(host.waiting(), MAX_PIXEL_REQUESTS);
        // A request already answered from what is kept is not a request that waits.
        host.deliver("a", 0, [10, 5], Ok(pixels()), 2);
        host.take();
        assert!(host.want(ask(5000, "a", 0, [10, 5], 0), 3).is_ok());

        let mut host = HostPixels::default();
        let big = [4096, 4096];
        let fit = MAX_PENDING_PIXEL_BYTES / (4096 * 4096 * 4);
        for token in 0..fit as u64 {
            host.want(ask(token, "b", token as usize, big, 0), 1)
                .unwrap();
        }
        assert!(matches!(
            host.want(ask(500, "b", 500, big, 0), 1),
            Err(CanvasError::Busy)
        ));
        assert_eq!(host.waiting(), fit, "the bytes, not the count, stopped it");
    }

    #[test]
    fn answers_a_host_never_takes_count_against_its_requests_k_times() {
        use super::MAX_PIXEL_REQUESTS;
        use crate::drawn::CanvasError;
        let mut host = HostPixels::default();
        host.want(ask(0, "a", 0, [10, 5], 0), 1).unwrap();
        host.deliver("a", 0, [10, 5], Ok(pixels()), 2);
        host.take();
        // The same slide at the same size again and again, each answered from what is kept and
        // none taken: the answers stop at the bound.
        let mut asked = 0usize;
        for token in 1..(4 * MAX_PIXEL_REQUESTS as u64) {
            match host.want(ask(token, "a", 0, [10, 5], 0), 3) {
                Ok(()) => asked += 1,
                Err(CanvasError::Busy) => {}
                Err(other) => panic!("{other:?}"),
            }
            assert!(host.ready.len() <= MAX_PIXEL_REQUESTS);
        }
        assert_eq!(asked, MAX_PIXEL_REQUESTS, "the answers held stopped it");
        assert_eq!(host.take().len(), MAX_PIXEL_REQUESTS);
        assert!(
            host.want(ask(1 << 40, "a", 0, [10, 5], 0), 4).is_ok(),
            "taken, asked again"
        );
    }

    #[test]
    fn a_picture_with_alpha_is_given_back_unmultiplied() {
        let image = ColorImage::new(
            [2, 1],
            vec![Color32::from_rgba_unmultiplied(200, 100, 50, 128); 2],
        );
        let out = Pixels::from_premultiplied(&image);
        assert_eq!((out.width, out.height), (2, 1));
        for channel in 0..3 {
            let want = [200_i32, 100, 50][channel];
            assert!(
                (i32::from(out.rgba[channel]) - want).abs() <= 2,
                "{:?}",
                out.rgba
            );
        }
        assert_eq!(out.rgba[3], 128);
    }

    #[test]
    fn the_lowest_priority_goes_first_and_ties_go_in_the_order_asked() {
        let mut host = HostPixels::default();
        host.want(ask(1, "a", 0, [10, 5], 5), 1).unwrap();
        host.want(ask(2, "b", 1, [10, 5], 0), 2).unwrap();
        host.want(ask(3, "c", 2, [10, 5], 0), 3).unwrap();
        assert_eq!(host.next(|_| false).map(|w| w.token), Some(2));
        host.cancel(2);
        assert_eq!(host.next(|_| false).map(|w| w.token), Some(3));
        assert!(!host.cancel(2));
        host.cancel(3);
        assert_eq!(host.next(|_| false).map(|w| w.token), Some(1));
        assert_eq!(host.waiting(), 1);
    }

    #[test]
    fn pixels_answer_every_request_for_the_slide_and_the_next_one_at_once() {
        let mut host = HostPixels::default();
        host.want(ask(1, "a", 0, [10, 5], 0), 1).unwrap();
        host.want(ask(2, "a", 0, [10, 5], 3), 2).unwrap();
        host.want(ask(3, "a", 0, [20, 10], 0), 3).unwrap();
        host.deliver("a", 0, [10, 5], Ok(pixels()), 4);
        let answered: Vec<u64> = host.take().into_iter().map(|(t, _)| t).collect();
        assert_eq!(answered, vec![1, 2]);
        assert_eq!(host.waiting(), 1);
        host.want(ask(4, "a", 0, [10, 5], 0), 5).unwrap();
        assert_eq!(host.take().len(), 1, "kept pixels answer without a draw");
        assert_eq!(host.waiting(), 1);
    }

    #[test]
    fn a_changed_slide_forgets_its_pixels_and_keeps_its_requests() {
        let mut host = HostPixels::default();
        host.want(ask(1, "a", 0, [10, 5], 0), 1).unwrap();
        host.deliver("a", 0, [10, 5], Ok(pixels()), 2);
        host.take();
        host.want(ask(2, "b", 1, [10, 5], 0), 3).unwrap();
        host.forget(PAGE, &PartChanges::of(PAGE, ["a"]));
        assert_eq!(host.kept(), 0);
        host.want(ask(3, "a", 0, [10, 5], 0), 4).unwrap();
        assert_eq!(host.waiting(), 2, "asked again, drawn again");
    }
}
