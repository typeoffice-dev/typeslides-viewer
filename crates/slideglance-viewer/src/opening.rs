//! Opening a presentation on the desktop: a presentation folder or a PPTX file chosen in the
//! open dialog, dropped on the window, picked from the recent list or named on the command
//! line ([`Viewer::open_path`]).
//!
//! A folder is a presentation when it holds the deck module ([`ENTRY`]); it is opened as a
//! view session ([`Session::view`]), which takes no write lock. A PPTX file is imported in
//! memory into a view session over the imported files ([`Session::view_pptx`]), read-only:
//! nothing is written, its binary parts stay in the file until they are loaded. What cannot be
//! opened leaves the presentation shown as it was and is answered with an [`OpenRefusal`],
//! which the window shows as an error bar with the button that opens another one.
//!
//! Opening is not an edit: it builds the presentation once, in full, before the first frame
//! that shows it, and resets the canvas. An edit made afterwards by the presentation's writer
//! goes through the session's incremental path as before.
//!
//! Bound: one refusal (the last), one open request, the recent list ([`RECENT_MAX`] entries)
//! and the rows the start page shows of it (at most the shown count), read again when the
//! list changes.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use egui::Ui;
use icu_calendar::{Date, Iso};
use icu_datetime::input::Time;
use slideglance_doc::ENTRY;
use slideglance_font::AppFonts;
use slideglance_l10n::{Args, DateTime, Message, ScreenText};
use slideglance_look::widgets::{
    RecentEntry as StartEntry, RecentKind as StartKind, StartAction, StartPage,
};
use slideglance_pptx::{PackageOrigin, PptxError};
use slideglance_session::Session;

use crate::app_data::Fallback;
use crate::commands::Command;
use crate::keys;
use crate::recent::{
    RECENT_MAX, RECENT_SHOWN, RecentEntry, RecentKind, RecentList, presentation_name,
};
use crate::settings::Startup;
use crate::{READ_LIMITS, Viewer, reason};

/// The button of an error bar that answers a refusal: the open dialog again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenAgain {
    /// 「다른 폴더 열기…」
    Folder,
    /// 「다른 파일 열기…」
    File,
}

/// Why a chosen path was not opened. The presentation shown stays shown.
#[derive(Clone, Debug, PartialEq)]
pub enum OpenRefusal {
    /// A folder without the deck module: 「프레젠테이션이 아닌 폴더」.
    NotAPresentationFolder { name: String },
    /// A PPTX file the import refused: 「열 수 없는 PPTX」, with the sentence of its kind of
    /// failure ([`reason::doc_error`]).
    UnreadablePptx { reason: Message },
    /// A file that is neither a presentation folder nor a PPTX file.
    NotAPresentation { name: String },
    /// A folder or file that is no longer where it was, as a recent entry or the command line
    /// named it; `listed` when it was a recent entry, which is dropped from the list.
    NotFound {
        name: String,
        kind: RecentKind,
        listed: bool,
    },
    /// A presentation folder that could not be read or watched.
    UnreadableFolder { name: String },
}

impl OpenRefusal {
    /// The sentence of the error bar.
    #[must_use]
    pub fn message(&self) -> Message {
        match self {
            OpenRefusal::NotAPresentationFolder { name } => Message::new(
                keys::VIEWER_OPEN_NOT_A_PRESENTATION_FOLDER,
                Args::new().text("name", name),
            ),
            OpenRefusal::UnreadablePptx { reason } => Message::new(
                keys::VIEWER_OPEN_PPTX,
                Args::new().message("reason", reason.clone()),
            ),
            OpenRefusal::NotAPresentation { name } => Message::new(
                keys::VIEWER_OPEN_NOT_A_PRESENTATION,
                Args::new().text("name", name),
            ),
            OpenRefusal::NotFound { name, listed, .. } => Message::new(
                match listed {
                    true => keys::VIEWER_OPEN_NOT_FOUND_LISTED,
                    false => keys::VIEWER_OPEN_NOT_FOUND,
                },
                Args::new().text("name", name),
            ),
            OpenRefusal::UnreadableFolder { name } => Message::new(
                keys::VIEWER_OPEN_FOLDER_UNREADABLE,
                Args::new().text("name", name),
            ),
        }
    }

