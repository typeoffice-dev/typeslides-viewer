//! `slideglance-viewer [<presentation folder or PPTX file>]`: the viewer in a desktop window.
//! Without an argument it shows the start page: the open dialog, the drop sentence and the
//! recent presentations, kept in the app data folder the editor shares. A presentation folder
//! is shown as its writer changes it on disk, without taking the write lock, so whoever writes
//! it keeps writing it; a PPTX file is imported in memory, read-only. The app font set is the
//! directory `$SLIDEGLANCE_FONTS` names, else the one packaged with the app, and the fonts
//! installed on the machine are read between the deck's and the set's ([`fonts`]); without the
//! set the slides are drawn with the installed fonts alone.
//! 「PDF로 내보내기」 opens the viewer's dialog, which starts at the presentation's name and
//! the folder it is in; showing the file in the Finder and opening it are the system's,
//! through the `export` module. The UI language is the one the settings
//! chose, else the first of the system's languages the viewer supports. The window draws in the look the viewer and the editor share
//! (`slideglance-look`), its UI fonts from the same app font set the slides use. 「열기」 runs
//! through the viewer's command table, which the window answers with the open dialog
//! ([`Viewer::answer_open`]); it and the export's save dialog are the system's, shown after the
//! frame through one host ([`dialogs`]). On macOS the menu bar is built from the viewer's menu table
//! ([`menu`]), its 「최근 사용한 파일 열기」 submenu from the recent list.

#[cfg(target_os = "macos")]
mod menu;
// The one module of the workspace that may use `unsafe`: it receives macOS's open-documents
// event and nothing else (see its documentation).
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod open_documents;

#[cfg(not(target_arch = "wasm32"))]
use eframe::{NativeOptions, Result as RunResult};
#[cfg(not(target_arch = "wasm32"))]
use slideglance_viewer::window_place::WindowTracker;
#[cfg(target_os = "macos")]
use winit::platform::macos::EventLoopBuilderExtMacOS as _;

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> RunResult {
    let exe = std::env::current_exe().ok();
    let (viewer, fonts) = desktop::viewer(
        std::env::args_os().skip(1).collect(),
        fonts::app_font_dir(std::env::var_os("SLIDEGLANCE_FONTS"), exe.as_deref()),
    );
    let places = desktop::places(&viewer);
    // Before AppKit starts and reads the app's languages for its panels.
    #[cfg(target_os = "macos")]
    dialog_language::follow(viewer.chosen_language());
    let options = NativeOptions {
        viewport: desktop::viewport(&viewer, &places),
        // The window's place is kept in the app data the viewer shares with the editor
        // ([`WindowTracker`]), never in a store of eframe's own.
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
        "slideglance-viewer",
        options,
        Box::new(|creation| {
            // A failure leaves the Finder's documents unopened in a running window, which goes
            // to the app's log; the command line, 「열기」 and dropping still open them.
            #[cfg(target_os = "macos")]
            if let Err(why) = open_documents::install(&creation.egui_ctx) {
                log::warn!("the Finder's open-documents event is not received: {why:?}");
            }
            Ok(Box::new(desktop::Window::new(
                &creation.egui_ctx,
                viewer,
                fonts,
                WindowTracker::new(places),
            )))
        }),
    )
}

#[cfg(not(target_arch = "wasm32"))]
mod colour;
#[cfg(target_os = "macos")]
mod dialog_language;
#[cfg(not(target_arch = "wasm32"))]
mod dialogs;
#[cfg(not(target_arch = "wasm32"))]
mod export;
#[cfg(not(target_arch = "wasm32"))]
mod fonts;
#[cfg(not(target_arch = "wasm32"))]
mod motion;

/// The about data the build generated: the version, the commit and the open-source list.
#[cfg(not(target_arch = "wasm32"))]
mod about {
    include!(concat!(env!("OUT_DIR"), "/about.rs"));
}

#[cfg(not(target_arch = "wasm32"))]
mod desktop {
    use std::ffi::OsString;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use eframe::egui::{Context, IconData, Ui, ViewportBuilder, ViewportCommand};
    use eframe::icon_data::from_png_bytes;
    use eframe::{App, Frame};
    use slideglance_font::{AppFonts, InstalledFonts};
    #[cfg(target_os = "macos")]
    use slideglance_l10n::Language;
    #[cfg(target_os = "macos")]
    use slideglance_l10n::Message;
    use slideglance_look::tokens::window::MIN_WINDOW;
    #[cfg(target_os = "macos")]
    use slideglance_look::tokens::window::WINDOW_BUTTONS_WIDTH;
    use slideglance_viewer::Viewer;
    use slideglance_viewer::about::APP_ICON_PNG;
    use slideglance_viewer::app_data::AppData;
    #[cfg(target_os = "macos")]
    use slideglance_viewer::keys::VIEWER_MENU_FAILED;
    use slideglance_viewer::window_place::{WindowPlaces, WindowTracker, read_places};

