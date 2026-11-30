//! The desktop app's log: the lines the viewer writes through the `log` facade (app data it
//! could not read or save, events of the system it does not receive), kept in a file in the
//! app data folder so a reason left there is found after the app closed (viewer.md 「저장하는
//! 값」).
//!
//! Bound: the file being written, [`log_file`] in [`LOG_FOLDER`], is closed and kept once it
//! passes [`LOG_FILE_BOUND`] bytes, and the [`LOG_FILES_KEPT`] closed files written last are
//! kept beside it; an older one is deleted when a newer one is closed. The log holds at most
//! `(LOG_FILES_KEPT + 1) * LOG_FILE_BOUND` bytes and a line. Lines below the warning level are
//! not written. The file is released when the [`AppLog`] the app holds is dropped, on exit.

use std::fmt;
use std::path::{Path, PathBuf};

use flexi_logger::{
    Cleanup, Criterion, FileSpec, FlexiLoggerError, Logger, LoggerHandle, Naming, WriteMode,
    detailed_format,
};
use typecore_apphost::identity::AppIdentity;

/// The folder of the log in the app data folder.
pub const LOG_FOLDER: &str = "logs";

/// The suffix of the log files.
const LOG_SUFFIX: &str = "log";

/// The name of the file being written by the app of `identity`, named by its log stem; a closed
/// one takes a number in place of `CURRENT` (`viewer_r00000.log`).
#[must_use]
pub fn log_file(identity: &AppIdentity) -> String {
    format!("{}_rCURRENT.{LOG_SUFFIX}", identity.log_stem)
}

/// The size in bytes past which the file being written is closed and a new one started.
pub const LOG_FILE_BOUND: u64 = 1 << 20;

/// How many closed files are kept beside the one being written.
pub const LOG_FILES_KEPT: usize = 2;

/// The level below which lines are not written.
const LEVEL: &str = "warn";

/// The log installed for the process; dropping it writes what is buffered and closes the file.
pub struct AppLog {
    handle: LoggerHandle,
    dir: PathBuf,
}

impl AppLog {
    /// Installs the process's logger for the app of `identity`, writing into [`LOG_FOLDER`]
    /// under the app data folder `app_data`, with the file bound [`LOG_FILE_BOUND`].
    ///
    /// # Errors
    ///
    /// When a logger is installed already or the folder cannot be made.
    pub fn install(identity: &AppIdentity, app_data: &Path) -> Result<AppLog, FlexiLoggerError> {
        AppLog::install_bounded(identity, app_data, LOG_FILE_BOUND)
    }

    /// [`AppLog::install`] with the file bound `bound` bytes.
    ///
    /// # Errors
    ///
    /// When a logger is installed already or the folder cannot be made.
    pub fn install_bounded(
        identity: &AppIdentity,
        app_data: &Path,
        bound: u64,
    ) -> Result<AppLog, FlexiLoggerError> {
        let dir = app_data.join(LOG_FOLDER);
        let handle = Logger::try_with_str(LEVEL)?
            .log_to_file(
                FileSpec::default()
                    .directory(&dir)
                    .basename(identity.log_stem)
                    .suffix(LOG_SUFFIX)
                    .suppress_timestamp(),
            )
            .rotate(
                Criterion::Size(bound),
                Naming::Numbers,
                Cleanup::KeepLogFiles(LOG_FILES_KEPT),
            )
            .cleanup_in_background_thread(false)
            .append()
            .write_mode(WriteMode::Direct)
            .format_for_files(detailed_format)
            .start()?;
        Ok(AppLog { handle, dir })
    }

    /// The folder the log files are in.
    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Writes what is buffered to the file.
    pub fn flush(&self) {
        self.handle.flush();
    }
}

impl fmt::Debug for AppLog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppLog")
            .field("dir", &self.dir)
            .finish_non_exhaustive()
    }
}

impl Drop for AppLog {
    fn drop(&mut self) {
        self.handle.shutdown();
    }
}
