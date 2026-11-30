//! Where the desktop window stands, kept in the app data per display (viewer.md 「상태의 소유와
//! 한도」 창 크기와 위치): one place for each display the window was last on there, so the window
//! opens again where it was left on the display it opens on.
//!
//! egui tells the app the size and scale of the display the window is on and the window's
//! rectangles in desktop points, not which display it is. A display is therefore known by its
//! size in points and its scale ([`Display`]): two displays alike in both share one place.
//!
//! The app opens the window at the place of the display it was last on ([`WindowPlaces::last`]).
//! Once the window reports where it landed ([`WindowTracker::track`]), a window that landed on no
//! display is moved onto the main one, and a window that landed on another display than the one
//! it was placed for (that display is gone) takes that display's own place, when there is one.
//! From then on each frame records where the window stands, outside the full screen of a show;
//! the places are saved when the window moves to another display and when it closes, never per
//! frame.

use egui::{Pos2, Vec2, ViewportCommand, ViewportInfo, pos2, vec2};
use serde::{Deserialize, Serialize};

use typecore_apphost::app_data::{AppData, AppDataError, Document, Loaded};
use typecore_apphost::identity::AppIdentity;

/// The schema version of the window places document this build reads and writes.
pub const WINDOW_SCHEMA: u32 = 1;

/// How many displays keep a place: the most recently used.
pub const PLACES_MAX: usize = 8;

/// A display, as egui describes the one the window is on: its size in points and its scale in
/// percent, both rounded to whole numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Display {
    pub width: u32,
    pub height: u32,
    pub scale: u32,
}

impl Display {
    /// The display the viewport `info` reports the window on, if it reports one.
    #[must_use]
    pub fn of(info: &ViewportInfo) -> Option<Display> {
        let size = info.monitor_size?;
        let scale = info.native_pixels_per_point?;
        let whole = |v: f32| (v.is_finite() && v > 0.0).then(|| v.round() as u32);
        Some(Display {
            width: whole(size.x)?,
            height: whole(size.y)?,
            scale: whole(scale * 100.0)?,
        })
    }

    /// Its size in points.
    fn size(self) -> Vec2 {
        vec2(self.width as f32, self.height as f32)
    }
}

/// Where the window stood on a display: the outer top-left corner in desktop points, the inner
/// size in points, and whether it was zoomed to fill the display (its corner and size are then
/// the ones it returns to).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub display: Display,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub maximized: bool,
}

impl Place {
    /// The outer top-left corner.
    #[must_use]
    pub fn position(&self) -> Pos2 {
        pos2(self.x, self.y)
    }

    /// The inner size.
    #[must_use]
    pub fn size(&self) -> Vec2 {
        vec2(self.width, self.height)
    }

    /// Whether every value is a number and the size is not empty.
    fn sound(&self) -> bool {
        [self.x, self.y, self.width, self.height]
            .iter()
            .all(|v| v.is_finite())
            && self.width > 0.0
            && self.height > 0.0
    }

    /// The commands that put a window here.
    fn commands(&self) -> Vec<ViewportCommand> {
        vec![
            ViewportCommand::Maximized(false),
            ViewportCommand::OuterPosition(self.position()),
            ViewportCommand::InnerSize(self.size()),
            ViewportCommand::Maximized(self.maximized),
        ]
    }
}

/// The window places document: one place per display, the most recently used first.
///
/// Bound: [`PLACES_MAX`] places, one per display; a place that is not sound is dropped.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WindowPlaces {
    pub places: Vec<Place>,
}

impl WindowPlaces {
    /// The place on the display the window was last on.
    #[must_use]
    pub fn last(&self) -> Option<&Place> {
        self.places.first()
    }

    /// The place on `display`.
    #[must_use]
    pub fn on(&self, display: Display) -> Option<&Place> {
        self.places.iter().find(|p| p.display == display)
    }

