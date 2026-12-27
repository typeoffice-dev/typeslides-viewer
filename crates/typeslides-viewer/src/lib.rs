//! The viewer: `typeslides-canvas` in view mode, wrapped in the viewer's UI. It opens a deck
//! through `typeslides-session` and never edits it.
//!
//! Views, as PowerPoint names them ([`View`]): normal (slide list, navigation, zoom, find),
//! slide sorter (every slide as a picture in a grid), reading view (the slides one by one in
//! the window), slide show (the slides one by one on the whole screen) and presenter view
//! (the slide shown, the next one, the notes and the time the show has run). A show skips
//! the slides the deck hides. The whole deck exports to PDF through `typecore-pdf`
//! ([`Viewer::export_pdf`]).
//!
//! Every view draws its slides through the one canvas state, so they share one bound
//! ([`typeslides_canvas::SlideCache`]) and one invalidation. A deck opened from a folder is
//! watched: the watch asks for a frame when it takes a change, and [`Viewer::logic`] drains it
//! then, at most every [`DRAIN_INTERVAL`], the cadence the watch's bound is sized for, so a
//! change made by the writer is shown while nothing else moves and a window whose deck does
//! not change asks for no frame. The slides a build redrew are dropped from
//! the canvas and drawn again from the new build, in whichever view shows them.
//!
//! On the desktop the viewer opens a presentation folder or a PPTX file itself
//! ([`App::open_path`]): chosen in the open dialog the app shows when asked
//! ([`App::take_open_request`]), dropped on the window, or picked from the recent list
//! ([`recent`]), which it keeps in the app data folder the editor shares.
//!
//! What a user chose is kept in the app data and applied at once ([`settings`]): the display
//! language ([`Viewer::choose_language`]; the system's languages the app gives with
//! [`Viewer::set_system_languages`] are followed until one is chosen) and the viewer's own
//! values ([`Viewer::change_settings`]), each read by the behaviour it changes. The settings
//! page, the about page and the open-source license list are pages over the view
//! ([`Page`]); the app gives the about page its version and licenses ([`about`]).
//!
//! Every command the viewer offers is a row of one table ([`commands::COMMANDS`]): the bars,
//! the keyboard, the shortcuts page and the macOS menu bar the desktop app builds all read it,
//! and every one of them runs a command through [`Viewer::run`], which runs only what
//! [`Viewer::enabled`] allows.
//!
//! Every text the viewer shows is a key of its `strings/<language>/*.ftl`, one file for each
//! screen or area, written in the UI language each frame ([`Viewer::set_language`]); status
//! messages are kept as keys with their values ([`Message`]), so a language switch reaches
//! them too. A failure reaches the screen as a sentence of `errors.ftl` chosen by the kind of
//! the error ([`reason`]), never as the error's own text, and the copy rules of `viewer.md`
//! (no 「덱」, no other vendor's product name, no path, source position or code name) are
//! tested over every resource file and every message.

// The export thread takes a copy of the deck, and the deck model nests deep enough that the
// compiler checks the copy is `Send` past its default depth.
#![recursion_limit = "256"]

// The tests inside the crate share their helpers with the tests beside it, which name the
// crate from outside.
#[cfg(all(test, not(target_arch = "wasm32")))]
extern crate self as typeslides_viewer;
mod animations;
pub mod app_data;
pub mod changed;
mod clip;
pub mod commands;
pub mod comments;
pub mod components;
pub use typeslides_panels::widgets::{EffectDetail, SIDES};
pub mod dispatch;
mod download;
mod draw;
#[cfg(not(target_arch = "wasm32"))]
mod export;
#[cfg(not(target_arch = "wasm32"))]
mod export_ui;
mod find;
#[cfg(not(target_arch = "wasm32"))]
mod following;
pub mod font_fetch;
mod font_report;
pub mod frameless;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod frames_building;
mod gestures;
mod hiding;
pub mod hosts;
mod ink_edit;
pub use ink_edit::SLIDE_STROKES;
mod inking;
mod linked_folder;
#[cfg(not(target_arch = "wasm32"))]
mod linked_show;
mod links;
pub mod media;
mod normal;
mod notes_pane;
#[cfg(not(target_arch = "wasm32"))]
pub mod opening;
mod pdf;
mod phone;
mod pptx_export;
pub mod presenter;
mod print;
pub mod reason;
pub mod refusal;
pub mod settings;
mod settings_show;
pub mod settings_ui;
mod settings_view;
pub mod shell;
mod shortcuts;
mod show_host;
mod sorter;
mod stepped;
mod variants;
mod waiting_show;
#[cfg(target_arch = "wasm32")]
pub mod web_media;
#[cfg(not(target_arch = "wasm32"))]
pub mod windows;

mod l10n {
    include!(concat!(env!("OUT_DIR"), "/l10n.rs"));
}

#[cfg(not(target_arch = "wasm32"))]
use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::{Deref, DerefMut};
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use typecore_session::Opener;

use egui::{Context, Event, Theme, Ui};
use typecore_canvas::CanvasError;
use typecore_canvas::Zoom;
use typecore_doc::DocError;
use typecore_doc::FolderFace;
use typecore_font::AppFonts;
use typecore_l10n::{FALLBACK, Localizer, Message, Resources};
use typecore_look::gesture::{DoublePressReader, SwipeReader};
use typecore_look::wheel::WheelPager;
use typecore_look::widgets::{Bar, MessageKind};
use typecore_package::Unlocking;
use typecore_panels::comments::CommentsPane;
use typecore_panels::shown::Shown;
use typecore_panels::stepping::FrameShare;
use typecore_panels::web_address;
use typecore_pdf::PdfOutput;
use typecore_render::UiLanguage;
use typecore_session::Session;
use typeslides_canvas::{CanvasState, Skipped};
use typeslides_doc::folder_faces_changed;
use typeslides_model::deck::Deck;
use typeslides_panels::SlidesShownOf;
use typeslides_panels::print::PrintForm;
use typeslides_panels::show::ink::path::PointerPath;
use typeslides_panels::show::{LinkedShows, Replay, ShowWindow};
use typeslides_panels::{DeckView, Panel, shown_in_show};
pub use typeslides_pptx::Written;
use typeslides_session::LinkedFolder;
#[cfg(not(target_arch = "wasm32"))]
use typeslides_session::SlidesEvent;

use crate::commands::{
    COMMANDS, Command, ViewerCommand, ViewerCommandSpec, ViewerCommands, ViewerRow,
};
use crate::dispatch::SHOW_ONLY_KEYS;
#[cfg(not(target_arch = "wasm32"))]
use crate::hosts::SlidesDialog;
#[cfg(not(target_arch = "wasm32"))]
use crate::links::LinkDialog;
#[cfg(not(target_arch = "wasm32"))]
use typecore_app::following::Refresh;
use typecore_app::hooks::AppHooks;
use typecore_app::refusal::DocumentBuild;
use typecore_app::stepped::SteppedCore;
use typecore_app::texts::AppTexts;
use typecore_apphost::identity::AppIdentity;
use typecore_apphost::recent::RecentKind;
use typecore_doc::Files;
use typecore_package::ReadLimits;
use typecore_package::deferred::PackageOrigin;
use typecore_panels::unlocking::UnlockingTexts;
use typecore_registry::BuildProgress;
use typeslides_doc::ENTRY;
use typeslides_panels::unlocking::UNLOCKING_TEXTS;
use typeslides_session::TYPESLIDES;
use typeslides_session::{FOLDER, PPTX, SlidesSession};

