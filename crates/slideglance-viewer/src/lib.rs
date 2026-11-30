//! The viewer: `slideglance-canvas` in view mode, wrapped in the viewer's UI. It opens a deck
//! through `slideglance-session` and never edits it.
//!
//! Views, as PowerPoint names them ([`View`]): normal (slide list, navigation, zoom, find),
//! slide sorter (every slide as a picture in a grid), reading view (the slides one by one in
//! the window), slide show (the slides one by one on the whole screen) and presenter view
//! (the slide shown, the next one, the notes and the time the show has run). A show skips
//! the slides the deck hides. The whole deck exports to PDF through `slideglance-pdf`
//! ([`Viewer::export_pdf`]).
//!
//! Every view draws its slides through the one canvas state, so they share one bound
//! ([`slideglance_canvas::SlideCache`]) and one invalidation. A deck opened from a folder is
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
extern crate self as slideglance_viewer;

pub mod about;
mod animations;
pub mod app_data;
pub mod build_state;
pub mod changed;
mod clip;
pub mod commands;
pub mod comments;
pub mod components;
pub use slideglance_panels::widgets::{EffectDetail, SIDES};
pub mod dispatch;
mod download;
mod draw;
#[cfg(not(target_arch = "wasm32"))]
pub mod editor;
#[cfg(not(target_arch = "wasm32"))]
mod export;
#[cfg(not(target_arch = "wasm32"))]
mod export_ui;
mod find;
#[cfg(not(target_arch = "wasm32"))]
mod following;
pub mod font_fetch;
mod font_report;
pub mod fonts_ui;
pub use fonts_ui::{place_message, place_summary};
mod form;
pub mod frameless;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod frames_building;
mod gestures;
mod hiding;
pub mod hooks;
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
pub mod reason;
pub mod recent;
pub mod refusal;
pub mod settings;
pub mod settings_fonts;
mod settings_show;
pub mod settings_ui;
mod settings_view;
pub mod shell;
mod shortcuts;
mod show_host;
mod slides;
mod sorter;
mod stepped;
pub mod texts;
pub mod unlocking;
mod variants;
#[cfg(target_arch = "wasm32")]
pub mod web_media;
#[cfg(target_arch = "wasm32")]
pub mod web_page;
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
use std::time::Instant;
use typecore_look::style::apply_theme;
#[cfg(not(target_arch = "wasm32"))]
use typecore_session::Opener;

use egui::{Context, Event, Rect, Theme, Ui};
use slideglance_canvas::{CanvasState, Skipped};
use slideglance_doc::folder_faces_changed;
#[cfg(not(target_arch = "wasm32"))]
use slideglance_font::InstalledSeen;
use slideglance_font::{AppFontError, AppFonts};
use slideglance_model::deck::Deck;
use slideglance_panels::SlidesShownOf;
use slideglance_panels::show::ink::path::PointerPath;
use slideglance_panels::show::{LinkedShows, Replay};
use slideglance_panels::{DeckView, Panel, shown_in_show};
use slideglance_pdf::PdfOutput;
pub use slideglance_pptx::Written;
use slideglance_session::LinkedFolder;
#[cfg(not(target_arch = "wasm32"))]
use slideglance_session::SlidesEvent;
use typecore_app::form::FormState;
#[cfg(not(target_arch = "wasm32"))]
use typecore_app::jobs::wake_window;
use typecore_canvas::CanvasError;
use typecore_canvas::Zoom;
use typecore_doc::DocError;
use typecore_doc::FolderFace;
#[cfg(not(target_arch = "wasm32"))]
use typecore_l10n::Args;
use typecore_l10n::{FALLBACK, Language, Localizer, Message, Resources, ScreenText};
use typecore_look::Look;
use typecore_look::gesture::{DoublePressReader, SwipeReader};
use typecore_look::wheel::WheelPager;
use typecore_look::widgets::{Bar, MessageKind, focus_ring};
use typecore_package::Unlocking;
use typecore_panels::comments::CommentsPane;
use typecore_panels::shown::Shown;
use typecore_panels::web_address;
use typecore_render::UiLanguage;
#[cfg(not(target_arch = "wasm32"))]
use typecore_session::DRAIN_INTERVAL;
use typecore_session::Holder;
#[cfg(not(target_arch = "wasm32"))]
use typecore_session::SessionError;
#[cfg(not(target_arch = "wasm32"))]
use typecore_session::SessionThread;
use typecore_session::{Session, Snapshot};

use crate::commands::{
    COMMANDS, Command, ViewerCommand, ViewerCommandSpec, ViewerCommands, ViewerRow,
};
use crate::dispatch::DispatchCore;
#[cfg(not(target_arch = "wasm32"))]
use crate::export::ExportCore;
#[cfg(not(target_arch = "wasm32"))]
use crate::following::FollowingCore;
#[cfg(not(target_arch = "wasm32"))]
use crate::following::{PendingOpen, Refresh};
use crate::font_fetch::FontDownloads;
use crate::fonts_ui::FontsUiCore;
use crate::form::FormCore;
use crate::hooks::AppHooks;
use crate::hosts::HostsCore;
#[cfg(not(target_arch = "wasm32"))]
use crate::links::LinkDialog;
#[cfg(not(target_arch = "wasm32"))]
use crate::opening::OpeningCore;
use crate::refusal::DocumentBuild;
use crate::settings_ui::SettingsUiCore;
use crate::shortcuts::ShortcutsCore;
use crate::slides::dispatch::SHOW_ONLY_KEYS;
#[cfg(not(target_arch = "wasm32"))]
use crate::slides::hosts::SlidesDialog;
use crate::stepped::SteppedCore;
use crate::texts::AppTexts;
use slideglance_doc::ENTRY;
use slideglance_panels::unlocking::UNLOCKING_TEXTS;
use slideglance_session::SLIDEGLANCE;
use slideglance_session::{FOLDER, PPTX, SlidesSession};
use typecore_apphost::identity::AppIdentity;
use typecore_apphost::recent::RecentKind;
use typecore_doc::Files;
use typecore_package::ReadLimits;
use typecore_package::deferred::PackageOrigin;
use typecore_panels::unlocking::UnlockingTexts;
use typecore_registry::BuildProgress;