    /// Records `place` as the place on its display, the most recent; whether anything changed.
    fn record(&mut self, place: Place) -> bool {
        if self.places.first() == Some(&place) {
            return false;
        }
        self.places.retain(|p| p.display != place.display);
        self.places.insert(0, place);
        self.bound();
        true
    }
}

impl Document for WindowPlaces {
    fn name(identity: &AppIdentity) -> &'static str {
        identity.window_document
    }
    const SCHEMA: u32 = WINDOW_SCHEMA;

    /// Keeps the first place of each display, sound ones only, then the newest [`PLACES_MAX`].
    fn bound(&mut self) {
        let mut seen = Vec::new();
        self.places.retain(|p| {
            let first = !seen.contains(&p.display);
            seen.push(p.display);
            first && p.sound()
        });
        self.places.truncate(PLACES_MAX);
    }
}

/// The window places `data` holds, or the defaults with why when the stored copy does not read.
/// No bar tells it (a place costs only where the window opens), but the reason, with its kind,
/// goes to the app's log.
#[must_use]
pub fn read_places(data: &AppData) -> Loaded<WindowPlaces> {
    let loaded = data.load::<WindowPlaces>();
    if let Some(why) = &loaded.fallback {
        log::warn!("the window places read as the defaults: {why}");
    }
    loaded
}

/// What the window does after a frame: the commands to send it, and whether to save the places
/// now.
#[derive(Debug, Default)]
pub struct Tracked {
    pub commands: Vec<ViewportCommand>,
    pub save: bool,
}

/// How far the window has come since it opened.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    /// Opened at the place of `placed_for` (or at the default place), not yet reported.
    Opening { placed_for: Option<Display> },
    /// Moved onto the main display after it landed on none; waiting for it to report again.
    Rescued,
    /// Recording where it stands.
    Tracking,
}

/// The window's places, and where the window stands among them.
///
/// Bound: the places document ([`PLACES_MAX`] places) and the display of the last frame.
#[derive(Debug)]
pub struct WindowTracker {
    places: WindowPlaces,
    stage: Stage,
    display: Option<Display>,
    unsaved: bool,
}

impl WindowTracker {
    /// The tracker of a window opened at `places`' last place.
    #[must_use]
    pub fn new(places: WindowPlaces) -> Self {
        let placed_for = places.last().map(|p| p.display);
        WindowTracker::placed_for(places, placed_for)
    }

    /// The tracker of a window opened at a place of its own on `display` (「새 창」 opens at the
    /// place of the window it copies), `places` being the places the app data holds.
    #[must_use]
    pub fn placed_for(places: WindowPlaces, display: Option<Display>) -> Self {
        WindowTracker {
            places,
            stage: Stage::Opening {
                placed_for: display,
            },
            display: None,
            unsaved: false,
        }
    }

    /// The places.
    #[must_use]
    pub fn places(&self) -> &WindowPlaces {
        &self.places
    }

    /// Whether a recorded place has not been saved yet.
    #[must_use]
    pub fn unsaved(&self) -> bool {
        self.unsaved
    }

    /// Saves the places in `data`: the places `data` holds now, which another window of the app
    /// may have saved since this one read them, with this window's place on its display put
    /// first, so the window that moved or closed last gives the place the next window opens at.
    /// No bar tells a failure (a place costs only where the next window opens), but it goes to
    /// the app's log with its kind, the places stay unsaved for the next try, and the error is
    /// the answer.
    ///
    /// # Errors
    ///
    /// What [`AppData::save`] refused with.
    pub fn save(&mut self, data: &AppData) -> Result<(), AppDataError> {
        let mut stored = read_places(data).value;
        if let Some(own) = self.places.last() {
            stored.record(*own);
        }
        self.places = stored;
        let saved = data.save(&self.places);
        match &saved {
            Ok(()) => self.unsaved = false,
            Err(e) => log::warn!("the window places were not saved: {e}"),
        }
        saved
    }

