//! The desktop's media host (viewer.md 「보기」 미디어, decision D4): the show's video and sound
//! play in the system's player. On macOS that is QuickTime Player, driven through its scripting
//! interface (`osascript`), so the show's commands reach it: play from a point, pause, resume,
//! move, the volume, stop and the loop. A video plays over the whole of the audience's display:
//! with one display the show stands in a full-screen space of its own, where no window of another
//! app can stand over the slide, so the player's own full screen is the one place the audience
//! sees it. The player fills the display its window stands on, so with the show on a display of
//! its own the player's window is moved there first; when the displays are swapped, the video's file
//! is closed and opened anew on the other one, from the point it reached. A video taken out of the
//! player's full screen (Esc there) is stopped, so the audience sees the slide again, and the window
//! takes the keyboard back. With one display the player keeps the keyboard until then, since the
//! system would leave its full-screen space for the window's, and the video hides the show's window,
//! whose show runs its frames all the same (`show_media_frame`); with the presenter view on another
//! display the window takes the keyboard back as soon as the player has come to the front for its
//! full screen ([`Keyboard`]): the player in front would lay its menu bar over the view's controls.
//! A sound's window is folded away. The player says that it plays before the point moves, up to half a
//! second later where it folds a window meanwhile, so the show is told that a media began once its
//! point has moved ([`moves`]) and gives it its whole length from then on. The keyboard is taken back
//! from the player alone: an app the person went to while a video plays stays in front when the video
//! is over. When the person quits the player, the system puts this app in front with the show's
//! full-screen space out of sight, a moment after the player is gone; its key window is then brought to
//! the front, which brings its space there ([`Behind`]).
//! A cameo's live feed is a new movie recording whose window
//! is put over the cameo's place, for a show in a window. On Windows and Linux the file opens in the
//! app the system gives its kind, and the show's later commands do not reach that app.
//!
//! A file of the deck is written to a folder of this process under the system's temporary
//! folder, one name each time it is opened, so each player is told apart by its path; the players of
//! one file have names of their own for one copy of it. The folder is removed when the host is dropped,
//! or the app ends ([`end_players`]). It has a name no one can guess and is readable by this user
//! alone, each file in it is created new (an existing file or a symbolic link there is never
//! followed), and a file's extension comes from what its first bytes say it is, from a fixed list of
//! sound and video formats; bytes that are none of them are not written, and nothing but a sound or a
//! video is ever handed to the system to open. The commands run in order on a thread of their own, so
//! a slow player never holds a frame. The thread asks QuickTime Player every half second which of its
//! players ended. A player the person quits is over for the show, and nothing starts it again but the
//! next video or sound: the question and the close are events sent to its process ([`to_player`]),
//! since the system's scripting opens an app that quits with an event under way, and every other
//! command asks first whether it runs ([`if_running`]).
//!
//! Bound: one copy of a file playing, removed when the last player of it stops; the players the show
//! started, let go when they stop, the show ends or the app does.

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui::{Pos2, Rect};
#[cfg(target_os = "macos")]
use objc2::MainThreadMarker;
#[cfg(target_os = "macos")]
use objc2_app_kit::NSApplication;
use tempfile::TempDir;
use typeslides_viewer::media::{HostCommand, MediaFile, MediaHost, MediaKind, PlayerId};
use typeslides_viewer::presenter::SystemDisplays;

/// How often the thread asks the player which media ended.
const POLL: Duration = Duration::from_millis(500);

/// How long the end of the app waits for the player to close what the show opened in it.
const ENDING: Duration = Duration::from_secs(5);

/// What the player's thread is given to do.
enum Job {
    Command(HostCommand),
    /// Close every player and end the thread.
    End,
}

/// A player thread that runs: where it takes its end from, and the channel it lets go as it ends.
struct Running {
    jobs: Sender<Job>,
    done: Receiver<()>,
}

/// The player threads of the app's windows. One is let go here when the next window opens.
static RUNNING: Mutex<Vec<Running>> = Mutex::new(Vec::new());

/// Closes what the shows of every window still have open in the system's player, as the app ends:
/// the player is another app and would play on. Waits [`ENDING`] at most.
pub fn end_players() {
    let running = std::mem::take(&mut *RUNNING.lock().unwrap_or_else(PoisonError::into_inner));
    for thread in &running {
        // A thread that has ended has closed its players.
        let _ = thread.jobs.send(Job::End);
    }
    let until = Instant::now() + ENDING;
    for thread in &running {
        let left = until.saturating_duration_since(Instant::now());
        if thread.done.recv_timeout(left) == Err(RecvTimeoutError::Timeout) {
            log::warn!("media: the player did not close within {ENDING:?}");
        }
    }
}

/// The media host of one window.
pub struct Media {
    jobs: Mutex<Sender<Job>>,
    ended: Arc<Mutex<Vec<PlayerId>>>,
    closed: Arc<Mutex<Vec<PlayerId>>>,
    lengths: Arc<Mutex<Vec<(PlayerId, f64)>>>,
    began: Arc<Mutex<Vec<PlayerId>>>,
    focus: Arc<AtomicBool>,
    closed_behind: Arc<Mutex<Behind>>,
    /// How many players the thread is yet to close.
    closing: Arc<AtomicUsize>,
}

impl Media {
    /// A host whose files go to a new folder under the system's temporary folder.
    #[must_use]
    pub fn new() -> Self {
        let (jobs, rx) = mpsc::channel();
        let ended = Arc::new(Mutex::new(Vec::new()));
        let closed = Arc::new(Mutex::new(Vec::new()));
        let lengths = Arc::new(Mutex::new(Vec::new()));
        let began = Arc::new(Mutex::new(Vec::new()));
        let focus = Arc::new(AtomicBool::new(false));
        let closed_behind = Arc::new(Mutex::new(Behind::default()));
        let closing = Arc::new(AtomicUsize::new(0));
        let worker = Worker {
            folder: None,
            players: BTreeMap::new(),
            cameras: BTreeMap::new(),
            recording: None,
            ended: Arc::clone(&ended),
            closed: Arc::clone(&closed),
            lengths: Arc::clone(&lengths),
            began: Arc::clone(&began),
            focus: Arc::clone(&focus),
            closed_behind: Arc::clone(&closed_behind),
            closing: Arc::clone(&closing),
            files: 0,
        };
        let (running, done) = mpsc::channel();
        let spawned = thread::Builder::new()
            .name("typeslides-media".into())
            .spawn(move || {
                worker.run(&rx);
                drop(rx);
                drop(running);
            });
        match spawned {
            Ok(_) => {
                let mut threads = RUNNING.lock().unwrap_or_else(PoisonError::into_inner);
                threads.retain(|t| t.done.try_recv() == Err(TryRecvError::Empty));
                threads.push(Running {
                    jobs: jobs.clone(),
                    done,
                });
            }
            Err(e) => log::warn!("media: the player thread did not start: {e}"),
        }
        Media {
            jobs: Mutex::new(jobs),
            ended,
            closed,
            lengths,
            began,
            focus,
            closed_behind,
            closing,
        }
    }
}