    use crate::about::ABOUT;
    use crate::colour;
    use crate::dialogs::{FileDialogs, Rfd};
    use crate::export::Host;
    use crate::fonts::{FontWatch, desktop_fonts};
    #[cfg(target_os = "macos")]
    use crate::menu::MenuBar;
    use crate::motion::SystemMotion;

    /// The window's inner size when no place is kept for it.
    const DEFAULT_SIZE: [f32; 2] = [1280.0, 800.0];

    /// The window: the viewer, drained of the writer's changes before each frame, with the
    /// file dialogs it asks for, the title last given to the window, the app font set its UI
    /// fonts come from, the watch over the installed fonts' folders, where the window stands on
    /// each display, the system's reduced-motion setting and, on macOS, the menu bar.
    pub struct Window {
        viewer: Viewer,
        dialogs: FileDialogs<Rfd>,
        title: String,
        fonts: Option<Arc<AppFonts>>,
        font_watch: Option<FontWatch>,
        places: WindowTracker,
        motion: SystemMotion,
        #[cfg(target_os = "macos")]
        menu: Option<MenuBar>,
        /// The language last written for the system's dialogs.
        #[cfg(target_os = "macos")]
        dialog_language: Option<Language>,
    }

    impl Window {
        /// The window over `viewer`, the viewer's look applied to `ctx` once: the style, and
        /// the UI fonts of `fonts` in the viewer's UI language. On macOS the menu bar is built and
        /// made the app's; when it cannot be, the window runs without it and says why in the
        /// status line.
        pub fn new(
            ctx: &Context,
            mut viewer: Viewer,
            fonts: Option<Arc<AppFonts>>,
            places: WindowTracker,
        ) -> Self {
            if let Some(app) = &fonts {
                let language = viewer.language();
                viewer.look_mut().set_fonts(ctx, app, language);
            }
            viewer.look().apply(ctx);
            let title = viewer.window_title().as_str().to_owned();
            #[cfg(target_os = "macos")]
            let menu = match MenuBar::new(ctx, &viewer) {
                Ok(menu) => Some(menu),
                Err(_) => {
                    viewer.notify(Message::from(VIEWER_MENU_FAILED));
                    None
                }
            };
            let font_watch = fonts
                .as_ref()
                .and_then(|set| set.installed())
                .and_then(|installed| FontWatch::new(installed));
            #[cfg(target_os = "macos")]
            let dialog_language = viewer.chosen_language();
            Window {
                viewer,
                dialogs: FileDialogs::new(Rfd),
                #[cfg(target_os = "macos")]
                dialog_language,
                title,
                fonts,
                font_watch,
                places,
                motion: SystemMotion::new(),
                #[cfg(target_os = "macos")]
                menu,
            }
        }
    }

    impl App for Window {
        fn logic(&mut self, ctx: &Context, frame: &mut Frame) {
            #[cfg(target_os = "macos")]
            if let Some(menu) = &mut self.menu
                && menu.update(ctx, &mut self.viewer).is_err()
            {
                self.viewer.notify(Message::from(VIEWER_MENU_FAILED));
                self.menu = None;
            }
            // The documents the Finder asked the running app to open, as 「열기」 opens them.
            #[cfg(target_os = "macos")]
            for path in crate::open_documents::take() {
                self.viewer.open_path(&path);
            }
            self.dialogs.update(ctx, frame, &mut self.viewer);
            // A font installed or removed: the folders' listing is read again and, when the
            // index changed, the presentation is built again; only the slides whose families
            // the change touched are laid out again.
            if self.font_watch.as_ref().is_some_and(FontWatch::take)
                && self
                    .fonts
                    .as_ref()
                    .and_then(|set| set.installed())
                    .is_some_and(|installed| installed.refresh())
            {
                self.viewer.faces_arrived();
            }
            if let Some(reduce) = self.motion.reduce() {
                self.viewer.set_system_motion(reduce);
            }
            colour::tag_srgb();
            self.viewer.logic(ctx);
            let tracked = self.places.track(&ctx.input(|i| i.viewport().clone()));
            for command in tracked.commands {
                ctx.send_viewport_cmd(command);
            }
            if tracked.save {
                self.save_places();
            }
            // The system's dialogs follow the language chosen from the next launch on.
            #[cfg(target_os = "macos")]
            if self.viewer.chosen_language() != self.dialog_language {
                self.dialog_language = self.viewer.chosen_language();
                crate::dialog_language::follow(self.dialog_language);
            }
            // The UI fonts follow the UI language: made again only when it changed.
            let language = self.viewer.language();
            if let Some(app) = &self.fonts
                && self.viewer.look().fonts().map(|(l, _)| l) != Some(language)
            {
                self.viewer.look_mut().set_fonts(ctx, app, language);
            }
        }

