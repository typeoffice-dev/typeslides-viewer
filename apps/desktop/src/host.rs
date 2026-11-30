//! The app's windows (viewer.md 「여러 창」): one viewer and one session per window, in one
//! process, each window an egui viewport of its own that draws and wakes alone.
//!
//! The first window is eframe's root viewport, which ends the app when it closes, so it is never
//! closed while the app runs: closing it hides it and gives it an empty viewer, and the next
//! window opened shows it again. The others are deferred viewports the first window's frame
//! registers. With no window shown the app keeps running with its menu bar, as the system's
//! presentation app does; its first window's logic still runs then (eframe ticks a hidden root
//! viewport's logic), which takes the menu bar's choices, the Finder's documents, the Dock's
//! reopen and the dialogs' answers.
//!
//! The windows share the app font set and the installed fonts' index, the decoded pictures, the
//! settings and display language, the recent list, the menu bar, one file dialog host and the
//! system's reduced-motion setting. A window that changed the settings, the language or the
//! recent list has every other window read them again from the app data.
//!
//! The viewers hold their sessions' script runtimes, which never leave the thread that made
//! them, so the windows live on the UI thread ([`HOST`]), where eframe runs every window's frame,
//! and each window's frame finds its own state there by its viewport.
//!
//! Live editing: a window's session, watch, build and canvas are its own. A change to the deck a
//! window shows wakes that window alone ([`slideglance_viewer`] asks for frames of the window that
//! started a session or job), and no other window builds or draws for it; one window costs one
//! viewer, one session and one canvas with its four drawing threads.

use std::cell::RefCell;
use std::fs;
use std::mem;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{
    Context, Pos2, Ui, Vec2, ViewportBuilder, ViewportCommand, ViewportId, ViewportInfo,
};
use slideglance_font::{AppFonts, InstalledFonts};
#[cfg(target_os = "macos")]
use slideglance_viewer::VIEWER;
use slideglance_viewer::commands::Command;
use slideglance_viewer::keys::{VIEWER_FONTS_INSTALLED_ONLY, VIEWER_MENU_FAILED};
use slideglance_viewer::settings::Settings;
use slideglance_viewer::{IMAGE_BUDGET, ImageCache, Viewer};
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_app::font_store::FontStore;
use typecore_app::opening::OpeningCore;
use typecore_app::settings::SettingsCore;
use typecore_app::window_place::{Display, WindowPlaces, WindowTracker, read_places};
use typecore_app::windows::WindowRequest;
use typecore_app::windows::{OpenIn, OpenWindow, next_window, open_in};
use typecore_apphost::recent::RecentEntry;
use typecore_l10n::Language;
#[cfg(target_os = "macos")]
use typecore_l10n::Message;

use crate::desktop;
#[cfg(target_os = "macos")]
use slideglance_viewer::commands::{MENU_BAR, ViewerCommand, system_label};
use typecore_desktop::colour;
use typecore_desktop::dialogs::{Answered, FileDialogs, Rfd, take_ask};
use typecore_desktop::fonts::{FontWatch, desktop_fonts};
#[cfg(target_os = "macos")]
use typecore_desktop::menu::{ListedWindow, MenuBar, MenuChoice, MenuTable};
use typecore_desktop::motion::SystemMotion;

thread_local! {
    /// The app's windows, on the UI thread that runs every window's frame.
    static HOST: RefCell<Option<Host>> = const { RefCell::new(None) };
}

/// The extension of a presentation folder's deck module, which the open dialogs of the desktops
/// that pick a file or a folder, not both, pick to open its folder.
const ENTRY_EXTENSION: &str = "tsx";

/// Makes `host` the app's.
pub fn install(host: Host) {
    HOST.with(|cell| *cell.borrow_mut() = Some(host));
}

/// Runs `f` on the app's host; nothing before [`install`] or on another thread.
pub fn with<R>(f: impl FnOnce(&mut Host) -> R) -> Option<R> {
    HOST.with(|cell| {
        let Ok(mut host) = cell.try_borrow_mut() else {
            log::warn!("a window's frame ran inside another's");
            return None;
        };
        host.as_mut().map(f)
    })
}

/// How many times, 50 ms apart, the window of the next dialog is asked to come forward before
/// the dialog is shown on the main window as it stands.
const DIALOG_WAITS: u32 = 20;

