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
//! when the host is dropped. The commands run in order on a thread of their own, so a slow
//! player never holds a frame. The thread asks QuickTime Player every half second which of its
//! players ended.
//!
//! Bound: one file a media playing, removed when it stops; the players the show started, let go
//! when they stop or the show ends.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use eframe::egui::{Pos2, Rect};
use slideglance_viewer::media::{HostCommand, MediaFile, MediaHost, MediaKind, PlayerId};

/// How often the thread asks the player which media ended.
const POLL: Duration = Duration::from_millis(500);

/// The media host of one window.
pub struct Media {
    jobs: Mutex<Sender<HostCommand>>,
    ended: Arc<Mutex<Vec<PlayerId>>>,
    lengths: Arc<Mutex<Vec<(PlayerId, f64)>>>,
    focus: Arc<AtomicBool>,
}

impl Media {
    /// A host whose files go to a new folder under the system's temporary folder.
    #[must_use]
    pub fn new() -> Self {
        let (jobs, rx) = mpsc::channel();
        let ended = Arc::new(Mutex::new(Vec::new()));
        let lengths = Arc::new(Mutex::new(Vec::new()));
        let focus = Arc::new(AtomicBool::new(false));
        let folder = std::env::temp_dir().join(format!("slideglance-media-{}", std::process::id()));
        let worker = Worker {
            folder,
            players: BTreeMap::new(),
            cameras: BTreeMap::new(),
            recording: None,
            ended: Arc::clone(&ended),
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
}

struct Worker {
    folder: PathBuf,
    players: BTreeMap<PlayerId, Player>,
    /// The camera feeds shown, by slide and shape, and the name of the movie recording that
    /// shows them.
    cameras: BTreeMap<(usize, String), ()>,
    recording: Option<String>,
    ended: Arc<Mutex<Vec<PlayerId>>>,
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
        let _ = fs::remove_dir_all(&self.folder);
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
            HostCommand::Pause { id, at } => self.on(&id, |f| pause_script(f, at)),
            HostCommand::Resume { id, from } => self.on(&id, |f| resume_script(f, from)),
            HostCommand::Seek { id, to } => self.on(&id, |f| seek_script(f, to)),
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
        let (path, copy) = match file {
            MediaFile::Bytes { name, bytes } => {
                fs::create_dir_all(&self.folder)?;
                self.files += 1;
                let path = self
                    .folder
                    .join(format!("{}-{}", self.files, safe_name(name)));
                fs::write(&path, bytes)?;
                (path, true)
            }
            MediaFile::Path(path) => {
                // A link of its own, so this player is told apart from another of the same
                // file; a copy where the folder is on another disk.
                fs::create_dir_all(&self.folder)?;
                self.files += 1;
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let own = self
                    .folder
                    .join(format!("{}-{}", self.files, safe_name(&name)));
                if fs::hard_link(path, &own).is_err() {
                    fs::copy(path, &own)?;
                }
                (own, true)
            }
            MediaFile::Web(url) => return open_in_system(Path::new(url)),
        };
        if !cfg!(target_os = "macos") {
            self.players.insert(
                id,
                Player {
                    file: path.clone(),
                    copy,
                    looped,
                    video: kind == MediaKind::Video,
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
            },
        );
        Ok(())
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

    /// Asks the player which media ended: a player that is not playing at the end of its file
    /// and does not repeat.
    fn poll(&mut self) {
        if !cfg!(target_os = "macos") || self.players.is_empty() {
            return;
        }
        let watched: Vec<(PlayerId, PathBuf)> = self
            .players
            .iter()
            .filter(|(_, p)| !p.looped)
            .map(|(id, p)| (id.clone(), p.file.clone()))
            .collect();
        for (id, file) in watched {
            match quicktime(&ended_script(&file)) {
                Ok(answer) if answer.trim() == "true" => {
                    self.ended
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push(id.clone());
                    self.stop(&id);
                }
                Ok(_) => {}
                Err(e) => log::warn!("media: {e}"),
            }
        }
    }
}

/// `name` with only the characters a file name keeps everywhere.
fn safe_name(name: &str) -> String {
    let kept: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if kept.is_empty() {
        "media".to_owned()
    } else {
        kept
    }
}

/// `text` as an AppleScript string literal.
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The QuickTime Player document playing `file`, as an AppleScript reference.
fn document(file: &Path) -> String {
    format!(
        "(first document whose path is {})",
        quoted(&file.to_string_lossy())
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
    if kind == MediaKind::Audio {
        // A sound shows no picture: its window stays out of the way.
        lines.push("set miniaturized of (first window whose document is d) to true".into());
    }
    lines.push("play d".into());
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

fn seek_script(file: &Path, to: f64) -> String {
    format!("set current time of {} to {}", document(file), seconds(to))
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

fn ended_script(file: &Path) -> String {
    let d = document(file);
    format!(
        "if exists {d} then\nreturn (not playing of {d}) and (current time of {d}) >= (duration of {d}) - 0.05\nend if\nreturn false"
    )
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
        "if exists {d} then set bounds of (first window whose document is {d}) to {}",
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
        return Err(io::Error::other(
            String::from_utf8_lossy(&out.stderr).trim().to_owned(),
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Opens `target` in the app the system gives its kind, or a web address in the browser.
fn open_in_system(target: &Path) -> io::Result<()> {
    let program = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(target_os = "windows") {
        "explorer.exe"
    } else {
        "xdg-open"
    };
    Command::new(program).arg(target).spawn().map(drop)
}

#[cfg(test)]
mod tests {
    use eframe::egui::pos2;

    use super::*;

    #[test]
    fn a_file_name_keeps_only_safe_characters_and_a_script_string_is_escaped() {
        assert_eq!(safe_name("clip one.mp4"), "clip_one.mp4");
        assert_eq!(safe_name("../x"), ".._x");
        assert_eq!(safe_name(""), "media");
        assert_eq!(quoted(r#"a"b\c"#), r#""a\"b\\c""#);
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
        assert!(s.contains("play d\nreturn duration of d"), "{s}");
        assert_eq!(
            bounds(Rect::from_min_max(pos2(10.4, 20.6), pos2(110.0, 220.0))),
            "{10, 21, 110, 220}"
        );
    }
}
