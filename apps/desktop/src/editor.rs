//! The hand-off of a presentation folder to the editor app on the desktop (viewer.md 「상태와
//! 문구」 빌드하지 못함 「편집기에서 열기」). The editor is its own app, found where an app is
//! installed: on macOS `SlideGlance Editor.app` in `/Applications` or in the user's
//! `Applications` folder, and the folder is handed to it as the Finder hands a folder to an app
//! (`open -a`), so a running editor opens it in a window of its own. No other system has an editor
//! app the viewer knows, so there the hand-off is not offered.

use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use slideglance_viewer::editor::EditorHost;

/// The editor app's bundle name.
const EDITOR_APP: &str = "SlideGlance Editor.app";

/// The editor app on this machine.
pub struct Editor;

/// Where the editor app is, among the places an app is installed on macOS: the system's
/// `Applications` folder first, then the user's under `home`; `exists` says whether a bundle
/// stands at a path.
fn editor_app(home: Option<&Path>, exists: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    let system = PathBuf::from("/Applications").join(EDITOR_APP);
    let user = home.map(|home| home.join("Applications").join(EDITOR_APP));
    std::iter::once(system)
        .chain(user)
        .find(|candidate| exists(candidate))
}

/// The editor app installed on this machine, if the system has one.
fn installed_app() -> Option<PathBuf> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let home = std::env::var_os("HOME").map(PathBuf::from);
    editor_app(home.as_deref(), Path::is_dir)
}

impl EditorHost for Editor {
    fn installed(&self) -> bool {
        installed_app().is_some()
    }

    fn open(&self, deck: &Path) -> io::Result<()> {
        let app = installed_app().ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "the editor is not installed")
        })?;
        let deck = std::path::absolute(deck)?;
        let status = Command::new("open")
            .arg("-a")
            .arg(&app)
            .arg(&deck)
            .status()?;
        if status.success() {
            Ok(())
        } else {
            Err(io::Error::other(format!("open exited with {status}")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_systems_applications_folder_comes_before_the_users() {
        let both = |_: &Path| true;
        assert_eq!(
            editor_app(Some(Path::new("/Users/a")), both),
            Some(PathBuf::from("/Applications/SlideGlance Editor.app"))
        );
    }

    #[test]
    fn the_users_applications_folder_holds_it_when_the_systems_does_not() {
        let user_only = |p: &Path| p.starts_with("/Users/a");
        assert_eq!(
            editor_app(Some(Path::new("/Users/a")), user_only),
            Some(PathBuf::from(
                "/Users/a/Applications/SlideGlance Editor.app"
            ))
        );
    }

    #[test]
    fn no_bundle_anywhere_is_no_editor() {
        assert_eq!(editor_app(Some(Path::new("/Users/a")), |_| false), None);
        assert_eq!(editor_app(None, |_| false), None);
    }
}
