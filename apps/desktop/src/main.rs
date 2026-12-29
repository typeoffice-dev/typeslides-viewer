//! `typeslides-viewer [<presentation folder or PPTX file>]`: the viewer in a desktop window.
//! Without an argument it shows the start page: the open dialog, the drop sentence and the
//! recent presentations, kept in the app data folder the editor shares. A presentation folder
//! is shown as its writer changes it on disk, without taking the write lock, so whoever writes
//! it keeps writing it; a PPTX file is imported in memory, read-only. The app font set is the
//! directory `$TYPECORE_FONTS` names, else the one packaged with the app, and the fonts
//! installed on the machine are read between the deck's and the set's ([`fonts`]); without the
//! set the slides are drawn with the installed fonts alone.
//! 「PDF로 내보내기」 opens the viewer's dialog, which starts at the presentation's name and
//! the folder it is in; showing the file in the Finder and opening it are the system's,
//! through the `export` module. The UI language is the one the settings
//! chose, else the first of the system's languages the viewer supports. The window draws in the look the viewer and the editor share
//! (`typecore-look`), its UI fonts from the same app font set the slides use. 「열기」 runs
//! through the viewer's command table, which the window answers with the open dialog
//! (`viewer.answer_open()`); it and the export's save dialog are the system's, shown after the
//! frame through one host ([`dialogs`]). On macOS the menu bar is built from the viewer's menu table
//! ([`menu`]), its 「최근 사용한 파일 열기」 submenu from the recent list. Each presentation opens
//! in a window of its own, the windows sharing the fonts, pictures, settings and menu bar
//! ([`host`], viewer.md 「여러 창」); the paths given on the command line open as 「열기」 opens
//! them, the first in the first window and each next one in a window of its own.

#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

#[cfg(not(target_arch = "wasm32"))]
use typecore_desktop::host;

#[cfg(not(target_arch = "wasm32"))]
use crate::seams::ViewerDesktop;
#[cfg(target_os = "macos")]
use typecore_desktop::{click_counts, dialog_language, open_documents, window_moves};

#[cfg(not(target_arch = "wasm32"))]
use typecore_app::opening::OpeningCore;
#[cfg(not(target_arch = "wasm32"))]
use typecore_desktop::fonts::{app_font_dir, font_store};
#[cfg(not(target_arch = "wasm32"))]
use typeslides_viewer::{VIEWER, give_hidden_frames};

#[cfg(not(target_arch = "wasm32"))]
use eframe::egui::{Context, RawInput, Ui, ViewportId};
#[cfg(not(target_arch = "wasm32"))]
use eframe::{App, Frame, NativeOptions, Result as RunResult};
#[cfg(not(target_arch = "wasm32"))]
use typecore_app::wheel::WheelEnds;
#[cfg(not(target_arch = "wasm32"))]
use typecore_compose::InputText;
#[cfg(not(target_arch = "wasm32"))]
use typecore_look::pace;
#[cfg(target_os = "macos")]
use winit::platform::macos::EventLoopBuilderExtMacOS as _;

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> RunResult {
    // Held until the windows close, so the lines of the whole run reach the file.
    let _log = desktop::app_log();
    let exe = std::env::current_exe().ok();
    let paths: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let font_dir = app_font_dir(typecore_font::env::FONTS.get(), exe.as_deref());
    let store = font_store(&VIEWER, font_dir);
    let (viewer, fonts) = desktop::viewer(paths.is_empty(), store.clone());
    let places = desktop::places(&viewer);
    // Before AppKit starts and reads the app's languages for its panels.
    #[cfg(target_os = "macos")]
    dialog_language::follow(viewer.chosen_language());
    let options = NativeOptions {
        viewport: desktop::viewport(viewer.window_title().as_str(), &places),
        // The windows' places are kept in the app data the viewer shares with the editor
        // ([`WindowTracker`](typecore_app::window_place::WindowTracker)), never in a store
        // of eframe's own.
        persist_window: false,
        // The viewer does not take the keyboard itself when it starts: opened from the Finder
        // or the Dock it comes forward through LaunchServices, and started in the background
        // (`open -g`) it leaves the frontmost app frontmost.
        #[cfg(target_os = "macos")]
        event_loop_builder: Some(Box::new(|builder| {
            builder.with_activate_ignoring_other_apps(false);
        })),
        ..NativeOptions::default()
    };
    eframe::run_native(
        "typeslides-viewer",
        options,
        Box::new(move |creation| {
            // A failure leaves the Finder's documents unopened in a running app, which goes to
            // the app's log; the command line, 「열기」 and dropping still open them.
            #[cfg(target_os = "macos")]
            if let Err(why) = open_documents::install(&creation.egui_ctx) {
                log::warn!("the Finder's open-documents event is not received: {why:?}");
            }
            // Without the monitor a double click is told by the frames' times.
            #[cfg(target_os = "macos")]
            if !click_counts::install() {
                log::warn!("the system's click counts are not received");
            }
            #[cfg(target_os = "macos")]
            window_moves::install(&creation.egui_ctx);
            let ctx = &creation.egui_ctx;
            host::install(host::Host::with_seams(
                ctx,
                viewer,
                (fonts, store),
                places,
                seams::system(),
            ));
            host::with::<ViewerDesktop, _>(|host| {
                for path in &paths {
                    host.open_given(ctx, path);
                }
            });
            Ok(Box::new(Windows::default()))
        }),
    )
}