/// What a menu bar choice asks a window to run in its own frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    Command(Command),
    Recent(usize),
}

/// One window.
struct Window {
    id: ViewportId,
    viewer: Viewer,
    /// The title last given to the window.
    title: String,
    places: WindowTracker,
    /// The place it opened at, given to egui unchanged each frame.
    builder: ViewportBuilder,
    /// The menu bar's choices waiting for the window's frame.
    asked: Vec<Asked>,
    /// The window the presentation this one opens for was chosen in, until it opens: a refusal
    /// is shown there and this window closes.
    chosen_in: Option<ViewportId>,
}

/// The settings, display language and recent list the windows last agreed on.
#[derive(Debug, Default, PartialEq)]
struct Shared {
    settings: Settings,
    language: Option<Language>,
    recent: Vec<RecentEntry>,
}

impl Shared {
    fn of(viewer: &Viewer) -> Self {
        Shared {
            settings: viewer.settings().clone(),
            language: viewer.chosen_language(),
            recent: viewer.recent().entries().to_vec(),
        }
    }

    fn agrees(&self, viewer: &Viewer) -> bool {
        self.settings == *viewer.settings()
            && self.language == viewer.chosen_language()
            && self.recent == viewer.recent().entries()
    }
}

/// Where a new window opens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Placement {
    /// At the place the app data keeps for the display (viewer.md 「여러 창」 창의 위치).
    Kept,
    /// At the outer corner `at` with the inner size `size`, on `display`: the place of the
    /// window 「새 창」 copies.
    At {
        at: Pos2,
        size: Vec2,
        display: Option<Display>,
    },
}

impl Placement {
    /// The place of the window `info` describes, when egui knows it.
    #[must_use]
    pub fn of(info: &ViewportInfo) -> Placement {
        match (info.outer_rect, info.inner_rect) {
            (Some(outer), Some(inner)) => Placement::At {
                at: outer.min,
                size: inner.size(),
                display: Display::of(info),
            },
            _ => Placement::Kept,
        }
    }

    /// The window's viewport at this place over `places`, titled `title`, and its tracker.
    #[must_use]
    pub fn open(self, title: &str, places: WindowPlaces) -> (ViewportBuilder, WindowTracker) {
        match self {
            Placement::Kept => (
                desktop::viewport(title, &places),
                WindowTracker::new(places),
            ),
            Placement::At { at, size, display } => (
                desktop::viewport(title, &WindowPlaces::default())
                    .with_position(at)
                    .with_inner_size(size),
                WindowTracker::placed_for(places, display),
            ),
        }
    }
}

/// What stands for the menu bar in a host: the bar on macOS, which the system draws once for
/// the whole app, and nothing elsewhere.
#[cfg(target_os = "macos")]
pub type MenuSlot = Option<MenuBar<ViewerCommand>>;
/// What stands for the menu bar in a host: the bar on macOS, which the system draws once for
/// the whole app, and nothing elsewhere.
#[cfg(not(target_os = "macos"))]
pub type MenuSlot = ();

/// What a host takes from outside its windows when it is made: the app's menu bar and the
/// viewer every window starts as. The app always makes its host over [`Seams::system`]; a test of
/// the window list passes its own, so it needs neither the system's menu bar nor the app data of
/// the person running it.
#[derive(Clone, Copy)]
pub struct Seams {
    /// Makes the menu bar over the first window and sets it as the app's.
    pub menu: fn(&Context, &mut Viewer) -> MenuSlot,
    /// Makes a viewer as every window starts, with the app font set and the store it fetches
    /// groups into.
    pub viewer: fn(Option<Arc<AppFonts>>, Option<FontStore>) -> Viewer,
}

impl Seams {
    /// The system's: the menu bar of the platform and the viewer of [`desktop::configured`].
    #[must_use]
    pub fn system() -> Self {
        Seams {
            menu: system_menu,
            viewer: desktop::configured,
        }
    }
}

