//! The fonts an app on the desktop measures and draws with: the app font set the app ships, read
//! from the folder the product's environment variable names or else from the one packaged with
//! the app, the groups fetched on the user's confirmation, kept in the app data's font folder
//! ([`font_store`]), and the fonts installed on the machine (step 3 of the chain,
//! `docs/design/architecture.md` 「글꼴」).
//!
//! When the app set reads none of its faces (the folder is missing or unreadable), the pages are
//! drawn with the installed fonts alone, whose last resort the builder supplies
//! ([`AppFonts::last_resort_faces`]), and the app says the app fonts could not be read.
//!
//! The installed fonts are indexed once per process ([`InstalledFonts::system`]). A [`FontWatch`]
//! over their folders marks a change; the window then reads the folders' listing again
//! ([`InstalledFonts::refresh`]) and, when the index changed, builds the document again, which
//! lays out again only the pages whose families the change touched.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use slideglance_font::{AppFonts, InstalledFonts};
use typecore_app::font_store::{FETCHED_FOLDER, FontStore};
use typecore_app::keys::{VIEWER_FONTS_NO_FACE, VIEWER_FONTS_UNREAD};
use typecore_apphost::app_data::AppData;
use typecore_apphost::identity::AppIdentity;
use typecore_l10n::{Key, Message};

/// The folder of the app font set: the one `env` names (the product's environment variable),
/// else the one packaged with the executable at `exe` when it exists ([`packaged_fonts`]).
pub fn app_font_dir(env: Option<OsString>, exe: Option<&Path>) -> Option<PathBuf> {
    if let Some(dir) = env.filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    exe.and_then(packaged_fonts).filter(|dir| dir.is_dir())
}

/// Where a packaged app keeps its font set beside the executable at `exe`: `Resources/fonts` of
/// the macOS app bundle (`<name>.app/Contents/MacOS/<exe>`), a `fonts` folder beside the
/// executable elsewhere.
pub fn packaged_fonts(exe: &Path) -> Option<PathBuf> {
    let dir = exe.parent()?;
    if cfg!(target_os = "macos") {
        Some(dir.parent()?.join("Resources").join("fonts"))
    } else {
        Some(dir.join("fonts"))
    }
}

/// The store of the app font set: the essential groups read from `dir`, the app's font folder,
/// and the groups fetched on confirmation kept in the app data's font folder; `None` when the
/// lock does not read.
pub fn font_store(identity: &AppIdentity, dir: Option<PathBuf>) -> Option<FontStore> {
    let fetched = AppData::system(*identity).map(|data| data.dir().join(FETCHED_FOLDER));
    FontStore::desktop(dir, fetched)
        .map_err(|why| log::warn!("the app font set's lock does not read: {why}"))
        .ok()
}

/// The app font set over `store` reading `installed` between the document's faces and its own (none
/// while 「컴퓨터에 설치된 글꼴 사용」 is off), and the message the app shows about it: none
/// when the set reads its faces, that the pages are drawn with the installed fonts when it reads
/// none of them, that no font could be read when the installed fonts end in no face either or
/// there is no store (no set is returned then).
pub fn desktop_fonts(
    store: Option<FontStore>,
    installed: Option<Arc<InstalledFonts>>,
    installed_only: Key,
) -> (Option<Arc<AppFonts>>, Option<Message>) {
    let Some(Ok(set)) = store.map(AppFonts::new) else {
        return (None, Some(Message::from(VIEWER_FONTS_UNREAD)));
    };
    let own = set.reads_an_own_face();
    let set = match installed {
        Some(installed) => set.with_installed(installed),
        None => set,
    };
    if own {
        (Some(Arc::new(set)), None)
    } else if set.reads_a_face() {
        (Some(Arc::new(set)), Some(Message::from(installed_only)))
    } else {
        (None, Some(Message::from(VIEWER_FONTS_NO_FACE)))
    }
}

/// A watch over the folders of the installed fonts that marks any change in them.
pub struct FontWatch {
    changed: Arc<AtomicBool>,
    // Held for as long as the watch is: dropping it ends the watch.
    _watcher: RecommendedWatcher,
}

