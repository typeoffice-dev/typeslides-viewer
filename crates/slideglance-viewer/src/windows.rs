//! The desktop viewer's several windows (viewer.md 「여러 창」). Each window holds a viewer of its
//! own, and the app that opens the windows (its window host) answers what a viewer cannot do
//! alone: where a presentation chosen in a window opens, 「새 창」, 「새 창에서 열기」 and
//! 「다음 창」. A viewer whose app answers windows ([`Viewer::answer_windows`]) hands every
//! presentation its user chooses (a recent entry, a folder or a file dropped on the window) to
//! the host as a [`WindowRequest`] in place of opening it itself; the host opens it in that
//! window when the window shows the start page, in a new window when it shows a presentation,
//! and brings forward the window that shows it already. A viewer no app answers opens what is
//! chosen in place, as a single window does.
//!
//! Bound: the requests made since the app last took them, at most one per command given and one
//! per presentation chosen in a frame.

use std::path::{Path, PathBuf};

use crate::Viewer;
use crate::refusal::OpenRefusal;

/// What a window asks its app's window host to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WindowRequest {
    /// Open the presentation at the path: in this window when it shows no presentation, else
    /// in a new window; the window that shows it already is brought forward instead.
    Open(PathBuf),
    /// Open the presentation at the path in a new window even when this window shows none
    /// (「새 창에서 열기」); the window that shows it already is brought forward instead.
    OpenInNewWindow(PathBuf),
    /// Open this window's presentation once more in a second window at this window's place and
    /// size, on the slide this window shows (「새 창」).
    NewWindow { path: PathBuf, slide: usize },
    /// Bring the next window forward (「다음 창」).
    NextWindow,
}

/// Why a presentation opened in a new window was refused, handed from that window to the one
/// it was chosen in ([`Viewer::take_refusal`]).
#[derive(Clone, Debug, PartialEq)]
pub struct HandedRefusal(OpenRefusal);

/// What the viewer knows of its app's windows.
#[derive(Debug, Default)]
pub(crate) struct Windows {
    /// Whether the app opens windows and takes the requests.
    answered: bool,
    /// How many windows the app has open.
    count: usize,
    requests: Vec<WindowRequest>,
    /// The slide the next presentation opened shows first, in place of the first.
    start_slide: Option<usize>,
}

impl Windows {
    /// The slide the presentation being opened shows first, taken once.
    pub(crate) fn take_start_slide(&mut self) -> Option<usize> {
        self.start_slide.take()
    }
}

impl Viewer {
    /// Hands the presentations this window's user chooses, 「새 창」, 「새 창에서 열기」 and 「다음
    /// 창」 to the app's window host ([`Viewer::take_window_requests`]): what the desktop app
    /// calls once for each window it opens.
    pub fn answer_windows(&mut self) {
        self.windows.answered = true;
    }

    /// Whether the app opens windows ([`Viewer::answer_windows`]).
    #[must_use]
    pub fn answers_windows(&self) -> bool {
        self.windows.answered
    }

    /// Tells the viewer how many windows its app has open, which 「다음 창」 needs two of.
    pub fn set_window_count(&mut self, count: usize) {
        self.windows.count = count;
    }

    /// How many windows the app has open, as it last said.
    #[must_use]
    pub fn window_count(&self) -> usize {
        self.windows.count
    }

    /// What the window asked its app's window host for since the last call, in the order it
    /// asked.
    pub fn take_window_requests(&mut self) -> Vec<WindowRequest> {
        std::mem::take(&mut self.windows.requests)
    }

    /// Shows the slide `slide` (from 0) first when the presentation being opened arrives, in
    /// place of the first: what a window opened by 「새 창」 shows. A slide past the last shows
    /// the last.
    pub fn start_at_slide(&mut self, slide: usize) {
        self.windows.start_slide = Some(slide);
    }