    /// The button the error bar offers.
    #[must_use]
    pub fn again(&self) -> OpenAgain {
        match self {
            OpenRefusal::NotAPresentationFolder { .. } | OpenRefusal::UnreadableFolder { .. } => {
                OpenAgain::Folder
            }
            OpenRefusal::NotFound {
                kind: RecentKind::Folder,
                ..
            } => OpenAgain::Folder,
            OpenRefusal::UnreadablePptx { .. }
            | OpenRefusal::NotAPresentation { .. }
            | OpenRefusal::NotFound {
                kind: RecentKind::Pptx,
                ..
            } => OpenAgain::File,
        }
    }
}

impl OpenAgain {
    /// The button's text.
    #[must_use]
    pub fn label(self) -> slideglance_l10n::Key {
        match self {
            OpenAgain::Folder => keys::VIEWER_OPEN_OTHER_FOLDER,
            OpenAgain::File => keys::VIEWER_OPEN_OTHER_FILE,
        }
    }
}

/// One row of the start page's recent list.
#[derive(Clone, Debug, PartialEq)]
pub struct RecentRow {
    /// The folder's name or the file's name without its extension, as written.
    pub name: String,
    /// The folder it is in, the home folder written `~`.
    pub location: String,
    /// When it was last changed, on the system's clock in its time zone; `None` when the
    /// system does not say.
    pub modified: Option<DateTime>,
    pub kind: RecentKind,
}

/// The start page's rows written in one language on one day.
struct Written {
    /// The localizer revision they were written in.
    revision: u64,
    /// The local day they were written on, which a date relative to today depends on.
    today: Option<Date<Iso>>,
    entries: Vec<StartEntry>,
}

/// What a chosen path opens.
#[derive(Debug, PartialEq, Eq)]
enum Target {
    Folder(PathBuf),
    Pptx(PathBuf),
}

/// What `path` opens, or why it opens nothing. A deck module chosen on its own (the open
/// dialog of a desktop that picks files or folders, not both) opens its folder.
fn target(path: &Path) -> Result<Target, OpenRefusal> {
    let pptx = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("pptx"));
    let meta = match std::fs::metadata(path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let kind = if pptx {
                RecentKind::Pptx
            } else {
                RecentKind::Folder
            };
            return Err(OpenRefusal::NotFound {
                name: presentation_name(path, kind),
                kind,
                listed: false,
            });
        }
        Err(e) if pptx => {
            return Err(OpenRefusal::UnreadablePptx {
                reason: reason::pptx_error(&PptxError::Io(e)),
            });
        }
        Err(_) => {
            return Err(OpenRefusal::UnreadableFolder {
                name: presentation_name(path, RecentKind::Folder),
            });
        }
    };
    if meta.is_dir() {
        let name = || presentation_name(path, RecentKind::Folder);
        // A folder that cannot be read is told as such, not as a folder without the module.
        return match std::fs::metadata(path.join(ENTRY)) {
            Ok(entry) if entry.is_file() => Ok(Target::Folder(path.to_path_buf())),
            Ok(_) => Err(OpenRefusal::NotAPresentationFolder { name: name() }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                Err(OpenRefusal::NotAPresentationFolder { name: name() })
            }
            Err(_) => Err(OpenRefusal::UnreadableFolder { name: name() }),
        };
    }
    if pptx {
        return Ok(Target::Pptx(path.to_path_buf()));
    }
    if path.file_name().is_some_and(|n| n == ENTRY)
        && let Some(folder) = path.parent()
    {
        return Ok(Target::Folder(folder.to_path_buf()));
    }
    Err(OpenRefusal::NotAPresentation {
        name: path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
    })
}

/// The desktop viewer's opening state: the app font set every presentation is opened with,
/// what is open, the recent list, the last refusal and a pending open request.
#[derive(Default)]
pub(crate) struct Opening {
    fonts: Option<Arc<AppFonts>>,
    opened: Option<(PathBuf, RecentKind)>,
    list: RecentList,
    shown: usize,
    /// The start page's rows, until the list changes.
    rows: Option<Vec<RecentRow>>,
    /// The rows as the start page draws them, until the rows, the UI language or the day
    /// change.
    written: Option<Written>,
    refusal: Option<OpenRefusal>,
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

impl Viewer {
    /// Opens every presentation from now on with the app font set `fonts`.
    pub fn set_app_fonts(&mut self, fonts: Option<Arc<AppFonts>>) {
        self.opening.fonts = fonts;
    }