/// The macOS menu bar built over `first` and made the app's; when it cannot be, the app runs
/// without it and `first` says why in its status line.
#[cfg(target_os = "macos")]
fn system_menu(ctx: &Context, first: &mut Viewer) -> MenuSlot {
    let table = MenuTable {
        bar: MENU_BAR,
        system_label,
    };
    match MenuBar::new(ctx, &*first, table) {
        Ok(menu) => Some(menu),
        Err(_) => {
            first.notify(Message::from(VIEWER_MENU_FAILED));
            None
        }
    }
}

/// Other systems have no menu bar of the app's own.
#[cfg(not(target_os = "macos"))]
fn system_menu(_ctx: &Context, _first: &mut Viewer) -> MenuSlot {}

/// The app's windows and what they share.
pub struct Host {
    /// The windows in the order they opened; the first is the root viewport.
    windows: Vec<Window>,
    /// Whether the root viewport shows a window.
    root_shown: bool,
    /// The window in front, which the menu bar acts on.
    front: ViewportId,
    /// The number the next window's viewport is named after.
    next: u64,
    fonts: Option<Arc<AppFonts>>,
    /// The folder of the app font set, which the set is read from again when 「컴퓨터에 설치된
    /// 글꼴 사용」 changes.
    /// The store of the app font set every window reads and fetches groups into.
    font_store: Option<FontStore>,
    images: Arc<ImageCache>,
    font_watch: Option<FontWatch>,
    motion: SystemMotion,
    dialogs: FileDialogs<Rfd, ViewportId>,
    /// How many times the window of the next dialog was asked to come forward.
    dialog_waits: u32,
    shared: Shared,
    #[cfg(target_os = "macos")]
    menu: MenuSlot,
    /// Where the viewer of each new window comes from.
    viewers: fn(Option<Arc<AppFonts>>, Option<FontStore>) -> Viewer,
    /// The language last written for the system's dialogs.
    #[cfg(target_os = "macos")]
    dialog_language: Option<Language>,
}

impl Host {
    /// The app over its first window, `first`, opened at `places`' last place, with the app
    /// font set `fonts`; the viewer's look applied to `ctx` once. On macOS the menu bar is built
    /// and made the app's; when it cannot be, the app runs without it and the first window says
    /// why in its status line.
    pub fn new(
        ctx: &Context,
        first: Viewer,
        fonts: (Option<Arc<AppFonts>>, Option<FontStore>),
        places: WindowPlaces,
    ) -> Self {
        Self::with_seams(ctx, first, fonts, places, Seams::system())
    }

    /// [`Host::new`] over `seams`.
    pub fn with_seams(
        ctx: &Context,
        mut first: Viewer,
        (fonts, font_store): (Option<Arc<AppFonts>>, Option<FontStore>),
        places: WindowPlaces,
        seams: Seams,
    ) -> Self {
        let images = Arc::new(ImageCache::new(IMAGE_BUDGET));
        first.share_images(Arc::clone(&images));
        first.answer_windows();
        if let Some(app) = &fonts {
            let language = first.language();
            first.look_mut().set_fonts(ctx, app, language);
        }
        first.look().apply(ctx);
        #[cfg(target_os = "macos")]
        let menu = (seams.menu)(ctx, &mut first);
        #[cfg(not(target_os = "macos"))]
        (seams.menu)(ctx, &mut first);
        let font_watch = fonts
            .as_ref()
            .and_then(|set| set.installed())
            .and_then(|installed| FontWatch::new(installed));
        let title = first.window_title().as_str().to_owned();
        let builder = desktop::viewport(&title, &places);
        Host {
            shared: Shared::of(&first),
            #[cfg(target_os = "macos")]
            dialog_language: first.chosen_language(),
            windows: vec![Window {
                id: ViewportId::ROOT,
                viewer: first,
                title,
                places: WindowTracker::new(places),
                builder,
                asked: Vec::new(),
                chosen_in: None,
            }],
            root_shown: true,
            front: ViewportId::ROOT,
            next: 1,
            fonts,
            font_store,
            images,
            font_watch,
            motion: SystemMotion::new(),
            dialogs: FileDialogs::new(Rfd::new(VIEWER.open_extensions, ENTRY_EXTENSION)),
            dialog_waits: 0,
            #[cfg(target_os = "macos")]
            menu,
            viewers: seams.viewer,
        }
    }

