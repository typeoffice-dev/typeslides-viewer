//! Fetching a font group on the user's confirmation (viewer.md 「글꼴」, plan 04 D11).
//!
//! The viewer never fetches a group nobody asked for: a group is queued only by 「받기」 on the
//! bar or the slide's card, by 「받고 시작」 · 「받고 내보내기」, or by 「받기」 · 「모두 받기」 in
//! 설정 › 글꼴 ([`FontDownloads::fetch`]). The groups queued are fetched one at a time; each file
//! is checked against the SHA-256 `fonts.lock` pins and kept ([`FontStore::take`]), on the
//! desktop in the app data's font folder, on the web in memory and the browser's storage.
//!
//! On the desktop a group is fetched on a job of the viewer's [`JobRunner`], through a
//! [`FontTransport`] ([`HttpTransport`] over HTTPS), from the address the lock names for each
//! file or from the mirror the app data names ([`FontOrigin`]). On the web the page fetches the
//! files beside it ([`FontDownloads::take_request`]) and reports back
//! ([`FontDownloads::received`], [`FontDownloads::ended`]).
//!
//! When a group has arrived the viewer builds again, which lays out again only the text that
//! waited for it, and redraws the slides that failed for it (one fetched group rebuilds only
//! the slides that use it; [`crate::Viewer::faces_arrived`]).
//!
//! Bound: one group fetched at a time, the queue at most every group of the lock once, a file
//! read up to the size the lock states.

use std::collections::VecDeque;
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};
#[cfg(not(target_arch = "wasm32"))]
use slideglance_font::AppFontSource;
use slideglance_font::{AppFontFile, AppFontGroup};
use slideglance_l10n::Message;

#[cfg(not(target_arch = "wasm32"))]
use egui::Context;

use crate::app_data::Document;
use crate::commands::Command;
use crate::font_store::FontStore;
#[cfg(not(target_arch = "wasm32"))]
use crate::jobs::{JobControl, JobEnd, JobId, JobRunner};
use crate::keys;

/// Why a group could not be fetched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FetchFailure {
    /// The server has no such file (404).
    Missing,
    /// The request or the read failed.
    Network,
    /// The bytes are not the file the lock pins.
    Corrupt,
    /// The fetched file could not be kept.
    Write,
}

impl FetchFailure {
    /// The reason the failure bar gives (viewer.md 「글꼴」 글꼴을 받지 못함).
    #[must_use]
    pub fn reason(self) -> Message {
        Message::from(match self {
            FetchFailure::Missing => keys::VIEWER_REASON_DOWNLOAD_MISSING,
            FetchFailure::Network => keys::VIEWER_REASON_DOWNLOAD,
            FetchFailure::Corrupt => keys::VIEWER_REASON_DOWNLOAD_CORRUPT,
            FetchFailure::Write => keys::VIEWER_REASON_WRITE,
        })
    }
}

/// Where the desktop fetches the groups from: the address `fonts.lock` names for each file, or
/// the mirror an organization names in the app data, which holds each file under its name
/// (`<mirror>/<file>`). Kept in the app data as `font-origin.json`; the viewer only reads it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct FontOrigin {
    /// The mirror's address, `https://` or `http://`.
    pub mirror: Option<String>,
}

/// The longest mirror address the viewer takes.
const MIRROR_MAX: usize = 2048;

impl Document for FontOrigin {
    const NAME: &'static str = "font-origin.json";
    const SCHEMA: u32 = 1;

    /// An address that is not HTTP(S), or longer than [`MIRROR_MAX`], is no mirror.
    fn bound(&mut self) {
        let keep = self.mirror.as_deref().is_some_and(|m| {
            m.len() <= MIRROR_MAX && (m.starts_with("https://") || m.starts_with("http://"))
        });
        if !keep {
            self.mirror = None;
        }
    }
}

impl FontOrigin {
    /// Where `file` is fetched from.
    #[must_use]
    pub fn url_of(&self, file: &AppFontFile) -> String {
        match &self.mirror {
            Some(mirror) => format!("{}/{}", mirror.trim_end_matches('/'), file.file),
            None => file.url.clone(),
        }
    }
}

