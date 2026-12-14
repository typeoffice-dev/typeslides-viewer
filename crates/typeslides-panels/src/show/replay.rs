//! Replaying a slide's ink (viewer.md 「잉크 재생」): the presentation's strokes drawn again one
//! after another in the order of the times they were drawn at, over the slide drawn without
//! them.
//!
//! The plan (when each stroke starts and how long it takes) is a pure function of the strokes;
//! the slide without ink is the deck's slide with its ink parts taken out, under a key of its
//! own so the canvas's drawings of the slide are not shared with it.

use std::cmp::Ordering;
use std::sync::Arc;

use egui::{Context, Rect, Ui};
use typecore_look::pace::ask_next_frame;
use typecore_model::ink::InkTrace;
use typecore_model::relationship::RelKind;
use typeslides_model::deck::Deck;
use typeslides_model::schema::p;
use typeslides_render::slide_inks;

use super::cx::ShowCx;
use super::ink::geometry::slide_height_emu;
use super::state::{HeldInk, ShowState, View};
use crate::widgets::ReplayLayer;

/// How long a stroke takes to draw per slide height of its length, and the least and the most
/// it takes, in seconds.
pub(crate) const SECONDS_PER_HEIGHT: f64 = 1.2;
pub(crate) const STROKE_MIN: f64 = 0.15;
pub(crate) const STROKE_MAX: f64 = 3.0;

/// The pause between the end of a stroke and the start of the next: the time the file states
/// between the two starts less the stroke's own time, kept between [`GAP_MIN`] and [`GAP_MAX`];
/// where a stroke has no time, [`GAP_UNTIMED`].
pub(crate) const GAP_MIN: f64 = 0.1;
pub(crate) const GAP_MAX: f64 = 1.0;
pub(crate) const GAP_UNTIMED: f64 = 0.25;

/// The longest a replay runs: a longer one is played faster to fit.
pub(crate) const TOTAL_MAX: f64 = 20.0;

/// How long the finished replay stands before the slide's own ink takes its place, in seconds.
pub(crate) const HOLD: f64 = 0.4;

/// The mark a replay leaves in the slide's key: the slide drawn without its ink is another
/// slide to the canvas's cache.
const KEY_MARK: &str = "\u{0}replay";

/// One stroke of the replay and when it is drawn, in seconds from the replay's start.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Planned {
    pub(crate) trace: InkTrace,
    pub(crate) start: f64,
    pub(crate) duration: f64,
}

/// The length of the stroke's line, in EMU.
fn length(trace: &InkTrace) -> f64 {
    trace
        .points
        .windows(2)
        .map(|w| {
            let (dx, dy) = (w[1].x - w[0].x, w[1].y - w[0].y);
            (dx * dx + dy * dy).sqrt()
        })
        .filter(|l| l.is_finite())
        .sum()
}

/// When each of `traces` is drawn: the strokes with a time in the order of the times (the file's
/// order among equal ones), those without after them in the file's order. `height` is the
/// slide's height in EMU.
pub(crate) fn plan(mut traces: Vec<InkTrace>, height: f64) -> Vec<Planned> {
    if !(height.is_finite() && height > 0.0) {
        return Vec::new();
    }
    // `sort_by` is stable: strokes of one time keep the file's order.
    traces.sort_by(|a, b| match (a.at, b.at) {
        (Some(x), Some(y)) => x.total_cmp(&y),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    });
    let durations: Vec<f64> = traces
        .iter()
        .map(|t| (length(t) / height * SECONDS_PER_HEIGHT).clamp(STROKE_MIN, STROKE_MAX))
        .collect();
    let mut planned = Vec::with_capacity(traces.len());
    let mut start = 0.0;
    for (i, trace) in traces.iter().enumerate() {
        let duration = durations[i];
        planned.push(Planned {
            trace: trace.clone(),
            start,
            duration,
        });
        let gap = match (trace.at, traces.get(i + 1).and_then(|n| n.at)) {
            (Some(now), Some(next)) => ((next - now) / 1000.0 - duration).clamp(GAP_MIN, GAP_MAX),
            _ => GAP_UNTIMED,
        };
        start += duration + gap;
    }
    let total = planned.last().map_or(0.0, |p| p.start + p.duration);
    if total > TOTAL_MAX {
        let k = TOTAL_MAX / total;
        for p in &mut planned {
            p.start *= k;
            p.duration *= k;
        }
    }
    planned
}