    /// A viewer for a new window: the first window's setup, sharing the app's fonts and pictures.
    fn viewer(&self) -> Viewer {
        let mut viewer = (self.viewers)(self.fonts.clone(), self.font_store.clone());
        viewer.share_images(Arc::clone(&self.images));
        viewer.answer_windows();
        viewer
    }

    /// The windows shown, in the order they opened.
    fn shown(&self) -> impl Iterator<Item = &Window> {
        self.windows
            .iter()
            .filter(|w| w.id != ViewportId::ROOT || self.root_shown)
    }

    fn index(&self, id: ViewportId) -> Option<usize> {
        self.windows.iter().position(|w| w.id == id)
    }

    /// The window the menu bar acts on: the one in front, the first window when none is shown.
    fn target(&self) -> ViewportId {
        if self.shown().any(|w| w.id == self.front) {
            self.front
        } else {
            ViewportId::ROOT
        }
    }

    /// The first window's logic, which runs whether or not any window is shown: hands the menu
    /// bar's choices to the window in front, opens the Finder's documents, opens the start page
    /// when the Dock asks the app back with no window, shows the dialogs asked for and hands
    /// their answers back, and runs what the first window's viewer asked for while it is hidden.
    pub fn logic(&mut self, ctx: &Context) {
        #[cfg(target_os = "macos")]
        self.take_menu_choices(ctx);
        #[cfg(target_os = "macos")]
        for path in typecore_desktop::open_documents::take() {
            let from = self.target();
            self.open(ctx, from, &path, false);
        }
        #[cfg(target_os = "macos")]
        if typecore_desktop::open_documents::take_reopen() {
            self.reopen(ctx);
        }
        // A window that does not come forward within a second (the app is not let in front)
        // gets its dialog anyway, on the main window.
        let front = self.front;
        let waited = self.dialog_waits >= DIALOG_WAITS;
        let (focus, answered) = self.dialogs.update(ctx, |w| waited || w == front);
        self.dialog_waits = if focus.is_some() {
            self.dialog_waits + 1
        } else {
            0
        };
        if let Some(window) = focus {
            ctx.send_viewport_cmd_to(window, ViewportCommand::Focus);
            ctx.request_repaint_after_for(Duration::from_millis(50), ViewportId::ROOT);
        }
        if let Some((window, answer)) = answered {
            self.answer(ctx, window, answer);
        }
        if !self.root_shown {
            self.hidden_root(ctx);
        }
        #[cfg(target_os = "macos")]
        {
            let language = self.windows[0].viewer.chosen_language();
            if language != self.dialog_language {
                self.dialog_language = language;
                typecore_desktop::dialog_language::follow(language);
            }
        }
    }

    /// The Dock asked the app back: the start page's window opens when no window is shown.
    #[cfg(target_os = "macos")]
    fn reopen(&mut self, ctx: &Context) {
        if self.shown().next().is_none() {
            let viewer = self.viewer();
            self.new_window(ctx, Placement::Kept, viewer);
        }
    }

    /// The first window's frame: draws it when it is shown and registers every other window.
    pub fn root_ui(&mut self, ui: &mut Ui) {
        if self.root_shown {
            self.window_frame(ui, ViewportId::ROOT);
        }
        let ctx = ui.ctx().clone();
        for window in self.windows.iter().skip(1) {
            let id = window.id;
            ctx.show_viewport_deferred(id, window.builder.clone(), move |ui, _| {
                with(|host| host.window_frame(ui, id));
            });
        }
    }

    /// Saves where every window stands, as the app ends.
    pub fn exit(&mut self) {
        for at in 0..self.windows.len() {
            self.save_places(at);
        }
    }

