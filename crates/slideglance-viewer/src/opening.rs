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

use egui::Ui;
use icu_calendar::{Date, Iso};
use slideglance_doc::ENTRY;
use slideglance_font::AppFonts;
use slideglance_panels::start_texts;
use slideglance_pptx::PptxError;
use slideglance_session::{FOLDER, PPTX};
use typecore_l10n::{Args, DateTime, ScreenText};
use typecore_look::widgets::{
    RecentEntry as StartEntry, RecentKind as StartKind, StartAction, StartPage,
};
// The session crate names what a thread opens `Opening`, as this module names its own state.
use slideglance_session::Opening as OpenTarget;
use typecore_package::Unlocking;
use typecore_session::Opener;

use crate::App;
use crate::commands::Command;
use crate::commands::{ViewerCommand, ViewerCommands};
use crate::dispatch::DispatchCore;
use crate::hooks::AppHooks;
use crate::hosts::HostsCore;
use crate::keys;
use crate::recent::{
    self, RECENT_MAX, RECENT_SHOWN, RecentChange, RecentEntry, RecentKind, RecentList, RecentRow,
    local_date_time, presentation_name, rows, shown,
};
use crate::refusal::{OpenRefusal, SlidesRefusal, is_pptx_extension};
use crate::settings::Startup;
use crate::shell::TitleView;
use crate::windows::WindowsCore;
use crate::{READ_LIMITS, Viewer, reason};
use typecore_commands::CoreCommand;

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

/// The presentation folder or PPTX file at `path`, with its recent kind, or why it is
/// neither.
pub(crate) fn presentation_target(path: &Path) -> Result<(PathBuf, RecentKind), OpenRefusal> {
    target(path).map(|target| match target {
        Target::Folder(root) => (root, FOLDER),
        Target::Pptx(file) => (file, PPTX),
    })
}

/// What opens the presentation at `path` of `kind` on the session's thread: a folder, a PPTX
/// file, or one answered with `unlocking`.
pub(crate) fn presentation_opener(
    path: PathBuf,
    kind: RecentKind,
    unlocking: Option<Unlocking>,
    fonts: Option<Arc<AppFonts>>,
) -> Opener {
    let opening = match (kind.folder, unlocking) {
        (true, _) => OpenTarget::Folder(path),
        (false, Some(unlocking)) => OpenTarget::PptxUnlocked(path, READ_LIMITS, unlocking),
        (false, None) => OpenTarget::Pptx(path, READ_LIMITS),
    };
    opening.opener(fonts)
}