/// A replay under way.
#[derive(Clone, Debug)]
pub struct Replay {
    /// The slide replayed.
    pub(crate) slide: usize,
    /// The deck with that slide drawn without its ink.
    pub(crate) deck: Arc<Deck>,
    pub(crate) plan: Vec<Planned>,
    /// The slide's height in EMU, which the strokes' points are laid out in.
    pub(crate) height: f64,
    /// The time of the frame the replay started in, in seconds; none until the first frame.
    pub(crate) started: Option<f64>,
}

impl Replay {
    /// How long the strokes take, in seconds.
    pub(crate) fn total(&self) -> f64 {
        self.plan.last().map_or(0.0, |p| p.start + p.duration)
    }

    /// The strokes drawn `t` seconds in, each with the share of it drawn (0 to 1); a stroke not
    /// yet begun is left out.
    pub(crate) fn drawn_at(&self, t: f64) -> Vec<(&InkTrace, f64)> {
        self.plan
            .iter()
            .filter(|p| t >= p.start)
            .map(|p| (&p.trace, ((t - p.start) / p.duration).clamp(0.0, 1.0)))
            .collect()
    }

    /// Whether the replay has run its course and stood [`HOLD`] seconds.
    pub(crate) fn over(&self, t: f64) -> bool {
        t >= self.total() + HOLD
    }
}

/// The slide at `index` of `deck` drawn without the ink parts [`slide_inks`] places: the deck
/// with that slide a copy under another key, its content parts of ink taken out of its shape
/// tree. `None` when the slide holds none.
pub(crate) fn without_ink(deck: &Deck, index: usize) -> Option<Deck> {
    let placed = slide_inks(deck, index);
    if placed.is_empty() {
        return None;
    }
    let mut out = deck.clone();
    let slide = Arc::make_mut(out.slides.get_mut(index)?);
    slide.key.push_str(KEY_MARK);
    let tree = slide
        .slide
        .c_sld
        .as_deref_mut()
        .and_then(|c| c.sp_tree.as_deref_mut())?;
    let mut gone: Vec<usize> = placed.iter().map(|p| p.index).collect();
    gone.sort_unstable();
    for i in gone.into_iter().rev() {
        tree.choice.remove(i);
    }
    Some(out)
}

/// The deck the shown slide at `index` is drawn from while `show` holds back recorded strokes
/// not yet started: `deck` with those content parts out of the slide, made once for each set of
/// parts held back; `deck` itself when none waits.
pub(crate) fn held_ink(show: &mut ShowState, deck: Arc<Deck>, index: usize) -> Arc<Deck> {
    let waiting = show.playback.waiting_ink(&deck);
    if waiting.is_empty() {
        show.held_ink = None;
        return deck;
    }
    if let Some(held) = &show.held_ink
        && held.slide == index
        && held.parts == waiting
        && Arc::ptr_eq(&held.from, &deck)
    {
        return Arc::clone(&held.deck);
    }
    let Some(held) = without_parts(&deck, index, &waiting, HELD_MARK) else {
        return deck;
    };
    let held = Arc::new(held);
    show.held_ink = Some(HeldInk {
        slide: index,
        parts: waiting,
        from: deck,
        deck: Arc::clone(&held),
    });
    held
}

/// The key mark of a slide drawn with recorded strokes held back; the count of parts held
/// follows it, so each set is drawn under a key of its own.
const HELD_MARK: &str = "\u{0}held";

/// `deck` with the shape tree children at `places` of the slide at `index` taken out, the
/// slide under its key with `mark` and the count after it, so the canvas's drawings of the
/// slide are not shared with it.
fn without_parts(deck: &Deck, index: usize, places: &[usize], mark: &str) -> Option<Deck> {
    let mut out = deck.clone();
    let slide = Arc::make_mut(out.slides.get_mut(index)?);
    slide.key.push_str(mark);
    slide.key.push_str(&places.len().to_string());
    let tree = slide
        .slide
        .c_sld
        .as_deref_mut()
        .and_then(|c| c.sp_tree.as_deref_mut())?;
    let mut gone = places.to_vec();
    gone.sort_unstable();
    gone.dedup();
    for i in gone.into_iter().rev() {
        if i < tree.choice.len() {
            tree.choice.remove(i);
        }
    }
    Some(out)
}