/// Fetches a file's bytes on the desktop.
#[cfg(not(target_arch = "wasm32"))]
pub trait FontTransport: Send + Sync {
    /// Fetches `url`, handing each part of the body to `part` as it comes, which answers
    /// whether to go on. Answers whether the body was read to its end.
    ///
    /// # Errors
    ///
    /// [`FetchFailure::Missing`] when the server has no such file, [`FetchFailure::Network`]
    /// when the request or the read failed.
    fn get(&self, url: &str, part: &mut dyn FnMut(&[u8]) -> bool) -> Result<bool, FetchFailure>;
}

/// The desktop's transport: HTTPS through `ureq`.
#[cfg(not(target_arch = "wasm32"))]
pub struct HttpTransport {
    agent: ureq::Agent,
}

#[cfg(not(target_arch = "wasm32"))]
impl Default for HttpTransport {
    fn default() -> Self {
        let config = ureq::Agent::config_builder()
            .user_agent(concat!("SlideGlance-Viewer/", env!("CARGO_PKG_VERSION")))
            .timeout_connect(Some(std::time::Duration::from_secs(20)))
            .build();
        HttpTransport {
            agent: config.into(),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl FontTransport for HttpTransport {
    fn get(&self, url: &str, part: &mut dyn FnMut(&[u8]) -> bool) -> Result<bool, FetchFailure> {
        use std::io::Read;

        let response = self.agent.get(url).call().map_err(|e| match e {
            ureq::Error::StatusCode(404) => FetchFailure::Missing,
            other => {
                log::warn!("a font file could not be fetched from {url}: {other}");
                FetchFailure::Network
            }
        })?;
        let mut body = response.into_body();
        let mut reader = body.as_reader();
        let mut buffer = vec![0_u8; 64 * 1024];
        loop {
            let read = reader.read(&mut buffer).map_err(|e| {
                log::warn!("a font file from {url} could not be read: {e}");
                FetchFailure::Network
            })?;
            if read == 0 {
                return Ok(true);
            }
            if !part(&buffer[..read]) {
                return Ok(false);
            }
        }
    }
}

/// What the viewer does once the groups it fetches for have arrived (「받고 시작」 ·
/// 「받고 내보내기」).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    /// Starts the show the way the command does.
    Show(Command),
    /// Opens the PDF export.
    Pdf,
}

/// A group's state as 설정 › 글꼴 lists it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GroupState {
    /// Shipped with the app (「앱에 포함」).
    Included,
    /// Fetched and kept (「받음」).
    Fetched,
    /// Not fetched (「받지 않음」).
    Missing,
    /// Being fetched, this share done (「받는 중」).
    Fetching(f32),
    /// Queued behind the group being fetched.
    Queued,
}

/// What the web page fetches for the viewer: the files of one group, from `fonts/` beside the
/// page, handing each to the store ([`FontStore::take`]).
#[derive(Clone, Debug)]
pub struct FontFetchRequest {
    /// The group, by its id.
    pub group: String,
    /// Its files the store does not hold yet.
    pub files: Vec<AppFontFile>,
    /// Set when the user cancels: the page stops before its next file.
    pub cancel: Arc<AtomicBool>,
}

/// The group being fetched.
struct Running {
    group: String,
    /// The bytes of its files.
    total: u64,
    /// The bytes received so far (web; the desktop's job counts its own).
    received: u64,
    cancel: Arc<AtomicBool>,
    #[cfg(not(target_arch = "wasm32"))]
    job: Option<JobId>,
}

/// What [`FontDownloads::poll`] found.
#[derive(Debug, Default)]
pub struct Polled {
    /// A group arrived: the presentation is built again.
    pub arrived: bool,
    /// What to do now that every group asked for arrived.
    pub after: Option<After>,
}

/// The viewer's font fetching: the store, the queue of confirmed groups, the one fetched now,
/// the failure the bar tells, and whether the confirmation bar was put off.
#[derive(Default)]
pub struct FontDownloads {
    store: Option<FontStore>,
    origin: FontOrigin,
    #[cfg(not(target_arch = "wasm32"))]
    transport: Option<Arc<dyn FontTransport>>,
    #[cfg(not(target_arch = "wasm32"))]
    jobs: Option<JobRunner<(), FetchFailure>>,
    queue: VecDeque<String>,
    running: Option<Running>,
    /// The request the web page has not taken yet.
    request: Option<FontFetchRequest>,
    failed: Option<(String, FetchFailure)>,
    /// 「나중에」 closed the confirmation bar for the presentation open.
    pub later: bool,
    then: Option<After>,
    /// How many group fetches started, which a test reads to see none starts unasked.
    started: u64,
    /// The store's arrival count the presentation was last built at (desktop): a file another
    /// window fetched into the shared store is built with too.
    #[cfg(not(target_arch = "wasm32"))]
    seen: u64,
}

impl FontDownloads {
    /// Reads the app font set through `store` from now on.
    pub fn set_store(&mut self, store: FontStore) {
        self.store = Some(store);
    }

