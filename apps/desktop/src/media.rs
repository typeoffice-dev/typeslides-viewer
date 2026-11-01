//! The desktop's media host (viewer.md 「보기」 미디어, decision D4): the show's video and sound
//! play in the system's player. On macOS that is QuickTime Player, driven through its scripting
//! interface (`osascript`), so the show's commands reach it: play from a point, pause, resume,
//! move, the volume, stop and the loop. A video plays over the whole screen: the show stands in
//! a full-screen space of its own, where no window of another app can stand over the slide, so
//! the player's own full screen is the one place the audience sees it; the window takes the
//! keyboard back when the video ends or stops. A sound's window is folded away and the window
//! takes the keyboard back at once. A cameo's live feed is a new movie recording whose window is
//! put over the cameo's place, for a show in a window. On Windows and Linux the file opens in the
//! app the system gives its kind, and the show's later commands do not reach that app.
//!
//! A file of the deck is written to a folder of this process under the system's temporary
//! folder, one file a start, so each player is told apart by its path; the folder is removed
//! when the host is dropped. The folder has a name no one can guess and is readable by this
//! user alone, each file in it is created new (an existing file or a symbolic link there is never
//! followed), and a file's extension comes from what its first bytes say it is, from a fixed list
//! of sound and video formats; bytes that are none of them are not written, and nothing but a
//! sound or a video is ever handed to the system to open. The commands run in order on a thread of their own, so a slow
//! player never holds a frame. The thread asks QuickTime Player every half second which of its
//! players ended.
//!
//! Bound: one file a media playing, removed when it stops; the players the show started, let go
//! when they stop or the show ends.

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use eframe::egui::{Pos2, Rect};
use slideglance_viewer::media::{
    HostCommand, MediaFile, MediaHost, MediaKind, PlayerId, WebAddress,
};
use tempfile::TempDir;

/// How often the thread asks the player which media ended.
const POLL: Duration = Duration::from_millis(500);

/// The media host of one window.
pub struct Media {
    jobs: Mutex<Sender<HostCommand>>,
    ended: Arc<Mutex<Vec<PlayerId>>>,
    closed: Arc<Mutex<Vec<PlayerId>>>,
    lengths: Arc<Mutex<Vec<(PlayerId, f64)>>>,
    focus: Arc<AtomicBool>,
}

impl Media {
    /// A host whose files go to a new folder under the system's temporary folder.
    #[must_use]
    pub fn new() -> Self {
        let (jobs, rx) = mpsc::channel();
        let ended = Arc::new(Mutex::new(Vec::new()));
        let closed = Arc::new(Mutex::new(Vec::new()));
        let lengths = Arc::new(Mutex::new(Vec::new()));
        let focus = Arc::new(AtomicBool::new(false));
        let worker = Worker {
            folder: None,
            players: BTreeMap::new(),
            cameras: BTreeMap::new(),
            recording: None,
            ended: Arc::clone(&ended),
            closed: Arc::clone(&closed),
            lengths: Arc::clone(&lengths),
            focus: Arc::clone(&focus),
            files: 0,
        };
        let spawned = thread::Builder::new()
            .name("slideglance-media".into())
            .spawn(move || worker.run(&rx));
        if let Err(e) = spawned {
            log::warn!("media: the player thread did not start: {e}");
        }
        Media {
            jobs: Mutex::new(jobs),
            ended,
            closed,
            lengths,
            focus,
        }
    }
}

impl MediaHost for Media {
    fn command(&self, command: HostCommand) {
        let sent = self
            .jobs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .send(command);
        if sent.is_err() {
            log::warn!("media: the player thread has stopped");
        }
    }