/// Whether the slide at `index` has a content part of ink in its own shape tree: what the
/// command's enabled state asks each frame, so it reads no InkML.
pub fn slide_has_ink(deck: &Deck, index: usize) -> bool {
    let Some(slide) = deck.slides.get(index) else {
        return false;
    };
    let Some(tree) = slide
        .slide
        .c_sld
        .as_deref()
        .and_then(|c| c.sp_tree.as_deref())
    else {
        return false;
    };
    tree.choice.iter().any(|child| {
        let p::GroupShapeChoiceChoice::ContentPart(part) = child else {
            return false;
        };
        part.r_id
            .as_deref()
            .and_then(|id| slide.rels.iter().find(|rel| rel.id == id))
            .is_some_and(|rel| rel.kind == RelKind::Ink)
    })
}

/// The deck the slide at `index` is drawn from: with the slide's ink out while `replay` replays
/// it.
#[must_use]
pub fn replayed_deck(replay: Option<&Replay>, deck: &Arc<Deck>, index: usize) -> Arc<Deck> {
    match replay {
        Some(r) if r.slide == index => Arc::clone(&r.deck),
        _ => Arc::clone(deck),
    }
}

impl<R: Copy + PartialEq> ShowCx<'_, R> {
    /// Whether the slide the window or the show stands on holds ink to replay, and a view that
    /// replays it.
    #[must_use]
    pub fn can_replay_ink(&self) -> bool {
        let Some(deck) = self.deck() else {
            return false;
        };
        let slide = match *self.view {
            View::Show => self.showing(),
            View::Normal => Some(*self.slide),
            _ => None,
        };
        slide.is_some_and(|i| slide_has_ink(deck, i))
    }

    /// Starts replaying the ink of the slide shown, or stops the replay under way.
    pub fn replay_ink(&mut self, ctx: &Context) -> bool {
        if self.replay.take().is_some() {
            ctx.request_repaint();
            return true;
        }
        let slide = match *self.view {
            View::Show => self.showing(),
            View::Normal => Some(*self.slide),
            _ => None,
        };
        let (Some(slide), Some(deck)) = (slide, self.deck_arc()) else {
            return false;
        };
        let traces: Vec<InkTrace> = slide_inks(&deck, slide)
            .into_iter()
            .flat_map(|p| p.traces)
            .collect();
        let height = slide_height_emu(&deck);
        let (Some(without), plan) = (without_ink(&deck, slide), plan(traces, height)) else {
            return false;
        };
        if plan.is_empty() {
            return false;
        }
        *self.replay = Some(Replay {
            slide,
            deck: Arc::new(without),
            plan,
            height,
            started: None,
        });
        ctx.request_repaint();
        true
    }

    /// Draws the replay's strokes over the slide standing at `slide`, kept within `clip`, for
    /// the frame at `now`; a replay of another slide than `index` ends.
    pub fn draw_replay(&mut self, ui: &mut Ui, index: usize, slide: Rect, clip: Rect) {
        if self.replay.as_ref().is_some_and(|r| r.slide != index) {
            *self.replay = None;
        }
        let now = ui.input(|i| i.time);
        if let Some((strokes, height)) = self.replayed(ui.ctx(), now) {
            ui.add(ReplayLayer::new(slide, clip, &strokes, height));
        }
    }

    /// The deck the slide at `index` is drawn from: with the slide's ink out while it replays.
    pub fn replay_deck(&self, deck: &Arc<Deck>, index: usize) -> Arc<Deck> {
        replayed_deck(self.replay.as_ref(), deck, index)
    }

    /// The strokes the replay has drawn now, with the slide's height in EMU, for the frame at
    /// `now`; the replay ends when it is over, and is asked another frame while it runs.
    pub(crate) fn replayed(
        &mut self,
        ctx: &Context,
        now: f64,
    ) -> Option<(Vec<(InkTrace, f64)>, f64)> {
        let replay = self.replay.as_mut()?;
        let started = *replay.started.get_or_insert(now);
        let t = now - started;
        if replay.over(t) {
            *self.replay = None;
            ctx.request_repaint();
            return None;
        }
        ask_next_frame(ctx);
        let drawn = replay
            .drawn_at(t)
            .into_iter()
            .map(|(trace, share)| (trace.clone(), share))
            .collect();
        Some((drawn, replay.height))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use typecore_model::ink::{InkBrush, InkPoint};

    fn trace(at: Option<f64>, length_emu: f64) -> InkTrace {
        InkTrace {
            brush: InkBrush::default(),
            points: vec![
                InkPoint {
                    x: 0.0,
                    y: 0.0,
                    pressure: None,
                },
                InkPoint {
                    x: length_emu,
                    y: 0.0,
                    pressure: None,
                },
            ],
            at,
        }
    }

    const HEIGHT: f64 = 6_858_000.0;

    #[test]
    fn strokes_are_drawn_in_the_order_of_their_times_and_untimed_ones_last() {
        let planned = plan(
            vec![
                trace(None, HEIGHT),
                trace(Some(2_000.0), HEIGHT),
                trace(Some(1_000.0), HEIGHT),
            ],
            HEIGHT,
        );
        let order: Vec<Option<f64>> = planned.iter().map(|p| p.trace.at).collect();
        assert_eq!(order, [Some(1_000.0), Some(2_000.0), None]);
        assert!(
            planned
                .windows(2)
                .all(|w| w[1].start >= w[0].start + w[0].duration)
        );
    }

    #[test]
    fn a_stroke_takes_its_length_in_time_within_bounds_and_the_gap_follows_the_file() {
        let planned = plan(
            vec![
                trace(Some(0.0), HEIGHT),
                trace(Some(60_000.0), HEIGHT / 100.0),
                trace(Some(60_000.0 + 400.0), 100.0 * HEIGHT),
            ],
            HEIGHT,
        );
        assert!((planned[0].duration - SECONDS_PER_HEIGHT).abs() < 1e-9);
        assert_eq!(
            planned[1].duration, STROKE_MIN,
            "a short stroke takes the least"
        );
        assert_eq!(planned[2].duration, STROKE_MAX, "a long one the most");
        // A minute between the first two starts is a pause of a second at most; 0.4 s between
        // the next two, less the stroke's own time, the rest of it.
        assert!((planned[1].start - (planned[0].duration + GAP_MAX)).abs() < 1e-9);
        let gap = 0.4 - STROKE_MIN;
        assert!((planned[2].start - (planned[1].start + planned[1].duration + gap)).abs() < 1e-9);
        // Starts closer together than the stroke takes leave the least pause.
        let crowded = plan(
            vec![trace(Some(0.0), HEIGHT), trace(Some(50.0), HEIGHT)],
            HEIGHT,
        );
        assert!((crowded[1].start - (crowded[0].duration + GAP_MIN)).abs() < 1e-9);
        let untimed = plan(vec![trace(None, HEIGHT), trace(None, HEIGHT)], HEIGHT);
        assert!((untimed[1].start - (untimed[0].duration + GAP_UNTIMED)).abs() < 1e-9);
    }

    #[test]
    fn a_long_replay_is_played_faster_to_fit_and_a_crafted_one_is_bounded() {
        let many: Vec<InkTrace> = (0..200)
            .map(|i| trace(Some(f64::from(i) * 900.0), HEIGHT))
            .collect();
        let planned = plan(many, HEIGHT);
        let total = planned.last().map(|p| p.start + p.duration).unwrap();
        assert!((total - TOTAL_MAX).abs() < 1e-6, "{total}");
        assert!(plan(vec![trace(Some(f64::NAN), f64::INFINITY)], HEIGHT)[0].duration <= STROKE_MAX);
        assert!(plan(vec![trace(None, 1.0)], 0.0).is_empty());
        assert!(plan(vec![trace(None, 1.0)], f64::NAN).is_empty());
    }

    #[test]
    fn the_replay_draws_what_has_begun_and_ends_a_moment_after_the_last_stroke() {
        let planned = plan(
            vec![trace(Some(0.0), HEIGHT), trace(Some(1_500.0), HEIGHT)],
            HEIGHT,
        );
        let replay = Replay {
            slide: 0,
            deck: Arc::new(Deck::default()),
            plan: planned,
            height: HEIGHT,
            started: Some(0.0),
        };
        assert!(replay.drawn_at(-1.0).is_empty());
        let half = replay.drawn_at(SECONDS_PER_HEIGHT / 2.0);
        assert_eq!(half.len(), 1);
        assert!((half[0].1 - 0.5).abs() < 1e-9);
        let end = replay.total();
        assert!(replay.drawn_at(end).iter().all(|(_, share)| *share == 1.0));
        assert!(!replay.over(end + HOLD - 0.01));
        assert!(replay.over(end + HOLD));
    }
}
