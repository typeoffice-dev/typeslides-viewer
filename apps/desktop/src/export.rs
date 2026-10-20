//! The system's part of the viewer's PDF export on the desktop: the save dialog (rfd), showing
//! the file in the file manager and opening it in the PDF app.

use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use rfd::FileDialog;
use slideglance_viewer::{ExportDefaults, ExportHost};

/// The export of the deck folder `root`: its name names the PDF, and the folder beside it is
/// where the first export is saved.
pub struct Host {
    root: PathBuf,
}

impl Host {
    pub fn new(root: PathBuf) -> Self {
        Host { root }
    }
}

impl ExportHost for Host {
    fn defaults(&self) -> ExportDefaults {
        ExportDefaults {
            deck_name: self
                .root
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            folder: self.root.parent().map(Path::to_path_buf),
        }
    }

    fn choose_location(
        &self,
        title: &str,
        folder: Option<&Path>,
        file_name: &str,
    ) -> Option<PathBuf> {
        let dialog = FileDialog::new()
            .set_title(title)
            .set_file_name(file_name)
            .add_filter("PDF", &["pdf"]);
        match folder {
            Some(folder) => dialog.set_directory(folder),
            None => dialog,
        }
        .save_file()
    }

    fn reveal(&self, file: &Path) -> io::Result<()> {
        #[cfg(target_os = "macos")]
        return run("open", [OsStr::new("-R"), file.as_os_str()]);
        #[cfg(target_os = "windows")]
        return run(
            "explorer",
            [std::ffi::OsString::from(format!(
                "/select,{}",
                file.display()
            ))],
        );
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        return run("xdg-open", [file.parent().unwrap_or(file).as_os_str()]);
    }

    fn open(&self, file: &Path) -> io::Result<()> {
        #[cfg(target_os = "macos")]
        return run("open", [file.as_os_str()]);
        #[cfg(target_os = "windows")]
        return run(
            "cmd",
            [
                OsStr::new("/C"),
                OsStr::new("start"),
                OsStr::new(""),
                file.as_os_str(),
            ],
        );
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        return run("xdg-open", [file.as_os_str()]);
    }
}

/// Runs `program` with `args` and waits for it; its failure is the error.
fn run<I, S>(program: &str, args: I) -> io::Result<()>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let status = Command::new(program).args(args).status()?;
    match status.success() {
        true => Ok(()),
        false => Err(io::Error::other(format!("{program} exited with {status}"))),
    }
}