    fn ended(&self) -> Vec<PlayerId> {
        std::mem::take(&mut *self.ended.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn closed(&self) -> Vec<PlayerId> {
        std::mem::take(&mut *self.closed.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn lengths(&self) -> Vec<(PlayerId, f64)> {
        std::mem::take(&mut *self.lengths.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn wants_focus(&self) -> bool {
        self.focus.swap(false, Ordering::Relaxed)
    }
}

/// A player the thread started: the file it plays, whether it was asked to repeat and whether
/// it shows a picture.
struct Player {
    file: PathBuf,
    /// Whether the file is this host's copy, removed when the player stops.
    copy: bool,
    looped: bool,
    video: bool,
    /// Whether the show paused it: a seek of a paused player stays paused.
    paused: bool,
    /// Whether its file's end was reported, so it is reported once until it plays again.
    ended: bool,
}

struct Worker {
    /// The private folder the files go to, made at the first file.
    folder: Option<TempDir>,
    players: BTreeMap<PlayerId, Player>,
    /// The camera feeds shown, by slide and shape, and the name of the movie recording that
    /// shows them.
    cameras: BTreeMap<(usize, String), ()>,
    recording: Option<String>,
    ended: Arc<Mutex<Vec<PlayerId>>>,
    /// The players whose document the person closed, which the viewer takes.
    closed: Arc<Mutex<Vec<PlayerId>>>,
    /// The lengths of the files opened, which the viewer takes.
    lengths: Arc<Mutex<Vec<(PlayerId, f64)>>>,
    /// Set when the window should take the keyboard back from the player.
    focus: Arc<AtomicBool>,
    /// The files written so far, which numbers the next.
    files: u64,
}

impl Worker {
    fn run(mut self, rx: &Receiver<HostCommand>) {
        loop {
            match rx.recv_timeout(POLL) {
                Ok(command) => self.command(command),
                Err(RecvTimeoutError::Timeout) => self.poll(),
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        let ids: Vec<PlayerId> = self.players.keys().cloned().collect();
        for id in ids {
            self.stop(&id);
        }
        if let Some(name) = self.recording.take() {
            let _ = quicktime(&close_recording(&name));
        }
        if let Some(folder) = self.folder.take()
            && let Err(e) = folder.close()
        {
            log::warn!("media: the media folder was not removed: {e}");
        }
    }

    /// The file a player plays for `file`, written into the private folder (whether it is this
    /// host's copy): a deck file's bytes, or a copy of a linked file, each named for the format
    /// its bytes are; a file that is no sound or video is refused.
    fn write(&mut self, file: &MediaFile) -> io::Result<(PathBuf, bool)> {
        match file {
            MediaFile::Bytes { name, bytes } => {
                let ext = format_of(bytes).ok_or_else(|| not_media(name))?;
                let (path, mut out) = self.new_file(ext)?;
                out.write_all(bytes)?;
                Ok((path, true))
            }
            MediaFile::Path(source) => {
                // A copy of its own, so this player is told apart from another of the same file.
                let mut input = File::open(source)?;
                let mut head = [0u8; HEAD];
                let read = read_head(&mut input, &mut head)?;
                let ext =
                    format_of(&head[..read]).ok_or_else(|| not_media(&source.to_string_lossy()))?;
                let (path, mut out) = self.new_file(ext)?;
                out.write_all(&head[..read])?;
                io::copy(&mut input, &mut out)?;
                Ok((path, true))
            }
            MediaFile::Web(address) => Err(not_media(address.as_str())),
        }
    }

    /// The private folder of this host, made the first time.
    fn folder(&mut self) -> io::Result<PathBuf> {
        if let Some(folder) = &self.folder {
            return Ok(folder.path().to_path_buf());
        }
        let folder = private_folder()?;
        let path = folder.path().to_path_buf();
        self.folder = Some(folder);
        Ok(path)
    }

    /// A new file of the folder for a medium of format `ext`, named after the folder and the
    /// next number: QuickTime Player tells its documents apart by name alone, and no other
    /// host's folder has this name.
    fn new_file(&mut self, ext: &str) -> io::Result<(PathBuf, File)> {
        let folder = self.folder()?;
        self.files += 1;
        let stem = folder.file_name().map_or_else(
            || "slideglance-media".to_owned(),
            |n| n.to_string_lossy().into_owned(),
        );
        let path = folder.join(format!("{stem}-{}.{ext}", self.files));
        let file = create_new(&path)?;
        Ok((path, file))
    }

    fn command(&mut self, command: HostCommand) {
        let result = match command {
            HostCommand::Start {
                id,
                file,
                kind,
                from,
                gain,
                looped,
                full_screen: _,
                captions: _,
            } => self.start(id, &file, kind, from, gain, looped),
            HostCommand::Pause { id, at } => {
                self.mark(&id, true);
                self.on(&id, |f| pause_script(f, at))
            }
            HostCommand::Resume { id, from } => {
                self.mark(&id, false);
                self.on(&id, |f| resume_script(f, from))
            }
            HostCommand::Seek { id, to } => {
                // A player not paused plays on from the point, also after it stopped at its
                // file's end (a repeat of its span).
                let paused = self.players.get(&id).is_some_and(|p| p.paused);
                if let Some(p) = self.players.get_mut(&id) {
                    p.ended = false;
                }
                self.on(&id, |f| seek_script(f, to, !paused))
            }
            HostCommand::Gain { id, gain } => self.on(&id, |f| gain_script(f, gain)),
            HostCommand::Stop { id } => {
                self.stop(&id);
                Ok(())
            }
            HostCommand::Place { id, rect, origin } => match rect {
                Some(rect) => {
                    let origin = origin.unwrap_or(Pos2::ZERO);
                    self.on(&id, |f| place_script(f, rect.translate(origin.to_vec2())))
                }
                None => Ok(()),
            },
            HostCommand::Camera {
                slide,
                spid,
                rect,
                origin,
            } => self.camera(
                slide,
                spid,
                rect.map(|r| r.translate(origin.unwrap_or(Pos2::ZERO).to_vec2())),
            ),
        };
        if let Err(e) = result {
            log::warn!("media: {e}");
        }
    }

    fn start(
        &mut self,
        id: PlayerId,
        file: &MediaFile,
        kind: MediaKind,
        from: f64,
        gain: f64,
        looped: bool,
    ) -> io::Result<()> {
        self.stop(&id);
        if let MediaFile::Web(address) = file {
            return open_address(address);
        }
        let (path, copy) = self.write(file)?;
        if !cfg!(target_os = "macos") {
            self.players.insert(
                id,
                Player {
                    file: path.clone(),
                    copy,
                    looped,
                    video: kind == MediaKind::Video,
                    paused: false,
                    ended: false,
                },
            );
            return open_in_system(&path);
        }
        let length = quicktime(&start_script(&path, kind, from, gain, looped))?;
        if let Ok(seconds) = length.trim().replace(',', ".").parse::<f64>() {
            self.lengths
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push((id.clone(), seconds * 1000.0));
        }
        // A sound shows nothing: the show keeps the keyboard.
        if kind == MediaKind::Audio {
            self.focus.store(true, Ordering::Relaxed);
        }
        self.players.insert(
            id,
            Player {
                file: path,
                copy,
                looped,
                video: kind == MediaKind::Video,
                paused: false,
                ended: false,
            },
        );
        Ok(())
    }

    /// Records whether the show paused `id`'s player; either way it plays from its point again.
    fn mark(&mut self, id: &PlayerId, paused: bool) {
        if let Some(p) = self.players.get_mut(id) {
            p.paused = paused;
            p.ended = false;
        }
    }

    /// Runs the script `script` makes for the file of `id`'s player.
    fn on(&self, id: &PlayerId, script: impl FnOnce(&Path) -> String) -> io::Result<()> {
        if !cfg!(target_os = "macos") {
            return Ok(());
        }
        let Some(player) = self.players.get(id) else {
            return Ok(());
        };
        quicktime(&script(&player.file)).map(drop)
    }

    fn stop(&mut self, id: &PlayerId) {
        let Some(player) = self.players.remove(id) else {
            return;
        };
        if cfg!(target_os = "macos")
            && let Err(e) = quicktime(&stop_script(&player.file))
        {
            log::warn!("media: {e}");
        }
        if player.copy {
            let _ = fs::remove_file(&player.file);
        }
        if player.video {
            self.focus.store(true, Ordering::Relaxed);
        }
    }

    fn camera(&mut self, slide: usize, spid: String, rect: Option<Rect>) -> io::Result<()> {
        if !cfg!(target_os = "macos") {
            return Ok(());
        }
        let key = (slide, spid);
        match rect {
            Some(rect) => {
                self.cameras.insert(key, ());
                let name = match &self.recording {
                    Some(name) => name.clone(),
                    None => {
                        let name = quicktime("name of (new movie recording)")?
                            .trim()
                            .to_owned();
                        self.recording = Some(name.clone());
                        name
                    }
                };
                quicktime(&camera_script(&name, rect)).map(drop)
            }
            None => {
                self.cameras.remove(&key);
                match (self.cameras.is_empty(), self.recording.take()) {
                    (true, Some(name)) => quicktime(&close_recording(&name)).map(drop),
                    (_, name) => {
                        self.recording = name;
                        Ok(())
                    }
                }
            }
        }
    }

    /// Asks the player about each media: whether it ended (it is not playing at the end of its file
    /// and does not repeat) and whether the person closed its document, which the viewer takes as
    /// the media stopped.
    fn poll(&mut self) {
        if !cfg!(target_os = "macos") || self.players.is_empty() {
            return;
        }
        let watched: Vec<(PlayerId, PathBuf, bool)> = self
            .players
            .iter()
            .filter(|(_, p)| !p.ended)
            .map(|(id, p)| (id.clone(), p.file.clone(), !p.looped && !p.paused))
            .collect();
        for (id, file, at_end) in watched {
            let answer = match quicktime(&ended_script(&file, at_end)) {
                Ok(answer) => Answer::of(&answer),
                Err(e) => {
                    log::warn!("media: {e}");
                    continue;
                }
            };
            // The show decides what the end means: a stop, or a repeat it seeks back for.
            let tell = match answer {
                Answer::Ended => &self.ended,
                Answer::Gone => &self.closed,
                Answer::Playing => continue,
            };
            tell.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(id.clone());
            if let Some(p) = self.players.get_mut(&id) {
                p.ended = true;
            }
        }
    }
}

/// How many first bytes [`format_of`] reads.
const HEAD: usize = 16;

/// The extension of the sound or video format `bytes` start with, from a fixed list: MPEG-4 and
/// QuickTime (`ftyp`), MP3 (an ID3 tag or an MPEG audio frame), AAC (ADTS), WAV, AVI, AIFF,
/// Windows Media (ASF) and WebM (Matroska); `None` for anything else.
fn format_of(bytes: &[u8]) -> Option<&'static str> {
    let at = |from: usize, sig: &[u8]| bytes.get(from..from + sig.len()) == Some(sig);
    if at(4, b"ftyp") {
        return Some(match bytes.get(8..12) {
            Some(b"qt  ") => "mov",
            Some(b"M4A ") | Some(b"M4B ") => "m4a",
            Some(b"M4V ") => "m4v",
            _ => "mp4",
        });
    }
    if at(0, b"RIFF") && at(8, b"WAVE") {
        return Some("wav");
    }
    if at(0, b"RIFF") && at(8, b"AVI ") {
        return Some("avi");
    }
    if at(0, b"FORM") && (at(8, b"AIFF") || at(8, b"AIFC")) {
        return Some("aiff");
    }
    if at(0, &[0x30, 0x26, 0xB2, 0x75, 0x8E, 0x66, 0xCF, 0x11]) {
        return Some("wmv");
    }
    if at(0, &[0x1A, 0x45, 0xDF, 0xA3]) {
        return Some("webm");
    }
    if at(0, b"ID3") {
        return Some("mp3");
    }
    match bytes {
        // ADTS: the sync word and layer 0.
        [0xFF, b, ..] if b & 0xF6 == 0xF0 => Some("aac"),
        // An MPEG audio frame: the sync word and a layer other than the reserved one.
        [0xFF, b, ..] if b & 0xE0 == 0xE0 && b & 0x06 != 0 => Some("mp3"),
        _ => None,
    }
}

/// Reads up to `head.len()` first bytes of `input`; how many it read.
fn read_head(input: &mut File, head: &mut [u8]) -> io::Result<usize> {
    let mut read = 0;
    while read < head.len() {
        match input.read(&mut head[read..])? {
            0 => break,
            n => read += n,
        }
    }
    Ok(read)
}

/// The error for a file that is no sound or video this host plays.
fn not_media(name: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("{name} is not a sound or video file"),
    )
}

/// A folder under the system's temporary folder with a name no one can guess, made new (never
/// an existing folder, so it is this user's) and, on Unix, open to this user alone: its mode is
/// checked after it is made.
fn private_folder() -> io::Result<TempDir> {
    let mut builder = tempfile::Builder::new();
    builder.prefix("slideglance-media-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(fs::Permissions::from_mode(0o700));
    }
    let folder = builder.tempdir()?;
    let meta = fs::symlink_metadata(folder.path())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if !meta.is_dir() || meta.permissions().mode() & 0o077 != 0 {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "the media folder is open to other users",
            ));
        }
    }
    #[cfg(not(unix))]
    if !meta.is_dir() {
        return Err(io::Error::other("the media folder is not a folder"));
    }
    Ok(folder)
}

/// `path` created new and written by this user alone; an existing file or a symbolic link there
/// is an error, never followed.
fn create_new(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

/// `text` as an AppleScript string literal.
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The name QuickTime Player gives the document playing `file`, and its window: the file's name.
fn document_name(file: &Path) -> String {
    file.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The QuickTime Player document playing `file`, as an AppleScript reference.
fn document(file: &Path) -> String {
    format!(
        "(first document whose name is {})",
        quoted(&document_name(file))
    )
}

/// Seconds, as AppleScript reads a real.
fn seconds(ms: f64) -> String {
    format!("{:.3}", ms.max(0.0) / 1000.0)
}

fn start_script(file: &Path, kind: MediaKind, from: f64, gain: f64, looped: bool) -> String {
    let mut lines = vec![
        format!(
            "set d to open POSIX file {}",
            quoted(&file.to_string_lossy())
        ),
        format!("set current time of d to {}", seconds(from)),
        format!("set audio volume of d to {:.3}", gain.clamp(0.0, 1.0)),
        format!("set looping of d to {looped}"),
    ];
    // A video plays over the whole screen, which the show's full-screen space leaves to it;
    // `p:video@fullScrn` asks the same.
    if kind == MediaKind::Video {
        lines.push("set presenting of d to true".into());
    }
    lines.push("play d".into());
    if kind == MediaKind::Audio {
        // A sound shows no picture: its window stays out of the way. QuickTime Player finds a
        // document's window by its name; a window it cannot fold leaves the sound playing.
        lines.push(
            "try\nset miniaturized of (first window whose name is (name of d)) to true\nend try"
                .into(),
        );
    }
    // The file's length, in seconds, for the show's clock.
    lines.push("return duration of d".into());
    lines.join("\n")
}

fn pause_script(file: &Path, at: f64) -> String {
    let d = document(file);
    format!("pause {d}\nset current time of {d} to {}", seconds(at))
}

fn resume_script(file: &Path, from: f64) -> String {
    let d = document(file);
    format!("set current time of {d} to {}\nplay {d}", seconds(from))
}

fn seek_script(file: &Path, to: f64, play: bool) -> String {
    let d = document(file);
    let moved = format!("set current time of {d} to {}", seconds(to));
    match play {
        true => format!("{moved}\nplay {d}"),
        false => moved,
    }
}

fn gain_script(file: &Path, gain: f64) -> String {
    format!(
        "set audio volume of {} to {:.3}",
        document(file),
        gain.clamp(0.0, 1.0)
    )
}

fn stop_script(file: &Path) -> String {
    let d = document(file);
    format!("if exists {d} then close {d} saving no")
}

/// What QuickTime Player answers for `file`'s document: `gone` when the document is not there (the
/// person closed it), else, when `at_end` asks (the media neither repeats nor is paused), whether it
/// stopped at the end of its file, `true` or `false`.
fn ended_script(file: &Path, at_end: bool) -> String {
    let d = document(file);
    let end = match at_end {
        true => {
            format!("(not playing of {d}) and (current time of {d}) >= (duration of {d}) - 0.05")
        }
        false => "false".to_owned(),
    };
    format!("if exists {d} then\nreturn {end}\nend if\nreturn \"gone\"")
}

/// What [`ended_script`] answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    /// The document stopped at the end of its file.
    Ended,
    /// The document is not there: the person closed it.
    Gone,
    /// The document is there and plays on.
    Playing,
}

impl Answer {
    fn of(answer: &str) -> Self {
        match answer.trim() {
            "true" => Answer::Ended,
            "gone" => Answer::Gone,
            _ => Answer::Playing,
        }
    }
}

/// AppleScript's window bounds of `rect`: left, top, right, bottom in screen points.
fn bounds(rect: Rect) -> String {
    format!(
        "{{{}, {}, {}, {}}}",
        rect.left().round() as i64,
        rect.top().round() as i64,
        rect.right().round() as i64,
        rect.bottom().round() as i64
    )
}

fn place_script(file: &Path, rect: Rect) -> String {
    let d = document(file);
    format!(
        "if exists {d} then set bounds of (first window whose name is {}) to {}",
        quoted(&document_name(file)),
        bounds(rect)
    )
}

fn camera_script(name: &str, rect: Rect) -> String {
    format!(
        "set bounds of (first window whose name is {}) to {}",
        quoted(name),
        bounds(rect)
    )
}

fn close_recording(name: &str) -> String {
    let d = format!("(first document whose name is {})", quoted(name));
    format!("if exists {d} then close {d} saving no")
}

/// Runs `script` in QuickTime Player; its answer.
fn quicktime(script: &str) -> io::Result<String> {
    let full = format!("tell application \"QuickTime Player\"\n{script}\nend tell");
    let out = Command::new("osascript").arg("-e").arg(full).output()?;
    if !out.status.success() {
        // The script is named so that the log says which command failed.
        return Err(io::Error::other(format!(
            "{} (script: {})",
            String::from_utf8_lossy(&out.stderr).trim(),
            script.replace('\n', "; ")
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Opens an online video's `address` with the system's URL opener API (`ShellExecuteW` on
/// Windows, `open` on macOS, `xdg-open` elsewhere): the address is its one argument and no
/// command line is built from it. [`WebAddress::parse`] already parsed and wrote it out again,
/// so it is a plain `http` or `https` URL with no user information, white space, control
/// character or backslash.
fn open_address(address: &WebAddress) -> io::Result<()> {
    opener::open(address.as_str()).map_err(io::Error::other)
}

/// Opens `target` in the app the system gives its kind: a sound or video file of the host's
/// folder, named for its format by [`format_of`]. The path is the one argument of the system's
/// opener (`ShellExecuteW` on Windows), never part of a command line.
fn open_in_system(target: &Path) -> io::Result<()> {
    opener::open(target).map_err(io::Error::other)
}

#[cfg(test)]
mod tests {
    use eframe::egui::pos2;

    use super::*;

    impl Worker {
        /// A worker no thread runs, for the file handling alone.
        fn detached() -> Self {
            Worker {
                folder: None,
                players: BTreeMap::new(),
                cameras: BTreeMap::new(),
                recording: None,
                ended: Arc::default(),
                closed: Arc::default(),
                lengths: Arc::default(),
                focus: Arc::default(),
                files: 0,
            }
        }
    }

    #[test]
    fn a_script_string_is_escaped() {
        assert_eq!(quoted(r#"a"b\c"#), r#""a\"b\\c""#);
    }

    #[test]
    fn a_file_is_named_for_the_format_its_bytes_are_and_other_bytes_are_refused() {
        let mp4 = [
            0, 0, 0, 0x18, b'f', b't', b'y', b'p', b'i', b's', b'o', b'm',
        ];
        assert_eq!(format_of(&mp4), Some("mp4"));
        assert_eq!(format_of(b"\0\0\0\x14ftypqt  "), Some("mov"));
        assert_eq!(format_of(b"RIFF\0\0\0\0WAVEfmt "), Some("wav"));
        assert_eq!(format_of(b"ID3\x04\0"), Some("mp3"));
        assert_eq!(format_of(&[0xFF, 0xFB, 0x90, 0x00]), Some("mp3"));
        assert_eq!(format_of(&[0xFF, 0xF1, 0x50, 0x80]), Some("aac"));
        // A script, an executable and an archive a deck might embed under a media name.
        assert_eq!(format_of(b"#!/bin/sh\nopen -a Calculator\n"), None);
        assert_eq!(format_of(&[0xCF, 0xFA, 0xED, 0xFE, 7, 0, 0, 1]), None);
        assert_eq!(format_of(b"PK\x03\x04\x14\0"), None);
        assert_eq!(format_of(b"MZ\x90\0"), None);
        assert_eq!(format_of(b""), None);
    }

    #[test]
    fn a_deck_file_that_is_no_media_is_not_written_and_one_that_is_goes_to_a_private_folder() {
        let mut worker = Worker::detached();
        let script = MediaFile::Bytes {
            name: "clip.command".into(),
            bytes: Arc::from(&b"#!/bin/sh\necho owned\n"[..]),
        };
        let refused = worker.write(&script).expect_err("not media");
        assert_eq!(refused.kind(), io::ErrorKind::InvalidData);
        assert!(worker.folder.is_none(), "nothing was written");
        let clip = MediaFile::Bytes {
            name: "clip.command".into(),
            bytes: Arc::from(&b"\0\0\0\x18ftypisom\0\0\0\0"[..]),
        };
        let (path, _) = worker.write(&clip).expect("written");
        assert_eq!(
            path.extension().and_then(|e| e.to_str()),
            Some("mp4"),
            "{path:?}"
        );
        let folder = path.parent().expect("a folder");
        let name = folder.file_name().and_then(|n| n.to_str()).unwrap_or("");
        assert_eq!(
            path.file_name().and_then(|n| n.to_str()),
            Some(format!("{name}-1.mp4").as_str()),
            "named after its folder, so no other host's player has its name"
        );
        assert!(
            name.starts_with("slideglance-media-")
                && name != format!("slideglance-media-{}", std::process::id())
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(folder).expect("folder").permissions().mode() & 0o777;
            assert_eq!(mode, 0o700, "the folder is this user's alone");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_file_is_created_new_and_a_symbolic_link_in_its_place_is_not_followed() {
        let dir = private_folder().expect("folder");
        let victim = dir.path().join("victim");
        fs::write(&victim, b"keep").expect("written");
        let planted = dir.path().join("1.mp4");
        std::os::unix::fs::symlink(&victim, &planted).expect("linked");
        let err = create_new(&planted).expect_err("not followed");
        assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&victim).expect("read"), b"keep");
    }

    #[test]
    fn the_start_script_sets_the_point_volume_and_loop_before_it_plays() {
        let s = start_script(
            Path::new("/tmp/1-a.mp4"),
            MediaKind::Video,
            1500.0,
            0.8,
            true,
        );
        assert!(s.contains("set current time of d to 1.500"), "{s}");
        assert!(s.contains("set audio volume of d to 0.800"), "{s}");
        assert!(s.contains("set looping of d to true"), "{s}");
        assert!(s.contains("set presenting of d to true"), "{s}");
        assert!(s.contains("play d"), "{s}");
        assert!(s.ends_with("return duration of d"), "{s}");
        assert_eq!(
            bounds(Rect::from_min_max(pos2(10.4, 20.6), pos2(110.0, 220.0))),
            "{10, 21, 110, 220}"
        );
    }

    /// A sound plays before its window is folded, and a window QuickTime Player cannot find
    /// does not keep it from playing (QuickTime Player does not compare a window's document).
    #[test]
    fn a_sound_plays_before_its_window_is_folded_and_a_fold_that_fails_is_passed_over() {
        let s = start_script(Path::new("/tmp/1.wav"), MediaKind::Audio, 0.0, 1.0, false);
        let play = s.find("play d").expect("plays");
        let fold = s.find("set miniaturized").expect("folds");
        assert!(play < fold, "{s}");
        assert!(
            s.contains("try\nset miniaturized of (first window whose name is (name of d))"),
            "{s}"
        );
        assert!(!s.contains("whose document is"), "{s}");
    }

    /// QuickTime Player does not compare a window's document: a script that asks for a window
    /// `whose document is` a document stops with error -1700, and one that asks for a window
    /// `whose name is (name of` the document stops with -10008, so a window is found by its
    /// name written out, which is its document's.
    #[test]
    fn a_video_is_placed_by_its_windows_name_not_its_document() {
        let s = place_script(
            Path::new("/tmp/1.mp4"),
            Rect::from_min_max(pos2(10.0, 20.0), pos2(110.0, 220.0)),
        );
        assert!(
            s.contains(
                "set bounds of (first window whose name is \"1.mp4\") to {10, 20, 110, 220}"
            ),
            "{s}"
        );
        assert!(!s.contains("whose document is"), "{s}");
    }

    /// A player the person closed in QuickTime Player is told apart from one that ended, whether
    /// the media repeats, is paused or plays on; a document that is there is asked about its end
    /// only when the media neither repeats nor is paused.
    #[test]
    fn a_player_the_person_closed_is_told_apart_from_one_that_ended() {
        let file = Path::new("/tmp/1.mp4");
        for at_end in [true, false] {
            let s = ended_script(file, at_end);
            assert!(s.ends_with("return \"gone\""), "{s}");
        }
        assert!(ended_script(file, true).contains("duration of"));
        assert!(!ended_script(file, false).contains("duration of"));
        assert_eq!(Answer::of("gone\n"), Answer::Gone);
        assert_eq!(Answer::of("true\n"), Answer::Ended);
        assert_eq!(Answer::of("false\n"), Answer::Playing);
        assert_eq!(Answer::of(""), Answer::Playing);
    }

    #[test]
    fn a_seek_plays_on_unless_the_player_is_paused() {
        let file = Path::new("/tmp/1.mp4");
        assert!(
            seek_script(file, 250.0, true)
                .ends_with("play (first document whose name is \"1.mp4\")"),
            "{}",
            seek_script(file, 250.0, true)
        );
        assert!(!seek_script(file, 250.0, false).contains("play"));
    }
}