    /// The store, once the app gave one.
    #[must_use]
    pub fn store(&self) -> Option<&FontStore> {
        self.store.as_ref()
    }

    /// Fetches through `transport` (desktop).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn set_transport(&mut self, transport: Arc<dyn FontTransport>) {
        self.transport = Some(transport);
    }

    /// Fetches from `origin` from now on.
    pub fn set_origin(&mut self, origin: FontOrigin) {
        self.origin = origin;
    }

    /// How many fetches of a group were started since the viewer was made.
    #[must_use]
    pub fn started(&self) -> u64 {
        self.started
    }

    /// Whether `group` is one the app fetches on confirmation and its files are not all held.
    #[must_use]
    pub fn missing(&self, group: &str) -> bool {
        let Some(store) = &self.store else {
            return false;
        };
        store
            .group(group)
            .is_some_and(|g| !g.essential && !store.holds_group(group))
    }

    /// The state of `group` for 설정 › 글꼴.
    #[must_use]
    pub fn state_of(&self, group: &AppFontGroup) -> GroupState {
        if group.essential {
            return GroupState::Included;
        }
        if let Some(running) = self.running.as_ref().filter(|r| r.group == group.id) {
            return GroupState::Fetching(self.share(running));
        }
        if self.queue.contains(&group.id) {
            return GroupState::Queued;
        }
        match self
            .store
            .as_ref()
            .is_some_and(|s| s.holds_group(&group.id))
        {
            true => GroupState::Fetched,
            false => GroupState::Missing,
        }
    }

