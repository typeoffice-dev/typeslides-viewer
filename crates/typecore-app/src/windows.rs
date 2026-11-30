//! Where a document chosen in a window opens among an app's open windows, and which window
//! 「다음 창」 brings forward (viewer.md 「여러 창」). The app's window host asks these as it
//! answers its windows' requests.

use std::path::{Path, PathBuf};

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
