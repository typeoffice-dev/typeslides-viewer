//! The system's click counts on macOS: AppKit counts the presses of a double or triple click
//! by the events' own times and gives each mouse-down its count (`NSEvent.clickCount`), which
//! winit drops. A local event monitor (`addLocalMonitorForEventsMatchingMask:handler:`) sees
//! each left mouse-down before the window does, queues its count with its time and hands the
//! event on unchanged; the window in front takes the queue each frame ([`take`]) and gives it to
//! its viewer (`Viewer::press_counts`), so a double click selects its word however late its
//! frame is drawn (viewer.md 「텍스트 선택과 복사」).
//!
//! This module and the open-documents module are the only code of the workspace with `unsafe`:
//! it installs the monitor and does nothing else.

use std::ptr::NonNull;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use block2::RcBlock;
use objc2_app_kit::{NSEvent, NSEventMask, NSEventType};
use objc2_foundation::NSProcessInfo;

/// How long a count waits for a frame to take it, in seconds: older counts belong to a press
/// another window or nothing drew, and are dropped.
const MAX_AGE: f64 = 2.0;

/// The most presses queued: a window that draws no frame takes none, and a press older than
/// [`MAX_AGE`] or past this many is let go when the next one comes.
const MAX_QUEUED: usize = 64;

/// The click counts of the presses since a frame last took them, with their times.
static QUEUE: Mutex<Presses> = Mutex::new(Presses::new());

/// Left mouse-downs as the system counted them, in the order pressed.
#[derive(Debug, Default)]
pub struct Presses {
    /// Each press's click count and its time, in seconds since the system started (the clock
    /// `NSEvent.timestamp` and `NSProcessInfo.systemUptime` share).
    queued: Vec<(u32, f64)>,
}

impl Presses {
    #[must_use]
    pub const fn new() -> Self {
        Presses { queued: Vec::new() }
    }

    /// Queues a press of click count `count` made at `time`; a count below 1 is read as 1.
    pub fn push(&mut self, count: i64, time: f64) {
        let count = u32::try_from(count.max(1)).unwrap_or(u32::MAX);
        self.queued.retain(|(_, queued)| time - queued <= MAX_AGE);
        if self.queued.len() >= MAX_QUEUED {
            self.queued.remove(0);
        }
        self.queued.push((count, time));
    }

    /// Takes the counts queued, in the order pressed, dropping those made more than
    /// [`MAX_AGE`] before `now`.
    pub fn take(&mut self, now: f64) -> Vec<u32> {
        self.queued
            .drain(..)
            .filter(|(_, time)| now - time <= MAX_AGE)
            .map(|(count, _)| count)
            .collect()
    }
}

/// Starts queueing the click count of each left mouse-down the app receives, for as long as
/// the app runs. Says whether AppKit took the monitor.
pub fn install() -> bool {
    let handler = RcBlock::new(|event: NonNull<NSEvent>| -> *mut NSEvent {
        // SAFETY: AppKit calls a local monitor with the event it is about to dispatch, a valid
        // `NSEvent` it keeps alive for the length of the call.
        let seen = unsafe { event.as_ref() };
        if seen.r#type() == NSEventType::LeftMouseDown
            && let Ok(mut queue) = QUEUE.lock()
        {
            queue.push(seen.clickCount() as i64, seen.timestamp());
        }
        event.as_ptr()
    });
    // SAFETY: the handler returns the event it was given, a valid `NSEvent` pointer, so AppKit
    // dispatches it unchanged.
    let monitor = unsafe {
        NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::LeftMouseDown, &handler)
    };
    let installed = monitor.is_some();
    // The monitor and its handler stay installed until the app ends: AppKit removes a monitor
    // only when given the object back, which nothing does.
    std::mem::forget(monitor);
    installed
}

/// Whether the system gives the app every mouse event ([`follow_pointer_path`]) now.
static EXACT: AtomicBool = AtomicBool::new(false);

/// Asks the system for every mouse-moved and mouse-dragged event while `exact` (a drawing tool
/// is on), and lets it merge them again when not. By default AppKit merges the events that
/// queue up while the app is busy into the newest, so a stroke drawn while a frame takes long
/// loses points and its corners (`+[NSEvent setMouseCoalescingEnabled:]`, which is a setting of
/// the whole app, so it follows the window in front).
pub fn follow_pointer_path(exact: bool) {
    if EXACT.swap(exact, Ordering::Relaxed) != exact {
        NSEvent::setMouseCoalescingEnabled(!exact);
    }
}

/// The click counts of the left mouse-downs since the last call, in the order pressed.
pub fn take() -> Vec<u32> {
    let now = NSProcessInfo::processInfo().systemUptime();
    QUEUE.lock().map(|mut q| q.take(now)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_come_in_the_order_pressed_and_only_once() {
        let mut presses = Presses::new();
        presses.push(1, 10.0);
        presses.push(2, 10.2);
        presses.push(3, 10.4);
        assert_eq!(presses.take(10.5), vec![1, 2, 3]);
        assert_eq!(presses.take(10.6), Vec::<u32>::new());
    }

    #[test]
    fn a_count_no_frame_took_in_time_is_dropped() {
        let mut presses = Presses::new();
        presses.push(2, 1.0);
        presses.push(1, 9.0);
        assert_eq!(presses.take(9.5), vec![1]);
    }

    #[test]
    fn presses_no_frame_takes_stay_within_the_bound_k_times() {
        let mut presses = Presses::new();
        // Many presses in a burst no frame answers, then a long quiet, then the same again.
        for round in 0..8 {
            let start = f64::from(round) * 100.0;
            for i in 0..(4 * MAX_QUEUED) {
                presses.push(1, start + i as f64 * 0.001);
                assert!(presses.queued.len() <= MAX_QUEUED);
            }
        }
        assert_eq!(
            presses.queued.len(),
            MAX_QUEUED,
            "the burst of the last round only"
        );
        assert!(presses.queued.iter().all(|(_, time)| *time >= 700.0));
    }

    #[test]
    fn the_system_merges_mouse_events_unless_a_tool_follows_the_path() {
        for _ in 0..3 {
            follow_pointer_path(true);
            assert!(!NSEvent::isMouseCoalescingEnabled());
            follow_pointer_path(true);
            assert!(!NSEvent::isMouseCoalescingEnabled());
            follow_pointer_path(false);
            assert!(NSEvent::isMouseCoalescingEnabled());
        }
    }

    #[test]
    fn a_count_below_one_reads_as_a_press() {
        let mut presses = Presses::new();
        presses.push(0, 1.0);
        presses.push(-3, 1.0);
        assert_eq!(presses.take(1.0), vec![1, 1]);
    }
}