    /// Queues the groups of `groups` the app fetches on confirmation that are not held, not
    /// queued and not being fetched; a failure the bar tells is cleared.
    pub fn fetch<'g>(&mut self, groups: impl IntoIterator<Item = &'g str>) {
        for group in groups {
            let busy = self.running.as_ref().is_some_and(|r| r.group == group)
                || self.queue.iter().any(|q| q == group);
            if self.missing(group) && !busy {
                self.queue.push_back(group.to_string());
            }
        }
        if !self.queue.is_empty() {
            self.failed = None;
        }
    }

    /// Queues the groups, then does `after` once every group asked for arrived.
    pub fn fetch_then<'g>(&mut self, groups: impl IntoIterator<Item = &'g str>, after: After) {
        self.fetch(groups);
        self.then = Some(after);
    }

    /// Stops the group being fetched and empties the queue (「취소」); what arrived stays.
    pub fn cancel(&mut self) {
        if let Some(running) = self.running.take() {
            running.cancel.store(true, Ordering::Relaxed);
            #[cfg(not(target_arch = "wasm32"))]
            if let (Some(jobs), Some(job)) = (&mut self.jobs, running.job) {
                jobs.cancel(job);
            }
        }
        self.request = None;
        self.queue.clear();
        self.then = None;
    }

    /// Fetches again the group that failed (「다시 시도」).
    pub fn retry(&mut self) {
        if let Some((group, _)) = self.failed.take() {
            self.queue.push_front(group);
        }
    }

    /// Closes the failure bar without fetching again.
    pub fn dismiss_failure(&mut self) {
        self.failed = None;
    }

    /// Removes the fetched files of `group` (「지우기」).
    ///
    /// # Errors
    ///
    /// The file system's refusal.
    pub fn forget(&mut self, group: &str) -> io::Result<()> {
        if self.running.as_ref().is_some_and(|r| r.group == group) {
            self.cancel();
        }
        self.queue.retain(|q| q != group);
        match &self.store {
            Some(store) => store.forget_group(group),
            None => Ok(()),
        }
    }

    /// The group that failed and why.
    #[must_use]
    pub fn failure(&self) -> Option<(&str, FetchFailure)> {
        self.failed.as_ref().map(|(g, f)| (g.as_str(), *f))
    }

    /// The group being fetched, the bytes received and the bytes it holds.
    #[must_use]
    pub fn progress(&self) -> Option<(&str, u64, u64)> {
        let running = self.running.as_ref()?;
        Some((
            running.group.as_str(),
            self.received(running),
            running.total,
        ))
    }

    /// Whether a group is being fetched or queued.
    #[must_use]
    pub fn busy(&self) -> bool {
        self.running.is_some() || !self.queue.is_empty()
    }

    fn received(&self, running: &Running) -> u64 {
        #[cfg(not(target_arch = "wasm32"))]
        if let (Some(jobs), Some(job)) = (&self.jobs, running.job) {
            return jobs.progress(job).map_or(0, |p| p.done as u64);
        }
        running.received
    }

    fn share(&self, running: &Running) -> f32 {
        match running.total {
            0 => 0.0,
            total => (self.received(running) as f64 / total as f64).clamp(0.0, 1.0) as f32,
        }
    }

    /// Starts the next queued group when none is being fetched, reads the end of the one being
    /// fetched, and tells what came of it.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn poll(&mut self, ctx: &Context) -> Polled {
        let mut polled = Polled::default();
        if let Some(jobs) = &mut self.jobs {
            for (id, end) in jobs.poll(ctx) {
                let ours = self.running.as_ref().is_some_and(|r| r.job == Some(id));
                if !ours {
                    continue;
                }
                let group = self.running.take().map(|r| r.group).unwrap_or_default();
                match end {
                    JobEnd::Done(()) => {}
                    JobEnd::Failed(why) => self.fail(group, why),
                    JobEnd::Interrupted => self.fail(group, FetchFailure::Network),
                }
            }
        }
        self.start_next(Some(ctx), &mut polled);
        // Every file kept, by this window or another, counts in the shared store.
        if let Some(generation) = self.store.as_ref().map(AppFontSource::generation)
            && generation != self.seen
        {
            self.seen = generation;
            polled.arrived = true;
        }
        polled
    }

    /// Starts the next queued group when none is being fetched, and tells what came of the
    /// groups the page reported.
    #[cfg(target_arch = "wasm32")]
    pub fn poll(&mut self) -> Polled {
        let mut polled = Polled::default();
        self.start_next(&mut polled);
        polled
    }

    fn fail(&mut self, group: String, why: FetchFailure) {
        self.failed = Some((group, why));
        self.queue.clear();
        self.then = None;
    }

    /// Starts the next queued group, or answers what follows the last.
    #[cfg(not(target_arch = "wasm32"))]
    fn start_next(&mut self, ctx: Option<&Context>, polled: &mut Polled) {
        if self.running.is_some() {
            return;
        }
        while let Some(group) = self.queue.pop_front() {
            let Some(store) = self.store.clone() else {
                break;
            };
            let files: Vec<AppFontFile> = store.missing_of(&group).into_iter().cloned().collect();
            if files.is_empty() {
                polled.arrived = true;
                continue;
            }
            let (Some(transport), Some(ctx)) = (self.transport.clone(), ctx) else {
                self.fail(group, FetchFailure::Network);
                return;
            };
            let total: u64 = files.iter().map(|f| f.bytes).sum();
            let urls: Vec<String> = files.iter().map(|f| self.origin.url_of(f)).collect();
            let cancel = Arc::new(AtomicBool::new(false));
            let jobs = self.jobs.get_or_insert_with(|| JobRunner::new(1));
            let work = fetch_group(store, transport, files, urls);
            match jobs.start(
                ctx,
                "font fetch",
                usize::try_from(total).unwrap_or(usize::MAX),
                work,
            ) {
                Ok(job) => {
                    self.started += 1;
                    self.running = Some(Running {
                        group,
                        total,
                        received: 0,
                        cancel,
                        job: Some(job),
                    });
                }
                Err(e) => {
                    log::warn!("the font fetch did not start: {e:?}");
                    self.fail(group, FetchFailure::Network);
                }
            }
            return;
        }
        if self.queue.is_empty() && self.running.is_none() {
            polled.after = self.then.take();
        }
    }

    /// Hands the next queued group to the page, or answers what follows the last.
    #[cfg(target_arch = "wasm32")]
    fn start_next(&mut self, polled: &mut Polled) {
        if self.running.is_some() {
            return;
        }
        while let Some(group) = self.queue.pop_front() {
            let Some(store) = self.store.clone() else {
                break;
            };
            let files: Vec<AppFontFile> = store.missing_of(&group).into_iter().cloned().collect();
            if files.is_empty() {
                polled.arrived = true;
                continue;
            }
            let total = files.iter().map(|f| f.bytes).sum();
            let cancel = Arc::new(AtomicBool::new(false));
            self.request = Some(FontFetchRequest {
                group: group.clone(),
                files,
                cancel: Arc::clone(&cancel),
            });
            self.started += 1;
            self.running = Some(Running {
                group,
                total,
                received: 0,
                cancel,
            });
            return;
        }
        if self.queue.is_empty() && self.running.is_none() {
            polled.after = self.then.take();
        }
    }

    /// The group the page is to fetch now, once.
    pub fn take_request(&mut self) -> Option<FontFetchRequest> {
        self.request.take()
    }

    /// The page received `bytes` of the group being fetched in all.
    pub fn received_bytes(&mut self, group: &str, bytes: u64) {
        if let Some(running) = self.running.as_mut().filter(|r| r.group == group) {
            running.received = bytes;
        }
    }

    /// The page ended the fetch of `group`: every file kept, or why not. Answers whether the
    /// group arrived.
    pub fn ended(&mut self, group: &str, end: Result<(), FetchFailure>) -> bool {
        if !self.running.as_ref().is_some_and(|r| r.group == group) {
            return false;
        }
        self.running = None;
        match end {
            Ok(()) => true,
            Err(why) => {
                self.fail(group.to_string(), why);
                false
            }
        }
    }
}