/// What `path` opens, or why it opens nothing. A deck module chosen on its own (the open
/// dialog of a desktop that picks files or folders, not both) opens its folder.
fn target(path: &Path) -> Result<Target, OpenRefusal> {
    let pptx = path
        .extension()
        .is_some_and(|e| is_pptx_extension(&e.to_string_lossy()));
    let meta = match std::fs::metadata(path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let kind = if pptx { PPTX } else { FOLDER };
            return Err(OpenRefusal::NotFound {
                name: presentation_name(path, kind),
                kind,
                listed: false,
            });
        }
        Err(e) if pptx => {
            return Err(OpenRefusal::from(SlidesRefusal::UnreadablePptx {
                reason: reason::pptx_error(&PptxError::Io(e)),
            }));
        }
        Err(_) => {
            return Err(OpenRefusal::UnreadableFolder {
                name: presentation_name(path, FOLDER),
            });
        }
    };
    if meta.is_dir() {
        let name = || presentation_name(path, FOLDER);
        // A folder that cannot be read is told as such, not as a folder without the module.
        return match std::fs::metadata(path.join(ENTRY)) {
            Ok(entry) if entry.is_file() => Ok(Target::Folder(path.to_path_buf())),
            Ok(_) => Err(OpenRefusal::from(SlidesRefusal::NotAPresentationFolder {
                name: name(),
            })),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                Err(OpenRefusal::from(SlidesRefusal::NotAPresentationFolder {
                    name: name(),
                }))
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
    Err(OpenRefusal::from(SlidesRefusal::NotAPresentation {
        name: path.file_name().map_or_else(String::new, shown),
    }))
}

/// The desktop viewer's opening state: the app font set every presentation is opened with,
/// what is open and the recent list.
#[derive(Default)]
pub(crate) struct Opening {
    pub(crate) fonts: Option<Arc<AppFonts>>,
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

impl Viewer {
    /// Draws the start page in `ui` (「뷰어 · 프레젠테이션 없음」) with the bar over it, and does
    /// what its user asked: 「찾아보기…」 asks for the open dialog, a row opens its entry.
    pub(crate) fn start_page(&mut self, ui: &mut Ui) {
        let now = local_date_time(SystemTime::now());
        self.write_rows(now);
        self.show_bar_in_flow(ui);
        let entries = self
            .app
            .opening
            .written
            .as_ref()
            .map_or(&[][..], |written| written.entries.as_slice());
        let texts = start_texts(&self.app.l10n);
        let mut page = StartPage::new(&self.app.look, &self.app.l10n, entries, &texts);
        // 「새 창에서 열기」 is a row's shortcut menu where the app opens windows.
        if self.enabled(Command::Product(ViewerCommand::OpenInNewWindow)) {
            page = page.row_menu(
                self.app.l10n.text(
                    Command::Product(ViewerCommand::OpenInNewWindow)
                        .spec()
                        .label,
                ),
            );
        }
        match page.show(ui) {
            Some(StartAction::Browse) => {
                let ctx = ui.ctx().clone();
                self.run(&ctx, Command::Core(CoreCommand::Open));
            }
            Some(StartAction::Open(index)) => self.open_recent(index),
            Some(StartAction::RowMenu(index))
                if self.enabled(Command::Product(ViewerCommand::OpenInNewWindow)) =>
            {
                self.open_recent_in_new_window(index);
            }
            // The viewer's page has no new presentation row.
            Some(StartAction::RowMenu(_) | StartAction::New) | None => {}
        }
    }
}

/// The app's code of this module, written over what the product hands it ([`AppHooks`]).
pub trait OpeningCore: AppHooks {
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
    /// Opens every presentation from now on with the app font set `fonts`.
    pub fn set_app_fonts(&mut self, fonts: Option<Arc<AppFonts>>) {
        self.installed_seen = fonts
            .as_ref()
            .map(|f| f.installed_seen())
            .unwrap_or_default();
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

    /// Whether `path` is neither a presentation folder nor a PPTX file: then the window answers
    /// with the refusal 「열기」 gives and keeps what it shows. The window host asks it of the
    /// window a presentation was chosen in before it opens a new window for it.
    pub fn refuse_unopenable(&mut self, path: &Path) -> bool {
        match target(path) {
            Ok(_) => false,
            Err(refusal) => {
                self.refuse(refusal);
                true
            }
        }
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

    fn remember(&mut self, entry: RecentEntry) {
        self.change_recent(|list| list.record(entry));
    }

    pub(crate) fn forget_recent(&mut self, path: &Path) {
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

#[cfg(test)]
mod tests {
    use std::thread::sleep;
    use std::time::Duration;

    use egui::Context;
    use typecore_l10n::Language;

    use super::*;
    use crate::AppCore;
    use crate::app_data::{AppData, VIEWER};

    /// Every presentation package kind opens as a PPTX file, by its extension in any case: a
    /// presentation, a slide show and a template, with or without macros; another file is
    /// none, and one that is gone is told by its kind.
    #[test]
    fn every_presentation_package_kind_is_a_pptx_file() {
        let dir = std::env::temp_dir().join(format!("sg-viewer-kinds-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for extension in [
            "pptx", "PPTM", "ppsx", "ppsm", "Potx", "potm", "ppt", "PPS", "Pot",
        ] {
            let file = dir.join(format!("deck.{extension}"));
            std::fs::write(&file, b"package").unwrap();
            assert_eq!(target(&file), Ok(Target::Pptx(file.clone())), "{extension}");
            let gone = dir.join(format!("gone.{extension}"));
            assert!(
                matches!(target(&gone), Err(OpenRefusal::NotFound { kind: PPTX, .. })),
                "{extension}"
            );
        }
        let other = dir.join("deck.docx");
        std::fs::write(&other, b"document").unwrap();
        assert!(matches!(
            target(&other)
                .err()
                .as_ref()
                .and_then(OpenRefusal::product::<SlidesRefusal>),
            Some(SlidesRefusal::NotAPresentation { .. })
        ));
        std::fs::remove_dir_all(&dir).unwrap();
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
        v.set_app_data(AppData::new(VIEWER, dir.join("app-data")));
        v.open_path(&deck);
        let ctx = Context::default();
        while v.opening_pending() {
            sleep(Duration::from_millis(5));
            v.logic(&ctx);
        }
        v.write_rows(local_date_time(SystemTime::now()));
        let written = v.app.opening.written.as_ref().unwrap();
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
        v.set_app_data(AppData::new(VIEWER, dir.join("app-data")));
        for (i, deck) in decks.iter().enumerate() {
            v.remember(RecentEntry {
                path: deck.clone(),
                kind: FOLDER,
                opened: 100 + i as u64,
            });
        }
        let now = local_date_time(SystemTime::now());
        v.write_rows(now);
        let drawn = |v: &Viewer| v.app.opening.written.as_ref().unwrap().entries.len();
        assert_eq!(drawn(&v), 3);
        v.set_recent_shown(2);
        v.recent_rows();
        v.write_rows(now);
        assert_eq!(drawn(&v), 2, "the lowered count is drawn");
        v.forget_recent(&decks[2]);
        v.recent_rows();
        v.write_rows(now);
        let names: Vec<&str> = v
            .app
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
}