impl FontWatch {
    /// A watch over every folder of `installed` that exists. A folder that cannot be watched is
    /// left out and logged; none watched answers `None`.
    pub fn new(installed: &InstalledFonts) -> Option<Self> {
        let changed = Arc::new(AtomicBool::new(false));
        let mark = Arc::clone(&changed);
        let mut watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
            if event.is_ok() {
                mark.store(true, Ordering::Release);
            }
        })
        .map_err(|why| log::warn!("the installed fonts are not watched: {why}"))
        .ok()?;
        let mut watched = 0;
        for dir in installed.directories().iter().filter(|d| d.is_dir()) {
            match watcher.watch(dir, RecursiveMode::Recursive) {
                Ok(()) => watched += 1,
                Err(why) => log::warn!("{} is not watched: {why}", dir.display()),
            }
        }
        (watched > 0).then_some(Self {
            changed,
            _watcher: watcher,
        })
    }

    /// Whether a folder changed since the last call.
    pub fn take(&self) -> bool {
        self.changed.swap(false, Ordering::AcqRel)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use typecore_app::keys::VIEWER_OPEN_DIALOG_TITLE;

    /// The message a product shows when the set reads none of its faces: a key no other answer
    /// of `desktop_fonts` gives.
    const INSTALLED_ONLY: Key = VIEWER_OPEN_DIALOG_TITLE;

    /// A folder of its own for one test, removed after.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("sg-desktop-fonts-{}-{name}", std::process::id()));
            // A folder an earlier run left holds nothing this one reads.
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("the folder is made");
            Self(dir)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// The store over the app font set in `dir`, fetching nothing.
    fn store(dir: Option<PathBuf>) -> Option<FontStore> {
        Some(FontStore::desktop(dir, None).expect("the lock reads"))
    }

    fn app_font_set() -> PathBuf {
        PathBuf::from(
            std::env::var_os("SLIDEGLANCE_FONTS")
                .expect("SLIDEGLANCE_FONTS names the app font set; run scripts/fetch-fonts.py"),
        )
    }

    #[test]
    fn the_variable_names_the_folder_before_the_packaged_one() {
        let folder = Folder::new("variable");
        let exe = folder.0.join("Example.app/Contents/MacOS/example");
        let packaged = packaged_fonts(&exe).expect("the executable has a folder");
        fs::create_dir_all(&packaged).expect("the packaged folder is made");
        assert_eq!(
            app_font_dir(Some("/somewhere/fonts".into()), Some(&exe)),
            Some(PathBuf::from("/somewhere/fonts"))
        );
        // An empty variable is no variable.
        assert_eq!(
            app_font_dir(Some(OsString::new()), Some(&exe)),
            Some(packaged)
        );
    }

    #[test]
    fn a_packaged_app_reads_the_folder_beside_its_executable() {
        let folder = Folder::new("packaged");
        let exe = folder.0.join("Example.app/Contents/MacOS/example");
        let expected = if cfg!(target_os = "macos") {
            folder.0.join("Example.app/Contents/Resources/fonts")
        } else {
            folder.0.join("Example.app/Contents/MacOS/fonts")
        };
        assert_eq!(packaged_fonts(&exe), Some(expected.clone()));
        // Not packaged (a build in `target/release`): no folder, so no set folder.
        assert_eq!(app_font_dir(None, Some(&exe)), None);
        fs::create_dir_all(&expected).expect("the packaged folder is made");
        assert_eq!(app_font_dir(None, Some(&exe)), Some(expected));
        assert_eq!(app_font_dir(None, None), None);
    }

    #[test]
    fn a_readable_set_is_used_with_the_installed_fonts_and_says_nothing() {
        let installed = Arc::new(InstalledFonts::in_directories(Vec::new()));
        let (set, message) = desktop_fonts(
            store(Some(app_font_set())),
            Some(Arc::clone(&installed)),
            INSTALLED_ONLY,
        );
        let set = set.expect("the app font set reads");
        assert!(message.is_none(), "{message:?}");
        assert!(set.reads_an_own_face());
        assert!(set.installed().is_some_and(|i| Arc::ptr_eq(i, &installed)));
    }

    #[test]
    fn a_missing_set_draws_with_the_installed_fonts_and_says_so() {
        let folder = Folder::new("installed-only");
        // The machine's fonts stand in as one installed face of the app set's.
        let source = app_font_set().join("LiberationSans-Regular.ttf");
        fs::copy(&source, folder.0.join("installed.ttf")).expect("the face is copied");
        let installed = Arc::new(
            InstalledFonts::in_directories(vec![folder.0.clone()])
                .with_last_resort(&["Liberation Sans"]),
        );
        let missing = folder.0.join("no-such-folder");
        let (set, message) = desktop_fonts(
            store(Some(missing)),
            Some(Arc::clone(&installed)),
            INSTALLED_ONLY,
        );
        let set = set.expect("the installed fonts end the chain");
        assert_eq!(message, Some(Message::from(INSTALLED_ONLY)));
        assert!(!set.reads_an_own_face());
        assert_eq!(set.last_resort_faces().len(), 1);

        // No folder at all reads the same way.
        let (set, message) = desktop_fonts(store(None), Some(installed), INSTALLED_ONLY);
        assert!(set.is_some());
        assert_eq!(message, Some(Message::from(INSTALLED_ONLY)));
    }

    /// With 「컴퓨터에 설치된 글꼴 사용」 off the set reads no installed face.
    #[test]
    fn a_set_with_the_installed_fonts_off_reads_none() {
        let (set, message) = desktop_fonts(store(Some(app_font_set())), None, INSTALLED_ONLY);
        let set = set.expect("the app font set reads");
        assert!(message.is_none(), "{message:?}");
        assert!(set.installed().is_none());
    }

    #[test]
    fn no_set_and_no_installed_face_is_refused() {
        let folder = Folder::new("nothing");
        let installed = Arc::new(InstalledFonts::in_directories(vec![folder.0.clone()]));
        let (set, message) = desktop_fonts(
            store(Some(folder.0.join("no-such-folder"))),
            Some(installed),
            INSTALLED_ONLY,
        );
        assert!(set.is_none());
        assert_eq!(message, Some(Message::from(VIEWER_FONTS_NO_FACE)));
    }
}