    /// Opens the presentation its user chose at `path`: through the window host when the app
    /// answers windows, else in place ([`Viewer::open_path`]).
    pub(crate) fn open_chosen(&mut self, path: &Path) {
        if self.windows.answered {
            self.windows
                .requests
                .push(WindowRequest::Open(path.to_path_buf()));
        } else {
            self.open_path(path);
        }
    }

    /// 「새 창에서 열기」 on the recent entry `index` of the start page's rows: asks the window
    /// host to open it in a new window, the start page staying in this one; an entry no longer
    /// where it was is dropped from the list and answered here as 「열기」 answers it.
    pub fn open_recent_in_new_window(&mut self, index: usize) {
        if !self.windows.answered {
            return;
        }
        if let Some(path) = self.recent_path(index) {
            self.windows
                .requests
                .push(WindowRequest::OpenInNewWindow(path));
        }
    }

    /// 「새 창」: asks the window host for a second window on the presentation shown, on the
    /// slide shown. Nothing when no presentation opened from a path is shown.
    pub(crate) fn request_new_window(&mut self) {
        let Some((path, _)) = self.opened() else {
            return;
        };
        let request = WindowRequest::NewWindow {
            path: path.to_path_buf(),
            slide: self.deck_view.slide,
        };
        self.windows.requests.push(request);
    }

    /// 「다음 창」: asks the window host to bring the next window forward.
    pub(crate) fn request_next_window(&mut self) {
        self.windows.requests.push(WindowRequest::NextWindow);
    }

    /// The canonical path of the presentation the window shows or is opening, if it came from
    /// a path: what the window host matches a chosen presentation against.
    #[must_use]
    pub fn presentation_path(&self) -> Option<PathBuf> {
        if let Some(pending) = &self.pending {
            return Some(
                std::fs::canonicalize(&pending.path).unwrap_or_else(|_| pending.path.clone()),
            );
        }
        self.opened().map(|(path, _)| path.to_path_buf())
    }

    /// The refusal of the presentation this window was opened for, taken from it while it shows
    /// nothing else: the window host closes such a window and shows the refusal in the window
    /// the presentation was chosen in, which keeps what it shows (viewer.md 「열기」 여는 방법).
    pub fn take_refusal(&mut self) -> Option<HandedRefusal> {
        if self.shows_presentation() {
            return None;
        }
        self.refusal.take().map(HandedRefusal)
    }

    /// Shows a refusal handed over from the window it happened in ([`Viewer::take_refusal`]).
    pub fn show_refusal(&mut self, refusal: HandedRefusal) {
        self.refuse(refusal.0);
    }

    /// Whether 「새 창」 runs: the app opens windows and a presentation opened from a path is
    /// shown.
    pub(crate) fn can_open_new_window(&self) -> bool {
        self.windows.answered && self.opened().is_some()
    }

    /// Whether 「다음 창」 runs: the app has another window.
    pub(crate) fn has_other_window(&self) -> bool {
        self.windows.answered && self.windows.count > 1
    }

    /// Whether 「새 창에서 열기」 runs: the app opens windows and the recent list has an entry.
    pub(crate) fn can_open_recent_in_new_window(&self) -> bool {
        self.windows.answered && !self.recent().entries().is_empty()
    }

    /// The path of the recent entry `index`, if it is still there; one no longer there is
    /// dropped from the list and answered with [`OpenRefusal::NotFound`].
    pub(crate) fn recent_path(&mut self, index: usize) -> Option<PathBuf> {
        let entry = self.recent().entries().get(index).cloned()?;
        if std::fs::exists(&entry.path).is_ok_and(|e| !e) {
            self.forget_recent(&entry.path);
            self.refuse(OpenRefusal::NotFound {
                name: entry.name(),
                kind: entry.kind,
                listed: true,
            });
            return None;
        }
        Some(entry.path)
    }
}