    /// One frame of the window `id`: its viewer's frame, and after it what the viewer asked of
    /// the app.
    pub fn window_frame(&mut self, ui: &mut Ui, id: ViewportId) {
        let ctx = ui.ctx().clone();
        let Some(at) = self.index(id) else {
            return;
        };
        let info = ctx.input(|i| i.viewport().clone());
        if info.close_requested() {
            self.close(&ctx, at);
            return;
        }
        if info.focused == Some(true) {
            self.front = id;
            // The window in front receives the presses: it takes their system click counts.
            #[cfg(target_os = "macos")]
            self.windows[at]
                .viewer
                .press_counts(typecore_desktop::click_counts::take());
            let exact = self.windows[at].viewer.follows_pointer_path();
            typecore_desktop::click_counts::follow_pointer_path(exact);
        }
        self.follow_font_setting(&ctx, at);
        self.follow_fonts(&ctx);
        let count = self.shown().count();
        let reduce = self.motion.reduce();
        let window = &mut self.windows[at];
        window.viewer.set_window_count(count);
        if let Some(reduce) = reduce {
            window.viewer.set_system_motion(reduce);
        }
        for asked in mem::take(&mut window.asked) {
            match asked {
                Asked::Command(command) => {
                    window.viewer.run(&ctx, command);
                }
                Asked::Recent(index) => {
                    window.viewer.run_recent(index);
                }
            }
        }
        colour::tag_srgb();
        window.viewer.follow_touch_events(&ctx);
        window.viewer.logic(&ctx);
        if self.hand_refusal(&ctx, at) {
            return;
        }
        let window = &mut self.windows[at];
        // The UI fonts follow the UI language: made again only when it changed.
        let language = window.viewer.language();
        if let Some(app) = &self.fonts
            && window.viewer.look().fonts().map(|(l, _)| l) != Some(language)
        {
            window.viewer.look_mut().set_fonts(&ctx, app, language);
        }
        window.viewer.show(ui);
        let title = window.viewer.window_title();
        if title.as_str() != window.title {
            window.title = title.as_str().to_owned();
            ctx.send_viewport_cmd(ViewportCommand::Title(window.title.clone()));
        }
        let tracked = window.places.track(&info);
        for command in tracked.commands {
            ctx.send_viewport_cmd(command);
        }
        if tracked.save {
            self.save_places(at);
        }
        self.after_frame(&ctx, at, &info);
        if self.front == id {
            self.update_menu(at);
        }
    }

    /// What the window at `at` asked of the app in its frame: windows, dialogs and the
    /// documents every window shares.
    fn after_frame(&mut self, ctx: &Context, at: usize, info: &ViewportInfo) {
        let id = self.windows[at].id;
        for request in self.windows[at].viewer.take_window_requests() {
            self.request(ctx, id, request, info);
        }
        let Some(at) = self.index(id) else {
            return;
        };
        if let Some(ask) = take_ask(&mut self.windows[at].viewer) {
            self.dialogs.ask(id, ask);
            ctx.request_repaint_of(ViewportId::ROOT);
        }
        if !self.shared.agrees(&self.windows[at].viewer) {
            self.shared = Shared::of(&self.windows[at].viewer);
            for other in self.windows.iter_mut().filter(|w| w.id != id) {
                other.viewer.reread_app_data();
                ctx.request_repaint_of(other.id);
            }
        }
    }

    /// Answers what the window `from` asked for.
    fn request(
        &mut self,
        ctx: &Context,
        from: ViewportId,
        request: WindowRequest,
        info: &ViewportInfo,
    ) {
        match request {
            WindowRequest::Open(path) => self.open(ctx, from, &path, false),
            WindowRequest::OpenInNewWindow(path) => self.open(ctx, from, &path, true),
            WindowRequest::NewWindow { path, page } => {
                let mut viewer = self.viewer();
                viewer.start_at_page(page);
                viewer.open_path(&path);
                self.new_window(ctx, Placement::of(info), viewer);
            }
            WindowRequest::NextWindow => {
                let order: Vec<ViewportId> = self.shown().map(|w| w.id).collect();
                if let Some(next) = next_window(&order, from) {
                    ctx.send_viewport_cmd_to(next, ViewportCommand::Focus);
                }
            }
        }
    }