    /// Reads the recent list from the app data.
    pub(crate) fn recent_loaded(&mut self) {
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

    /// Opens the presentation the settings ask for at start-up: the one opened last when
    /// 「시작할 때」 says so and the recent list has one. The apps call it when they were given
    /// no presentation to open.
    pub fn open_startup(&mut self) {
        if self.settings.startup == Startup::LastPresentation {
            self.open_recent(0);
        }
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
        self.opening.rows.get_or_insert_with(|| {
            let home = dirs::home_dir();
            list.entries()
                .iter()
                .take(shown)
                .map(|entry| RecentRow {
                    name: entry.name(),
                    location: location(entry.path.parent().unwrap_or(&entry.path), home.as_deref()),
                    modified: modified(&entry.path, entry.kind).and_then(local_date_time),
                    kind: entry.kind,
                })
                .collect()
        })
    }

    /// Draws the start page in `ui` (「뷰어 · 프레젠테이션 없음」) with the bar over it, and does
    /// what its user asked: 「찾아보기…」 asks for the open dialog, a row opens its entry.
    pub(crate) fn start_page(&mut self, ui: &mut Ui) {
        let now = local_date_time(SystemTime::now());
        self.write_rows(now);
        self.show_bar_in_flow(ui);
        let entries = self
            .opening
            .written
            .as_ref()
            .map_or(&[][..], |written| written.entries.as_slice());
        let action = StartPage::new(&self.look, &self.l10n, entries).show(ui);
        match action {
            Some(StartAction::Browse) => {
                let ctx = ui.ctx().clone();
                self.run(&ctx, Command::Open);
            }
            Some(StartAction::Open(index)) => self.open_recent(index),
            None => {}
        }
    }

    /// Writes the start page's rows in the UI language as of `now`, the local time, unless
    /// they were written for the same rows, language and day.
    fn write_rows(&mut self, now: Option<DateTime>) {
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
                kind: match row.kind {
                    RecentKind::Folder => StartKind::Folder,
                    RecentKind::Pptx => StartKind::Pptx,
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

    /// Why the last chosen path was not opened, until the bar is closed or a presentation
    /// opens.
    #[must_use]
    pub fn open_refusal(&self) -> Option<&OpenRefusal> {
        self.opening.refusal.as_ref()
    }

    /// Closes the error bar of a refusal.
    pub fn dismiss_open_refusal(&mut self) {
        self.opening.refusal = None;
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
    pub(crate) fn forget_opened(&mut self) {
        self.opening.opened = None;
    }

    /// The name of the presentation shown: its folder's name, or its file's name without the
    /// extension.
    #[must_use]
    pub fn presentation_name(&self) -> Option<String> {
        self.opened()
            .map(|(path, kind)| presentation_name(path, kind))
    }

    /// The window's title: the app's name with nothing open, the reading view's title in the
    /// reading view, else the presentation's name and that it is read-only (viewer.md 「열기」,
    /// 「PPTX」, 「보기」 읽기용 보기).
    #[must_use]
    pub fn window_title(&self) -> ScreenText {
        if let Some(title) = self.reading_title() {
            return title;
        }
        match self.presentation_name() {
            Some(name) => self.l10n.text_with(
                keys::VIEWER_WINDOW_TITLE_OPEN,
                &Args::new().text("name", name),
            ),
            None => self.l10n.text(keys::VIEWER_WINDOW_TITLE),
        }
    }

    /// Opens the presentation folder or PPTX file at `path` in place of the one shown and
    /// lists it first among the recent presentations; or, when it is neither or cannot be
    /// read, keeps the one shown and answers with an [`OpenRefusal`].
    pub fn open_path(&mut self, path: &Path) {
        let target = match target(path) {
            Ok(target) => target,
            Err(refusal) => {
                self.opening.refusal = Some(refusal);
                return;
            }
        };
        let fonts = self.opening.fonts.clone();
        let (opened, kind) = match target {
            Target::Folder(root) => match Session::view(&root, fonts) {
                Ok(session) => {
                    self.open(session);
                    (root, RecentKind::Folder)
                }
                Err(_) => {
                    self.opening.refusal = Some(OpenRefusal::UnreadableFolder {
                        name: presentation_name(&root, RecentKind::Folder),
                    });
                    return;
                }
            },
            Target::Pptx(file) => {
                match Session::view_pptx(PackageOrigin::File(file.clone()), &READ_LIMITS, fonts) {
                    Ok(session) => {
                        self.open(session);
                        (file, RecentKind::Pptx)
                    }
                    Err(e) => {
                        self.opening.refusal = Some(OpenRefusal::UnreadablePptx {
                            reason: reason::doc_error(&e),
                        });
                        return;
                    }
                }
            }
        };
        let opened = std::fs::canonicalize(&opened).unwrap_or(opened);
        self.opening.refusal = None;
        self.remember(RecentEntry {
            path: opened.clone(),
            kind,
            opened: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
        });
        self.opening.opened = Some((opened, kind));
    }

    /// Opens the recent entry `index` of the start page's rows; an entry no longer where it
    /// was is dropped from the list and answered with [`OpenRefusal::NotFound`].
    pub fn open_recent(&mut self, index: usize) {
        let Some(entry) = self.opening.list.entries().get(index).cloned() else {
            return;
        };
        if std::fs::exists(&entry.path).is_ok_and(|e| !e) {
            self.forget(&entry.path);
            self.opening.refusal = Some(OpenRefusal::NotFound {
                name: entry.name(),
                kind: entry.kind,
                listed: true,
            });
            return;
        }
        self.open_path(&entry.path);
    }

    /// Opens the first folder or file dropped on the window this frame.
    pub(crate) fn take_dropped(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));
        if let Some(path) = dropped {
            self.open_path(&path);
        }
    }

    fn remember(&mut self, entry: RecentEntry) {
        self.change_recent(|list| list.record(entry));
    }

    fn forget(&mut self, path: &Path) {
        self.change_recent(|list| {
            list.remove(path);
        });
    }

    /// Applies `change` to the list the app data holds now (the editor may have written it
    /// since) and keeps the result; to the list held when there is no app data or its copy
    /// does not read. A list a newer app wrote is left as it is and nothing is applied. A list that cannot be stored is kept for this window, and the window
    /// tells it ([`Viewer::data_saved`]).
    fn change_recent(&mut self, change: impl FnOnce(&mut RecentList)) {
        self.opening.forget_rows();
        let stored = self.app_data().map(|data| data.load::<RecentList>());
        // A newer app's list is kept as it is and this window adds nothing to it.
        if let Some(loaded) = &stored
            && let Some(fallback @ Fallback::Newer { .. }) = &loaded.fallback
        {
            self.data_notices.loaded::<RecentList>(Some(fallback));
            self.opening.list = RecentList::default();
            return;
        }
        let stored = stored.filter(|loaded| loaded.fallback.is_none());
        let mut list = match stored {
            Some(loaded) => loaded.value,
            None => self.opening.list.clone(),
        };
        change(&mut list);
        self.data_saved(&list);
        self.opening.list = list;
    }
}

/// `path` as the start page shows it: below the home folder `home` as `~/…`.
fn location(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|h| path.strip_prefix(h).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Some(rest) => format!("~/{}", rest.to_string_lossy()),
        None => path.to_string_lossy().into_owned(),
    }
}

/// When the presentation at `path` last changed: a file's modification time, and for a
/// folder the later of the folder's and its deck module's.
fn modified(path: &Path, kind: RecentKind) -> Option<SystemTime> {
    let at = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    match kind {
        RecentKind::Pptx => at(path),
        RecentKind::Folder => at(path).max(at(&path.join(ENTRY))),
    }
}

/// `at` on the system's clock in the system's time zone, to the second.
fn local_date_time(at: SystemTime) -> Option<DateTime> {
    let zoned = jiff::Timestamp::try_from(at)
        .ok()?
        .to_zoned(jiff::tz::TimeZone::system());
    let civil = zoned.datetime();
    let date = Date::try_new_iso(
        i32::from(civil.year()),
        u8::try_from(civil.month()).ok()?,
        u8::try_from(civil.day()).ok()?,
    )
    .ok()?;
    let time = Time::try_new(
        u8::try_from(civil.hour()).ok()?,
        u8::try_from(civil.minute()).ok()?,
        u8::try_from(civil.second()).ok()?,
        0,
    )
    .ok()?;
    Some(DateTime { date, time })
}

#[cfg(test)]
mod tests {
    use slideglance_l10n::Language;