        fn on_exit(&mut self) {
            if self.places.unsaved() {
                self.save_places();
            }
        }

        fn ui(&mut self, ui: &mut Ui, _frame: &mut Frame) {
            self.viewer.show(ui);
            let title = self.viewer.window_title();
            if title.as_str() != self.title {
                self.title = title.as_str().to_owned();
                ui.send_viewport_cmd(ViewportCommand::Title(self.title.clone()));
            }
        }
    }

    impl Window {
        /// Saves where the window stands on each display ([`WindowTracker::save`]).
        fn save_places(&mut self) {
            if let Some(data) = self.viewer.app_data() {
                // A failure is logged with its kind by the tracker and the places stay unsaved,
                // tried again when the window closes; no bar tells it.
                let _ = self.places.save(data);
            }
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

    /// The SlideGlance icon, which eframe sets as the app's icon at runtime (the Dock's on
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

    /// The window as it opens: at the place it was last left on its display, else at its
    /// default size, never smaller than the smallest window the viewer draws for. On macOS its
    /// content runs under the system's title bar (a full-size content view), so the viewer
    /// draws the title bar under the system's window buttons.
    pub fn viewport(viewer: &Viewer, places: &WindowPlaces) -> ViewportBuilder {
        let mut viewport = ViewportBuilder::default()
            .with_icon(app_icon())
            .with_title(viewer.window_title().as_str())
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

    /// The viewer with its words in the app font set under `fonts` and the fonts installed on
    /// this system ([`desktop_fonts`]) and the app data of this system, having opened each of
    /// `paths` in turn as 「열기」 would (the last presentation that opens is shown, a path that
    /// is none answers with its bar over it), or the start page without one, and the font set,
    /// which the UI fonts come from too; that the app set could not be read is shown in its
    /// status line.
    pub fn viewer(paths: Vec<OsString>, fonts: Option<PathBuf>) -> (Viewer, Option<Arc<AppFonts>>) {
        let mut viewer = Viewer::default();
        viewer.set_system_languages(sys_locale::get_locales().collect());
        viewer.set_about(ABOUT);
        let (fonts, message) = desktop_fonts(fonts, InstalledFonts::system());
        viewer.set_app_fonts(fonts.clone());
        #[cfg(target_os = "macos")]
        viewer.draw_title_bar(WINDOW_BUTTONS_WIDTH);
        viewer.set_export_host(Arc::new(Host));
        viewer.set_link_host(Arc::new(Host));
        viewer.answer_open();
        if let Some(data) = AppData::system() {
            viewer.set_app_data(data);
        }
        if paths.is_empty() {
            viewer.open_startup();
        }
        for path in &paths {
            viewer.open_path(Path::new(path));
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
    use slideglance_viewer::Viewer;
    use slideglance_viewer::commands::Command;
    use slideglance_viewer::window_place::WindowPlaces;

    /// The window answers 「열기」 with its dialog, so the command runs from the start.
    #[test]
    fn the_desktop_viewer_answers_open() {
        let (viewer, _) = super::desktop::viewer(Vec::new(), None);
        assert!(viewer.enabled(Command::Open));
    }

    /// The window carries the SlideGlance icon, so eframe sets it as the app's icon in place of
    /// egui's own.
    #[test]
    fn the_window_carries_the_slideglance_icon() {
        let viewport = super::desktop::viewport(&Viewer::default(), &WindowPlaces::default());
        let icon = viewport.icon.expect("the window has an icon");
        assert_eq!((icon.width, icon.height), (1024, 1024));
        assert_eq!(icon.rgba.len(), 1024 * 1024 * 4);
        // The 100 px margin of a macOS app icon is transparent.
        assert_eq!(icon.rgba[3], 0, "the corner is transparent");
    }
}