use crate::keys::{
    VIEWER_FONTS_DOWNLOADING_TITLE__HINT, VIEWER_FONTS_MISSING_TITLE,
    VIEWER_SETTINGS_A11Y_MOTION__DESCRIPTION, VIEWER_SETTINGS_FETCH_ALL__DESCRIPTION,
    VIEWER_SETTINGS_INSTALLED_FONTS__DESCRIPTION, VIEWER_SETTINGS_LANGUAGE__DESCRIPTION,
    VIEWER_WEB_FONTS_FAILED_TITLE,
};
use crate::settings::OpenView;
use crate::settings::OpenZoom;
use crate::settings::Settings;
use typecore_app::App;
use typecore_app::AppCore;
use typecore_app::AppProduct;
#[cfg(not(target_arch = "wasm32"))]
use typecore_app::export_ui::ExportBarAction;
use typecore_app::hosts::BarCommand;
use typecore_app::hosts::Source;
use typecore_app::refusal::OpenRefusal;
use typecore_app::settings::AppSettings;
use typecore_app::settings::Section;
use typecore_app::settings_ui::Intent;
use typecore_app::shell::TitleView;
use typecore_registry::part::PartChanges;
use typeslides_registry::kinds::SLIDE;

#[cfg(not(target_arch = "wasm32"))]
pub use export::PdfSnapshot;
pub use find::{Hit, HitPlace};
pub use l10n::RESOURCES;

/// The keys of the texts the viewer shows: its own, and the shared panels' sentences of why a
/// presentation could not be read, of the dialogs a link pressed in a show opens and of the
/// questions before a protected or damaged PPTX opens, which both apps show.
pub mod keys {
    pub use crate::l10n::keys::*;
    pub use typecore_panels::keys::{
        PANELS_PASSWORD_CANCEL, PANELS_PASSWORD_FIELD, PANELS_PASSWORD_FILE_NAME,
        PANELS_PASSWORD_OPEN, PANELS_PASSWORD_RETRY, PANELS_PASSWORD_TITLE, PANELS_PASSWORD_WRONG,
        PANELS_REASON_ENCRYPTED, PANELS_REASON_ENCRYPTION_DAMAGED,
        PANELS_REASON_ENCRYPTION_UNSUPPORTED, PANELS_REASON_INTEGRITY, PANELS_REASON_NEEDS_REPAIR,
        PANELS_REASON_READ_FAILED, PANELS_REASON_SOURCE, PANELS_REASON_TOO_LARGE,
        PANELS_REASON_TOO_MANY_PARTS, PANELS_REASON_TOO_MUCH_CONTENT, PANELS_REASON_UNKNOWN,
        PANELS_REASON_WRONG_PASSWORD, PANELS_REPAIR_CANCEL, PANELS_REPAIR_DO, PANELS_REPAIR_DONE,
        PANELS_UNVERIFIED_NO, PANELS_UNVERIFIED_QUESTION, PANELS_UNVERIFIED_TITLE,
        PANELS_UNVERIFIED_YES,
    };
    pub use typeslides_panels::keys::{
        VIEWER_LINK_CANCEL, VIEWER_LINK_DEPTH, VIEWER_LINK_DEPTH_HINT, VIEWER_LINK_DEPTH_TITLE,
        VIEWER_LINK_FILE, VIEWER_LINK_FILE_TITLE, VIEWER_LINK_KIND, VIEWER_LINK_KIND_HINT,
        VIEWER_LINK_KIND_TITLE, VIEWER_LINK_MACRO, VIEWER_LINK_MACRO_HINT, VIEWER_LINK_MACRO_TITLE,
        VIEWER_LINK_MISSING, VIEWER_LINK_MISSING_TITLE, VIEWER_LINK_MISSING_WHERE, VIEWER_LINK_OK,
        VIEWER_LINK_OPEN, VIEWER_LINK_OPEN_HINT, VIEWER_LINK_PRESENTATION,
        VIEWER_LINK_PRESENTATION_SLIDE, VIEWER_LINK_PRESENTATION_TITLE, VIEWER_LINK_PROGRAM,
        VIEWER_LINK_PROGRAM_HINT, VIEWER_LINK_PROGRAM_TITLE, VIEWER_LINK_REMOTE,
        VIEWER_LINK_REMOTE_HINT, VIEWER_LINK_REMOTE_TITLE, VIEWER_LINK_UNREADABLE,
        VIEWER_LINK_UNREADABLE_TITLE, VIEWER_LINK_VERB, VIEWER_LINK_VERB_HINT,
        VIEWER_LINK_VERB_TITLE, VIEWER_PASSWORD_PROMPT, VIEWER_REASON_LAYOUT,
        VIEWER_REASON_MERGE_PARTS, VIEWER_REASON_MERGE_STRICT, VIEWER_REASON_NO_PRESENTATION,
        VIEWER_REASON_NOT_PACKAGE, VIEWER_REASON_OLD_FORMAT, VIEWER_REASON_PART_TOO_LARGE,
        VIEWER_REASON_SCRIPT, VIEWER_REASON_STRUCTURE, VIEWER_REASON_TOO_MUCH_STRUCTURE,
        VIEWER_REPAIR_QUESTION, VIEWER_REPAIR_TITLE,
    };
}
#[cfg(not(target_arch = "wasm32"))]
pub use links::LinkHost;
pub use pdf::PdfExportError;
pub use pptx_export::{PPTX_NAME, PptxExportError, pptx_download_notice};
pub use refusal::SlidesRefusal;
pub use refusal::is_pptx_extension;
/// How much a still frame of the show draws ahead ([`Viewer::set_ahead`]).
pub use typecore_canvas::AheadLimits;
pub use typecore_canvas::IMAGE_BUDGET;
pub use typecore_session::{BROWSER_READ_LIMITS, DESKTOP_READ_LIMITS, READ_LIMITS};
pub use typeslides_canvas::ImageCache;
pub use typeslides_panels::THUMBNAIL_WIDTH;
pub use typeslides_panels::show::{clock, give_hidden_frames};

/// The screen text the viewer shows: `typecore-l10n`'s (units), `typecore-look`'s (the
/// start page, the recent list and the widgets), `typecore-panels`'s and `typeslides-panels`'s
/// (the shared panels) and its own.
#[must_use]
pub fn resources() -> [&'static Resources; 6] {
    [
        &typecore_l10n::RESOURCES,
        &typecore_look::RESOURCES,
        &typecore_panels::RESOURCES,
        &typecore_app::RESOURCES,
        &typeslides_panels::RESOURCES,
        &RESOURCES,
    ]
}

/// How the viewer shows the deck, as PowerPoint names its views.
pub use typeslides_panels::show::View;

/// The viewer's state: the session it shows, the view and the slide shown, the canvas, the
/// find, a show in progress, the page open over the view and the look its widgets draw in.
///
/// Bound: the canvas's ([`typeslides_canvas::SlideCache`]), the session's, the look's
/// ([`Look`]: its icon textures), the hits of one search (released when the deck changes or
/// another search runs), one PDF export until the app takes it ([`Viewer::take_pdf`]) and,
/// on the desktop, the recent list ([`recent::RECENT_MAX`] entries) with the rows the start
/// page shows and the last refusal to open; one notice per app data document ([`app_data`]);
/// the settings (a fixed number of values) and, while the license list is open, one row for each
/// entry the app gave ([`about::AboutInfo`]), released when the page closes.
pub struct Viewer {
    /// What every app built on the shared library keeps of its window ([`App`]).
    pub(crate) app: App,
    /// What the window keeps of the presentation's own views ([`SlidesPart`]).
    pub(crate) slides: SlidesPart,
}

