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

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use egui::ColorImage;

use crate::drawn::CanvasError;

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

/// The identity of pixels held: the slide's key, its index and the size.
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
    pub(crate) fn want(&mut self, mut ask: Wanted, clock: u64) {
        if let Some(held) = self.held.get_mut(&(ask.key.clone(), ask.index, ask.size)) {
            held.used = clock;
            self.ready.push((ask.token, Ok(Arc::clone(&held.pixels))));
            return;
        }
        self.order += 1;
        ask.order = self.order;
        self.requests.push(ask);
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

    /// Forgets the pixels of every slide, or of the slides `keys` names.
    pub(crate) fn forget(&mut self, all: bool, keys: &BTreeSet<String>) {
        match all {
            true => self.held.clear(),
            false => self.held.retain(|(key, _, _), _| !keys.contains(key)),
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
    use std::collections::BTreeSet;
    use std::sync::Arc;

    use egui::{Color32, ColorImage};

    use super::{HostPixels, Pixels, Wanted};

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
        host.want(ask(1, "a", 0, [10, 5], 5), 1);
        host.want(ask(2, "b", 1, [10, 5], 0), 2);
        host.want(ask(3, "c", 2, [10, 5], 0), 3);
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
        host.want(ask(1, "a", 0, [10, 5], 0), 1);
        host.want(ask(2, "a", 0, [10, 5], 3), 2);
        host.want(ask(3, "a", 0, [20, 10], 0), 3);
        host.deliver("a", 0, [10, 5], Ok(pixels()), 4);
        let answered: Vec<u64> = host.take().into_iter().map(|(t, _)| t).collect();
        assert_eq!(answered, vec![1, 2]);
        assert_eq!(host.waiting(), 1);
        host.want(ask(4, "a", 0, [10, 5], 0), 5);
        assert_eq!(host.take().len(), 1, "kept pixels answer without a draw");
        assert_eq!(host.waiting(), 1);
    }

    #[test]
    fn a_changed_slide_forgets_its_pixels_and_keeps_its_requests() {
        let mut host = HostPixels::default();
        host.want(ask(1, "a", 0, [10, 5], 0), 1);
        host.deliver("a", 0, [10, 5], Ok(pixels()), 2);
        host.take();
        host.want(ask(2, "b", 1, [10, 5], 0), 3);
        host.forget(false, &BTreeSet::from(["a".to_owned()]));
        assert_eq!(host.kept(), 0);
        host.want(ask(3, "a", 0, [10, 5], 0), 4);
        assert_eq!(host.waiting(), 2, "asked again, drawn again");
    }
}