    /// Reads where the window stands from its viewport `info`: what to send it and whether to
    /// save the places. Nothing is recorded while the window fills the screen (a show) or is
    /// minimized, or while egui does not know where it is.
    pub fn track(&mut self, info: &ViewportInfo) -> Tracked {
        let mut tracked = Tracked::default();
        if info.fullscreen == Some(true) || info.minimized == Some(true) {
            return tracked;
        }
        let (Some(outer), Some(inner)) = (info.outer_rect, info.inner_rect) else {
            return tracked;
        };
        let Some(display) = Display::of(info) else {
            // The window stands on no display: the place it opened at lies where a display
            // was. The main display's top-left corner is the desktop's origin.
            if matches!(self.stage, Stage::Opening { .. }) {
                self.stage = Stage::Rescued;
                tracked
                    .commands
                    .push(ViewportCommand::OuterPosition(Pos2::ZERO));
            }
            return tracked;
        };
        match self.stage {
            Stage::Opening { placed_for } => {
                self.stage = Stage::Tracking;
                self.display = Some(display);
                if placed_for != Some(display)
                    && let Some(place) = self.places.on(display)
                {
                    tracked.commands = place.commands();
                    return tracked;
                }
                if inner.width() > display.size().x || inner.height() > display.size().y {
                    tracked
                        .commands
                        .push(ViewportCommand::InnerSize(inner.size().min(display.size())));
                    return tracked;
                }
            }
            Stage::Rescued => {
                self.stage = Stage::Tracking;
                self.display = Some(display);
                // Centred on the main display it was moved onto.
                let at = ((display.size() - outer.size()) / 2.0).max(Vec2::ZERO);
                tracked
                    .commands
                    .push(ViewportCommand::OuterPosition(at.to_pos2()));
                return tracked;
            }
            Stage::Tracking => {}
        }
        let maximized = info.maximized == Some(true);
        let place = match (maximized, self.places.on(display)) {
            // A zoomed window keeps the corner and size it returns to.
            (true, Some(before)) => Place {
                maximized: true,
                ..*before
            },
            _ => Place {
                display,
                x: outer.min.x,
                y: outer.min.y,
                width: inner.width(),
                height: inner.height(),
                maximized,
            },
        };
        if self.places.record(place) {
            self.unsaved = true;
        }
        if self.display != Some(display) {
            self.display = Some(display);
            tracked.save = self.unsaved;
        }
        tracked
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use typecore_apphost::app_data::Fallback;
    use typecore_apphost::identity::AppIdentity;

    /// The app the tests keep their windows for.
    const TEST_APP: AppIdentity = AppIdentity {
        name: "Test App",
        bundle_id: "dev.test.app",
        data_folder: "TestApp",
        document_dir: ".test-app",
        default_stem: "document",
        open_extensions: &[],
        recent_kinds: &[],
        earlier: &[],
        log_stem: "test-app",
        window_document: "test-app-window.json",
    };
    use egui::Rect;

    const LAPTOP: Display = Display {
        width: 1512,
        height: 982,
        scale: 200,
    };
    const MONITOR: Display = Display {
        width: 2560,
        height: 1440,
        scale: 100,
    };

    /// The viewport of a window whose outer corner is `at`, its inner size `size`, on `display`
    /// (none: on no display).
    fn info(display: Option<Display>, at: (f32, f32), size: (f32, f32)) -> ViewportInfo {
        let outer = Rect::from_min_size(pos2(at.0, at.1), vec2(size.0, size.1 + 28.0));
        ViewportInfo {
            monitor_size: display.map(Display::size),
            native_pixels_per_point: display.map(|d| d.scale as f32 / 100.0),
            outer_rect: Some(outer),
            inner_rect: Some(Rect::from_min_size(
                pos2(at.0, at.1 + 28.0),
                vec2(size.0, size.1),
            )),
            maximized: Some(false),
            fullscreen: Some(false),
            minimized: Some(false),
            ..ViewportInfo::default()
        }
    }

    fn place(display: Display, at: (f32, f32), size: (f32, f32)) -> Place {
        Place {
            display,
            x: at.0,
            y: at.1,
            width: size.0,
            height: size.1,
            maximized: false,
        }
    }

    #[test]
    fn a_display_is_its_size_in_points_and_its_scale() {
        let mut viewport = info(Some(LAPTOP), (0.0, 0.0), (800.0, 600.0));
        assert_eq!(Display::of(&viewport), Some(LAPTOP));
        viewport.monitor_size = Some(vec2(1511.6, 982.4));
        assert_eq!(Display::of(&viewport), Some(LAPTOP));
        viewport.native_pixels_per_point = None;
        assert_eq!(Display::of(&viewport), None);
    }

    #[test]
    fn the_window_records_where_it_stands_on_each_display_and_saves_when_it_changes_display() {
        let mut tracker = WindowTracker::new(WindowPlaces::default());
        // The first report only settles where it landed.
        let t = tracker.track(&info(Some(LAPTOP), (40.0, 40.0), (1280.0, 800.0)));
        assert!(t.commands.is_empty() && !t.save);
        let t = tracker.track(&info(Some(LAPTOP), (100.0, 60.0), (1200.0, 760.0)));
        assert!(t.commands.is_empty() && !t.save);
        assert_eq!(
            tracker.places().last(),
            Some(&place(LAPTOP, (100.0, 60.0), (1200.0, 760.0)))
        );
        assert!(tracker.unsaved());
        // Dragged onto the monitor: the laptop's place is final, the places are saved.
        let t = tracker.track(&info(Some(MONITOR), (1700.0, 200.0), (1200.0, 760.0)));
        assert!(t.save);
        tracker.unsaved = false;
        assert_eq!(tracker.places().places.len(), 2);
        assert_eq!(tracker.places().last().map(|p| p.display), Some(MONITOR));
        assert_eq!(
            tracker.places().on(LAPTOP),
            Some(&place(LAPTOP, (100.0, 60.0), (1200.0, 760.0)))
        );
        // Standing still records nothing more.
        let t = tracker.track(&info(Some(MONITOR), (1700.0, 200.0), (1200.0, 760.0)));
        assert!(!t.save && !tracker.unsaved());
    }

    #[test]
    fn a_window_that_lands_on_another_display_takes_that_displays_place() {
        let places = WindowPlaces {
            places: vec![
                place(MONITOR, (1700.0, 200.0), (1400.0, 900.0)),
                place(LAPTOP, (100.0, 60.0), (1200.0, 760.0)),
            ],
        };
        let mut tracker = WindowTracker::new(places);
        // Placed for the monitor, which is gone: the system put it on the laptop.
        let t = tracker.track(&info(Some(LAPTOP), (0.0, 25.0), (1400.0, 900.0)));
        assert_eq!(
            t.commands,
            place(LAPTOP, (100.0, 60.0), (1200.0, 760.0)).commands()
        );
        // Placed for the display it landed on: it stays as it is.
        let places = WindowPlaces {
            places: vec![place(LAPTOP, (100.0, 60.0), (1200.0, 760.0))],
        };
        let mut tracker = WindowTracker::new(places);
        let t = tracker.track(&info(Some(LAPTOP), (100.0, 60.0), (1200.0, 760.0)));
        assert!(t.commands.is_empty());
    }

    #[test]
    fn a_window_on_no_display_is_moved_onto_the_main_one_and_centred() {
        let places = WindowPlaces {
            places: vec![place(MONITOR, (3000.0, 200.0), (1000.0, 700.0))],
        };
        let mut tracker = WindowTracker::new(places);
        let t = tracker.track(&info(None, (3000.0, 200.0), (1000.0, 700.0)));
        assert_eq!(t.commands, [ViewportCommand::OuterPosition(Pos2::ZERO)]);
        let t = tracker.track(&info(Some(LAPTOP), (0.0, 0.0), (1000.0, 700.0)));
        assert_eq!(
            t.commands,
            [ViewportCommand::OuterPosition(pos2(256.0, 127.0))]
        );
    }

    #[test]
    fn a_window_larger_than_its_display_is_made_to_fit() {
        let mut tracker = WindowTracker::new(WindowPlaces::default());
        let t = tracker.track(&info(Some(LAPTOP), (0.0, 0.0), (1600.0, 1000.0)));
        assert_eq!(
            t.commands,
            [ViewportCommand::InnerSize(vec2(1512.0, 982.0))]
        );
    }

    #[test]
    fn a_show_and_a_zoomed_window_keep_the_place_it_returns_to() {
        let mut tracker = WindowTracker::new(WindowPlaces::default());
        tracker.track(&info(Some(LAPTOP), (100.0, 60.0), (1200.0, 760.0)));
        tracker.track(&info(Some(LAPTOP), (100.0, 60.0), (1200.0, 760.0)));
        let mut full = info(Some(LAPTOP), (0.0, 0.0), (1512.0, 982.0));
        full.fullscreen = Some(true);
        tracker.track(&full);
        let mut zoomed = info(Some(LAPTOP), (0.0, 25.0), (1512.0, 930.0));
        zoomed.maximized = Some(true);
        tracker.track(&zoomed);
        let kept = Place {
            maximized: true,
            ..place(LAPTOP, (100.0, 60.0), (1200.0, 760.0))
        };
        assert_eq!(tracker.places().last(), Some(&kept));
    }

    /// Bound: however many displays the window visits, the places stay within [`PLACES_MAX`],
    /// one per display.
    #[test]
    fn the_places_stay_within_their_bound_however_many_displays_the_window_visits() {
        let mut tracker = WindowTracker::new(WindowPlaces::default());
        tracker.track(&info(Some(LAPTOP), (0.0, 0.0), (800.0, 600.0)));
        for k in 0..200_u32 {
            let display = Display {
                width: 1000 + k % 40,
                height: 800,
                scale: 100,
            };
            tracker.track(&info(Some(display), (10.0, 10.0), (800.0, 600.0)));
            assert!(tracker.places().places.len() <= PLACES_MAX);
        }
        let mut displays: Vec<_> = tracker.places().places.iter().map(|p| p.display).collect();
        displays.dedup();
        assert_eq!(displays.len(), PLACES_MAX);
    }

    #[test]
    fn the_bound_drops_a_second_place_of_a_display_and_an_unsound_place() {
        let mut places = WindowPlaces {
            places: vec![
                place(LAPTOP, (1.0, 1.0), (800.0, 600.0)),
                place(LAPTOP, (2.0, 2.0), (800.0, 600.0)),
                place(MONITOR, (f32::NAN, 0.0), (800.0, 600.0)),
                place(MONITOR, (0.0, 0.0), (0.0, 600.0)),
            ],
        };
        places.bound();
        assert_eq!(places.places, [place(LAPTOP, (1.0, 1.0), (800.0, 600.0))]);
    }

    /// A copy that does not read gives the default places with why, and a save the file system
    /// refuses is answered with its error and leaves the places unsaved for the next try.
    #[test]
    fn a_fallback_and_a_failed_save_come_back_with_their_error() {
        let dir =
            std::env::temp_dir().join(format!("slideglance-window-places-{}", std::process::id()));
        if dir.exists() {
            std::fs::remove_dir_all(&dir).unwrap();
        }
        std::fs::create_dir_all(&dir).unwrap();
        let data = AppData::new(TEST_APP, dir.clone());
        std::fs::write(dir.join(TEST_APP.window_document), "{ broken").unwrap();
        let loaded = read_places(&data);
        assert_eq!(loaded.value, WindowPlaces::default());
        assert!(matches!(loaded.fallback, Some(Fallback::Damaged(_))));

        let mut tracker = WindowTracker::new(loaded.value);
        tracker.track(&info(Some(LAPTOP), (10.0, 10.0), (800.0, 600.0)));
        tracker.track(&info(Some(LAPTOP), (20.0, 10.0), (800.0, 600.0)));
        assert!(tracker.unsaved());
        std::fs::remove_file(dir.join(TEST_APP.window_document)).unwrap();
        std::fs::create_dir_all(dir.join(TEST_APP.window_document).join("in-the-way")).unwrap();
        assert!(matches!(tracker.save(&data), Err(AppDataError::Io(_))));
        assert!(tracker.unsaved(), "a failed save is tried again");
        std::fs::remove_dir_all(dir.join(TEST_APP.window_document)).unwrap();
        tracker.save(&data).unwrap();
        assert!(!tracker.unsaved());
        assert_eq!(read_places(&data).value, *tracker.places());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Two windows save one places document: each save keeps what the other saved and puts the
    /// saving window's place first, so the window that moved or closed last gives the place the
    /// next window opens at, and a place another window kept on another display stays.
    #[test]
    fn the_window_that_saved_last_gives_the_next_windows_place() {
        let dir =
            std::env::temp_dir().join(format!("slideglance-two-windows-{}", std::process::id()));
        if dir.exists() {
            std::fs::remove_dir_all(&dir).unwrap();
        }
        std::fs::create_dir_all(&dir).unwrap();
        let data = AppData::new(TEST_APP, dir.clone());
        let mut first = WindowTracker::new(WindowPlaces::default());
        let mut second = WindowTracker::new(WindowPlaces::default());
        first.track(&info(Some(MONITOR), (100.0, 80.0), (1200.0, 760.0)));
        second.track(&info(Some(LAPTOP), (40.0, 30.0), (900.0, 600.0)));
        second.track(&info(Some(LAPTOP), (60.0, 30.0), (900.0, 600.0)));
        first.track(&info(Some(MONITOR), (120.0, 90.0), (1200.0, 760.0)));
        first.save(&data).unwrap();
        second.save(&data).unwrap();
        let kept = read_places(&data).value;
        assert_eq!(
            kept.last(),
            Some(&place(LAPTOP, (60.0, 30.0), (900.0, 600.0)))
        );
        assert_eq!(
            kept.on(MONITOR),
            Some(&place(MONITOR, (120.0, 90.0), (1200.0, 760.0)))
        );
        first.save(&data).unwrap();
        assert_eq!(
            read_places(&data).value.last(),
            Some(&place(MONITOR, (120.0, 90.0), (1200.0, 760.0))),
            "the first window saved last"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A window opened at a place of its own (「새 창」 at the place of the window it copies) is
    /// not moved to the kept place of its display when it reports where it landed, and a
    /// window opened at the kept place of another display is.
    #[test]
    fn a_new_window_at_its_own_place_stays_there() {
        let mut places = WindowPlaces::default();
        places.record(place(MONITOR, (10.0, 10.0), (1000.0, 700.0)));
        places.record(place(LAPTOP, (30.0, 40.0), (900.0, 600.0)));
        let mut copy = WindowTracker::placed_for(places.clone(), Some(MONITOR));
        let tracked = copy.track(&info(Some(MONITOR), (300.0, 120.0), (1200.0, 800.0)));
        assert!(tracked.commands.is_empty(), "{:?}", tracked.commands);
        let mut kept = WindowTracker::new(places);
        let tracked = kept.track(&info(Some(MONITOR), (300.0, 120.0), (1200.0, 800.0)));
        assert!(
            !tracked.commands.is_empty(),
            "placed for the laptop, it lands on the monitor"
        );
    }
}