/// One open window as the window host sees it when it decides where a presentation opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenWindow<W> {
    /// The host's name for the window.
    pub id: W,
    /// The presentation it shows or is opening, by its canonical path.
    pub shows: Option<PathBuf>,
    /// Whether it shows the start page: no presentation, none being opened.
    pub empty: bool,
}

/// Where a presentation chosen in a window opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenIn<W> {
    /// The window that shows it already: bring it forward.
    Front(W),
    /// The window it was chosen in, which shows the start page.
    Here(W),
    /// A new window.
    NewWindow,
}

/// Where the presentation at `path` (canonical) chosen in the window `from` opens among the
/// open `windows` (viewer.md 「여러 창」): the window that shows it already, else `from` when it
/// shows the start page and the user did not ask for a new window (`new_window`), else a new
/// window. A `from` no longer open asks for a new window.
#[must_use]
pub fn open_in<W: Copy + PartialEq>(
    windows: &[OpenWindow<W>],
    from: W,
    path: &Path,
    new_window: bool,
) -> OpenIn<W> {
    if let Some(open) = windows.iter().find(|w| w.shows.as_deref() == Some(path)) {
        return OpenIn::Front(open.id);
    }
    match windows.iter().find(|w| w.id == from) {
        Some(window) if window.empty && !new_window => OpenIn::Here(from),
        _ => OpenIn::NewWindow,
    }
}

/// The window 「다음 창」 brings forward from `front` among the open windows in the order they
/// opened (`order`): the one after it, the first after the last; `None` with fewer than two.
#[must_use]
pub fn next_window<W: Copy + PartialEq>(order: &[W], front: W) -> Option<W> {
    if order.len() < 2 {
        return None;
    }
    let at = order
        .iter()
        .position(|w| *w == front)
        .unwrap_or(order.len() - 1);
    Some(order[(at + 1) % order.len()])
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{OpenIn, OpenWindow, next_window, open_in};

    fn window(id: u8, shows: Option<&str>) -> OpenWindow<u8> {
        OpenWindow {
            id,
            shows: shows.map(PathBuf::from),
            empty: shows.is_none(),
        }
    }

    /// A presentation opens in the start page it was chosen in, in a new window from a window
    /// that shows one, and brings forward the window that shows it already, from anywhere.
    #[test]
    fn a_presentation_opens_where_powerpoint_opens_it() {
        let windows = [window(1, Some("/d/a.pptx")), window(2, None)];
        let b = Path::new("/d/b.pptx");
        assert_eq!(open_in(&windows, 2, b, false), OpenIn::Here(2));
        assert_eq!(open_in(&windows, 1, b, false), OpenIn::NewWindow);
        let a = Path::new("/d/a.pptx");
        assert_eq!(open_in(&windows, 2, a, false), OpenIn::Front(1));
        assert_eq!(open_in(&windows, 1, a, false), OpenIn::Front(1));
        assert_eq!(open_in(&windows, 2, a, true), OpenIn::Front(1));
    }

    /// 「새 창에서 열기」 leaves the start page where it is; a window gone asks for a new one.
    #[test]
    fn open_in_new_window_keeps_the_start_page() {
        let windows = [window(2, None)];
        let b = Path::new("/d/b.pptx");
        assert_eq!(open_in(&windows, 2, b, true), OpenIn::NewWindow);
        assert_eq!(open_in(&windows, 9, b, false), OpenIn::NewWindow);
        assert_eq!(open_in::<u8>(&[], 1, b, false), OpenIn::NewWindow);
    }

    /// 「다음 창」 steps through the windows in the order they opened and wraps; with one
    /// window it does nothing.
    #[test]
    fn the_next_window_follows_the_opening_order() {
        assert_eq!(next_window(&[1, 2, 3], 1), Some(2));
        assert_eq!(next_window(&[1, 2, 3], 3), Some(1));
        assert_eq!(next_window(&[1, 2, 3], 7), Some(1));
        assert_eq!(next_window(&[1], 1), None);
        assert_eq!(next_window::<u8>(&[], 1), None);
    }
}