// The app's part is what the shared library will hold; the presentation's app reads it through
// the viewer as if it were the viewer's own.
impl Deref for Viewer {
    type Target = App;

    fn deref(&self) -> &App {
        &self.app
    }
}

impl DerefMut for Viewer {
    fn deref_mut(&mut self) -> &mut App {
        &mut self.app
    }
}

/// The app's name. It is the product's name and is never translated.
pub const APP_NAME: &str = "TypeSlides Viewer";
/// The app's icon: the logo drawn at 1024 px inside the 100 px margin of a macOS app icon,
/// with transparent rounded corners (the 1024 px image of `apps/desktop/packaging/AppIcon.icns`).
pub const APP_ICON_PNG: &[u8] = include_bytes!("../assets/slideglance-icon.png");
/// The address of the app's source repository.
pub const REPOSITORY: &str = "https://github.com/typeoffice-dev/typeslides-viewer";

/// The viewer's identity: the product's ([`TYPESLIDES`]) under the viewer's name and bundle
/// identifier, as its bundle's `Info.plist` names it.
pub const VIEWER: AppIdentity = AppIdentity {
    name: "TypeSlides Viewer",
    bundle_id: "dev.typeoffice.typeslides.viewer",
    log_stem: "viewer",
    window_document: "viewer-window.json",
    ..TYPESLIDES
};

#[cfg(all(test, not(target_arch = "wasm32")))]
mod identity_tests {
    use super::VIEWER;

    /// The name and bundle identifier the viewer's bundle is written with are its identity's.
    #[test]
    fn the_bundle_names_the_viewer_as_its_identity_does() {
        let plist = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../apps/desktop/packaging/Info.plist.in"),
        )
        .unwrap();
        for (key, value) in [
            ("CFBundleIdentifier", VIEWER.bundle_id),
            ("CFBundleName", VIEWER.name),
        ] {
            assert!(
                plist.contains(&format!("<key>{key}</key><string>{value}</string>")),
                "{key}"
            );
        }
    }
}

/// The presentation's bars, by the number the app's bar source carries: hidden slides, slides
/// left out, and ink.
const HIDE_BAR: u8 = 0;
const SKIPPED_BAR: u8 = 1;
const INK_BAR: u8 = 2;
/// The bar that says where a pasted location leads.
const LOCATOR_BAR: u8 = 3;

/// The program file names the editor writes into the lock file it holds, its own and the one
/// earlier versions wrote: the status bar calls it 「편집기」 in the UI language.
pub const EDITOR_PROGRAMS: &[&str] = &["typeslides-editor", "slideglance"];

/// The names of the browser's cache that keeps the font groups the user confirmed on the web:
/// its own, then the one earlier versions kept them under.
pub const WEB_FONT_CACHE: &[&str] = &["typeslides-fonts", "slideglance-fonts"];

/// The presentation's keys of the app's sentences.
pub static SLIDES_TEXTS: AppTexts = AppTexts {
    dark_mode_off_description: keys::VIEWER_SETTINGS_DARK_MODE_OFF_DESCRIPTION,
    open_dialog_filter: keys::VIEWER_OPEN_DIALOG_FILTER,
    fonts_installed_row: keys::VIEWER_FONTS_INSTALLED_ROW,
    fonts_confirm_hint: keys::VIEWER_FONTS_CONFIRM_HINT,
    fonts_downloading_title: keys::VIEWER_FONTS_DOWNLOADING_TITLE,
    fonts_missing_title_hint: keys::VIEWER_FONTS_MISSING_TITLE__HINT,
    web_fonts_failed_title_hint: keys::VIEWER_WEB_FONTS_FAILED_TITLE__HINT,
    settings_fetch_all: keys::VIEWER_SETTINGS_FETCH_ALL,
    settings_installed_fonts: keys::VIEWER_SETTINGS_INSTALLED_FONTS,
    settings_a11y_motion: keys::VIEWER_SETTINGS_A11Y_MOTION,
    settings_language: keys::VIEWER_SETTINGS_LANGUAGE,
    open_not_found: keys::VIEWER_OPEN_NOT_FOUND,
    open_not_found_listed: keys::VIEWER_OPEN_NOT_FOUND_LISTED,
    recent_unread: keys::VIEWER_RECENT_UNREAD,
    recent_unsaved: keys::VIEWER_RECENT_UNSAVED,
    pdf_cause_no_pages: keys::VIEWER_PDF_CAUSE_NO_SLIDES,
    pdf_cause_not_built: keys::VIEWER_PDF_CAUSE_NOT_BUILT,
    pdf_cause_fonts: keys::VIEWER_PDF_CAUSE_FONTS,
    pdf_cause_page: keys::VIEWER_PDF_CAUSE_SLIDE,
    pdf_cause_picture: keys::VIEWER_PDF_CAUSE_PICTURE,
    pdf_cause_effect: keys::VIEWER_PDF_CAUSE_EFFECT,
    pdf_cause_link: keys::VIEWER_PDF_CAUSE_LINK,
    pdf_cause_face: keys::VIEWER_PDF_CAUSE_FACE,
    pdf_installed: keys::VIEWER_PDF_INSTALLED,
    fonts_confirm_message: keys::VIEWER_FONTS_CONFIRM_MESSAGE,
    fonts_downloading_title_hint: VIEWER_FONTS_DOWNLOADING_TITLE__HINT,
    fonts_missing_title: VIEWER_FONTS_MISSING_TITLE,
    fonts_pages: keys::VIEWER_FONTS_SLIDES,
    fonts_substituted_hint: keys::VIEWER_FONTS_SUBSTITUTED_HINT,
    fonts_substituted_title: keys::VIEWER_FONTS_SUBSTITUTED_TITLE,
    fonts_unread_missing: keys::VIEWER_FONTS_UNREAD_MISSING,
    fonts_unread_not_enabled: keys::VIEWER_FONTS_UNREAD_NOT_ENABLED,
    fonts_unread_title: keys::VIEWER_FONTS_UNREAD_TITLE,
    settings_fetch_all_description: VIEWER_SETTINGS_FETCH_ALL__DESCRIPTION,
    window_title: keys::VIEWER_WINDOW_TITLE,
    about_license: keys::VIEWER_ABOUT_LICENSE,
    editor_open_failed: keys::VIEWER_EDITOR_OPEN_FAILED,
    external_folder_missing_message: keys::VIEWER_EXTERNAL_FOLDER_MISSING_MESSAGE,
    external_file_missing_message: keys::VIEWER_EXTERNAL_PPTX_MISSING_MESSAGE,
    fonts_download_message: keys::VIEWER_FONTS_DOWNLOAD_MESSAGE,
    making_laying_out: keys::VIEWER_MAKING_LAYING_OUT,
    making_running: keys::VIEWER_MAKING_RUNNING,
    making_pages: keys::VIEWER_MAKING_SLIDES,
    making_title: keys::VIEWER_MAKING_TITLE,
    opening_file: keys::VIEWER_OPENING_FILE,
    opening_folder: keys::VIEWER_OPENING_FOLDER,
    opening_title: keys::VIEWER_OPENING_TITLE,
    settings_a11y_announce: keys::VIEWER_SETTINGS_A11Y_ANNOUNCE,
    settings_a11y_announce_description: keys::VIEWER_SETTINGS_A11Y_ANNOUNCE__DESCRIPTION,
    settings_a11y_motion_description: VIEWER_SETTINGS_A11Y_MOTION__DESCRIPTION,
    settings_installed_fonts_description: VIEWER_SETTINGS_INSTALLED_FONTS__DESCRIPTION,
    settings_language_description: VIEWER_SETTINGS_LANGUAGE__DESCRIPTION,
    settings_pdf_folder_beside: keys::VIEWER_SETTINGS_PDF_FOLDER_BESIDE,
    settings_recent_count: keys::VIEWER_SETTINGS_RECENT_COUNT,
    settings_recent_count_description: keys::VIEWER_SETTINGS_RECENT_COUNT__DESCRIPTION,
    settings_startup_last: keys::VIEWER_SETTINGS_STARTUP_LAST,
    no_document_title: keys::VIEWER_SLIDES_NO_DECK_TITLE,
    rebuild_broken_message: keys::VIEWER_SLIDES_REBUILD_BROKEN_MESSAGE,
    status_building: keys::VIEWER_STATUS_BUILDING,
    status_importing: keys::VIEWER_STATUS_IMPORTING,
    status_laying_out: keys::VIEWER_STATUS_LAYING_OUT,
    status_running: keys::VIEWER_STATUS_RUNNING,
    watch_failed: keys::VIEWER_WATCH_FAILED,
    web_file_only_hint: keys::VIEWER_WEB_FILE_ONLY_HINT,
    web_fonts_failed_title: VIEWER_WEB_FONTS_FAILED_TITLE,
    web_no_document_title: keys::VIEWER_WEB_NO_DECK_TITLE,
    web_no_document_title_hint: keys::VIEWER_WEB_NO_DECK_TITLE__HINT,
    web_phone_hint: keys::VIEWER_WEB_PHONE_HINT,
    web_slow_origin: keys::VIEWER_WEB_SLOW_ORIGIN,
};