impl Drop for Media {
    fn drop(&mut self) {
        // A thread that has ended needs no word of it.
        let _ = self
            .jobs
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner)
            .send(Job::End);
    }
}

impl MediaHost for Media {
    fn command(&self, command: HostCommand) {
        let closes = matches!(command, HostCommand::Stop { .. });
        if closes {
            self.closing.fetch_add(1, Ordering::Relaxed);
        }
        let sent = self
            .jobs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .send(Job::Command(command));
        if sent.is_err() {
            log::warn!("media: the player thread has stopped");
            if closes {
                self.closing.fetch_sub(1, Ordering::Relaxed);
            }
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

    fn hides_show(&self) -> bool {
        cfg!(target_os = "macos")
    }

    fn tells_begin(&self) -> bool {
        cfg!(target_os = "macos")
    }

    fn began(&self) -> Vec<PlayerId> {
        std::mem::take(&mut *self.began.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn wants_focus(&self) -> bool {
        let front = app_in_front();
        let mut behind = self
            .closed_behind
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let behind = behind.asks(front, Instant::now());
        // The window's own request does nothing for a window that is key already, as one in a space out
        // of sight may be.
        (self.focus.swap(false, Ordering::Relaxed) || behind) && !(front && bring_key_window())
    }

    fn closing(&self) -> bool {
        // The thread says what the window does about the keyboard before it counts the player as closed.
        self.closing.load(Ordering::Acquire) > 0
            || self.focus.load(Ordering::Relaxed)
            || self
                .closed_behind
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .waits()
    }
}

/// How long the window waits for this app to come to the front once a video was closed with the player
/// not there: the system puts it there a moment after a player that the person quit is gone. An app the
/// person went to stays in front.
const COMES_FRONT: Duration = Duration::from_secs(3);

/// A video closed with the player not in front: until when the window is brought in sight as soon as
/// this app is in front.
#[derive(Default)]
struct Behind {
    until: Option<Instant>,
}

impl Behind {
    fn closed(&mut self, now: Instant) {
        self.until = Some(now + COMES_FRONT);
    }

    fn waits(&self) -> bool {
        self.until.is_some()
    }

    /// Whether the window is to be brought in sight at `now`, this app in `front` or not: once.
    fn asks(&mut self, front: bool, now: Instant) -> bool {
        let Some(until) = self.until else {
            return false;
        };
        if front || now >= until {
            self.until = None;
        }
        front
    }
}

/// Whether this app is the one in front, whatever window of it is in sight. Asked on the main thread,
/// where the shows run.
#[cfg(target_os = "macos")]
fn app_in_front() -> bool {
    MainThreadMarker::new().is_some_and(|main| NSApplication::sharedApplication(main).isActive())
}

/// The player is another app only on macOS: the window has nothing to take back elsewhere.
#[cfg(not(target_os = "macos"))]
fn app_in_front() -> bool {
    false
}

/// Brings this app's key window to the front, and the space it stands in in sight; whether there is one.
/// Asked on the main thread, as [`app_in_front`] is.
#[cfg(target_os = "macos")]
fn bring_key_window() -> bool {
    let window =
        MainThreadMarker::new().and_then(|main| NSApplication::sharedApplication(main).keyWindow());
    if let Some(window) = &window {
        window.makeKeyAndOrderFront(None);
    }
    window.is_some()
}

#[cfg(not(target_os = "macos"))]
fn bring_key_window() -> bool {
    false
}

/// A player the thread started: the file it plays, whether it was asked to repeat and whether
/// it shows a picture.
struct Player {
    file: PathBuf,
    /// The file of the deck, or the linked one, it plays.
    source: MediaFile,
    /// Whether the file is this host's copy, removed when the player stops.
    copy: bool,
    looped: bool,
    video: bool,
    /// Whether the show paused it: a seek of a paused player stays paused.
    paused: bool,
    /// Whether its file's end was reported, so it is reported once until it plays again.
    ended: bool,
    /// Whether the player was seen to fill the display with it: out of it again is the person's
    /// doing.
    presented: bool,
    keyboard: Keyboard,
}

/// Who is to have the keyboard while a player plays. The player comes to the front by itself for its
/// full screen, a moment after its script ended, so a keyboard asked back with the script is lost
/// again: it is asked back when the player was seen in front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Keyboard {
    /// The player, which the person may work in, or which never came to the front.
    Player,
    /// The window, once the player has come to the front.
    Awaited,
    /// The window, which was asked to take it.
    Asked,
}

impl Keyboard {
    /// For a video over the display `over` the window has the keyboard; over the one the show itself
    /// stands on, taking it would put the show's space before the video's.
    fn of(kind: MediaKind, over: Option<Rect>) -> Self {
        match (kind, over) {
            (MediaKind::Video, Some(_)) => Keyboard::Awaited,
            _ => Keyboard::Player,
        }
    }

    /// What follows from the player seen in front, or not. Once the window has the keyboard the
    /// player may take it again: that is the person's click in it.
    fn seen(self, front: bool) -> Self {
        match (self, front) {
            (Keyboard::Awaited | Keyboard::Asked, true) => Keyboard::Asked,
            (Keyboard::Asked, false) => Keyboard::Player,
            (same, _) => same,
        }
    }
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
    /// The players that play since the viewer asked last.
    began: Arc<Mutex<Vec<PlayerId>>>,
    /// Set when the window should take the keyboard back from the player.
    focus: Arc<AtomicBool>,
    /// A video closed with the player not in front: the window takes the keyboard only if this app comes
    /// to the front.
    closed_behind: Arc<Mutex<Behind>>,
    /// How many players it is yet to close, which [`Media::command`] counts up.
    closing: Arc<AtomicUsize>,
    /// The files written so far, which numbers the next.
    files: u64,
}

impl Worker {
    fn run(mut self, rx: &Receiver<Job>) {
        loop {
            match rx.recv_timeout(POLL) {
                Ok(Job::Command(command)) => self.command(command),
                Err(RecvTimeoutError::Timeout) => self.poll(),
                Ok(Job::End) | Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        let ids: Vec<PlayerId> = self.players.keys().cloned().collect();
        for id in ids {
            self.stop(&id);
        }
        if let Some(name) = self.recording.take() {
            let _ = quicktime(&if_running(&close_recording(&name)));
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
        if let Some(path) = self.another_name(file) {
            return Ok((path, true));
        }
        match file {
            MediaFile::Bytes { name, bytes } => {
                let ext = format_of(bytes).ok_or_else(|| not_media(name))?;
                let (path, mut out) = self.new_file(ext)?;
                written_whole(path, out.write_all(bytes))
            }
            MediaFile::Path(source) => {
                // A copy of its own, so this player is told apart from another of the same file.
                let mut input = File::open(source)?;
                let mut head = [0u8; HEAD];
                let read = read_head(&mut input, &mut head)?;
                let ext =
                    format_of(&head[..read]).ok_or_else(|| not_media(&source.to_string_lossy()))?;
                let (path, mut out) = self.new_file(ext)?;
                let written = out
                    .write_all(&head[..read])
                    .and_then(|()| io::copy(&mut input, &mut out).map(drop));
                written_whole(path, written)
            }
            // The show follows an address on the web as the hyperlink with that address.
            MediaFile::Web(address) => Err(not_media(address.as_str())),
        }
    }

    /// A name of its own for the copy another player has of `file`, so many players of one file
    /// take the disk once; `None` where none plays it or the folder's disk has no second names.
    fn another_name(&mut self, file: &MediaFile) -> Option<PathBuf> {
        let mut players = self.players.values();
        let copy = players.find(|p| p.copy && p.source == *file)?.file.clone();
        let path = self.new_name(copy.extension()?.to_str()?).ok()?;
        fs::hard_link(&copy, &path).ok()?;
        Some(path)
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

    /// A name not used yet for a medium of format `ext`, of the folder and the next number:
    /// QuickTime Player tells its documents apart by name alone, and no other host's folder has
    /// this name.
    fn new_name(&mut self, ext: &str) -> io::Result<PathBuf> {
        let folder = self.folder()?;
        self.files += 1;
        let stem = folder.file_name().map_or_else(
            || "typeslides-media".to_owned(),
            |n| n.to_string_lossy().into_owned(),
        );
        Ok(folder.join(format!("{stem}-{}.{ext}", self.files)))
    }

    /// A new file of the folder for a medium of format `ext`.
    fn new_file(&mut self, ext: &str) -> io::Result<(PathBuf, File)> {
        let path = self.new_name(ext)?;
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
                display,
            } => {
                let how = Playing {
                    kind,
                    from,
                    gain,
                    looped,
                    over: display.and_then(SystemDisplays::bounds),
                };
                let started = self.start(id.clone(), &file, &how);
                self.tell(id, &started);
                started
            }
            HostCommand::Pause { id, at } => {
                self.mark(&id, true);
                self.on(&id, |f| pause_script(f, at))
            }
            HostCommand::Resume { id, from } => {
                self.mark(&id, false);
                let played = self.on(&id, |f| resume_script(f, from));
                self.plays_on(id);
                played
            }
            HostCommand::Seek { id, to } => {
                // A player not paused plays on from the point, also after it stopped at its
                // file's end (a repeat of its span).
                let paused = self.players.get(&id).is_some_and(|p| p.paused);
                if let Some(p) = self.players.get_mut(&id) {
                    p.ended = false;
                }
                let moved = self.on(&id, |f| seek_script(f, to, !paused));
                if !paused {
                    self.plays_on(id);
                }
                moved
            }
            HostCommand::Gain { id, gain } => self.on(&id, |f| gain_script(f, gain)),
            HostCommand::Stop { id } => {
                self.stop(&id);
                self.closing.fetch_sub(1, Ordering::Release);
                Ok(())
            }
            HostCommand::Display { id, display } => {
                let moved = match SystemDisplays::bounds(display) {
                    Some(over) => self.take_over(&id, over),
                    None => Ok(()),
                };
                self.tell(id, &moved);
                moved
            }
            // A video fills the audience's display: given the bounds of its place, the player would
            // show it that small on a black screen.
            HostCommand::Place { .. } => Ok(()),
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

    fn start(&mut self, id: PlayerId, file: &MediaFile, how: &Playing) -> io::Result<()> {
        self.stop(&id);
        let (path, copy) = self.write(file)?;
        if !cfg!(target_os = "macos") {
            self.players.insert(
                id,
                Player {
                    file: path.clone(),
                    source: file.clone(),
                    copy,
                    looped: how.looped,
                    video: how.kind == MediaKind::Video,
                    paused: false,
                    ended: false,
                    presented: false,
                    keyboard: Keyboard::Player,
                },
            );
            return open_in_system(&path);
        }
        let answer = play_in_player(&path, how).inspect_err(|_| {
            // No player holds the copy, so nothing would remove it.
            if copy {
                let _ = fs::remove_file(&path);
            }
        })?;
        let (length, front) = started(&answer);
        if let Some(seconds) = length {
            self.lengths
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push((id.clone(), seconds * 1000.0));
        }
        // A sound shows nothing: the show keeps the keyboard.
        if how.kind == MediaKind::Audio && front {
            self.focus.store(true, Ordering::Relaxed);
        }
        self.players.insert(
            id,
            Player {
                file: path,
                source: file.clone(),
                copy,
                looped: how.looped,
                video: how.kind == MediaKind::Video,
                paused: false,
                ended: false,
                presented: false,
                keyboard: Keyboard::of(how.kind, how.over),
            },
        );
        Ok(())
    }

    /// Plays the video of `id` on over `display`, opened anew there: the player puts a window that
    /// leaves its full screen back on the display it came from, whatever moved it meanwhile. The
    /// file gets another name for it, so that the document being closed is not taken for the new
    /// one.
    fn take_over(&mut self, id: &PlayerId, display: Rect) -> io::Result<()> {
        if !cfg!(target_os = "macos") {
            return Ok(());
        }
        let Some(from) = self.players.get(id).map(|p| p.file.clone()) else {
            return Ok(());
        };
        let ext = from.extension().unwrap_or_default().to_string_lossy();
        let to = self.new_name(&ext)?;
        fs::hard_link(&from, &to)?;
        let moved = quicktime(&if_running(&display_script(&from, &to, display)));
        if moved.is_err() {
            // The script may have stopped before it closed the document.
            javascript(&stop_script(&from))?;
        }
        if let Some(p) = self.players.get_mut(id) {
            p.file = to;
            p.presented = false;
            p.keyboard = Keyboard::Awaited;
        }
        fs::remove_file(&from)?;
        moved.map(drop)
    }

    /// Tells the show that `id` plays on after a pause or from another point. One that could not is
    /// not waited for either: the next question to the player finds whether it is still there.
    fn plays_on(&self, id: PlayerId) {
        self.tell(id, &Ok(()));
    }

    /// Tells the show that `id` plays, or that it does not and is over.
    fn tell(&self, id: PlayerId, played: &io::Result<()>) {
        let told = match played {
            Ok(()) => &self.began,
            Err(_) => &self.closed,
        };
        told.lock().unwrap_or_else(PoisonError::into_inner).push(id);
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
        quicktime(&if_running(&script(&player.file))).map(drop)
    }

    fn stop(&mut self, id: &PlayerId) {
        let Some(player) = self.players.get(id) else {
            return;
        };
        if cfg!(target_os = "macos") {
            let answer = javascript(&stop_script(&player.file)).map(|a| Answer::of(&a));
            if let Err(e) = &answer {
                log::warn!("media: {e}");
            }
            if player.video {
                self.video_closed(matches!(answer, Ok(Answer::Closed { front: true })));
            }
        }
        self.let_go(id);
    }

    /// What the window does about the keyboard once a video is closed: it takes it from the player that
    /// was in front, and otherwise only when the system has put this app there.
    fn video_closed(&self, front: bool) {
        if front {
            self.focus.store(true, Ordering::Relaxed);
        } else {
            self.closed_behind
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .closed(Instant::now());
        }
    }

    /// Lets go of the player of `id`, whose document is closed, and of its file.
    fn let_go(&mut self, id: &PlayerId) {
        if let Some(player) = self.players.remove(id)
            && player.copy
        {
            let _ = fs::remove_file(&player.file);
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
                quicktime(&if_running(&camera_script(&name, rect))).map(drop)
            }
            None => {
                self.cameras.remove(&key);
                match (self.cameras.is_empty(), self.recording.take()) {
                    (true, Some(name)) => quicktime(&if_running(&close_recording(&name))).map(drop),
                    (_, name) => {
                        self.recording = name;
                        Ok(())
                    }
                }
            }
        }
    }

    /// Asks the player about each media: whether it ended (it is not playing at the end of its file
    /// and does not repeat) and whether the person closed its document or took its video out of the
    /// full screen, which the viewer takes as the media stopped. A video out of the full screen is
    /// closed with the question, so that the audience sees the slide again soon.
    fn poll(&mut self) {
        if !cfg!(target_os = "macos") || self.players.is_empty() {
            return;
        }
        let watched: Vec<(PlayerId, String)> = self
            .players
            .iter()
            .filter(|(_, p)| !p.ended)
            .map(|(id, p)| {
                let asks = Asks {
                    at_end: !p.looped && !p.paused,
                    video: p.video,
                    presented: p.presented,
                    front: p.keyboard != Keyboard::Player,
                };
                (id.clone(), ended_script(&p.file, asks))
            })
            .collect();
        for (id, script) in watched {
            let answer = match javascript(&script) {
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
                Answer::Closed { front } => {
                    self.video_closed(front);
                    self.let_go(&id);
                    &self.closed
                }
                Answer::Playing | Answer::Front | Answer::Window => {
                    if let Some(p) = self.players.get_mut(&id) {
                        p.presented = answer != Answer::Window;
                        if p.presented {
                            p.keyboard = p.keyboard.seen(answer == Answer::Front);
                        }
                    }
                    if answer == Answer::Front {
                        self.focus.store(true, Ordering::Relaxed);
                    }
                    continue;
                }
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
    builder.prefix("typeslides-media-");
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

/// The copy at `path`, `written` telling whether all of it was; one written in part is removed.
fn written_whole(path: PathBuf, written: io::Result<()>) -> io::Result<(PathBuf, bool)> {
    match written {
        Ok(()) => Ok((path, true)),
        Err(e) => {
            let _ = fs::remove_file(&path);
            Err(e)
        }
    }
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

/// Moves the window of `file`'s player to the middle of `display`, a rectangle in screen points;
/// a window that cannot be moved is passed over and logged.
fn onto(file: &Path, display: Rect) -> String {
    let middle = Rect::from_center_size(display.center(), display.size() / 2.0);
    format!(
        "try\nset bounds of (first window whose name is {}) to {}\non error why\nlog why\nend try",
        quoted(&document_name(file)),
        bounds(middle)
    )
}

/// The lines that play the document `d`, a reference whose point is set, with `beside` right after,
/// and wait until the point has moved: it stands for a while in a player that says it plays. The point
/// is compared with the one the player has, which may round what it was given, for any difference,
/// since a media that repeats may start again meanwhile. Nothing is waited for with the point at the
/// end of the file, in a file whose length the player does not know, or in a player that stopped; a
/// point that never moves is waited for two seconds.
fn moves(d: &str, beside: &str) -> String {
    format!(
        "set stood to current time of {d}\n\
         play {d}\n\
         {beside}\
         if stood < (duration of {d}) then\n\
         repeat 100 times\n\
         if current time of {d} is not stood then exit repeat\n\
         delay 0.02\n\
         if not (playing of {d}) then exit repeat\n\
         end repeat\n\
         end if"
    )
}

/// Closes the video of `from` on the display it fills and opens the same video, named `to`, over
/// `display`: from the point it reached, as loud, and playing if it played.
fn display_script(from: &Path, to: &Path, display: Rect) -> String {
    let d = document(from);
    [
        format!("if exists {d} then"),
        format!("set reached to current time of {d}"),
        format!("set loudness to audio volume of {d}"),
        format!("set again to looping of {d}"),
        format!("set played to playing of {d}"),
        format!("close {d} saving no"),
        format!("set d to open POSIX file {}", quoted(&to.to_string_lossy())),
        onto(to, display),
        "set current time of d to reached".into(),
        "set audio volume of d to loudness".into(),
        "set looping of d to again".into(),
        "set presenting of d to true".into(),
        "if played then".into(),
        moves("d", ""),
        "end if".into(),
        "end if".into(),
    ]
    .join("\n")
}

/// How a player starts.
struct Playing {
    kind: MediaKind,
    /// The point it plays from, in ms.
    from: f64,
    gain: f64,
    looped: bool,
    /// The display a video fills, in screen points; the one its window opens on when `None`.
    over: Option<Rect>,
}

/// How often the player is given a file it does not open. With the 10 seconds [`arrives_script`] waits
/// each time, the show hears that the media does not play before it stops waiting for it.
const GIVEN: usize = 2;

/// Plays `file` in QuickTime Player as `how` says; what [`start_script`] answered. A player that does
/// not have the file after a while is given it again, and one the person quits meanwhile is not.
fn play_in_player(file: &Path, how: &Playing) -> io::Result<String> {
    for _ in 0..GIVEN {
        give(file)?;
        match javascript(&arrives_script(file))?.trim() {
            HERE => return quicktime(&start_script(file, how)),
            ABSENT => log::warn!("media: the player did not open {}", file.display()),
            _ => return Err(io::Error::other("the player was quit")),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::TimedOut,
        "the player did not open the file",
    ))
}

/// Gives `file` to QuickTime Player, which the system starts with it if it does not run: a player
/// started without a file shows its open panel, and may leave a file it is asked for right after
/// unopened. The player stays behind the app in front until its video fills the display.
fn give(file: &Path) -> io::Result<()> {
    let out = Command::new("/usr/bin/open")
        .args(GIVE)
        .arg(file)
        .output()?;
    if out.status.success() {
        return Ok(());
    }
    Err(io::Error::other(
        String::from_utf8_lossy(&out.stderr).trim().to_owned(),
    ))
}

/// What the system's opener is told beside the file: the player, in the background.
const GIVE: [&str; 3] = ["-g", "-b", PLAYER];

/// What [`arrives_script`] answers when the player has the file open.
const HERE: &str = "here";

/// What it answers when the player does not have the file in time.
const ABSENT: &str = "absent";

/// Waits for the player to have `file` open in a window, for 10 seconds: a player that answers is asked
/// ten times a second, and one that does not has two seconds for each answer. It answers [`HERE`],
/// [`ABSENT`], or `gone` when the person quits the player. A player the system is starting may not be
/// listed, or not take events yet: it has three seconds to be listed, and is gone only once it no longer
/// is.
///
/// The system asks the person whether this app may control the player at the first event but `exists`,
/// which it lets through (macOS 26.6): the question comes with [`start_script`], whose events wait two
/// minutes for its answer, and none of the ten seconds pass meanwhile. An event that is refused ends the
/// wait with an error, and the file is not given again.
fn arrives_script(file: &Path) -> String {
    let listed = format!(
        "for (let n = 0; n < 30 && Number($.NSRunningApplication\
         .runningApplicationsWithBundleIdentifier('{PLAYER}').count) === 0; n++) delay(0.1);"
    );
    let wait = format!(
        "waitSeconds = 2;\n\
         let tries = 100;\n\
         while (tries > 0) {{\n\
         try {{\n\
         if (d.exists() && w.exists()) return '{HERE}';\n\
         }} catch (e) {{\n\
         if (e.refused || gone()) throw e;\n\
         if (e.late) tries -= 20;\n\
         }}\n\
         tries -= 1;\n\
         delay(0.1);\n\
         }}\n\
         return '{ABSENT}';"
    );
    format!("{listed}\n{}", to_player(file, &[wait], "gone"))
}

/// The script that plays `file`, which the player has open, as `how` says.
fn start_script(file: &Path, how: &Playing) -> String {
    let mut lines = vec![
        "if it is not running then error \"the player was quit\"".into(),
        format!("set d to {}", document(file)),
    ];
    // The player fills the display its window stands on, and opens the window on the one the
    // person works at: the window goes to the audience's before anything else. A window that
    // cannot be moved leaves the video playing where it opened.
    if how.kind == MediaKind::Video
        && let Some(display) = how.over
    {
        lines.push(onto(file, display));
    }
    lines.extend([
        format!("set current time of d to {}", seconds(how.from)),
        format!("set audio volume of d to {:.3}", how.gain.clamp(0.0, 1.0)),
        format!("set looping of d to {}", how.looped),
    ]);
    // A video plays over the whole of the audience's display; `p:video@fullScrn` asks the same.
    if how.kind == MediaKind::Video {
        lines.push("set presenting of d to true".into());
    }
    lines.push(match how.kind {
        // A sound shows no picture: its window stays out of the way. QuickTime Player finds a
        // document's window by its name; a window it cannot fold leaves the sound playing.
        MediaKind::Audio => moves(
            "d",
            "try\nset miniaturized of (first window whose name is (name of d)) to true\nend try\n",
        ),
        MediaKind::Video => moves("d", ""),
    });
    // The file's length, in seconds, for the show's clock.
    lines.push("return {duration of d, frontmost}".into());
    lines.join("\n")
}

/// What [`start_script`] answered: the file's length in seconds, whose decimal sign is the system's,
/// and whether the player is the app in front.
fn started(answer: &str) -> (Option<f64>, bool) {
    let answer = answer.trim();
    let (length, front) = answer.rsplit_once(", ").unwrap_or((answer, ""));
    (length.replace(',', ".").parse().ok(), front == "true")
}

fn pause_script(file: &Path, at: f64) -> String {
    let d = document(file);
    format!("pause {d}\nset current time of {d} to {}", seconds(at))
}

fn resume_script(file: &Path, from: f64) -> String {
    let d = document(file);
    format!(
        "set current time of {d} to {}\n{}",
        seconds(from),
        moves(&d, "")
    )
}

fn seek_script(file: &Path, to: f64, play: bool) -> String {
    let d = document(file);
    let moved = format!("set current time of {d} to {}", seconds(to));
    match play {
        true => format!("{moved}\n{}", moves(&d, "")),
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

/// The player, by the name the system knows its running processes under.
const PLAYER: &str = "com.apple.QuickTimePlayerX";

/// `script`, for a player that runs: one that does not is not opened for it.
fn if_running(script: &str) -> String {
    format!("if it is not running then return\n{script}")
}

/// What sends the events of [`to_player`]'s scripts to the player's process.
const PLAYER_EVENTS: &str = include_str!("player.js");

/// `lines` of JavaScript for the player `p`, its document `d` playing `file` and that one's window `w`, over
/// [`PLAYER_EVENTS`].
/// The player is found among the system's running apps and spoken to by its process, so that one the
/// person quits meanwhile is not opened again by the events on their way to it; `absent` is the answer
/// when it does not run, or ends before it answers.
fn to_player(file: &Path, lines: &[String], absent: &str) -> String {
    format!(
        "(() => {{\n\
         const players = () => $.NSRunningApplication.runningApplicationsWithBundleIdentifier('{PLAYER}');\n\
         const gone = () => Number(players().count) === 0;\n\
         if (gone()) return '{absent}';\n\
         try {{\n\
         const {{ p, d, w }} = playerOf(players().objectAtIndex(0).processIdentifier, {name});\n\
         {lines}\n\
         }} catch (e) {{\n\
         if (e.gone || gone()) return '{absent}';\n\
         throw e;\n\
         }}\n\
         }})()",
        name = quoted(&document_name(file)),
        lines = lines.join("\n"),
    )
}

/// Closes the document `d`, and answers whether the player was the app in front before: closing it may
/// bring another app there ([`Answer::Closed`]).
const CLOSE: &str = "const front = p.frontmost();\n\
                     if (d.exists()) d.close();\n\
                     return 'closed ' + front;";

/// Closes the document of `file`.
fn stop_script(file: &Path) -> String {
    to_player(file, &[CLOSE.into()], "closed false")
}

/// What the player is asked about a document it has open ([`ended_script`]).
#[derive(Clone, Copy, Debug, Default)]
struct Asks {
    /// Whether it stopped at the end of its file: the media neither repeats nor is paused.
    at_end: bool,
    /// Whether it fills the display: the media is a video.
    video: bool,
    /// Whether it was seen to fill the display, so that one that does not any more is closed.
    presented: bool,
    /// Whether the player is the app in front.
    front: bool,
}

/// What QuickTime Player answers for `file`'s document: `gone` when the document is not there (the
/// person closed it, or quit the player), else, as `asks` says, `true` when it stopped at the end of its
/// file, `window` for a video that does not fill the display yet, `closed` for one that filled it and
/// does no more, which this closes, `front` when the player is the app in front, and `false` otherwise.
fn ended_script(file: &Path, asks: Asks) -> String {
    let mut lines = vec!["if (!d.exists()) return 'gone';".into()];
    if asks.at_end {
        lines.push(
            "if (!d.playing() && d.currentTime() >= d.duration() - 0.05) return 'true';".into(),
        );
    }
    if asks.video && asks.presented {
        lines.push(format!("if (!d.presenting()) {{\n{CLOSE}\n}}"));
    } else if asks.video {
        lines.push("if (!d.presenting()) return 'window';".into());
    }
    if asks.front {
        lines.push("if (p.frontmost()) return 'front';".into());
    }
    lines.push("return 'false';".into());
    to_player(file, &lines, "gone")
}

/// What [`ended_script`] or [`stop_script`] answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    /// The document stopped at the end of its file.
    Ended,
    /// The document is not there: the person closed it.
    Gone,
    /// The video plays in the player's window and does not fill the display yet.
    Window,
    /// The document was closed, with the player the app in front before or not.
    Closed { front: bool },
    /// The document is there and plays on.
    Playing,
    /// It plays on, and the player is the app in front.
    Front,
}

impl Answer {
    fn of(answer: &str) -> Self {
        match answer.trim() {
            "true" => Answer::Ended,
            "gone" => Answer::Gone,
            "window" => Answer::Window,
            "closed true" => Answer::Closed { front: true },
            "closed false" => Answer::Closed { front: false },
            "front" => Answer::Front,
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

/// Runs `script` in QuickTime Player, which is opened for it; its answer.
fn quicktime(script: &str) -> io::Result<String> {
    let full = format!("tell application \"QuickTime Player\"\n{script}\nend tell");
    osascript(&["-e", &full])
}

/// Runs `script` of JavaScript, as [`to_player`] makes them; its answer.
fn javascript(script: &str) -> io::Result<String> {
    osascript(&["-l", "JavaScript", "-e", PLAYER_EVENTS, "-e", script])
}

/// Runs the system's scripting with `args`, the script the last of them; the script's answer.
fn osascript(args: &[&str]) -> io::Result<String> {
    let out = Command::new("osascript").args(args).output()?;
    if !out.status.success() {
        // The script is named so that the log says which command failed.
        return Err(io::Error::other(format!(
            "{} (script: {})",
            String::from_utf8_lossy(&out.stderr).trim(),
            args.last().copied().unwrap_or_default().replace('\n', "; ")
        )));
    }
    // What a script passed over and wrote with `log`.
    let passed = String::from_utf8_lossy(&out.stderr);
    if !passed.trim().is_empty() {
        log::warn!("media: {}", passed.trim());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Opens `target` in the app the system gives its kind: a sound or video file of the host's
/// folder, named for its format by [`format_of`]. The path is the one argument of the system's
/// opener (`ShellExecuteW` on Windows), never part of a command line.
fn open_in_system(target: &Path) -> io::Result<()> {
    opener::open(target).map_err(io::Error::other)
}

#[cfg(test)]
mod tests {
    use eframe::egui::{pos2, vec2};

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
                began: Arc::default(),
                focus: Arc::default(),
                closed_behind: Arc::default(),
                closing: Arc::default(),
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
    fn a_media_that_cannot_be_played_is_over_for_the_show() {
        let mut worker = Worker::detached();
        let id = PlayerId::Media {
            slide: 0,
            spid: "4".into(),
        };
        worker.command(HostCommand::Start {
            id: id.clone(),
            file: MediaFile::Bytes {
                name: "clip.mp4".into(),
                bytes: Arc::from(&b"#!/bin/sh\necho owned\n"[..]),
            },
            kind: MediaKind::Video,
            from: 0.0,
            gain: 1.0,
            looped: false,
            full_screen: false,
            captions: Vec::new(),
            display: None,
        });
        assert_eq!(*worker.closed.lock().unwrap(), [id]);
        assert!(worker.began.lock().unwrap().is_empty());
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
            name.starts_with("typeslides-media-")
                && name != format!("typeslides-media-{}", std::process::id())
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
    fn players_of_one_file_have_names_of_their_own_for_one_copy() {
        use std::os::unix::fs::MetadataExt;
        let mut worker = Worker::detached();
        let clip = |last: u8| MediaFile::Bytes {
            name: "clip.mp4".into(),
            bytes: Arc::from([&b"\0\0\0\x18ftypisom\0\0\0"[..], &[last]].concat()),
        };
        let mut paths = Vec::new();
        for (n, last) in [(0, 0), (1, 0), (2, 0), (3, 1)] {
            let source = clip(last);
            let (file, copy) = worker.write(&source).expect("written");
            paths.push(file.clone());
            let player = Player {
                file,
                source,
                copy,
                looped: false,
                video: true,
                paused: false,
                ended: false,
                presented: false,
                keyboard: Keyboard::Player,
            };
            worker
                .players
                .insert(PlayerId::Transition { slide: n }, player);
        }
        let on_disk = |path: &Path| fs::metadata(path).map(|m| (m.ino(), m.nlink()));
        let first = on_disk(&paths[0]).expect("there");
        assert_eq!(first.1, 3, "one copy with three names");
        assert_eq!(on_disk(&paths[1]).expect("there"), first);
        assert_ne!(on_disk(&paths[3]).expect("there").0, first.0);
        // The others keep the copy when one player stops.
        fs::remove_file(&paths[0]).expect("removed");
        assert_eq!(on_disk(&paths[2]).expect("there"), (first.0, 2));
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

    /// A media played once from its start, on the display its window opens on.
    fn playing(kind: MediaKind) -> Playing {
        Playing {
            kind,
            from: 0.0,
            gain: 1.0,
            looped: false,
            over: None,
        }
    }

    /// The player fills the display its window stands on, so a video for the audience's display
    /// has its window there before the player fills it; a move that fails leaves it playing.
    #[test]
    fn a_video_for_a_display_has_its_window_there_before_it_fills_it() {
        let file = Path::new("/tmp/1.mp4");
        let over = Rect::from_min_max(pos2(1792.0, 0.0), pos2(4352.0, 1440.0));
        let s = start_script(
            file,
            &Playing {
                over: Some(over),
                ..playing(MediaKind::Video)
            },
        );
        let moved = s
            .find(
                "try\nset bounds of (first window whose name is \"1.mp4\") \
                 to {2432, 360, 3712, 1080}\non error",
            )
            .expect("the window is moved");
        let fills = s.find("set presenting of d to true").expect("fills");
        assert!(moved < fills, "{s}");
        let opened = s
            .find("set d to (first document whose name is \"1.mp4\")")
            .expect("opens");
        let point = s.find("set current time").expect("the point");
        assert!(opened < moved && moved < point, "{s}");
        let alone = start_script(file, &playing(MediaKind::Video));
        assert!(!alone.contains("set bounds"), "{alone}");
    }

    /// The player puts a window that leaves its full screen back where it came from, so a video
    /// goes to another display as a document of its own: read where it stands, closed, opened there
    /// and played on only if it played, in which case the script ends once its point has moved.
    #[test]
    fn a_video_goes_to_another_display_as_a_new_document_from_the_point_it_reached() {
        let over = Rect::from_min_max(pos2(0.0, 0.0), pos2(1792.0, 1120.0));
        let s = display_script(Path::new("/tmp/1.mp4"), Path::new("/tmp/2.mp4"), over);
        let steps = [
            "if exists (first document whose name is \"1.mp4\")",
            "set reached to current time of (first document whose name is \"1.mp4\")",
            "set played to playing of (first document whose name is \"1.mp4\")",
            "close (first document whose name is \"1.mp4\") saving no",
            "set d to open POSIX file \"/tmp/2.mp4\"",
            "set bounds of (first window whose name is \"2.mp4\") to {448, 280, 1344, 840}",
            "set current time of d to reached",
            "set presenting of d to true",
            "if played then\nset stood to current time of d\nplay d",
            "if current time of d is not stood then exit repeat",
            "end if\nend if",
        ];
        let places = steps.map(|step| s.find(step).unwrap_or_else(|| panic!("{step} in {s}")));
        assert!(places.is_sorted(), "{s}");
        assert!(!s.contains("to false"), "the window is not taken out: {s}");
    }

    #[test]
    fn the_start_script_sets_the_point_volume_and_loop_before_it_plays() {
        let s = start_script(
            Path::new("/tmp/1-a.mp4"),
            &Playing {
                from: 1500.0,
                gain: 0.8,
                looped: true,
                ..playing(MediaKind::Video)
            },
        );
        assert!(s.contains("set current time of d to 1.500"), "{s}");
        assert!(s.contains("set audio volume of d to 0.800"), "{s}");
        assert!(s.contains("set looping of d to true"), "{s}");
        assert!(s.contains("set presenting of d to true"), "{s}");
        assert!(s.contains("play d"), "{s}");
        assert!(s.ends_with("return {duration of d, frontmost}"), "{s}");
        assert_eq!(
            bounds(Rect::from_min_max(pos2(10.4, 20.6), pos2(110.0, 220.0))),
            "{10, 21, 110, 220}"
        );
    }

    /// The player is started with the file, never without one and then asked for it.
    #[test]
    fn a_player_is_given_its_file_and_not_asked_to_open_it() {
        assert_eq!(GIVE, ["-g", "-b", "com.apple.QuickTimePlayerX"]);
        for kind in [MediaKind::Audio, MediaKind::Video] {
            let s = start_script(Path::new("/tmp/1.media"), &playing(kind));
            assert!(
                s.starts_with(
                    "if it is not running then error \"the player was quit\"\n\
                     set d to (first document whose name is \"1.media\")\n"
                ),
                "{s}"
            );
            assert!(!s.contains("POSIX file"), "{s}");
        }
    }

    /// The document and its window are waited for with events to the player's process, for a bounded time
    /// also in a player that does not answer. A player that is being started is not taken for one the
    /// person quit, and one the person quits meanwhile is not opened again.
    #[test]
    fn a_file_the_player_was_given_is_waited_for_in_its_process() {
        let s = arrives_script(Path::new("/tmp/1.mp4"));
        let steps = [
            "for (let n = 0; n < 30 && ",
            "if (gone()) return 'gone';",
            "const { p, d, w } = playerOf(",
            "waitSeconds = 2;",
            "while (tries > 0) {",
            "if (d.exists() && w.exists()) return 'here';",
            "if (e.refused || gone()) throw e;",
            "if (e.late) tries -= 20;",
            "tries -= 1;",
            "return 'absent';",
            "if (e.gone || gone()) return 'gone';",
        ];
        let places = steps.map(|step| s.find(step).unwrap_or_else(|| panic!("{step} in {s}")));
        assert!(places.is_sorted(), "{s}");
        assert!(PLAYER_EVENTS.contains("let waitSeconds = "));
        assert!(PLAYER_EVENTS.contains("refused: number === REFUSED"));
        // Whether something exists is all the wait asks: the system's question comes with no other event
        // than those of the script that starts to play.
        for other in [
            "d.playing",
            "d.presenting",
            "d.currentTime",
            "d.duration",
            "d.close",
            "p.frontmost",
        ] {
            assert!(!s.contains(other), "{other} in {s}");
        }
        assert!(
            !s.contains("Application(") && !s.contains("tell application"),
            "{s}"
        );
    }

    /// QuickTime Player says that it plays while the point still stands, up to half a second for a
    /// sound whose window it folds: the script answers, for the show's clock to go on, once the point
    /// has moved from where the player set it. It waits a bounded time, and not at the file's end.
    #[test]
    fn the_start_script_answers_once_the_players_point_has_moved() {
        for kind in [MediaKind::Audio, MediaKind::Video] {
            let s = start_script(Path::new("/tmp/1.media"), &playing(kind));
            let beside = match kind {
                MediaKind::Audio => "set miniaturized of",
                MediaKind::Video => "play d",
            };
            let steps = [
                "set current time of d to 0.000",
                "set stood to current time of d",
                "play d",
                beside,
                "if stood < (duration of d) then",
                "repeat 100 times",
                "if current time of d is not stood then exit repeat",
                "delay 0.02",
                "if not (playing of d) then exit repeat",
                "end repeat",
                "return {duration of d, frontmost}",
            ];
            let places = steps.map(|step| s.find(step).unwrap_or_else(|| panic!("{step} in {s}")));
            assert!(places.is_sorted(), "{s}");
        }
    }

    /// A sound plays before its window is folded, and a window QuickTime Player cannot find
    /// does not keep it from playing (QuickTime Player does not compare a window's document).
    #[test]
    fn a_sound_plays_before_its_window_is_folded_and_a_fold_that_fails_is_passed_over() {
        let s = start_script(Path::new("/tmp/1.wav"), &playing(MediaKind::Audio));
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
    fn a_video_is_moved_by_its_windows_name_not_its_document() {
        let s = start_script(
            Path::new("/tmp/1.mp4"),
            &Playing {
                over: Some(Rect::from_min_max(pos2(0.0, 0.0), pos2(200.0, 400.0))),
                ..playing(MediaKind::Video)
            },
        );
        assert!(
            s.contains(
                "set bounds of (first window whose name is \"1.mp4\") to {50, 100, 150, 300}"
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
        let video = Asks {
            video: true,
            ..Asks::default()
        };
        let sound = Asks::default();
        for at_end in [true, false] {
            let s = ended_script(file, Asks { at_end, ..video });
            assert!(s.contains("if (!d.exists()) return 'gone';"), "{s}");
        }
        let at_end = Asks {
            at_end: true,
            ..sound
        };
        assert!(ended_script(file, at_end).contains("duration"));
        assert!(!ended_script(file, sound).contains("duration"));
        // A video that fills the display no more is closed; at its end it is told as ended.
        let shown = ended_script(
            file,
            Asks {
                at_end: true,
                presented: true,
                ..video
            },
        );
        assert!(
            shown.find("return 'true'") < shown.find("d.close()"),
            "{shown}"
        );
        assert!(!shown.contains("window"), "{shown}");
        // One that has not filled it yet plays on.
        let comes = ended_script(file, video);
        assert!(comes.contains("return 'window'"), "{comes}");
        assert!(!comes.contains("d.close"), "{comes}");
        assert!(!ended_script(file, at_end).contains("presenting"));
        assert_eq!(Answer::of("window\n"), Answer::Window);
        assert_eq!(Answer::of("gone\n"), Answer::Gone);
        assert_eq!(Answer::of("true\n"), Answer::Ended);
        assert_eq!(Answer::of("false\n"), Answer::Playing);
        assert_eq!(Answer::of(""), Answer::Playing);
    }

    /// Beside a video on the audience's display the window takes the keyboard back when the player
    /// has come to the front, and again until it has it; a player the person clicks after that, a
    /// video on the show's own display and a sound keep it.
    #[test]
    fn the_window_takes_the_keyboard_once_the_player_came_to_the_front() {
        let display = Some(Rect::from_min_size(pos2(1792.0, 0.0), vec2(2560.0, 1440.0)));
        let start = Keyboard::of(MediaKind::Video, display);
        assert_eq!(start.seen(false), start, "the player is yet to come");
        let asked = start.seen(true);
        assert_eq!(asked, Keyboard::Asked);
        assert_eq!(asked.seen(true), asked, "it is asked for until it is there");
        let taken = asked.seen(false);
        assert_eq!(taken, Keyboard::Player);
        assert_eq!(taken.seen(true), taken, "a click in the player");
        assert_eq!(Keyboard::of(MediaKind::Video, None), Keyboard::Player);
        assert_eq!(Keyboard::of(MediaKind::Audio, display), Keyboard::Player);

        // The player is asked whether it is in front once its video fills the display, and only
        // while the window waits for the keyboard.
        let file = Path::new("/tmp/1.mp4");
        let video = Asks {
            video: true,
            ..Asks::default()
        };
        let asks = ended_script(
            file,
            Asks {
                front: true,
                ..video
            },
        );
        assert!(
            asks.find("return 'window'") < asks.find("if (p.frontmost()) return 'front'"),
            "{asks}"
        );
        assert!(!ended_script(file, video).contains("frontmost"));
        assert_eq!(Answer::of("front\n"), Answer::Front);
    }

    /// The keyboard is taken back from the player alone: whether it is in front is read before its
    /// document closes, which may bring another app there.
    #[test]
    fn a_closed_player_says_whether_it_was_in_front() {
        let stop = stop_script(Path::new("/tmp/1.mp4"));
        assert!(
            stop.find("const front = p.frontmost()") < stop.find("d.close("),
            "{stop}"
        );
        assert!(stop.contains("return 'closed ' + front;"), "{stop}");
        for (answer, front) in [("closed true\n", true), ("closed false\n", false)] {
            assert_eq!(Answer::of(answer), Answer::Closed { front });
        }

        // The length comes with the system's decimal sign.
        assert_eq!(started("12.5, false\n"), (Some(12.5), false));
        assert_eq!(started("1,044, true\n"), (Some(1.044), true));
        assert_eq!(started("missing value, true"), (None, true));
        assert_eq!(started(""), (None, false));
    }

    /// What asks the player or closes its document sends its events to the player's process: through an
    /// `Application` object, the one of a process too, the scripting opens an app that quits with an event
    /// under way. A player that ends before it answers is one that does not run. Every other script for a
    /// player that is there is run only while it runs.
    #[test]
    fn a_player_the_person_quit_is_not_opened_again() {
        let file = Path::new("/tmp/1.mp4");
        let ended = ended_script(file, Asks::default());
        for (script, absent) in [(ended, "gone"), (stop_script(file), "closed false")] {
            let gone = format!("if (gone()) return '{absent}';");
            assert!(script.find(&gone) < script.find("playerOf("), "{script}");
            assert!(
                script.contains("objectAtIndex(0).processIdentifier, \"1.mp4\")"),
                "{script}"
            );
            let ends = format!("if (e.gone || gone()) return '{absent}';");
            assert!(script.contains(&ends), "{script}");
            for sent in [script.as_str(), PLAYER_EVENTS] {
                assert!(!sent.contains("Application("), "{sent}");
                assert!(!sent.contains("tell application"), "{sent}");
            }
        }
        assert_eq!(
            if_running(&gain_script(file, 0.5)).lines().next(),
            Some("if it is not running then return")
        );
    }

    /// A video closed behind another app leaves that app in front: the window waits a moment for its own
    /// app to come there, and the show then runs no more frames for it. One closed with the player in
    /// front gives the window the keyboard.
    #[test]
    fn a_video_closed_behind_another_app_leaves_it_in_front() {
        let media = Media::new();
        let worker = Worker {
            focus: Arc::clone(&media.focus),
            closed_behind: Arc::clone(&media.closed_behind),
            ..Worker::detached()
        };
        worker.video_closed(false);
        assert!(media.closing(), "the show is yet to ask");
        assert!(!media.wants_focus(), "the test's process is not in front");
        assert!(media.closing(), "it may come there yet");

        worker.video_closed(true);
        assert!(media.wants_focus());
        assert!(!media.wants_focus(), "asked for once");
    }

    /// The system puts this app in front a moment after the player the person quit is gone: the window is
    /// brought in sight then, once, and is waited for no longer than [`COMES_FRONT`].
    #[test]
    fn the_window_comes_in_sight_once_its_app_is_in_front() {
        let closed = Instant::now();
        let after = |ms| closed + Duration::from_millis(ms);
        let mut behind = Behind::default();
        assert!(!behind.waits() && !behind.asks(true, closed), "none closed");

        behind.closed(closed);
        assert!(!behind.asks(false, after(100)) && behind.waits());
        assert!(behind.asks(true, after(400)), "the app came to the front");
        assert!(!behind.waits() && !behind.asks(true, after(500)), "once");

        behind.closed(closed);
        assert!(!behind.asks(false, closed + COMES_FRONT));
        assert!(!behind.waits(), "another app stays in front");
        assert!(!behind.asks(true, after(9000)));
    }

    #[test]
    fn the_end_of_the_app_ends_the_players_thread() {
        let media = Media::new();
        end_players();
        let jobs = media.jobs.lock().unwrap_or_else(PoisonError::into_inner);
        assert!(jobs.send(Job::End).is_err(), "the thread runs on");
    }

    #[test]
    fn a_seek_plays_on_unless_the_player_is_paused() {
        let file = Path::new("/tmp/1.mp4");
        assert!(
            seek_script(file, 250.0, true)
                .contains("\nplay (first document whose name is \"1.mp4\")\n"),
            "{}",
            seek_script(file, 250.0, true)
        );
        assert!(!seek_script(file, 250.0, false).contains("play"));
    }

    /// The show's clock stands for a media that plays on after a pause or from another point as it
    /// does for one that starts: the scripts end once the point has moved from there.
    #[test]
    fn a_resume_and_a_move_answer_once_the_players_point_has_moved() {
        let file = Path::new("/tmp/1.wav");
        for s in [resume_script(file, 250.0), seek_script(file, 250.0, true)] {
            let steps = [
                "set current time of (first document whose name is \"1.wav\") to 0.250",
                "set stood to current time of (first document whose name is \"1.wav\")",
                "play (first document whose name is \"1.wav\")",
                "repeat 100 times",
                "if current time of (first document whose name is \"1.wav\") is not stood then exit repeat",
                "end repeat\nend if",
            ];
            let places = steps.map(|step| s.find(step).unwrap_or_else(|| panic!("{step} in {s}")));
            assert!(places.is_sorted(), "{s}");
        }
    }
}
