//! Opening a presentation on the desktop: a presentation folder or a PPTX file chosen in the
//! open dialog, dropped on the window, picked from the recent list or named on the command
//! line ([`App::open_path`]).
//!
//! A folder is a presentation when it holds the deck module ([`ENTRY`]); it is opened as a
//! view session ([`Session::view`]), which takes no write lock. A PPTX file is imported in
//! memory into a view session over the imported files ([`Session::view_pptx`]), read-only:
//! nothing is written, its binary parts stay in the file until they are loaded. Either session
//! lives on a thread of its own ([`crate::following`]), so the window draws while it opens. What
//! cannot be opened leaves the presentation shown as it was and is answered with an
//! [`OpenRefusal`], which the window shows as an error bar with the button that opens another
//! one.
//!
//! Opening is not an edit: it builds the presentation once, in full, before it is shown, and
//! resets the canvas. An edit made afterwards by the presentation's writer goes through the
//! session's incremental path as before.
//!
//! Bound: the recent list ([`RECENT_MAX`] entries)
//! and the rows the start page shows of it (at most the shown count), read again when the
//! list changes.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use icu_calendar::{Date, Iso};
use slideglance_font::AppFonts;
use typecore_l10n::{Args, DateTime, ScreenText};
use typecore_look::widgets::{RecentEntry as StartEntry, RecentKind as StartKind};
// The session crate names what a thread opens `Opening`, as this module names its own state.
use typecore_package::Unlocking;

use crate::App;
use crate::hooks::AppHooks;
use crate::keys;
use crate::recent;
use crate::refusal::OpenRefusal;
use crate::settings::Startup;
use crate::shell::TitleView;
use crate::windows::WindowsCore;
use typecore_apphost::recent::RECENT_MAX;
use typecore_apphost::recent::RECENT_SHOWN;
use typecore_apphost::recent::RecentChange;
use typecore_apphost::recent::RecentEntry;
use typecore_apphost::recent::RecentKind;
use typecore_apphost::recent::RecentList;
use typecore_apphost::recent::RecentRow;
use typecore_apphost::recent::presentation_name;
use typecore_apphost::recent::rows;

/// The start page's rows written in one language on one day.
struct Written {
    /// The localizer revision they were written in.
    revision: u64,
    /// The local day they were written on, which a date relative to today depends on.
    today: Option<Date<Iso>>,
    pub(crate) entries: Vec<StartEntry>,
}

/// The desktop viewer's opening state: the app font set every presentation is opened with,
/// what is open and the recent list.
#[derive(Default)]
pub struct Opening {
    pub fonts: Option<Arc<AppFonts>>,
    opened: Option<(PathBuf, RecentKind)>,
    list: RecentList,
    shown: usize,
    /// The start page's rows, until the list changes.
    rows: Option<Vec<RecentRow>>,
    /// The rows as the start page draws them, until the rows, the UI language or the day
    /// change.
    written: Option<Written>,
}

impl Opening {
    pub(crate) fn new() -> Self {
        Opening {
            shown: RECENT_SHOWN,
            ..Opening::default()
        }
    }

    /// Lets the rows and their drawing go when the list or the shown count changed. Both go
    /// together: another reader of the rows (the macOS menu bar's 「최근 사용한 파일 열기」) reads
    /// them again before the start page does, which must not leave the old drawing current.
    fn forget_rows(&mut self) {
        self.rows = None;
        self.written = None;
    }
}

/// The app's code of this module, written over what the product hands it ([`AppHooks`]).
pub trait OpeningCore: AppHooks {
    /// Whether `path` is not a document the product opens: then the window answers with the
    /// refusal 「열기」 gives and keeps what it shows. The window host asks it of the window a
    /// document was chosen in before it opens a new window for it.
    fn refuse_unopenable(&mut self, path: &Path) -> bool {
        match self.path_target(path) {
            Ok(_) => false,
            Err(refusal) => {
                self.app_mut().refuse(refusal);
                true
            }
        }
    }