use crate::hosts::Source;
use crate::settings::{AppSettings, OpenView, OpenZoom, Section, Settings};
use crate::settings_ui::Intent;
use crate::shell::TitleView;
use slideglance_registry::kinds::SLIDE;
use typecore_registry::part::PartChanges;

pub use dispatch::{OpenRequest, Page};
#[cfg(not(target_arch = "wasm32"))]
pub use export::{
    ExportCause, ExportDefaults, ExportHost, ExportStage, LeftOut, LeftOutKind, LocationRequest,
    SlideFault,
};
#[cfg(not(target_arch = "wasm32"))]
pub use export_ui::ExportBarAction;
pub use find::{Hit, HitPlace};
pub use font_report::{FontReport, UnreadFont};
pub use hosts::{BarCommand, StatusPopover};
pub use l10n::RESOURCES;
#[cfg(not(target_arch = "wasm32"))]
pub use slides::export::PdfSnapshot;

/// The keys of the texts the viewer shows: its own, and the shared panels' sentences of why a
/// presentation could not be read, of the dialogs a link pressed in a show opens and of the
/// questions before a protected or damaged PPTX opens, which both apps show.
pub mod keys {
    pub use crate::l10n::keys::*;
    pub use slideglance_panels::keys::{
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
    pub use typecore_panels::keys::{
        VIEWER_PASSWORD_CANCEL, VIEWER_PASSWORD_FIELD, VIEWER_PASSWORD_FILE_NAME,
        VIEWER_PASSWORD_OPEN, VIEWER_PASSWORD_RETRY, VIEWER_PASSWORD_TITLE, VIEWER_PASSWORD_WRONG,
        VIEWER_REASON_ENCRYPTED, VIEWER_REASON_ENCRYPTION_DAMAGED,
        VIEWER_REASON_ENCRYPTION_UNSUPPORTED, VIEWER_REASON_INTEGRITY, VIEWER_REASON_NEEDS_REPAIR,
        VIEWER_REASON_READ_FAILED, VIEWER_REASON_SOURCE, VIEWER_REASON_TOO_LARGE,
        VIEWER_REASON_TOO_MANY_PARTS, VIEWER_REASON_TOO_MUCH_CONTENT, VIEWER_REASON_UNKNOWN,
        VIEWER_REASON_WRONG_PASSWORD, VIEWER_REPAIR_CANCEL, VIEWER_REPAIR_DO, VIEWER_REPAIR_DONE,
        VIEWER_UNVERIFIED_NO, VIEWER_UNVERIFIED_QUESTION, VIEWER_UNVERIFIED_TITLE,
        VIEWER_UNVERIFIED_YES,
    };
}
#[cfg(not(target_arch = "wasm32"))]
pub use links::LinkHost;
pub use pdf::PdfExportError;
pub use pptx_export::{PPTX_NAME, PptxExportError, pptx_download_notice};
#[cfg(not(target_arch = "wasm32"))]
pub use recent::RecentRow;
pub use refusal::{OpenAgain, OpenRefusal, Reading};
pub use slideglance_canvas::ImageCache;
pub use slideglance_panels::THUMBNAIL_WIDTH;
pub use slideglance_panels::show::clock;
pub use slides::refusal::SlidesRefusal;
pub use slides::refusal::is_pptx_extension;
/// How much a still frame of the show draws ahead ([`Viewer::set_ahead`]).
pub use typecore_canvas::AheadLimits;
pub use typecore_canvas::IMAGE_BUDGET;
pub use typecore_session::{BROWSER_READ_LIMITS, DESKTOP_READ_LIMITS, READ_LIMITS};

/// The app font set a deck is laid out and drawn in, or why there is none. A layout refuses a
/// set that reads none of the faces every resolver chain ends in
/// ([`AppFonts::reads_a_face`]), so such a set is answered with its first unread file and the
/// deck is opened without one: its slides are drawn with no words and the reason is shown.
///
/// # Errors
///
/// The message to show when the set's lock does not read or the set reads no face.
pub fn readable_fonts(set: Result<AppFonts, AppFontError>) -> Result<Arc<AppFonts>, Message> {
    let set = set.map_err(|_| Message::from(keys::VIEWER_FONTS_UNREAD))?;
    if !set.reads_a_face() {
        return Err(Message::from(keys::VIEWER_FONTS_NO_FACE));
    }
    Ok(Arc::new(set))
}

/// The screen text the viewer shows: `typecore-l10n`'s (units), `typecore-look`'s (the
/// start page, the recent list and the widgets), `typecore-panels`'s and `slideglance-panels`'s
/// (the shared panels) and its own.
#[must_use]
pub fn resources() -> [&'static Resources; 5] {
    [
        &typecore_l10n::RESOURCES,
        &typecore_look::RESOURCES,
        &typecore_panels::RESOURCES,
        &slideglance_panels::RESOURCES,
        &RESOURCES,
    ]
}

/// How the viewer shows the deck, as PowerPoint names its views.
pub use slideglance_panels::show::View;

/// The viewer's state: the session it shows, the view and the slide shown, the canvas, the
/// find, a show in progress, the page open over the view and the look its widgets draw in.
///
/// Bound: the canvas's ([`slideglance_canvas::SlideCache`]), the session's, the look's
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

/// What every app built on the shared library keeps of its window: the document's session and
/// the build shown, the open flow and its questions, the hosts, the look, the language and the
/// form, the app data, the fonts and the long jobs.
pub struct App {
    /// The product's identity: its name, which the about page shows, and where it keeps its data.
    identity: &'static AppIdentity,
    /// The address of the product's source repository, which the about page opens.
    repository: &'static str,
    /// The product's sentence of why its document could not be built or opened.
    doc_error: fn(&DocError) -> Message,
    /// The product's sentence of why its document's session failed.
    #[cfg(not(target_arch = "wasm32"))]
    session_error: fn(&SessionError) -> Message,
    /// The keys of the app's sentences, in the product's words.
    texts: &'static AppTexts,
    /// What makes the shown state of a document's first build.
    new_shown: NewShown,
    /// The file a document folder holds its document's entry in, by which the recent rows
    /// tell a folder from what it is not.
    #[cfg(not(target_arch = "wasm32"))]
    document_entry: &'static str,
    session: Option<Session>,
    /// What the screens draw of the presentation's last build, from `session` or `thread`.
    shown: Option<Shown>,
    /// The session of a presentation opened from a path, on a thread of its own.
    #[cfg(not(target_arch = "wasm32"))]
    thread: Option<SessionThread<Message>>,
    /// Changes from outside wait to be applied ([`Refresh`]).
    #[cfg(not(target_arch = "wasm32"))]
    refresh: Refresh,
    /// A presentation chosen and being opened on its thread.
    #[cfg(not(target_arch = "wasm32"))]
    pending: Option<PendingOpen>,
    /// Whether the pending open's thread asks for frames.
    #[cfg(not(target_arch = "wasm32"))]
    pending_waking: bool,
    /// Whether a text field had the keyboard in the last frame: its own ⌘C copies then, so the
    /// menu's 「복사」 is off and leaves the key to it.
    typing: bool,
    /// The text the platform's paste brought, while 「붙여 넣은 위치로 이동」 runs with it.
    pasted: Option<String>,
    /// What opening the presentation shown tells: that it was repaired as it opened.
    open_notice: Option<(MessageKind, Message)>,
    /// What came of the last PDF the web page handed to the browser's downloads, on the
    /// message bar until it is closed or the next export answers ([`App::tell_download`]).
    download_bar: Option<(MessageKind, Message)>,
    /// Whether the next build from the session's thread is its answer to slides hidden or
    /// shown, which the header does not call a change from outside.
    #[cfg(not(target_arch = "wasm32"))]
    own_build: bool,
    /// Whether the bar saying the presentation's folder or file is gone was closed, until it
    /// is back.
    #[cfg(not(target_arch = "wasm32"))]
    gone_closed: bool,
    /// The installed faces the shown slides were drawn with, which an installed font change
    /// is compared with ([`Viewer::installed_fonts_changed`]).
    #[cfg(not(target_arch = "wasm32"))]
    installed_seen: InstalledSeen,
    /// The PDF export a desktop window runs: its dialog, its thread and its bar.
    #[cfg(not(target_arch = "wasm32"))]
    export: export::Export,
    /// What hands the presentation shown to the editor app ([`App::set_editor_host`]).
    #[cfg(not(target_arch = "wasm32"))]
    editor: Option<Arc<dyn editor::EditorHost>>,
    /// Why the deck could not be opened, watched or drawn.
    message: Option<Message>,
    /// Why the last presentation chosen was not opened.
    refusal: Option<refusal::OpenRefusal>,
    /// The presentation chosen and being read, until it opens or is refused.
    reading: Option<refusal::Reading>,
    /// A PPTX package that waits for its password or for the answer to its integrity question
    /// ([`unlocking`]).
    locked: Option<unlocking::Locked>,
    /// The PPTX file that changed on disk and failed its integrity check again after the
    /// person let its earlier bytes open, with how it is unlocked, until the question is asked
    /// again ([`unlocking`]).
    #[cfg(not(target_arch = "wasm32"))]
    integrity_again: Option<(PathBuf, Unlocking)>,
    /// The name of the presentation shown when it was opened from memory, by the name of the
    /// file or folder it was read from.
    named: Option<String>,
    /// What the app reports of something done: where an export went.
    notice: Option<Message>,
    /// Why app fonts could not be fetched, until the bar that says so is closed or its
    /// 「다시 시도」 pressed: it outlives an opening, since every presentation opened meanwhile
    /// lacks those faces.
    fonts_problem: Option<Message>,
    /// The font groups fetched on the user's confirmation ([`font_fetch`]).
    font_downloads: FontDownloads,
    /// The web's first build of the presentation chosen, running between frames.
    stepped: Option<stepped::SteppedOpen>,
    /// The rest of a presentation whose chosen slide was shown first, built between frames.
    completing: Option<stepped::Completing>,
    /// When the rest of the presentation began to wait for the slide shown first to be drawn.
    completion_waiting_since: Option<f64>,
    /// Whether the question about fonts not fetched was answered for the show or export run
    /// next, which then starts without asking again.
    fonts_asked: bool,
    /// Whether the fonts bar's 「다시 시도」 was pressed, until the app takes it.
    fonts_retry: bool,
    /// Whether the page runs where the browser executes the viewer without its compiler, until
    /// the bar that says so is closed (web).
    slow_origin: bool,
    /// The UI language and its parsed text.
    l10n: Localizer,
    /// Whether the window last reported that it takes the whole screen.
    fullscreen_seen: Option<bool>,
    /// The page drawn over the view.
    page: Option<Page>,
    /// Where the last frame drew a field that takes text, in points.
    // The slide boxes take `Rect` (slideglance-draw) in this file; the screen's is egui's.
    text_field: Option<Rect>,
    /// What 「열기」 asked the app's open dialog for since the app last looked.
    open_requested: Option<dispatch::OpenRequest>,
    /// Whether the app answers that request ([`App::answer_open`]).
    open_answered: bool,
    /// Whether the app's way to choose a presentation takes folders ([`App::offer_folders`]).
    folders: bool,
    /// The look the widgets draw in: its style, UI fonts and icon textures.
    look: Look,
    /// The room the system's window buttons take at the left of the title bar, when the app
    /// draws the title bar itself ([`App::draw_title_bar`]).
    title_bar: Option<f32>,
    /// The window's one dialog host and one message bar host.
    hosts: hosts::Hosts,
    /// What 「글꼴 대체 n」 and its popover show, folded again when a build or a drawing moves it.
    font_report: FontReport,
    /// Where the documents the apps keep are read and written.
    app_data: Option<app_data::AppData>,
    /// The display language the user chose.
    language_choice: settings::DisplayLanguage,
    /// Whether the bar says that the system's dialogs take a language chosen while the app
    /// runs at the next launch (macOS reads the app's languages once).
    #[cfg(target_os = "macos")]
    restart_notice: bool,
    /// The system's languages, most wanted first.
    system_languages: Vec<String>,
    /// Whether the device has a pointer (a mouse, a trackpad or a pen) next to touch
    /// ([`App::set_pointer_device`]); the settings that only a pointer uses show only then.
    pointer_device: bool,
    /// The window's form: the input kind, the sizes it is read from, and the form this frame
    /// ([`App::form`]).
    window_form: FormState,
    /// Whether the narrow layout's settings show their menu page rather than a section's.
    settings_menu_page: bool,
    /// The shape a press in the show landed on while 「트리거 재생」 runs for it.
    /// Whether the system asks for reduced motion; `None` until the app tells.
    system_motion: Option<bool>,
    /// What the app gave the about page.
    about: Option<about::AboutInfo>,
    /// What the license list keeps while its page is open.
    licenses: settings_ui::Licenses,
    /// Whether the about page copied the version text since it was opened.
    version_copied: bool,
    /// What the window tells of the app data.
    data_notices: app_data::DataNotices<Message>,
    #[cfg(not(target_arch = "wasm32"))]
    drained: Option<Instant>,
    /// Whether the session's watch asks the window for a frame when it takes a change.
    #[cfg(not(target_arch = "wasm32"))]
    waking: bool,
    /// What is open, the recent list and how opening the last chosen path went.
    #[cfg(not(target_arch = "wasm32"))]
    opening: opening::Opening,
    /// What the viewer knows of its app's windows and asked of them.
    #[cfg(not(target_arch = "wasm32"))]
    windows: windows::Windows,
    /// Whether faces arrived while the rest of the presentation was being built: the deck is
    /// built again once it is.
    faces_late: bool,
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
pub const APP_NAME: &str = "SlideGlance Viewer";
/// The app's icon: the logo drawn at 1024 px inside the 100 px margin of a macOS app icon,
/// with transparent rounded corners (the 1024 px image of `apps/desktop/packaging/AppIcon.icns`).
pub const APP_ICON_PNG: &[u8] = include_bytes!("../assets/slideglance-icon.png");
/// The address of the app's source repository.
pub const REPOSITORY: &str = "https://github.com/SlideGlance/slideglance-viewer";

/// The viewer's identity: the product's ([`SLIDEGLANCE`]) under the viewer's name and bundle
/// identifier, as its bundle's `Info.plist` names it.
pub const VIEWER: AppIdentity = AppIdentity {
    name: "SlideGlance Viewer",
    bundle_id: "dev.slideglance.viewer",
    log_stem: "viewer",
    window_document: "viewer-window.json",
    ..SLIDEGLANCE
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

/// The presentation's keys of the app's sentences.
pub static SLIDES_TEXTS: AppTexts = AppTexts {
    open_not_found: keys::VIEWER_OPEN_NOT_FOUND,
    open_not_found_listed: keys::VIEWER_OPEN_NOT_FOUND_LISTED,
    recent_unread: keys::VIEWER_RECENT_UNREAD,
    recent_unsaved: keys::VIEWER_RECENT_UNSAVED,
    pdf_cause_no_slides: keys::VIEWER_PDF_CAUSE_NO_SLIDES,
    pdf_cause_not_built: keys::VIEWER_PDF_CAUSE_NOT_BUILT,
    pdf_cause_fonts: keys::VIEWER_PDF_CAUSE_FONTS,
    pdf_cause_slide: keys::VIEWER_PDF_CAUSE_SLIDE,
    pdf_cause_picture: keys::VIEWER_PDF_CAUSE_PICTURE,
    pdf_cause_effect: keys::VIEWER_PDF_CAUSE_EFFECT,
    pdf_cause_link: keys::VIEWER_PDF_CAUSE_LINK,
    pdf_cause_face: keys::VIEWER_PDF_CAUSE_FACE,
    pdf_installed: keys::VIEWER_PDF_INSTALLED,
    fonts_confirm_message: keys::VIEWER_FONTS_CONFIRM_MESSAGE,
    fonts_downloading_title_hint: keys::VIEWER_FONTS_DOWNLOADING_TITLE__HINT,
    fonts_missing_title: keys::VIEWER_FONTS_MISSING_TITLE,
    fonts_slides: keys::VIEWER_FONTS_SLIDES,
    fonts_substituted_hint: keys::VIEWER_FONTS_SUBSTITUTED_HINT,
    fonts_substituted_title: keys::VIEWER_FONTS_SUBSTITUTED_TITLE,
    fonts_unread_missing: keys::VIEWER_FONTS_UNREAD_MISSING,
    fonts_unread_not_enabled: keys::VIEWER_FONTS_UNREAD_NOT_ENABLED,
    fonts_unread_title: keys::VIEWER_FONTS_UNREAD_TITLE,
    settings_fetch_all_description: keys::VIEWER_SETTINGS_FETCH_ALL__DESCRIPTION,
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
    settings_a11y_motion_description: keys::VIEWER_SETTINGS_A11Y_MOTION__DESCRIPTION,
    settings_installed_fonts_description: keys::VIEWER_SETTINGS_INSTALLED_FONTS__DESCRIPTION,
    settings_language_description: keys::VIEWER_SETTINGS_LANGUAGE__DESCRIPTION,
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
    web_fonts_failed_title: keys::VIEWER_WEB_FONTS_FAILED_TITLE,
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

    #[cfg(not(target_arch = "wasm32"))]
    fn path_target(&self, path: &Path) -> Result<(PathBuf, RecentKind), OpenRefusal> {
        slides::opening::presentation_target(path)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn path_opener(
        &self,
        path: PathBuf,
        kind: RecentKind,
        unlocking: Option<Unlocking>,
        fonts: Option<Arc<AppFonts>>,
    ) -> Opener {
        slides::opening::presentation_opener(path, kind, unlocking, fonts)
    }

    fn unlocking_texts(&self) -> &'static UnlockingTexts {
        &UNLOCKING_TEXTS
    }

    fn opens_file(&self, name: &str) -> bool {
        slides::refusal::is_pptx(name)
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
        slides::font_report::refresh_font_report(
            &mut report,
            self.app.shown(),
            self.slides.deck_view.canvas.cache(),
        );
        *self.app.font_report_mut() = report;
    }

    fn frame_tick(&mut self, ctx: &Context) {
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
    /// ([`Viewer::installed_fonts_changed`], [`Viewer::hosted_fonts_changed`]).
    pub(crate) installed_changed: Option<Option<BTreeSet<String>>>,
    /// The theme the last frame drew in, whose selection colour the find's marks take.
    pub(crate) theme: Theme,
    /// What a frameless viewer keeps for the page embedding it.
    pub(crate) frameless: frameless::Frame,
    /// What a frameless viewer keeps of the presentation.
    pub(crate) frame: frameless::SlidesFrame,
    pub(crate) view: View,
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
    pub(crate) dialog: Option<slides::hosts::SlidesDialog>,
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
    /// The package the last 「Export as PPTX」 made, until the app takes it.
    pub(crate) pptx: Option<Result<Written, PptxExportError>>,
    /// The slide that could not be drawn and why, until it is drawn or the deck is built again.
    pub(crate) slide_problem: Option<(usize, Message)>,
    /// What a played position left out, by slide and cause, once each: the record behind the
    /// status line's note of a slide drawn without an element ([`Viewer::skipped_causes`]).
    pub(crate) skipped_seen: BTreeSet<(String, String)>,
    /// Where the viewer last put the window: in its place, on the whole screen or on a display.
    pub(crate) screen: presenter::WindowScreen,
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
    /// The decoded pictures this window shares with the app's other windows, kept for the
    /// canvas each presentation opened starts again with.
    pub(crate) images: Option<Arc<ImageCache>>,
    pub(crate) animations: animations::AnimationDisplay,
}

impl Default for Viewer {
    fn default() -> Self {
        Viewer {
            app: App {
                identity: &VIEWER,
                repository: REPOSITORY,
                doc_error: reason::doc_error,
                #[cfg(not(target_arch = "wasm32"))]
                session_error: reason::session_error,
                faces_late: false,
                texts: &SLIDES_TEXTS,
                new_shown: <Shown as SlidesShownOf>::new,
                #[cfg(not(target_arch = "wasm32"))]
                document_entry: ENTRY,
                session: None,
                shown: None,
                #[cfg(not(target_arch = "wasm32"))]
                thread: None,
                #[cfg(not(target_arch = "wasm32"))]
                refresh: Refresh::default(),
                #[cfg(not(target_arch = "wasm32"))]
                pending: None,
                #[cfg(not(target_arch = "wasm32"))]
                pending_waking: false,
                typing: false,
                pasted: None,
                open_notice: None,
                download_bar: None,
                #[cfg(not(target_arch = "wasm32"))]
                own_build: false,
                #[cfg(not(target_arch = "wasm32"))]
                gone_closed: false,
                #[cfg(not(target_arch = "wasm32"))]
                installed_seen: InstalledSeen::default(),
                #[cfg(not(target_arch = "wasm32"))]
                export: export::Export::default(),
                #[cfg(not(target_arch = "wasm32"))]
                editor: None,
                message: None,
                refusal: None,
                reading: None,
                locked: None,
                #[cfg(not(target_arch = "wasm32"))]
                integrity_again: None,
                named: None,
                notice: None,
                fonts_problem: None,
                font_downloads: FontDownloads::default(),
                stepped: None,
                completing: None,
                completion_waiting_since: None,
                fonts_asked: false,
                fonts_retry: false,
                slow_origin: false,
                l10n: Localizer::new(FALLBACK, &resources()),
                fullscreen_seen: None,
                page: None,
                text_field: None,
                open_requested: None,
                open_answered: false,
                folders: true,
                look: Look::new(),
                title_bar: None,
                hosts: hosts::Hosts::default(),
                font_report: FontReport::default(),
                app_data: None,
                language_choice: settings::DisplayLanguage::default(),
                #[cfg(target_os = "macos")]
                restart_notice: false,
                system_languages: Vec::new(),
                system_motion: None,
                pointer_device: true,
                window_form: FormState::default(),
                settings_menu_page: false,

                about: None,
                licenses: settings_ui::Licenses::default(),
                version_copied: false,
                data_notices: app_data::DataNotices::default(),
                #[cfg(not(target_arch = "wasm32"))]
                drained: None,
                #[cfg(not(target_arch = "wasm32"))]
                waking: false,
                #[cfg(not(target_arch = "wasm32"))]
                opening: opening::Opening::new(),
                #[cfg(not(target_arch = "wasm32"))]
                windows: windows::Windows::default(),
            },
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
                ahead: slideglance_panels::show::AHEAD,
                pdf: None,
                pptx: None,
                slide_problem: None,
                skipped_seen: BTreeSet::new(),
                screen: presenter::WindowScreen::Window,
                display_host: None,
                media_host: None,
                time_of_day: slideglance_panels::show::platform::system_time_of_day,
                #[cfg(not(target_arch = "wasm32"))]
                link_host: None,
                linked: LinkedShows::default(),
                #[cfg(not(target_arch = "wasm32"))]
                linked_sessions: linked_show::LinkedSessions::default(),
                #[cfg(not(target_arch = "wasm32"))]
                mount_table: links::MountTable::default(),
                linked_folder: LinkedFolder::default(),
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
        let started = self.app.windows_mut().take_start_slide();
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
    /// read now ([`slideglance_canvas::SlideCache::invalidate_installed`]). A slide that asked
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

    /// The faces the page's host serves changed (`families`: the families they answer otherwise,
    /// `None` for every family): the presentation is built again, which lays out again only the
    /// slides that measured such a family, and once that build is shown the slides drawn with
    /// one are drawn again.
    #[cfg(target_arch = "wasm32")]
    pub fn hosted_fonts_changed(&mut self, families: Option<BTreeSet<String>>) {
        self.slides.installed_changed = Some(families);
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

impl App {
    /// Whether the window shows a presentation or is opening one, as opposed to the start
    /// page.
    #[must_use]
    pub fn shows_presentation(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        if self.pending.is_some() {
            return true;
        }
        self.shown.is_some()
    }

    /// Opens 설정 › 글꼴: 「설정에서 끄기」 of 「이 컴퓨터의 글꼴」.
    pub(crate) fn open_font_settings(&mut self) {
        self.open_page(Page::Settings(Section::Fonts));
    }

    /// Shows why a deck could not be opened.
    pub fn fail(&mut self, message: impl Into<Message>) {
        self.reading = None;
        self.message = Some(message.into());
    }

    /// Says in an error bar with 「다시 시도」 that app fonts could not be fetched, `message`
    /// saying which and why, until the bar is closed or the retry pressed (viewer.md 「웹」
    /// 앱 글꼴을 받지 못함).
    pub fn fonts_failed(&mut self, message: impl Into<Message>) {
        self.fonts_problem = Some(message.into());
    }

    /// Says in a warning bar that the browser runs the viewer without its compiler at this
    /// address, so opening and drawing a presentation takes many times longer: Safari and other
    /// WebKit browsers do so for a page served over plain HTTP from anywhere but this computer
    /// (viewer.md 「웹」 느리게 실행하는 주소).
    pub fn slow_origin(&mut self) {
        self.slow_origin = true;
    }

    /// Whether app fonts could not be fetched and the bar saying so is still up.
    #[must_use]
    pub fn fonts_problem(&self) -> Option<&Message> {
        self.fonts_problem.as_ref()
    }

    /// Whether the fonts bar's 「다시 시도」 was pressed since this was last asked: the app
    /// fetches the fonts that failed again.
    pub fn take_fonts_retry(&mut self) -> bool {
        std::mem::take(&mut self.fonts_retry)
    }

    /// Shows on the message bar what came of a PDF handed to the browser's downloads: an
    /// information bar naming the file, or an error bar, until it is closed or the next export
    /// answers.
    pub fn tell_download(&mut self, kind: MessageKind, message: impl Into<Message>) {
        self.download_bar = Some((kind, message.into()));
    }

    /// Shows what was done, in the status line, until the next notice.
    pub fn notify(&mut self, notice: impl Into<Message>) {
        self.notice = Some(notice.into());
    }

    /// The UI language.
    #[must_use]
    pub fn language(&self) -> Language {
        self.l10n.language()
    }

    /// The UI language's text, for the apps around the viewer.
    #[must_use]
    pub fn localizer(&self) -> &Localizer {
        &self.l10n
    }

    /// The look the viewer draws in, which the app applies to its context once
    /// ([`Look::apply`]).
    #[must_use]
    pub fn look(&self) -> &Look {
        &self.look
    }

    /// The look, to give it the UI fonts ([`Look::set_fonts`]) when the app font set is read
    /// and when the UI language changes.
    pub fn look_mut(&mut self) -> &mut Look {
        &mut self.look
    }

    /// The text of `message` in the UI language.
    #[must_use]
    pub fn text(&self, message: &Message) -> ScreenText {
        self.l10n.message(message)
    }

    /// The session shown when the viewer owns it: one handed over ([`Viewer::open`]), not the
    /// session of a presentation opened from a path, which lives on a thread of its own.
    #[must_use]
    pub fn session(&self) -> Option<&Session> {
        self.session.as_ref()
    }

    /// Whether a presentation chosen is being read, before it shows.
    #[must_use]
    pub fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    /// Where the last frame drew a field that takes text (the find field), in points: what a
    /// touch screen's app reads to give its text input the keyboard within the tap that lands
    /// on it, which its system requires before it shows the on-screen keyboard.
    #[must_use]
    // The slide boxes take `Rect` (slideglance-draw) in this file; the screen's is egui's.
    pub fn text_field(&self) -> Option<Rect> {
        self.text_field
    }

    /// What 「글꼴 대체 n」 and its popover show.
    #[must_use]
    pub fn font_report(&self) -> &FontReport {
        &self.font_report
    }

    /// The status indicator's popover open.
    #[must_use]
    pub fn status_popover(&self) -> Option<StatusPopover> {
        self.hosts.popovers.current().copied()
    }

    /// The program holding the write lock of the presentation folder shown, which the status
    /// bar names (「편집기에서 고치는 중」).
    #[must_use]
    pub fn writer(&self) -> Option<&Holder> {
        self.shown.as_ref()?.writer()
    }

    /// Why the deck could not be opened, watched or drawn.
    #[must_use]
    pub fn message(&self) -> Option<&Message> {
        self.message.as_ref()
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

/// The language the renderer draws its own text in (a chart's display-unit name) for the UI
/// language: the pseudo language draws English, whose text it stretches.
pub(crate) fn render_language(language: Language) -> UiLanguage {
    match language {
        Language::Korean => UiLanguage::Korean,
        Language::English | Language::Pseudo => UiLanguage::English,
    }
}

/// Takes into `shown` what `session` holds now, its changes taken: the next build of the
/// presentation shown, or the first when none is shown.
pub(crate) fn take_shown(
    shown: &mut Option<Shown>,
    session: &mut Session,
    language: Language,
    make: NewShown,
    describe: fn(&DocError) -> Message,
) {
    adopt_snapshot(shown, Snapshot::take(session, describe), language, make);
}

/// What makes the shown state of a document's first build, its renderer text drawn in a
/// language: the product's, which holds its own part of it.
pub type NewShown = fn(Snapshot<Message>, UiLanguage) -> Shown;

/// Takes `snapshot` into `shown`: the next build of the presentation shown, or the first when
/// none is shown.
pub(crate) fn adopt_snapshot(
    shown: &mut Option<Shown>,
    snapshot: Snapshot<Message>,
    language: Language,
    make: NewShown,
) {
    match shown {
        Some(shown) => shown.update(snapshot),
        None => *shown = Some(make(snapshot, render_language(language))),
    }
}

impl App {
    /// The PDF export a desktop window runs: its dialog, its thread and its bar.
    #[cfg(not(target_arch = "wasm32"))]
    #[must_use]
    pub(crate) fn export(&self) -> &export::Export {
        &self.export
    }

    /// The window's one dialog host and one message bar host.
    #[must_use]
    pub(crate) fn hosts(&self) -> &hosts::Hosts {
        &self.hosts
    }

    /// The installed faces the shown slides were drawn with, which an installed font change
    /// is compared with ([`Viewer::installed_fonts_changed`]).
    #[cfg(not(target_arch = "wasm32"))]
    #[must_use]
    pub(crate) fn installed_seen(&self) -> &InstalledSeen {
        &self.installed_seen
    }

    /// The name of the presentation shown when it was opened from memory, by the name of the
    /// file or folder it was read from.
    #[must_use]
    pub(crate) fn named(&self) -> &Option<String> {
        &self.named
    }

    /// What is open, the recent list and how opening the last chosen path went.
    #[cfg(not(target_arch = "wasm32"))]
    #[must_use]
    pub(crate) fn opening(&self) -> &opening::Opening {
        &self.opening
    }

    /// The presentation chosen and being read, until it opens or is refused.
    #[must_use]
    pub(crate) fn reading(&self) -> &Option<refusal::Reading> {
        &self.reading
    }

    /// Why the last presentation chosen was not opened.
    #[must_use]
    pub(crate) fn refusal(&self) -> &Option<refusal::OpenRefusal> {
        &self.refusal
    }

    /// The session of a presentation opened from a path, on a thread of its own.
    #[cfg(not(target_arch = "wasm32"))]
    #[must_use]
    pub(crate) fn thread(&self) -> &Option<SessionThread<Message>> {
        &self.thread
    }

    /// The room the system's window buttons take at the left of the title bar, when the app
    /// draws the title bar itself ([`App::draw_title_bar`]).
    #[must_use]
    pub(crate) fn title_bar(&self) -> Option<f32> {
        self.title_bar
    }

    /// The window's form: the input kind, the sizes it is read from, and the form this frame
    /// ([`App::form`]).
    #[must_use]
    pub(crate) fn window_form(&self) -> &FormState {
        &self.window_form
    }

    /// [`App::export`], to change.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn export_mut(&mut self) -> &mut export::Export {
        &mut self.export
    }

    /// [`App::font_report`], to change.
    pub(crate) fn font_report_mut(&mut self) -> &mut FontReport {
        &mut self.font_report
    }

    /// [`App::hosts`], to change.
    pub(crate) fn hosts_mut(&mut self) -> &mut hosts::Hosts {
        &mut self.hosts
    }

    /// What the viewer knows of its app's windows and asked of them.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn windows_mut(&mut self) -> &mut windows::Windows {
        &mut self.windows
    }

    /// Where the documents the apps keep are read and written.
    pub(crate) fn app_data_mut(&mut self) -> &mut Option<app_data::AppData> {
        &mut self.app_data
    }

    /// [`App::installed_seen`], to change.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn installed_seen_mut(&mut self) -> &mut InstalledSeen {
        &mut self.installed_seen
    }

    /// [`App::message`], to change.
    pub(crate) fn message_mut(&mut self) -> &mut Option<Message> {
        &mut self.message
    }

    /// [`App::named`], to change.
    pub(crate) fn named_mut(&mut self) -> &mut Option<String> {
        &mut self.named
    }

    /// What the app reports of something done: where an export went.
    pub(crate) fn notice_mut(&mut self) -> &mut Option<Message> {
        &mut self.notice
    }

    /// What opening the presentation shown tells: that it was repaired as it opened.
    pub(crate) fn open_notice_mut(&mut self) -> &mut Option<(MessageKind, Message)> {
        &mut self.open_notice
    }

    /// The page drawn over the view.
    pub(crate) fn page_mut(&mut self) -> &mut Option<Page> {
        &mut self.page
    }

    /// [`App::reading`], to change.
    pub(crate) fn reading_mut(&mut self) -> &mut Option<refusal::Reading> {
        &mut self.reading
    }

    /// Changes from outside wait to be applied ([`Refresh`]).
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn refresh_mut(&mut self) -> &mut Refresh {
        &mut self.refresh
    }

    /// [`App::refusal`], to change.
    pub(crate) fn refusal_mut(&mut self) -> &mut Option<refusal::OpenRefusal> {
        &mut self.refusal
    }

    /// Whether the session's watch asks the window for a frame when it takes a change.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn waking_mut(&mut self) -> &mut bool {
        &mut self.waking
    }

    /// [`App::session`], to change.
    pub(crate) fn session_mut(&mut self) -> Option<&mut Session> {
        self.session.as_mut()
    }

    /// The state the app shows of the document: its snapshot, the build shown and the product's
    /// view of them; `None` before a document is shown.
    #[must_use]
    pub(crate) fn shown(&self) -> Option<&Shown> {
        self.shown.as_ref()
    }

    /// [`App::shown`], to change.
    pub(crate) fn shown_mut(&mut self) -> Option<&mut Shown> {
        self.shown.as_mut()
    }

    /// Takes the state shown again from the session the app owns, after the product changed
    /// it (slides hidden, ink, a variant, faces arrived).
    pub(crate) fn retake_shown(&mut self) {
        if let Some(session) = &mut self.session {
            take_shown(
                &mut self.shown,
                session,
                self.l10n.language(),
                self.new_shown,
                self.doc_error,
            );
        }
    }

    /// The UI language and its parsed text.
    #[must_use]
    pub(crate) fn l10n(&self) -> &Localizer {
        &self.l10n
    }

    /// The notice the status line says when nothing else is to say.
    #[must_use]
    pub(crate) fn notice(&self) -> Option<&Message> {
        self.notice.as_ref()
    }
}

/// The app's code of this module, written over what the product hands it ([`AppHooks`]).
pub trait AppCore: AppHooks {
    /// Shows `session` from its first slide in the normal view, in place of what was shown.
    fn open(&mut self, mut session: Session) {
        self.app_mut().completing = None;
        self.app_mut().completion_waiting_since = None;
        self.app_mut().refusal = None;
        let make = self.app().new_shown;
        self.app_mut().shown = Some(make(
            Snapshot::take(&mut session, self.app().doc_error),
            render_language(self.app_mut().l10n.language()),
        ));
        self.app_mut().session = Some(session);
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.app_mut().thread = None;
        }
        self.document_opened();
    }

    /// Shows every text in `language` from the next frame: the text the next frame lays out
    /// is read from the other language's bundle (parsed the first time it is used). The
    /// session is not called and nothing is built. When the language the renderer draws its
    /// own text in changes (a chart's display-unit name), the canvas drops the slides it
    /// keeps, since it keys them by deck and slide, and draws the ones shown again.
    fn set_language(&mut self, language: Language) {
        self.app_mut().l10n.set_language(language);
        self.set_drawn_language(render_language(language));
    }

    /// Opens what was dropped on the window ([`App::open_path`]) and takes what the writer
    /// changed: drains the watch when it holds a change and [`DRAIN_INTERVAL`] has passed since
    /// the last drain, and asks `ctx` for a frame when the next drain is due. The watch asks
    /// `ctx` for a frame itself when it takes a change, so a viewer whose deck nothing changes
    /// asks for none.
    #[cfg(not(target_arch = "wasm32"))]
    fn logic(&mut self, ctx: &Context) {
        self.logic_at(ctx, Instant::now());
    }

    /// [`Viewer::logic`] at the time `now`.
    #[cfg(not(target_arch = "wasm32"))]
    fn logic_at(&mut self, ctx: &Context, now: Instant) {
        let texts = self.app().texts;
        self.step_document(ctx);
        self.poll_fonts(ctx);
        self.take_dropped(ctx);
        self.follow_threads(ctx, now);
        self.follow_product(ctx);
        if self
            .app_mut()
            .session
            .as_ref()
            .is_some_and(Session::needs_drain)
        {
            self.before_rebuild();
        }
        let app = self.app_mut();
        let Some(session) = &mut app.session else {
            return;
        };
        if session.watch_pending().is_none() {
            return;
        }
        if !app.waking {
            session.set_waker(Arc::new(wake_window(ctx)));
            app.waking = true;
        }
        if !session.needs_drain() {
            return;
        }
        let since = app.drained.map(|at| now.duration_since(at));
        if since.is_some_and(|since| since < DRAIN_INTERVAL) {
            ctx.request_repaint_after(DRAIN_INTERVAL - since.unwrap_or_default());
            return;
        }
        app.drained = Some(now);
        match session.poll() {
            Ok(true) => {
                let language = app.l10n.language();
                take_shown(
                    &mut app.shown,
                    session,
                    language,
                    app.new_shown,
                    app.doc_error,
                );
                self.document_rebuilt(false);
            }
            Ok(false) => {}
            Err(e) => {
                app.message = Some(Message::new(
                    texts.watch_failed,
                    Args::new().message("reason", (app.session_error)(&e)),
                ));
            }
        }
        // What came in during the drain, or a deck gone and looked for again, is drained next.
        if self
            .app_mut()
            .session
            .as_ref()
            .is_some_and(Session::needs_drain)
        {
            ctx.request_repaint_after(DRAIN_INTERVAL);
        }
    }

    /// A deck in memory changes only when another is opened; the font groups the page
    /// fetched are taken.
    #[cfg(target_arch = "wasm32")]
    fn logic(&mut self, ctx: &Context) {
        self.step_document(ctx);
        self.poll_fonts(ctx);
        self.follow_product(ctx);
    }

    /// What every frame does before it draws: applies the look and the theme, reads the form,
    /// moves a show to this frame's time, and runs the frame's keys.
    fn begin_frame(&mut self, ui: &mut Ui) {
        self.app_mut().look.apply_once(ui.ctx());
        self.read_form(ui.ctx());
        // The theme the settings choose; the system's is followed by egui frame by frame. A
        // switch repaints the chrome in the other palette and rebuilds nothing.
        apply_theme(ui.ctx(), self.app_settings().appearance().dark());
        self.app_mut().text_field = None;
        if ui.ctx().options(|o| o.zoom_with_keyboard) {
            ui.ctx().options_mut(|o| o.zoom_with_keyboard = false);
        }
        self.refresh_font_report();
        // The product moves to this frame's time before the frame's keys move it on.
        self.frame_tick(ui.ctx());
        self.keyboard(ui);
        #[cfg(not(target_arch = "wasm32"))]
        self.poll_export(ui.ctx());
    }

    /// Draws the viewer in `ui`, in its view or the page open over it and in its look, which
    /// the first frame applies to the context unless the app did ([`Look::apply_once`]) and in the
    /// theme the settings choose, after
    /// running the commands this frame's keys give. The window takes the whole screen while a
    /// slide show runs and gives it back when the show ends, however it ended. The window's
    /// keys are the command table's alone: egui's own zoom keys are turned off.
    fn show(&mut self, ui: &mut Ui) {
        if self.shows_without_frame() {
            self.show_without_frame(ui);
            return;
        }
        self.begin_frame(ui);
        // The license list's rows are kept only while its page is open, however it was closed.
        if self.app_mut().page != Some(Page::Licenses) && self.app_mut().licenses.revision.is_some()
        {
            self.app_mut().licenses = settings_ui::Licenses::default();
        }
        match self.app_mut().page {
            Some(Page::Shortcuts) => self.shortcuts_page(ui),
            Some(Page::Settings(section)) => self.settings_page(ui, section),
            Some(Page::Licenses) => self.licenses_page(ui),
            None => self.show_document(ui),
        }
        self.end_document_frame(ui.ctx());
        self.show_dialogs(ui.ctx());
        self.show_product_download(ui.ctx());
        focus_ring(ui.ctx(), self.app_settings().focus_always());
        self.place_product_windows(ui);
        // The system shows the window's frames composed into its move to or from the whole
        // screen, and may show a frame drawn during it unfinished; once the window reports
        // the move done, it is drawn again so the screen holds a whole frame.
        let seen = ui.input(|i| i.viewport().fullscreen);
        if seen != self.app_mut().fullscreen_seen {
            self.app_mut().fullscreen_seen = seen;
            ui.ctx().request_repaint();
        }
    }
}

impl<H: AppHooks + ?Sized> AppCore for H {}