    /// Opens the presentation at `path` chosen in the window `from` where viewer.md 「여러 창」
    /// opens it ([`open_in`]); `new_window` for 「새 창에서 열기」. A path that is no presentation
    /// is answered in `from`, which keeps what it shows.
    fn open(&mut self, ctx: &Context, from: ViewportId, path: &Path, new_window: bool) {
        let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let windows: Vec<OpenWindow<ViewportId>> = self
            .shown()
            .map(|w| OpenWindow {
                id: w.id,
                shows: w.viewer.document_path(),
                empty: !w.viewer.shows_document(),
            })
            .collect();
        match open_in(&windows, from, &canonical, new_window) {
            OpenIn::Front(id) => ctx.send_viewport_cmd_to(id, ViewportCommand::Focus),
            OpenIn::Here(id) => {
                if let Some(at) = self.index(id) {
                    self.windows[at].viewer.open_path(path);
                    ctx.request_repaint_of(id);
                }
            }
            OpenIn::NewWindow => {
                if let Some(at) = self.index(from)
                    && self.windows[at].viewer.refuse_unopenable(path)
                {
                    ctx.request_repaint_of(from);
                    return;
                }
                let mut viewer = self.viewer();
                viewer.open_path(path);
                self.new_window(ctx, Placement::Kept, viewer);
                let opened = self.windows.iter_mut().find(|w| w.id == self.front);
                if let Some(window) = opened {
                    window.chosen_in = Some(from);
                }
            }
        }
    }

    /// A window opened for a presentation that was refused: closed, the refusal shown in the
    /// window the presentation was chosen in, if it is still shown. Whether it closed.
    fn hand_refusal(&mut self, ctx: &Context, at: usize) -> bool {
        let window = &mut self.windows[at];
        let Some(from) = window.chosen_in else {
            return false;
        };
        if window.viewer.shows_document() {
            window.chosen_in = None;
            return false;
        }
        let shown = self.shown().any(|w| w.id == from);
        let window = &mut self.windows[at];
        if !shown || window.viewer.open_refusal().is_none() {
            return false;
        }
        let Some(refusal) = window.viewer.take_refusal() else {
            return false;
        };
        if let Some(source) = self.index(from) {
            self.windows[source].viewer.show_refusal(refusal);
            ctx.request_repaint_of(from);
            ctx.send_viewport_cmd_to(from, ViewportCommand::Focus);
        }
        self.close(ctx, at);
        true
    }

    /// Opens the presentation at `path` named on the command line, as 「열기」 opens it from the
    /// first window: there while it shows the start page, else in a window of its own.
    pub fn open_given(&mut self, ctx: &Context, path: &Path) {
        self.open(ctx, ViewportId::ROOT, path, false);
    }

    /// Opens a window over `viewer` at `placement`: the first window when it is hidden, else a
    /// new viewport, which the first window's next frame registers.
    fn new_window(&mut self, ctx: &Context, placement: Placement, viewer: Viewer) {
        let places = self.kept_places();
        let title = viewer.window_title().as_str().to_owned();
        let (builder, tracker) = placement.open(&title, places);
        if !self.root_shown {
            let root = &mut self.windows[0];
            root.viewer = viewer;
            root.places = tracker;
            root.title = title.clone();
            root.asked.clear();
            root.chosen_in = None;
            let send = |command| ctx.send_viewport_cmd_to(ViewportId::ROOT, command);
            if let (Some(at), Some(size)) = (builder.position, builder.inner_size) {
                send(ViewportCommand::OuterPosition(at));
                send(ViewportCommand::InnerSize(size));
            }
            send(ViewportCommand::Title(title));
            send(ViewportCommand::Visible(true));
            send(ViewportCommand::Focus);
            self.root_shown = true;
            self.front = ViewportId::ROOT;
            ctx.request_repaint_of(ViewportId::ROOT);
            return;
        }
        let id = ViewportId::from_hash_of(("slideglance-window", self.next));
        self.next += 1;
        self.windows.push(Window {
            id,
            viewer,
            title,
            places: tracker,
            builder,
            asked: Vec::new(),
            chosen_in: None,
        });
        self.front = id;
        ctx.request_repaint_of(ViewportId::ROOT);
    }

    /// Closes the window at `at`: saves its place and lets its viewer and session go. The first
    /// window is hidden instead, with an empty viewer, since closing it ends the app.
    fn close(&mut self, ctx: &Context, at: usize) {
        self.save_places(at);
        let id = self.windows[at].id;
        self.dialogs.forget(id);
        if id == ViewportId::ROOT {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            let viewer = self.viewer();
            let root = &mut self.windows[0];
            root.viewer = viewer;
            root.asked.clear();
            self.root_shown = false;
        } else {
            self.windows.remove(at);
            ctx.request_repaint_of(ViewportId::ROOT);
        }
        if self.front == id {
            self.front = self.shown().last().map_or(ViewportId::ROOT, |w| w.id);
            ctx.send_viewport_cmd_to(self.front, ViewportCommand::Focus);
        }
        for window in self.windows.iter().filter(|w| w.id != id) {
            ctx.request_repaint_of(window.id);
        }
    }