/// The app eframe runs: its first window's logic and frame, which run the host's.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
struct Windows {
    /// The ends of scroll gestures held a frame, so that a slow frame does not discard the moves.
    wheel: WheelEnds,
    /// The text around the caret of the field being typed in, for the system's input method.
    input_text: InputText,
}

#[cfg(not(target_arch = "wasm32"))]
impl App for Windows {
    fn raw_input_hook(&mut self, ctx: &Context, raw_input: &mut RawInput) {
        self.wheel.apply(ctx, raw_input);
        self.input_text.before_frame(raw_input);
    }

    fn logic(&mut self, ctx: &Context, frame: &mut Frame) {
        // What moves is paced at the refresh rate of the display the window stands on.
        let rate = frame
            .winit_window()
            .and_then(|w| w.current_monitor())
            .and_then(|m| m.refresh_rate_millihertz());
        pace::frame_begins(ctx, rate);
        host::with::<ViewerDesktop, _>(|host| host.logic(ctx));
        give_hidden_frames(ctx, Instant::now());
    }

    fn on_exit(&mut self) {
        host::with::<ViewerDesktop, _>(host::Host::exit);
        media::end_players();
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut Frame) {
        debug_assert_eq!(ui.ctx().viewport_id(), ViewportId::ROOT);
        host::with::<ViewerDesktop, _>(|host| host.root_ui(ui));
        self.input_text.after_frame(ui.ctx(), frame.winit_window());
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[cfg(not(target_arch = "wasm32"))]
mod media;
#[cfg(not(target_arch = "wasm32"))]
mod seams;
#[cfg(test)]
mod windows;

/// The about data the build generated: the version, the commit and the open-source list.
#[cfg(not(target_arch = "wasm32"))]
mod about {
    include!(concat!(env!("OUT_DIR"), "/about.rs"));
}

#[cfg(not(target_arch = "wasm32"))]
mod desktop {
    use std::sync::Arc;

    use eframe::egui::{IconData, ViewportBuilder};
    use eframe::icon_data::from_png_bytes;
    use typecore_app::opening::OpeningCore;
    use typecore_app::settings::SettingsCore;
    use typecore_font::{AppFonts, InstalledFonts};
    use typecore_look::tokens::window::MIN_WINDOW;
    #[cfg(target_os = "macos")]
    use typecore_look::tokens::window::WINDOW_BUTTONS_WIDTH;
    use typeslides_viewer::Viewer;

    use std::io;
    use std::path::Path;
    use typecore_app::font_store::FontStore;
    use typecore_app::window_place::{WindowPlaces, read_places};
    use typecore_apphost::app_data::AppData;
    use typecore_apphost::app_log::AppLog;
    use typecore_apphost::fetch::HttpTransport;
    use typecore_apphost::file_manager;
    #[cfg(target_os = "macos")]
    use typecore_desktop::dialog_language;
    use typecore_desktop::editor::Editor;
    use typeslides_panels::keys::VIEWER_FONTS_INSTALLED_ONLY;
    use typeslides_viewer::APP_ICON_PNG;
    use typeslides_viewer::LinkHost;
    use typeslides_viewer::VIEWER;
    use typeslides_viewer::font_fetch::FONT_USER_AGENT;

    use crate::about::ABOUT;
    use crate::media::Media;
    use typecore_desktop::export::Host;
    use typecore_desktop::fonts::desktop_fonts;
    use typeslides_viewer::presenter::SystemDisplays;

    /// The window's inner size when no place is kept for it.
    const DEFAULT_SIZE: [f32; 2] = [1280.0, 800.0];

    /// The bundle names of the viewer's editor app: its own, then the one earlier versions were
    /// installed under.
    const EDITOR_APPS: &[&str] = &["TypeSlides Editor.app", "TypeSlides Editor.app"];

    /// What opens a file or presentation a show's link names, once the person confirmed it: the
    /// app the system gives its kind.
    struct Links;

    impl LinkHost for Links {
        fn open(&self, file: &Path) -> io::Result<()> {
            file_manager::open(file)
        }
    }

    /// The window places the app data keeps, read as the defaults when they do not read: no bar
    /// tells it, the reason goes to the log ([`read_places`]).
    pub fn places(viewer: &Viewer) -> WindowPlaces {
        viewer
            .app_data()
            .map(|data| read_places(data).value)
            .unwrap_or_default()
    }

    /// The TypeSlides icon, which eframe sets as the app's icon at runtime (the Dock's on
    /// macOS, the taskbar's on Windows) in place of the bundle's. The PNG is committed with the
    /// app and decodes; were it ever not to, an empty icon leaves the bundle's in place.
    fn app_icon() -> Arc<IconData> {
        match from_png_bytes(APP_ICON_PNG) {
            Ok(icon) => Arc::new(icon),
            Err(e) => {
                log::warn!("the app icon does not decode: {e}");
                Arc::new(IconData::default())
            }
        }
    }

    /// A window as it opens, titled `title`: at the place it was last left on its display,
    /// else at its default size, never smaller than the smallest window the viewer draws for.
    /// On macOS its content runs under the system's title bar (a full-size content view), so
    /// the viewer draws the title bar under the system's window buttons.
    pub fn viewport(title: &str, places: &WindowPlaces) -> ViewportBuilder {
        let mut viewport = ViewportBuilder::default()
            .with_icon(app_icon())
            .with_title(title)
            .with_min_inner_size(MIN_WINDOW)
            .with_drag_and_drop(true);
        viewport = match places.last() {
            Some(place) => viewport
                .with_position(place.position())
                .with_inner_size(place.size())
                .with_maximized(place.maximized),
            None => viewport.with_inner_size(DEFAULT_SIZE),
        };
        #[cfg(target_os = "macos")]
        {
            viewport = viewport
                .with_fullsize_content_view(true)
                .with_titlebar_shown(false)
                .with_title_shown(false);
        }
        viewport
    }

    /// The system's languages, most wanted first. On macOS the process's own list starts with
    /// the language the app wrote for its dialogs ([`dialog_language`]), so the global one is
    /// read.
    fn system_languages() -> Vec<String> {
        #[cfg(target_os = "macos")]
        if let Some(languages) = dialog_language::system_languages() {
            return languages;
        }
        sys_locale::get_locales().collect()
    }

    /// A viewer as every window of this system starts: its words in the app font set
    /// `fonts` (the UI fonts too), the system's languages, the about page's data, the export and
    /// link hosts, the open dialog answered and the app data of this system.
    pub fn configured(fonts: Option<Arc<AppFonts>>, store: Option<FontStore>) -> Viewer {
        let mut viewer = Viewer::default();
        viewer.set_system_languages(system_languages());
        viewer.set_about(ABOUT);
        viewer.set_app_fonts(fonts);
        // The groups a presentation needs are fetched only on the user's confirmation.
        if let Some(store) = store {
            viewer.set_font_store(store);
            viewer.set_font_transport(Arc::new(HttpTransport::new(FONT_USER_AGENT)));
        }
        #[cfg(target_os = "macos")]
        viewer.draw_title_bar(WINDOW_BUTTONS_WIDTH);
        viewer.set_export_host(Arc::new(Host));
        viewer.set_editor_host(Arc::new(Editor::new(EDITOR_APPS)));
        viewer.set_link_host(Arc::new(Links));
        viewer.set_display_host(Arc::new(SystemDisplays));
        viewer.set_media_host(Arc::new(Media::new()));
        viewer.answer_open();
        if let Some(data) = AppData::system(VIEWER) {
            viewer.set_app_data(data);
        }
        viewer
    }

    /// The app's log in this system's app data folder (`typeslides_viewer::app_log`); `None`
    /// when the system names no data folder or the log cannot be started, which goes to the
    /// standard error since no log takes it.
    pub fn app_log() -> Option<AppLog> {
        let data = AppData::system(VIEWER)?;
        AppLog::install(&VIEWER, data.dir())
            .map_err(|why| eprintln!("typeslides-viewer: the app's log is not written: {why}"))
            .ok()
    }

    /// The first window's viewer, with the app font set over `store` and the fonts installed
    /// on this system ([`desktop_fonts`]), and the font set, which the UI fonts come from too;
    /// that the app set could not be read is shown in its status line. With no presentation
    /// given (`startup`), it opens what 「시작할 때」 asks for.
    pub fn viewer(startup: bool, store: Option<FontStore>) -> (Viewer, Option<Arc<AppFonts>>) {
        let mut viewer = configured(None, store.clone());
        // The settings read with the app data say whether the installed fonts are read.
        let installed = viewer
            .settings()
            .installed_fonts
            .then(InstalledFonts::system);
        let (fonts, message) = desktop_fonts(store, installed, VIEWER_FONTS_INSTALLED_ONLY);
        viewer.set_app_fonts(fonts.clone());
        if startup {
            viewer.open_startup();
        }
        match (&fonts, message) {
            (Some(_), Some(message)) => viewer.notify(message),
            (None, Some(message)) => viewer.fail(message),
            (_, None) => {}
        }
        (viewer, fonts)
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use typecore_app::dispatch::DispatchCore;
    use typecore_app::window_place::WindowPlaces;
    use typecore_commands::CoreCommand;
    use typeslides_viewer::commands::Command;

    /// The window answers 「열기」 with its dialog, so the command runs from the start.
    #[test]
    fn the_desktop_viewer_answers_open() {
        let (viewer, _) = super::desktop::viewer(false, None);
        assert!(viewer.enabled(Command::Core(CoreCommand::Open)));
    }

    /// The window carries the TypeSlides icon, so eframe sets it as the app's icon in place of
    /// egui's own.
    #[test]
    fn the_window_carries_the_app_icon() {
        let viewport = super::desktop::viewport("TypeSlides Viewer", &WindowPlaces::default());
        let icon = viewport.icon.expect("the window has an icon");
        assert_eq!((icon.width, icon.height), (1024, 1024));
        assert_eq!(icon.rgba.len(), 1024 * 1024 * 4);
        // The 100 px margin of a macOS app icon is transparent.
        assert_eq!(icon.rgba[3], 0, "the corner is transparent");
    }
}