impl AppHooks for Viewer {
    type Command = ViewerCommand;
    type Row = ViewerRow;

    fn app(&self) -> &App {
        &self.app
    }

    fn app_mut(&mut self) -> &mut App {
        &mut self.app
    }

    fn app_settings(&self) -> &dyn AppSettings {
        &self.slides.settings
    }

    fn command_rows(&self) -> &'static [ViewerCommandSpec] {
        COMMANDS
    }

    fn command_spec(&self, command: Command) -> &'static ViewerCommandSpec {
        command.spec()
    }

    fn command_enabled(&self, command: Command, trigger: bool) -> bool {
        self.presentation_enabled(command, trigger)
    }

    fn runs_over_pages(&self, command: Command) -> bool {
        command.spec().product.when.over_pages
    }

    fn frame_runs(&self, command: Command) -> bool {
        self.slides.frameless.on && frameless::is_frame_command(command)
    }

    fn shows_without_frame(&self) -> bool {
        self.slides.frameless.on
    }

    fn export_waits_for_host(&mut self) -> bool {
        // A frameless viewer tells its page it may export; the page makes the PDF.
        if self.slides.frameless.on {
            self.slides.frameless.pdf_ready = true;
        }
        self.slides.frameless.on
    }

    fn password_asked(&mut self) {
        self.slides.frameless.password_tries = 0;
    }

    fn command_checked(&self, command: Command) -> bool {
        self.presentation_checked(command)
    }

    fn trigger_pressed(&self) -> bool {
        self.slides
            .deck_view
            .show
            .as_ref()
            .is_some_and(|s| s.trigger_press().is_some())
    }

    fn interrupt(&mut self, ctx: &Context, command: Command) -> bool {
        self.end_replay_for(ctx, command)
    }

    fn waits_for_fonts(&self, command: Command) -> bool {
        Viewer::waits_for_fonts_here(command)
    }

    fn fonts_waited_for(&self, each: &mut dyn FnMut(usize, &[String])) {
        let Some(deck) = self.deck() else {
            return;
        };
        for (index, groups) in self.slides.deck_view.canvas.cache().waiting(deck) {
            each(index, groups);
        }
    }

    fn fonts_arrived(&mut self) {
        self.faces_arrived();
    }

    /// The presentation is built again, which lays out again only the slides that measured such
    /// a family, and once that build is shown the slides drawn with one are drawn again.
    #[cfg(target_arch = "wasm32")]
    fn hosted_faces_changed(&mut self, families: Option<BTreeSet<String>>) {
        self.slides.installed_changed = Some(families);
        self.faces_arrived();
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn path_target(&self, path: &Path) -> Result<(PathBuf, RecentKind), OpenRefusal> {
        opening::presentation_target(path)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn path_opener(
        &self,
        path: PathBuf,
        kind: RecentKind,
        unlocking: Option<Unlocking>,
        fonts: Option<Arc<AppFonts>>,
    ) -> Opener {
        opening::presentation_opener(path, kind, unlocking, fonts)
    }

    fn unlocking_texts(&self) -> &'static UnlockingTexts {
        &UNLOCKING_TEXTS
    }

    fn opens_file(&self, name: &str) -> bool {
        refusal::is_pptx(name)
    }

    fn is_document_files(&self, files: &Files) -> bool {
        files.contains_key(ENTRY)
    }

    fn file_kind(&self) -> RecentKind {
        PPTX
    }

    fn folder_kind(&self) -> RecentKind {
        FOLDER
    }

    fn not_a_document(&self, name: String, folder: bool) -> OpenRefusal {
        Viewer::not_a_presentation(name, folder)
    }

    fn package_session(
        &self,
        origin: PackageOrigin,
        limits: ReadLimits,
        unlocking: &Unlocking,
        fonts: Option<Arc<AppFonts>>,
        name: Option<&str>,
    ) -> Result<Session, DocError> {
        Viewer::pptx_session(origin, limits, unlocking, fonts, name)
    }

    fn package_build(
        &self,
        origin: PackageOrigin,
        limits: ReadLimits,
        unlocking: Unlocking,
        fonts: Option<Arc<AppFonts>>,
        first: Option<Arc<BuildProgress>>,
        start: Option<usize>,
    ) -> DocumentBuild {
        Viewer::pptx_build(origin, limits, unlocking, fonts, first, start)
    }

    fn files_session(&self, files: Files, fonts: Option<Arc<AppFonts>>) -> Session {
        Session::view_files(files, ENTRY, fonts)
    }

    fn files_build(
        &self,
        files: Files,
        fonts: Option<Arc<AppFonts>>,
        first: Option<Arc<BuildProgress>>,
        start: Option<usize>,
    ) -> DocumentBuild {
        Viewer::folder_build(files, fonts, first, start)
    }

    fn document_opened(&mut self) {
        self.show_opened();
    }

    fn set_drawn_language(&mut self, drawn: UiLanguage) {
        if !self
            .app
            .shown_mut()
            .is_some_and(|shown| shown.set_ui_language(drawn))
        {
            return;
        }
        self.slides
            .deck_view
            .canvas
            .invalidate(&PartChanges::everything());
        self.forget_ahead();
        #[cfg(not(target_arch = "wasm32"))]
        self.share_build();
    }

    fn load_settings(&mut self) {
        self.slides.settings = self.data_loaded::<Settings>();
    }

    fn motion_changed(&mut self) {
        self.show_motion();
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn before_rebuild(&mut self) {
        self.remember_slide();
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn document_rebuilt(&mut self, own: bool) {
        self.rebuilt(own);
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn product_event(&mut self, event: Box<dyn Any + Send>) {
        match SlidesEvent::of(event) {
            Ok(event) => self.slides_answered(event),
            Err(e) => log::error!("a session event was not read: {e}"),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn holds_outside_changes(&self) -> bool {
        matches!(self.slides.view, View::Show | View::Presenter)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn linked_refused(&mut self, name: String, error: &DocError) {
        self.open_slides_dialog(SlidesDialog::Link(LinkDialog::Unreadable {
            name,
            reason: Some(reason::doc_error(error)),
        }));
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn open_linked(&mut self, path: PathBuf, page: Option<u32>, unlocking: Unlocking) {
        self.open_linked_show(path, page, unlocking);
    }

    fn run_command(&mut self, ctx: &Context, command: Command) -> bool {
        self.run_presentation(ctx, command)
    }

    fn full_screen(&self) -> bool {
        self.slides.view.is_show()
    }

    fn escape_closes_popups(&self) -> bool {
        // A menu of the show tools closes, not the show; the normal view's bar menus close
        // the same way, not turning the drawing tool off.
        self.slides.view.is_show() || self.slides.view == View::Normal
    }

    fn keys_first(&mut self, ctx: &Context, events: &[Event], typing: bool) -> Vec<usize> {
        self.presentation_keys(ctx, events, typing)
    }

    fn settings_sections(&self) -> &'static [Section] {
        &settings::SLIDES_SECTIONS
    }

    fn product_settings_rows(&self, ui: &mut Ui, section: Section, intents: &mut Vec<Intent>) {
        self.presentation_settings_rows(ui, section, intents);
    }

    fn apply_settings_intent(&mut self, intent: Intent) {
        self.write_settings_intent(intent);
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn export_bar_action(&mut self, action: ExportBarAction, ctx: &Context) {
        self.export_bar_pressed(action, ctx);
    }

    fn product_bars(&self, bars: &mut Vec<(Source, Bar<BarCommand>)>) {
        for (source, bar) in [
            (Source::Product(LOCATOR_BAR), &self.slides.locator_bar),
            (Source::Product(HIDE_BAR), &self.slides.hide_bar),
            (Source::Product(SKIPPED_BAR), &self.slides.skipped_bar),
            (Source::Product(INK_BAR), &self.slides.ink_bar),
        ] {
            if let Some((kind, message)) = bar {
                bars.push((source, Bar::new(*kind, message.clone()).closable()));
            }
        }
    }

    fn product_bar_closed(&mut self, source: Source) {
        match source {
            Source::Product(LOCATOR_BAR) => self.slides.locator_bar = None,
            Source::Product(HIDE_BAR) => self.slides.hide_bar = None,
            Source::Product(SKIPPED_BAR) => self.slides.skipped_bar = None,
            Source::Product(INK_BAR) => self.slides.ink_bar = None,
            _ => {}
        }
    }

    fn show_product_dialogs(&mut self, ctx: &Context) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.show_export_dialogs(ctx);
            self.show_link_dialogs(ctx);
        }
        self.show_keep_ink_dialog(ctx);
        self.show_print_dialog(ctx);
    }

    fn show_document(&mut self, ui: &mut Ui) {
        match self.slides.view {
            View::Normal => self.normal(ui),
            View::Sorter => self.sorter(ui),
            View::Reading | View::Show | View::Presenter => self.show_view(ui),
        }
    }

    fn show_without_frame(&mut self, ui: &mut Ui) {
        self.show_frameless(ui);
    }

    fn end_document_frame(&mut self, ctx: &Context) {
        self.draw_ahead(ctx);
    }

    fn show_product_download(&mut self, ctx: &Context) {
        self.show_download_dialog(ctx);
    }

    fn place_product_windows(&mut self, ui: &Ui) {
        self.place_window(ui);
    }

    fn refresh_font_report(&mut self) {
        let mut report = std::mem::take(self.app.font_report_mut());
        font_report::refresh_font_report(
            &mut report,
            self.app.shown(),
            self.slides.deck_view.canvas.cache(),
        );
        *self.app.font_report_mut() = report;
    }

    fn frame_tick(&mut self, ctx: &Context) {
        self.follow_waiting_show(ctx);
        // A show moves to this frame's time.
        self.show_tick(ctx);
        self.pump_ink();
    }

    fn name_built_package(&mut self, session: &mut Session, file: &str) {
        session.name_package(file);
    }

    fn show_page(&mut self, index: usize) {
        self.go_to(index);
    }

    fn page_count(&self) -> usize {
        self.slide_count()
    }

    fn unreadable_document(&self, error: &DocError) -> OpenRefusal {
        OpenRefusal::from(SlidesRefusal::UnreadablePptx {
            reason: reason::doc_error(error),
        })
    }

    fn page_still_drawing(&self) -> bool {
        self.slides.frameless.drawing
    }

    fn pages_jumped(&mut self, completed: bool) {
        if completed {
            self.slides.frameless.completed = true;
        }
        // A slide that waited for faces is drawn again, whether or not the build changed it.
        self.slides.deck_view.canvas.cache_mut().retry_failed();
        self.forget_ahead();
        self.rebuilt(true);
    }

    fn build_completed(&mut self) {
        self.rebuilt(true);
        self.slides.frameless.completed = true;
    }

    fn show_shortcuts(&mut self, ui: &mut Ui) -> bool {
        self.shortcut_sheet(ui)
    }

    fn find_asked(&mut self) {
        self.open_find();
    }

    fn fitted_scale(&self) -> Option<f32> {
        self.slides.fitted
    }

    fn step_document(&mut self, ctx: &Context) {
        self.step_completion(ctx);
        self.step_open(ctx);
    }

    fn follow_product(&mut self, ctx: &Context) {
        #[cfg(not(target_arch = "wasm32"))]
        self.follow_linked(ctx);
        self.step_linked(ctx);
    }

    fn document_zoom(&self) -> Zoom {
        self.slides.deck_view.canvas.zoom
    }

    fn zoom_document(&mut self, zoom: Zoom) {
        self.zoom_presentation(zoom);
    }

    fn title_view(&self) -> TitleView {
        self.presentation_title_view()
    }

    fn name_on_top(&self) -> Option<String> {
        self.linked_name()
    }

    fn key_gives(&self, command: Command) -> bool {
        !(self.slides.view == View::Normal && SHOW_ONLY_KEYS.contains(&command))
    }
}

/// What the window keeps of the presentation's own views: the slide panels' state, the ink and
/// the pen, the show's screen, its media and its links, the linked shows, the animation pane,
/// the PDF and PPTX exports, and the bars that tell of them.
pub(crate) struct SlidesPart {
    /// Whether the phone's find bar stands in the toolbar's place.
    pub(crate) find_bar: bool,
    /// Whether the find field takes the keyboard when it is next drawn.
    pub(crate) find_focus: bool,
    /// The scale the normal view's last frame drew a fitted slide at, which a zoom step
    /// starts from.
    pub(crate) fitted: Option<f32>,
    /// What the last pasted locator found, on the message bar until it is closed or the next
    /// one is pasted.
    pub(crate) locator_bar: Option<(MessageKind, Message)>,
    /// The double presses on the slide area (「창에 맞춤」).
    pub(crate) double_presses: DoublePressReader,
    /// The file name typed in the download dialog, which the app saves the PDF under.
    pub(crate) download_name: Option<String>,
    /// The font files under the deck folder's `fonts/` the build shown was measured with, which
    /// the next build's are compared with ([`Viewer::rebuilt`]).
    pub(crate) folder_seen: Vec<FolderFace>,
    /// The families a font change touched (installed fonts, or on a page the faces its host
    /// serves), `Some(None)` for every family, until the build after it is shown
    /// ([`Viewer::installed_fonts_changed`], [`AppHooks::hosted_faces_changed`]).
    pub(crate) installed_changed: Option<Option<BTreeSet<String>>>,
    /// The theme the last frame drew in, whose selection colour the find's marks take.
    pub(crate) theme: Theme,
    /// What a frameless viewer keeps for the page embedding it.
    pub(crate) frameless: frameless::Frame,
    /// What a frameless viewer keeps of the presentation.
    pub(crate) frame: frameless::SlidesFrame,
    pub(crate) view: View,
    /// The show asked for before the presentation is open ([`crate::waiting_show`]).
    pub(crate) waiting_show: Option<waiting_show::WaitingShow>,
    /// The finger a swipe on the normal view's slide is read from.
    pub(crate) slide_swipes: SwipeReader,
    /// The scrolling over the normal view's slide that turns it.
    pub(crate) slide_wheel: WheelPager,
    /// The settings in force.
    pub(crate) settings: settings::Settings,
    /// Whether the phone's slide list drawer and notes sheet are open.
    pub(crate) drawer_open: bool,
    pub(crate) notes_sheet_open: bool,
    /// The presentation's dialog while the dialog host shows [`hosts::ViewerDialog::Product`].
    pub(crate) dialog: Option<hosts::SlidesDialog>,
    /// The view state the panels share: the slide shown and the window's canvas.
    pub(crate) deck_view: DeckView,
    /// What came of the last 「슬라이드 숨기기」 or 「숨기기 취소」, on the message bar until it
    /// is closed or the next one answers.
    pub(crate) hide_bar: Option<(MessageKind, Message)>,
    /// The bar that says a show left an element out of a slide, once for each slide and cause,
    /// until it is closed or the presentation is built again.
    pub(crate) skipped_bar: Option<(MessageKind, Message)>,
    /// Whether the bar said once that hidden slides of this presentation live in memory only.
    pub(crate) memory_told: bool,
    /// The ink picked, the window's ink edits and their undo and redo
    /// ([`crate::ink_edit::InkEditor`]).
    pub(crate) ink: ink_edit::InkEditor,
    /// The normal view's drawing tools and the strokes drawn in it ([`crate::draw`]).
    pub(crate) drawing: draw::Drawing,
    /// What came of the last ink edit, on the message bar until it is closed or the next one
    /// answers.
    pub(crate) ink_bar: Option<(MessageKind, Message)>,
    /// The replay of a slide's ink under way (viewer.md 「잉크 재생」).
    pub(crate) replay: Option<Replay>,
    /// Whether the bar said once that this presentation's ink lives in memory only.
    pub(crate) ink_memory_told: bool,
    /// Where the strokes drawn go: into the presentation, or to the host of a frameless viewer.
    pub(crate) ink_target: frameless::InkTarget,
    /// The pressure of the pen touching the page, where the page tells it ([`Viewer::set_pen`]).
    pub(crate) pen_pressure: Option<f32>,
    /// The press of the drawing tool in use, as the frames' events tell it.
    pub(crate) pointer: PointerPath,
    /// The index and key of the slide shown when the last drain began, so a build that drops
    /// that slide can show the one before it.
    pub(crate) slide_seen: Option<(usize, String)>,
    /// How much a still frame of the show draws ahead.
    pub(crate) ahead: AheadLimits,
    pub(crate) pdf: Option<Result<PdfOutput, PdfExportError>>,
    /// What 「인쇄」 was last answered in this window, which it opens with again.
    pub(crate) print: Option<PrintForm>,
    /// The package the last 「Export as PPTX」 made, until the app takes it.
    pub(crate) pptx: Option<Result<Written, PptxExportError>>,
    /// The slide that could not be drawn and why, until it is drawn or the deck is built again.
    pub(crate) slide_problem: Option<(usize, Message)>,
    /// What a played position left out, by slide and cause, once each: the record behind the
    /// status line's note of a slide drawn without an element ([`Viewer::skipped_causes`]).
    pub(crate) skipped_seen: BTreeSet<(String, String)>,
    /// Where a show put the window, and what the window goes back to after it.
    pub(crate) screen: ShowWindow,
    /// How the system's displays are read ([`Viewer::set_display_host`]).
    pub(crate) display_host: Option<Arc<dyn presenter::DisplayHost>>,
    /// The displays read as a show starts, kept until that show's screens are decided.
    /// What plays the show's video and sound ([`Viewer::set_media_host`]).
    pub(crate) media_host: Option<Arc<dyn media::MediaHost>>,
    /// How the time of day is read when a show starts ([`Viewer::set_time_of_day`]).
    pub(crate) time_of_day: fn() -> Option<u32>,
    /// The links of the slide a show shows, and the link pressed this frame.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) link_host: Option<Arc<dyn links::LinkHost>>,
    /// The presentations links opened in the show, each played as a show of its own over it
    /// ([`linked_show`]).
    pub(crate) linked: LinkedShows,
    /// The session of each linked show and the presentation being read for a link.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) linked_sessions: linked_show::LinkedSessions,
    /// The system's table of mounts, read once a show and kept until it ends.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) mount_table: links::MountTable,
    /// The session of each linked show of a presentation given as files, and the build under
    /// way ([`linked_folder`]).
    pub(crate) linked_folder: LinkedFolder<Message>,
    /// How much of each frame the build of a linked presentation takes.
    pub(crate) linked_share: FrameShare,
    /// The decoded pictures this window shares with the app's other windows, kept for the
    /// canvas each presentation opened starts again with.
    pub(crate) images: Option<Arc<ImageCache>>,
    pub(crate) animations: animations::AnimationDisplay,
}

impl Default for Viewer {
    fn default() -> Self {
        Viewer {
            app: App::new(AppProduct {
                identity: &VIEWER,
                repository: REPOSITORY,
                texts: &SLIDES_TEXTS,
                new_shown: <Shown as SlidesShownOf>::new,
                doc_error: reason::doc_error,
                #[cfg(not(target_arch = "wasm32"))]
                session_error: reason::session_error,
                #[cfg(not(target_arch = "wasm32"))]
                document_entry: ENTRY,
                l10n: Localizer::new(FALLBACK, &resources()),
            }),
            slides: SlidesPart {
                find_bar: false,
                find_focus: false,
                fitted: None,
                locator_bar: None,
                double_presses: DoublePressReader::default(),
                download_name: None,
                folder_seen: Vec::new(),
                installed_changed: None,
                theme: Theme::Light,
                frameless: frameless::Frame::default(),
                frame: frameless::SlidesFrame::default(),
                view: View::Normal,
                waiting_show: None,
                slide_swipes: SwipeReader::default(),
                slide_wheel: WheelPager::default(),
                settings: settings::Settings::default(),
                drawer_open: false,
                notes_sheet_open: false,
                dialog: None,
                deck_view: DeckView::default(),
                hide_bar: None,
                skipped_bar: None,
                ink: ink_edit::InkEditor::default(),
                drawing: draw::Drawing::default(),
                ink_bar: None,
                replay: None,
                ink_memory_told: false,
                ink_target: frameless::InkTarget::default(),
                pen_pressure: None,
                pointer: PointerPath::default(),
                memory_told: false,
                slide_seen: None,
                ahead: typeslides_panels::show::AHEAD,
                pdf: None,
                print: None,
                pptx: None,
                slide_problem: None,
                skipped_seen: BTreeSet::new(),
                screen: ShowWindow::default(),
                display_host: None,
                media_host: None,
                time_of_day: typeslides_panels::show::platform::system_time_of_day,
                #[cfg(not(target_arch = "wasm32"))]
                link_host: None,
                linked: LinkedShows::default(),
                #[cfg(not(target_arch = "wasm32"))]
                linked_sessions: linked_show::LinkedSessions::default(),
                #[cfg(not(target_arch = "wasm32"))]
                mount_table: links::MountTable::default(),
                linked_folder: LinkedFolder::default(),
                linked_share: FrameShare::default(),
                images: None,
                animations: animations::AnimationDisplay::default(),
            },
        }
    }
}

impl Viewer {
    /// A viewer showing `session` from its first slide.
    #[must_use]
    pub fn new(session: Session) -> Self {
        let mut viewer = Viewer::default();
        viewer.open(session);
        viewer
    }

    /// Decodes the slides' pictures into `images`, shared with the app's other windows, in
    /// place of a cache of this window's own: the canvas of every presentation this window
    /// opens draws through it.
    pub fn share_images(&mut self, images: Arc<ImageCache>) {
        self.slides
            .deck_view
            .canvas
            .share_images(Arc::clone(&images));
        self.slides.images = Some(images);
    }

    /// Shows the presentation just opened ([`Viewer::open`], or a session's thread that
    /// opened it) from its first slide in the normal view, in place of what was shown.
    fn show_opened(&mut self) {
        self.slides.locator_bar = None;
        self.slides.print = None;
        *self.app.open_notice_mut() = None;
        self.app.font_downloads_mut().later = false;
        self.slides.deck_view.picked.clear();
        self.slides.hide_bar = None;
        self.slides.skipped_bar = None;
        self.slides.memory_told = false;
        self.slides.ink.reset();
        self.draw_off();
        self.slides.drawing = draw::Drawing::default();
        self.slides.ink_bar = None;
        self.slides.ink_memory_told = false;
        #[cfg(not(target_arch = "wasm32"))]
        {
            *self.app.waking_mut() = false;
            *self.app.refresh_mut() = Refresh::default();
        }
        // A window opened by 「새 창」 shows its slide in the normal view whatever view the
        // setting opens a presentation in.
        #[cfg(not(target_arch = "wasm32"))]
        let started = self.app.windows_mut().take_start_page();
        #[cfg(target_arch = "wasm32")]
        let started: Option<usize> = None;
        #[cfg_attr(target_arch = "wasm32", allow(clippy::unnecessary_literal_unwrap))]
        {
            self.slides.deck_view.slide = started.unwrap_or(0);
        }
        self.slides.deck_view.folded.clear();
        self.slides.deck_view.list.motion.start_from_top();
        self.slides.deck_view.sorter.motion.start_from_top();
        self.slides.view = match (started, self.slides.settings.open_view) {
            (Some(_), _) => View::Normal,
            (None, OpenView::Sorter) => View::Sorter,
            (None, OpenView::Last) if self.slides.settings.last_view == OpenView::Sorter => {
                View::Sorter
            }
            (None, OpenView::Normal | OpenView::Last) => View::Normal,
        };
        self.slides.deck_view.show = None;
        self.forget_linked();
        self.slides.deck_view.find.forget_hits();
        self.slides.deck_view.changed.clear();
        self.slides.deck_view.notes.open = self.slides.settings.show_notes;
        self.slides.deck_view.comments = CommentsPane::default();
        *self.app.message_mut() = None;
        // A refusal still up came after this presentation was chosen (opening it closed the
        // ones before, [`App::open_path`]): a path that is none named after it on the
        // command line, which stays told over it.
        *self.app.reading_mut() = None;
        *self.app.named_mut() = None;
        self.slides.slide_problem = None;
        *self.app.notice_mut() = None;
        self.slides.fitted = None;
        self.slides.deck_view.canvas = CanvasState::default();
        if let (OpenZoom::Last, Some(scale)) = (
            self.slides.settings.open_zoom,
            self.slides.settings.last_zoom,
        ) {
            self.slides.deck_view.canvas.zoom = Zoom::Scale(scale);
        }
        if let Some(images) = &self.slides.images {
            self.slides
                .deck_view
                .canvas
                .share_images(Arc::clone(images));
        }
        // A session handed over comes from no path; [`App::open_path`] names its own after.
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.forget_opened();
            self.reset_export();
        }
        self.app.reset_print();
        self.rebuilt(false);
        self.slides.deck_view.comments.open = self.slides.settings.open_comments
            && !self.slides.deck_view.comments.threads.is_empty();
        // A host of a frameless viewer decides the tags itself and keeps its choice across
        // presentations.
        if !self.slides.frameless.on {
            self.slides.animations.open = self.slides.settings.open_animations;
        }
        self.slides.frameless.opened += 1;
        self.slides.frame.forget_effects();
        self.slides.frameless.drawn = None;
        self.slides.frame.shown_scale = None;
        self.slides.frame.preparing.clear();
        self.supersede_thumbnails();
        self.slides.frameless.password_tries = 0;
    }

    /// Builds the deck again after faces the app font set was waiting for arrived
    /// ([`Session::faces_arrived`]), keeping the slide and the view shown.
    pub fn faces_arrived(&mut self) {
        if self.app.defer_faces() {
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(thread) = &self.app.thread() {
            // The thread builds and sends the build, which is shown when it lands: the
            // window's own build, no change from outside.
            thread.rebuild();
            self.app.expect_own_build(true);
            return;
        }
        if let Some(session) = self.app.session_mut() {
            session.faces_arrived();
            self.app.retake_shown();
        }
        // A slide that waited for these faces is drawn again, whether or not the build
        // changed it.
        self.slides.deck_view.canvas.cache_mut().retry_failed();
        self.forget_ahead();
        self.rebuilt(true);
    }

    /// Fonts were installed on the machine or removed from it: the presentation is built again,
    /// which lays out again only the slides that measured a family the change touched, and once
    /// that build is shown the slides drawn with such a family are drawn again, in the faces
    /// read now ([`typeslides_canvas::SlideCache::invalidate_installed`]). A slide that asked
    /// nothing of the changed families keeps its picture.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn installed_fonts_changed(&mut self) {
        let now = self
            .app
            .opening()
            .fonts
            .as_ref()
            .map(|fonts| fonts.installed_seen())
            .unwrap_or_default();
        self.slides.installed_changed = Some(self.app.installed_seen().changed_families(&now));
        *self.app.installed_seen_mut() = now;
        self.faces_arrived();
    }

    /// The view.
    #[must_use]
    pub fn view(&self) -> View {
        self.slides.view
    }

    /// The slide shown, from 0. In a show, the slide the show stands on, or the last one it
    /// showed while it shows its end.
    #[must_use]
    pub fn slide(&self) -> usize {
        self.slides.deck_view.slide
    }

    /// The generation of the build shown, counted from the presentation's opening, and the
    /// generation each panel and the centre slide last drew: in one frame they all draw the
    /// same build.
    #[must_use]
    pub fn generations(&self) -> Option<(u64, &BTreeMap<Panel, u64>)> {
        let shown = self.app.shown()?;
        Some((shown.generation(), self.slides.deck_view.drawn()))
    }

    /// The canvas's state.
    #[must_use]
    pub fn canvas(&self) -> &CanvasState {
        &self.slides.deck_view.canvas
    }

    /// The hits of the last search and the one shown.
    #[must_use]
    pub fn hits(&self) -> (&[Hit], Option<usize>) {
        (
            self.slides.deck_view.find.hits(),
            self.slides.deck_view.find.hit,
        )
    }

    /// Why the slide the status line names could not be drawn, until it is drawn or the deck
    /// is built again.
    #[must_use]
    pub fn slide_problem(&self) -> Option<&Message> {
        self.slides.slide_problem.as_ref().map(|(_, m)| m)
    }

    /// Notes how drawing the slide `index` went: a failure is told in the status line, and a
    /// slide drawn takes back what was told of it.
    pub fn drew(&mut self, index: usize, error: Option<&CanvasError>) {
        self.records().note_drew(index, error);
    }

    /// Notes that the slide `index` was drawn without the elements `skipped` names: each slide
    /// and cause is recorded once, in the log and in [`Viewer::skipped_causes`], and told once
    /// by an information bar the window shows when the show has ended (viewer.md 「그리지 못한
    /// 슬라이드」), however many frames repeat it.
    pub fn drew_without(&mut self, index: usize, skipped: &[Skipped]) {
        let Some(slide) = self
            .deck()
            .and_then(|d| d.slides.get(index))
            .map(|s| s.key.clone())
        else {
            return;
        };
        self.records().note_drew_without(index, &slide, skipped);
    }

    /// The slides and causes a played position left an element out for, each once, in order.
    #[must_use]
    pub fn skipped_causes(&self) -> Vec<(String, String)> {
        self.slides.skipped_seen.iter().cloned().collect()
    }

    /// Notes which slide is shown before a build replaces the deck, so a build that takes it out
    /// of the deck can show the slide before it.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn remember_slide(&mut self) {
        self.slides.slide_seen = self
            .deck()
            .and_then(|deck| deck.slides.get(self.slides.deck_view.slide))
            .map(|slide| (self.slides.deck_view.slide, slide.key.clone()));
    }

    /// Shows the slide `index`, kept within the deck.
    pub fn go_to(&mut self, index: usize) {
        self.slides.deck_view.go_to(self.app.shown(), index);
        self.mark_hits();
    }

    /// After a build: drops the slides it redrew from the canvas, makes the deck's faces
    /// again, drops the hits, which may stand elsewhere now, and keeps a show on a slide the
    /// deck still has.
    fn rebuilt(&mut self, own: bool) {
        let Some(session) = self.app.shown_mut() else {
            return;
        };
        let changes = session.take_drawn_changes();
        let count = session.built().map_or(0, |b| b.deck.slides.len());
        let changed: Vec<usize> = session.built().map_or(Vec::new(), |b| {
            b.deck
                .slides
                .iter()
                .enumerate()
                .filter(|(_, s)| changes.contains(SLIDE, &s.key))
                .map(|(i, _)| i)
                .collect()
        });
        self.slides.frame.changed.note(changes.all, &changed);
        self.slides.ink.forget_changed(changes.all, &changed);
        // The slides the show skips are read again for the slides the build changed.
        if let Some(built) = session.built() {
            let skipped = |i: usize| !shown_in_show(&built.deck, i);
            match changes.all {
                true => self
                    .slides
                    .frame
                    .skipped
                    .rebuilt(count, (0..count).map(|i| (i, skipped(i)))),
                false => self
                    .slides
                    .frame
                    .skipped
                    .rebuilt(count, changed.iter().map(|&i| (i, skipped(i)))),
            }
        }
        // The slides are drawn again from this build, and say again what they cannot draw.
        self.slides.slide_problem = None;
        self.slides.skipped_seen.clear();
        if self.slides.animations.rebuilt() && self.slides.frameless.on {
            self.slides
                .frameless
                .push(frameless::FrameEvent::EffectsEnded(
                    frameless::EffectsEnd::Rebuilt,
                ));
        }
        self.slides.skipped_bar = None;
        let rebuilt = self.slides.deck_view.rebuilt(session, &changes);
        let changed = rebuilt.changed;
        // A font file that arrived under the deck folder's `fonts/` since the build before, or
        // left it, is a font change like an installed one: the slides whose text named one of
        // its families are drawn again, in the faces read now.
        if session.built().is_some() {
            let faces = session.folder_faces().to_vec();
            let changed = folder_faces_changed(&self.slides.folder_seen, &faces);
            self.slides.folder_seen = faces;
            if !changed.is_empty() {
                match &mut self.slides.installed_changed {
                    Some(None) => {}
                    Some(Some(families)) => families.extend(changed),
                    none => *none = Some(Some(changed)),
                }
            }
        }
        // The font change is dropped whatever the build changed.
        #[cfg(not(target_arch = "wasm32"))]
        if self.drop_installed_change() | changed
            || self.slides.deck_view.canvas.cache().source().is_none()
        {
            self.share_build();
        }
        #[cfg(target_arch = "wasm32")]
        self.drop_installed_change();
        let deck = self.deck_arc();
        self.searched(rebuilt.failures);
        // The slide shown taken out of the deck: the slide before it is shown.
        if let (Some((index, key)), Some(deck)) = (self.slides.slide_seen.take(), &deck)
            && self.slides.deck_view.slide == index
            && !deck.slides.iter().any(|slide| slide.key == key)
        {
            self.slides.deck_view.slide = index.saturating_sub(1);
        }
        self.go_to(self.slides.deck_view.slide);
        if changed {
            // What this window did itself (ink, slides hidden, a variant, faces that arrived) is
            // no change from outside: it is neither marked 「방금 바뀜」 nor followed.
            if !own {
                self.note_changes(&changes);
            }
            // The show read the timing of the slides the build changed again (`DeckView::rebuilt`)
            // and stands on its slide.
            if let Some(i) = self.showing() {
                self.slides.deck_view.slide = i;
            }
        }
    }

    /// Gives the canvas's drawing threads the build shown ([`DeckView::share_build`]).
    #[cfg(not(target_arch = "wasm32"))]
    fn share_build(&mut self) {
        self.slides.deck_view.share_build(self.app.shown());
    }

    /// The frame's step of the pictures drawn ahead ([`DeckView::end_frame`]), urgent while
    /// a host waits for a slide's picture, and the pictures a host asked for collected.
    fn draw_ahead(&mut self, ctx: &Context) {
        let Some(shown) = &self.app.shown() else {
            return;
        };
        let urgent = !self.slides.frame.preparing.is_empty();
        if self.slides.deck_view.end_frame(ctx, shown, urgent) {
            self.collect_thumbnails();
        }
    }

    /// The scale the normal view shows its slide at, which the zoom control names as a
    /// percentage; `None` before a fitted slide was first drawn.
    fn zoom_scale(&self) -> Option<f32> {
        match self.slides.deck_view.canvas.zoom {
            Zoom::Fit => self.slides.fitted,
            Zoom::Scale(s) => Some(s),
        }
    }
}

impl Viewer {
    fn slide_count(&self) -> usize {
        self.deck().map_or(0, |d| d.slides.len())
    }
}

impl Viewer {
    /// The deck shown: the last build of the presentation open that succeeded.
    #[must_use]
    pub fn presentation(&self) -> Option<&Deck> {
        self.deck()
    }

    fn deck(&self) -> Option<&Deck> {
        self.app.shown()?.built().map(|b| b.deck.as_ref())
    }

    /// The deck shown, shared.
    fn deck_arc(&self) -> Option<Arc<Deck>> {
        self.app.shown()?.built().map(|b| Arc::clone(&b.deck))
    }
}

impl Viewer {
    /// Drops what the canvas keeps of the slides drawn in a family the font change before this
    /// build touched, so they are drawn again through faces read now; whether there was such a
    /// change.
    fn drop_installed_change(&mut self) -> bool {
        let Some(families) = self.slides.installed_changed.take() else {
            return false;
        };
        match families {
            Some(families) => self
                .slides
                .deck_view
                .canvas
                .cache_mut()
                .invalidate_installed(&families),
            None => self
                .slides
                .deck_view
                .canvas
                .cache_mut()
                .invalidate(&PartChanges::everything()),
        }
        true
    }
}