    /// Opens the presentation the settings ask for at start-up: the one opened last when
    /// 「시작할 때」 says so and the recent list has one. The apps call it when they were given
    /// no presentation to open.
    fn open_startup(&mut self) {
        if self.app_settings().startup() == Startup::LastPresentation {
            self.open_recent(0);
        }
    }

    /// The window's title: the app's name with nothing open, the reading view's title in the
    /// reading view, the presenter view's in the presenter view, else the presentation's name
    /// and that it is read-only (viewer.md 「열기」, 「PPTX」, 「보기」 읽기용 보기 and 발표자 보기).
    #[must_use]
    fn window_title(&self) -> ScreenText {
        let texts = self.app().texts;
        if let TitleView::Slim {
            title: Some(title), ..
        } = self.title_view()
        {
            return title;
        }
        // The presentation being opened names the window from the moment it was chosen.
        let opening = || self.app().being_read().map(|reading| reading.name.clone());
        match self.app().presentation_name().or_else(opening) {
            Some(name) => self.app().l10n.text_with(
                keys::VIEWER_WINDOW_TITLE_OPEN,
                &Args::new().text("name", name),
            ),
            None => self.app().l10n.text(texts.window_title),
        }
    }

    /// Opens the presentation folder or PPTX file at `path` in place of the one shown and
    /// lists it first among the recent presentations; or, when it is neither or cannot be
    /// read, keeps the one shown and answers with an [`OpenRefusal`].
    fn open_path(&mut self, path: &Path) {
        self.app_mut().forget_locked();
        let (path, kind) = match self.path_target(path) {
            Ok(target) => target,
            Err(refusal) => {
                self.app_mut().refuse(refusal);
                return;
            }
        };
        let fonts = self.app_mut().opening.fonts.clone();
        let opener = self.path_opener(path.clone(), kind, None, fonts);
        if !self
            .app_mut()
            .start_open(opener, path.clone(), kind, Unlocking::default())
        {
            self.app_mut().refuse(OpenRefusal::UnreadableFolder {
                name: presentation_name(&path, kind),
            });
        }
    }

    /// Opens the presentation shown again from where it was opened, measured in the app font
    /// set given since ([`App::set_app_fonts`]): the app does so when 「컴퓨터에 설치된 글꼴
    /// 사용」 changes, which changes the fonts every slide may be measured in.
    fn reopen(&mut self) {
        if let Some((path, _)) = self.app_mut().opened().map(|(p, k)| (p.to_path_buf(), k)) {
            self.open_path(&path);
        }
    }

    /// Opens the recent entry `index` of the start page's rows; an entry no longer where it
    /// was is dropped from the list and answered with [`OpenRefusal::NotFound`].
    /// The entry is handed to the app's window host when the app answers windows
    /// ([`crate::windows`]).
    fn open_recent(&mut self, index: usize) {
        if let Some(path) = self.app_mut().recent_path(index) {
            self.open_chosen(&path);
        }
    }

    /// Opens the first folder or file dropped on the window this frame.
    fn take_dropped(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));
        if let Some(path) = dropped {
            self.open_chosen(&path);
        }
    }
}

impl<H: AppHooks + ?Sized> OpeningCore for H {}

impl App {
    /// The start page's rows, written for today in the language shown; empty before the first
    /// write.
    pub fn start_entries(&self) -> &[StartEntry] {
        self.opening
            .written
            .as_ref()
            .map_or(&[][..], |written| written.entries.as_slice())
    }
}

impl App {
    /// Opens every presentation from now on with the app font set `fonts`.
    pub fn set_app_fonts(&mut self, fonts: Option<Arc<AppFonts>>) {
        self.installed_seen = fonts
            .as_ref()
            .map(|f| f.installed_seen())
            .unwrap_or_default();
        self.opening.fonts = fonts;
    }

    /// Reads the recent list from the app data.
    pub fn recent_loaded(&mut self) {
        self.opening.list = self.data_loaded::<RecentList>();
        self.opening.forget_rows();
    }

    /// The recent list, most recent first.
    #[must_use]
    pub fn recent(&self) -> &RecentList {
        &self.opening.list
    }