    /// Hands the dialog's answer to the window `window` that asked for it, if it is still open;
    /// the answer of a window closed meanwhile is dropped.
    fn answer(&mut self, ctx: &Context, window: ViewportId, answer: Answered) {
        if !self.shown().any(|w| w.id == window) {
            return;
        }
        match answer {
            Answered::Open(Some(path)) => self.open(ctx, window, &path, false),
            Answered::Open(None) => {}
            Answered::Location(chosen) => {
                if let Some(at) = self.index(window) {
                    self.windows[at].viewer.answer_location(chosen);
                    ctx.request_repaint_of(window);
                }
            }
        }
    }

    /// What the first window's viewer asked for while no frame of it runs: the menu bar's
    /// commands, run here, and the windows and dialogs they asked for. A page opened over it
    /// (settings, about, shortcuts) shows the window.
    fn hidden_root(&mut self, ctx: &Context) {
        let root = &mut self.windows[0];
        for asked in mem::take(&mut root.asked) {
            match asked {
                Asked::Command(command) => {
                    root.viewer.run(ctx, command);
                }
                Asked::Recent(index) => {
                    root.viewer.run_recent(index);
                }
            }
        }
        let shows_page = root.viewer.page().is_some();
        let info = ViewportInfo::default();
        for request in root.viewer.take_window_requests() {
            self.request(ctx, ViewportId::ROOT, request, &info);
        }
        // A dialog is a sheet on a window: the start page's window comes back for it.
        let asked = take_ask(&mut self.windows[0].viewer);
        if let Some(ask) = &asked {
            self.dialogs.ask(ViewportId::ROOT, ask.clone());
            ctx.request_repaint_of(ViewportId::ROOT);
        }
        if (shows_page || asked.is_some()) && !self.root_shown {
            let viewer = mem::take(&mut self.windows[0].viewer);
            self.new_window(ctx, Placement::Kept, viewer);
        }
    }

    /// Hands the menu bar's choices to the window in front, which runs them in its frame; a row
    /// of the window list brings its window forward.
    #[cfg(target_os = "macos")]
    fn take_menu_choices(&mut self, ctx: &Context) {
        let Some(menu) = &mut self.menu else {
            return;
        };
        let choices = menu.take_choices();
        for choice in choices {
            let asked = match choice {
                MenuChoice::Window(place) => {
                    if let Some(window) = self.shown().nth(place) {
                        ctx.send_viewport_cmd_to(window.id, ViewportCommand::Focus);
                    }
                    continue;
                }
                MenuChoice::Command(command) => Asked::Command(command),
                MenuChoice::Recent(index) => Asked::Recent(index),
            };
            let target = self.target();
            if let Some(at) = self.index(target) {
                self.windows[at].asked.push(asked);
                ctx.request_repaint_of(target);
            }
        }
        if !self.root_shown && self.shown().next().is_none() {
            self.update_menu(0);
        }
    }