/// The job that fetches `files` of a group through `transport` from `urls`, one at a time,
/// reporting the bytes received, each checked and kept by `store`.
#[cfg(not(target_arch = "wasm32"))]
fn fetch_group(
    store: FontStore,
    transport: Arc<dyn FontTransport>,
    files: Vec<AppFontFile>,
    urls: Vec<String>,
) -> impl FnOnce(&JobControl) -> Result<(), FetchFailure> + Send + 'static {
    move |control| {
        let mut received: u64 = 0;
        for (file, url) in files.iter().zip(&urls) {
            let limit = usize::try_from(file.bytes).unwrap_or(usize::MAX);
            let mut bytes: Vec<u8> = Vec::with_capacity(limit.min(64 << 20));
            let mut too_long = false;
            let complete = transport.get(url, &mut |part| {
                if bytes.len() + part.len() > limit {
                    too_long = true;
                    return false;
                }
                bytes.extend_from_slice(part);
                control.step(usize::try_from(received).unwrap_or(usize::MAX) + bytes.len())
            })?;
            if too_long {
                return Err(FetchFailure::Corrupt);
            }
            if !complete {
                // Cancelled: nobody reads this end.
                return Err(FetchFailure::Network);
            }
            store.take(&file.file, Arc::new(bytes))?;
            received += file.bytes;
            control.report(usize::try_from(received).unwrap_or(usize::MAX));
        }
        Ok(())
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