    /// Empties the recent list and keeps the empty list in the app data.
    pub fn clear_recent(&mut self) {
        self.change_recent(|list| *list = RecentList::default());
    }

    /// Shows `count` recent entries on the start page, at most [`RECENT_MAX`].
    pub fn set_recent_shown(&mut self, count: usize) {
        self.opening.shown = count.min(RECENT_MAX);
        self.opening.forget_rows();
    }

    /// The rows the start page lists: the recent entries it shows, each with its name, the
    /// folder it is in and the time it last changed. Read again from the file system only
    /// when the list changed.
    pub fn recent_rows(&mut self) -> &[RecentRow] {
        let shown = self.opening.shown;
        let list = &self.opening.list;
        self.opening
            .rows
            .get_or_insert_with(|| rows(list, shown, self.document_entry))
    }

    /// Writes the start page's rows in the UI language as of `now`, the local time, unless
    /// they were written for the same rows, language and day.
    pub fn write_rows(&mut self, now: Option<DateTime>) {
        let revision = self.l10n.revision();
        let today = now.map(|at| at.date);
        let current = self.opening.rows.is_some()
            && self
                .opening
                .written
                .as_ref()
                .is_some_and(|w| w.revision == revision && w.today == today);
        if current {
            return;
        }
        let rows = self.recent_rows().to_vec();
        let entries = rows
            .into_iter()
            .map(|row| StartEntry {
                kind: match row.kind.folder {
                    true => StartKind::Folder,
                    false => StartKind::Pptx,
                },
                name: row.name,
                location: row.location,
                modified: row.modified.map(|at| match &now {
                    Some(now) => self.l10n.relative_date(&at, now),
                    None => self.l10n.date_time(&at),
                }),
            })
            .collect();
        self.opening.written = Some(Written {
            revision,
            today,
            entries,
        });
    }

    /// The folder or file shown, and which it is.
    #[must_use]
    pub fn opened(&self) -> Option<(&Path, RecentKind)> {
        self.opening
            .opened
            .as_ref()
            .map(|(path, kind)| (path.as_path(), *kind))
    }

    /// Forgets the path of the presentation shown, for one handed over from no path.
    pub fn forget_opened(&mut self) {
        self.opening.opened = None;
    }

    /// The name of the presentation shown: its folder's name, or its file's name without the
    /// extension.
    #[must_use]
    pub fn presentation_name(&self) -> Option<String> {
        self.opened()
            .map(|(path, kind)| presentation_name(path, kind))
    }

    /// Lists the presentation just opened from `opened` (`kind`) first among the recent
    /// presentations and names it as the one shown.
    pub(crate) fn opened_from(&mut self, opened: PathBuf, kind: RecentKind) {
        let opened = std::fs::canonicalize(&opened).unwrap_or(opened);
        self.remember(RecentEntry {
            path: opened.clone(),
            kind,
            opened: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
        });
        self.opening.opened = Some((opened, kind));
    }

    pub fn remember(&mut self, entry: RecentEntry) {
        self.change_recent(|list| list.record(entry));
    }

    pub fn forget_recent(&mut self, path: &Path) {
        self.change_recent(|list| {
            list.remove(path);
        });
    }

    /// Applies `change` to the list the app data holds now (the editor may have written it
    /// since) and keeps the result ([`recent::change`]). A list a newer app wrote is left as it is and
    /// nothing is applied. A list that cannot be stored is kept for this window, and the window
    /// tells it.
    fn change_recent(&mut self, change: impl FnOnce(&mut RecentList)) {
        self.opening.forget_rows();
        match recent::change(self.app_data(), &self.opening.list, change) {
            RecentChange::Newer(fallback) => {
                self.data_fell_back::<RecentList>(&fallback);
                self.opening.list = RecentList::default();
            }
            RecentChange::Applied { list, saved } => {
                if let Some(result) = saved {
                    self.data_saved_as::<RecentList>(&result);
                }
                self.opening.list = list;
            }
        }
    }
}