    /// Sets the menu bar's rows from the viewer of the window at `at`, the one in front, and
    /// lists the windows shown.
    fn update_menu(&mut self, at: usize) {
        #[cfg(target_os = "macos")]
        {
            let front = self.front;
            let listed: Vec<ListedWindow> = self
                .shown()
                .map(|w| ListedWindow {
                    title: w.title.clone(),
                    front: w.id == front,
                })
                .collect();
            let Some(menu) = &mut self.menu else {
                return;
            };
            let viewer = &mut self.windows[at].viewer;
            if menu.update(viewer, &listed).is_err() {
                viewer.notify(Message::from(VIEWER_MENU_FAILED));
                self.menu = None;
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = at;
    }

    /// 「컴퓨터에 설치된 글꼴 사용」 changed in a window's settings: the app font set is read
    /// again with the installed fonts or without them, every window takes it and opens its
    /// presentation again, and the installed fonts are watched only while they are read.
    fn follow_font_setting(&mut self, ctx: &Context, at: usize) {
        let wanted = self.windows[at].viewer.settings().installed_fonts;
        let reads = self
            .fonts
            .as_ref()
            .is_some_and(|set| set.installed().is_some());
        if wanted == reads || self.fonts.is_none() {
            return;
        }
        let installed = wanted.then(InstalledFonts::system);
        let (fonts, message) = desktop_fonts(
            self.font_store.clone(),
            installed,
            VIEWER_FONTS_INSTALLED_ONLY,
        );
        self.font_watch = fonts
            .as_ref()
            .and_then(|set| set.installed())
            .and_then(|installed| FontWatch::new(installed));
        self.fonts = fonts;
        for window in &mut self.windows {
            window.viewer.set_app_fonts(self.fonts.clone());
            window.viewer.reopen();
            if let Some(message) = &message {
                window.viewer.notify(message.clone());
            }
            ctx.request_repaint_of(window.id);
        }
    }

    /// A font installed or removed: the folders' listing is read again and, when the index
    /// changed, every window builds its presentation again; only the slides whose families the
    /// change touched are laid out again.
    fn follow_fonts(&mut self, ctx: &Context) {
        if self.font_watch.as_ref().is_some_and(FontWatch::take)
            && self
                .fonts
                .as_ref()
                .and_then(|set| set.installed())
                .is_some_and(|installed| installed.refresh())
        {
            for window in &mut self.windows {
                window.viewer.installed_fonts_changed();
                ctx.request_repaint_of(window.id);
            }
        }
    }

    /// The places the app data keeps now, the defaults when they do not read.
    fn kept_places(&self) -> WindowPlaces {
        self.windows[0]
            .viewer
            .app_data()
            .map(|data| read_places(data).value)
            .unwrap_or_default()
    }

    /// Saves where the window at `at` stands ([`WindowTracker::save`]).
    fn save_places(&mut self, at: usize) {
        let Window { viewer, places, .. } = &mut self.windows[at];
        if !places.unsaved() {
            return;
        }
        if let Some(data) = viewer.app_data() {
            // A failure is logged with its kind by the tracker and the place stays unsaved, tried
            // again when the window closes; no bar tells it.
            let _ = places.save(data);
        }
    }
}

#[cfg(test)]
mod windows;

#[cfg(test)]
mod tests {
    use eframe::egui::{Rect, ViewportInfo, pos2, vec2};
    use typecore_app::window_place::{Display, Place, WindowPlaces};

    use super::Placement;

    const MONITOR: Display = Display {
        width: 2048,
        height: 1250,
        scale: 200,
    };

    /// 「새 창」 opens at the outer corner and inner size of the window it copies, as
    /// PowerPoint's 「새 창」 does; a presentation opened in a new window takes the place the app
    /// data keeps, whatever other windows stand there (no cascade).
    #[test]
    fn a_new_window_opens_where_powerpoint_opens_it() {
        let info = ViewportInfo {
            monitor_size: Some(vec2(2048.0, 1250.0)),
            native_pixels_per_point: Some(2.0),
            outer_rect: Some(Rect::from_min_size(pos2(300.0, 120.0), vec2(1200.0, 828.0))),
            inner_rect: Some(Rect::from_min_size(pos2(300.0, 148.0), vec2(1200.0, 800.0))),
            ..ViewportInfo::default()
        };
        let copy = Placement::of(&info);
        assert_eq!(
            copy,
            Placement::At {
                at: pos2(300.0, 120.0),
                size: vec2(1200.0, 800.0),
                display: Some(MONITOR),
            }
        );
        let (builder, _) = copy.open("분기 보고", WindowPlaces::default());
        assert_eq!(builder.position, Some(pos2(300.0, 120.0)));
        assert_eq!(builder.inner_size, Some(vec2(1200.0, 800.0)));

        let kept = WindowPlaces {
            places: vec![Place {
                display: MONITOR,
                x: 100.0,
                y: 180.0,
                width: 1600.0,
                height: 900.0,
                maximized: false,
            }],
        };
        for _ in 0..3 {
            let (builder, _) = Placement::Kept.open("제품 소개", kept.clone());
            assert_eq!(builder.position, Some(pos2(100.0, 180.0)));
            assert_eq!(builder.inner_size, Some(vec2(1600.0, 900.0)));
        }
        assert_eq!(Placement::of(&ViewportInfo::default()), Placement::Kept);
    }
}