    use super::*;
    use crate::app_data::AppData;

    #[test]
    fn a_path_below_home_is_written_from_the_tilde() {
        let home = Path::new("/Users/someone");
        assert_eq!(
            location(Path::new("/Users/someone/Decks/q"), Some(home)),
            "~/Decks/q"
        );
        assert_eq!(location(Path::new("/Users/someone"), Some(home)), "~");
        assert_eq!(
            location(Path::new("/Volumes/x/q"), Some(home)),
            "/Volumes/x/q"
        );
        assert_eq!(location(Path::new("/Volumes/x/q"), None), "/Volumes/x/q");
    }

    /// A presentation changed today is dated 「오늘」 with its time, relative to the local day the
    /// rows are written on.
    #[test]
    fn the_recent_rows_are_dated_relative_to_today() {
        let dir = std::env::temp_dir().join(format!("slideglance-rows-{}", std::process::id()));
        let deck = dir.join("분기 보고");
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../slideglance-canvas/tests/deck");
        for (path, bytes) in slideglance_doc::read_folder(&source).unwrap() {
            let file = deck.join(&path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, bytes).unwrap();
        }
        let mut v = Viewer::default();
        v.set_language(Language::Korean);
        v.set_app_data(AppData::new(dir.join("app-data")));
        v.open_path(&deck);
        v.write_rows(local_date_time(SystemTime::now()));
        let written = v.opening.written.as_ref().unwrap();
        let date = written.entries[0].modified.as_ref().unwrap();
        assert!(date.as_str().starts_with("오늘 "), "{}", date.as_str());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The start page draws the rows of the list and the count as they are now, even when the
    /// menu bar read the rows again first: a shown count lowered and an entry dropped are seen
    /// on the next frame.
    #[test]
    fn the_start_page_redraws_its_rows_when_another_reader_read_them_first() {
        let dir =
            std::env::temp_dir().join(format!("slideglance-rows-read-{}", std::process::id()));
        let decks: Vec<PathBuf> = ["하나", "둘", "셋"].iter().map(|n| dir.join(n)).collect();
        for deck in &decks {
            std::fs::create_dir_all(deck).unwrap();
        }
        let mut v = Viewer::default();
        v.set_language(Language::Korean);
        v.set_app_data(AppData::new(dir.join("app-data")));
        for (i, deck) in decks.iter().enumerate() {
            v.remember(RecentEntry {
                path: deck.clone(),
                kind: RecentKind::Folder,
                opened: 100 + i as u64,
            });
        }
        let now = local_date_time(SystemTime::now());
        v.write_rows(now);
        let drawn = |v: &Viewer| v.opening.written.as_ref().unwrap().entries.len();
        assert_eq!(drawn(&v), 3);
        v.set_recent_shown(2);
        v.recent_rows();
        v.write_rows(now);
        assert_eq!(drawn(&v), 2, "the lowered count is drawn");
        v.forget(&decks[2]);
        v.recent_rows();
        v.write_rows(now);
        let names: Vec<&str> = v
            .opening
            .written
            .as_ref()
            .unwrap()
            .entries
            .iter()
            .map(|e| e.name.as_str())
            .collect();
        assert!(
            !names.contains(&"셋"),
            "the dropped entry is not drawn: {names:?}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_unix_epoch_is_a_civil_date() {
        let at = local_date_time(UNIX_EPOCH).unwrap();
        // 1970-01-01 at UTC and east of it, 1969-12-31 west of it.
        let year = at.date.era_year().extended_year;
        assert!(year == 1970 || year == 1969, "{year}");
    }
}
