//! The presentation's part of `opening`.

use egui::Ui;
use std::time::SystemTime;
use typecore_look::widgets::{StartAction, StartPage};
use typeslides_panels::show::platform::saved_now;
use typeslides_panels::start_texts;
// The session crate names what a thread opens `Opening`, as this module names its own state.
use crate::READ_LIMITS;
use crate::Viewer;
use crate::commands::Command;
use crate::commands::{ViewerCommand, ViewerCommands};
use crate::reason;
use crate::refusal::SlidesRefusal;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use typecore_app::dispatch::DispatchCore;
use typecore_app::hosts::HostsCore;
use typecore_app::opening::OpeningCore;
use typecore_app::refusal::OpenRefusal;
use typecore_apphost::names::shown;
use typecore_apphost::recent::RecentKind;
use typecore_apphost::recent::document_name;
use typecore_apphost::recent::local_date_time;
use typecore_commands::CoreCommand;
use typecore_font::AppFonts;
use typecore_package::Unlocking;
use typecore_session::Opener;
use typeslides_doc::ENTRY;
use typeslides_pptx::PptxError;
use typeslides_session::FOLDER;
use typeslides_session::Opening as OpenTarget;
use typeslides_session::PPTX;
use typeslides_session::SlidesSession;
use typeslides_session::is_pptx_extension;

impl Viewer {
    /// Draws the start page in `ui` (「뷰어 · 프레젠테이션 없음」) with the bar over it, and does
    /// what its user asked: 「찾아보기…」 asks for the open dialog, a row opens its entry.
    pub(crate) fn start_page(&mut self, ui: &mut Ui) {
        let now = local_date_time(SystemTime::now());
        self.write_rows(now);
        self.show_bar_in_flow(ui);
        let entries = self.app.start_entries();
        let texts = start_texts(self.app.l10n());
        let mut page = StartPage::new(self.app.look(), self.app.l10n(), entries, &texts);
        // 「새 창에서 열기」 is a row's shortcut menu where the app opens windows.
        if self.enabled(Command::Product(ViewerCommand::OpenInNewWindow)) {
            page = page.row_menu(
                self.app.l10n().text(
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
/// file, or one answered with `unlocking`. The ink and the hidden slides a PPTX file takes are
/// saved in it at the time on the system's clock.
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
    let open = opening.opener(fonts);
    Box::new(move |progress| {
        let mut session = open(progress)?;
        session.date_saves(saved_now);
        Ok(session)
    })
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
                name: document_name(path, kind),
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
                name: document_name(path, FOLDER),
            });
        }
    };
    if meta.is_dir() {
        let name = || document_name(path, FOLDER);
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

#[cfg(test)]
mod tests {
    use crate::Viewer;
    use crate::refusal::SlidesRefusal;
    use std::path::Path;
    use std::path::PathBuf;
    use std::thread::sleep;
    use std::time::Duration;
    use typecore_app::refusal::OpenRefusal;
    use typecore_apphost::recent::RecentEntry;
    use typecore_apphost::recent::local_date_time;
    use typeslides_session::FOLDER;

    use egui::Context;
    use typecore_l10n::Language;

    use super::*;
    use crate::VIEWER;
    use typecore_app::AppCore;
    use typecore_apphost::app_data::AppData;

    /// Every presentation package kind opens as a PPTX file, by its extension in any case: a
    /// presentation, a slide show and a template, with or without macros; another file is
    /// none, and one that is gone is told by its kind.
    #[test]
    fn every_presentation_package_kind_is_a_pptx_file() {
        let dir =
            std::env::temp_dir().join(format!("typeslides-viewer-kinds-{}", std::process::id()));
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
        let dir = std::env::temp_dir().join(format!("typeslides-rows-{}", std::process::id()));
        let deck = dir.join("분기 보고");
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../typeslides-canvas/tests/deck");
        for (path, bytes) in typeslides_doc::read_folder(&source).unwrap() {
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
        let date = v.app.start_entries()[0].modified.as_ref().unwrap();
        assert!(date.as_str().starts_with("오늘 "), "{}", date.as_str());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The start page draws the rows of the list and the count as they are now, even when the
    /// menu bar read the rows again first: a shown count lowered and an entry dropped are seen
    /// on the next frame.
    #[test]
    fn the_start_page_redraws_its_rows_when_another_reader_read_them_first() {
        let dir = std::env::temp_dir().join(format!("typeslides-rows-read-{}", std::process::id()));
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
        let drawn = |v: &Viewer| v.app.start_entries().len();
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
            .start_entries()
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
