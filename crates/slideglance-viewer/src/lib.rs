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
//! ([`Viewer::open_path`]): chosen in the open dialog the app shows when asked
//! ([`Viewer::take_open_request`]), dropped on the window, or picked from the recent list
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
#[cfg(not(target_arch = "wasm32"))]
pub mod app_log;
pub mod build_state;
pub mod changed;
mod clip;
pub mod commands;
pub mod comments;
pub mod components;
pub use components::{EffectDetail, SIDES};
mod dispatch;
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
pub mod font_store;
mod fonts_ui;
pub use fonts_ui::{place_message, place_summary};
mod form;
pub mod frameless;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod frames_building;
mod gestures;
mod hiding;
mod hosts;
mod ink_aids;
mod ink_edit;
pub use ink_edit::SLIDE_STROKES;
mod ink_replay;
mod ink_ruler;
mod ink_segments;
mod ink_select;
mod ink_shapes;
mod inking;
#[cfg(not(target_arch = "wasm32"))]
pub mod jobs;
#[cfg(not(target_arch = "wasm32"))]
mod link_target;
mod links;
#[cfg(not(target_arch = "wasm32"))]
mod local_fs;
pub mod media;
mod normal;
mod notes_pane;
pub mod online_video;
#[cfg(not(target_arch = "wasm32"))]
mod opening;
mod pdf;
mod phone;
mod play;
mod pointer_path;
mod pptx_export;
pub mod presenter;
pub mod reason;
pub mod recent;
mod refusal;
mod sections;
pub mod settings;
mod settings_fonts;
mod settings_show;
mod settings_ui;
mod settings_view;
mod shell;
mod shortcuts;
mod show;
mod show_bars;
mod show_ink;
mod show_media;
mod show_pen;
mod show_tools;
mod shown;
mod sorter;
mod stepped;
mod unlocking;
mod variants;
mod web_address;
#[cfg(target_arch = "wasm32")]
pub mod web_media;
#[cfg(target_arch = "wasm32")]
pub mod web_page;
pub mod wheel;
#[cfg(not(target_arch = "wasm32"))]
pub mod window_place;
#[cfg(not(target_arch = "wasm32"))]
pub mod windows;

mod l10n {
    include!(concat!(env!("OUT_DIR"), "/l10n.rs"));
}

use std::collections::BTreeSet;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

use egui::{Context, InputOptions, Rect, Theme, Ui, Vec2};
#[cfg(not(target_arch = "wasm32"))]
use slideglance_canvas::DrawSource;
use slideglance_canvas::{CanvasError, CanvasState, DeckFonts, Skipped, Zoom};
use slideglance_doc::{FolderFace, LayoutFailure, folder_faces_changed};
use slideglance_draw::NodeKey;
#[cfg(not(target_arch = "wasm32"))]
use slideglance_font::InstalledSeen;
use slideglance_font::{AppFontError, AppFonts};
use slideglance_l10n::{Args, FALLBACK, Language, Localizer, Message, Resources, ScreenText};
use slideglance_look::Look;
use slideglance_look::form::Form;
use slideglance_look::gesture::{DoublePressReader, SwipeReader};
use slideglance_look::tokens::window::SLIDE_LIST_WIDTH;
use slideglance_look::wheel::WheelPager;
use slideglance_look::widgets::{MessageKind, focus_ring};
use slideglance_model::deck::Deck;
use slideglance_pdf::PdfOutput;
#[cfg(not(target_arch = "wasm32"))]
use slideglance_pptx::Unlocking;
pub use slideglance_pptx::Written;
use slideglance_pptx::{END_RECORDS, ENTRIES, INPUT_BYTES, RELATIONSHIPS, ReadLimits};
use slideglance_render::UiLanguage;
#[cfg(not(target_arch = "wasm32"))]
use slideglance_session::DRAIN_INTERVAL;
#[cfg(not(target_arch = "wasm32"))]
use slideglance_session::SessionThread;
use slideglance_session::{FontFiles, Holder, Session};

#[cfg(not(target_arch = "wasm32"))]
use crate::following::{PendingOpen, Refresh};
use crate::font_fetch::FontDownloads;

use crate::settings::{OpenView, OpenZoom, Section};
use crate::shown::Shown;

use crate::components::NUMBER_COLUMN;

pub use comments::{Note, Thread, has_comments, threads};
pub use dispatch::{OpenRequest, Page};
#[cfg(not(target_arch = "wasm32"))]
pub use export::{
    ExportCause, ExportDefaults, ExportHost, ExportStage, LeftOut, LeftOutKind, LocationRequest,
    PdfSnapshot, SlideFault,
};
#[cfg(not(target_arch = "wasm32"))]
pub use export_ui::ExportBarAction;
pub use find::{Hit, HitPlace};
pub use font_report::{FontReport, UnreadFont};
pub use hosts::{BarCommand, StatusPopover};
pub use l10n::{RESOURCES, keys};
#[cfg(not(target_arch = "wasm32"))]
pub use links::LinkHost;
#[cfg(not(target_arch = "wasm32"))]
pub use opening::RecentRow;
pub use pdf::PdfExportError;
pub use pptx_export::{PPTX_NAME, PptxExportError, pptx_download_notice};
pub use refusal::{OpenAgain, OpenRefusal, PPTX_EXTENSIONS, Reading, is_pptx_extension};
pub use show::clock;
/// How much a still frame of the show draws ahead ([`Viewer::set_ahead`]).
pub use slideglance_canvas::AheadLimits;
pub use slideglance_canvas::{IMAGE_BUDGET, ImageCache};

/// What a PPTX opened in the browser may inflate. A wasm32 page addresses at most 4 GiB.
/// The browser holds the package's bytes it was given, once: its pictures, media and other
/// binary parts are inflated from them only when they are loaded, a video never before
/// playback. A part loaded whole (a picture, an embedded font, a preview) may hold 64 MiB, and
/// the deck's files 256 MiB together once one is loaded, the least recently loaded released to
/// make room. A central directory costs at most twice the directory limit and 48 MB more while
/// it is parsed (eight end records over 65,534 entries), about 80 MB at 16 MiB. Opened in the
/// viewer, XML costs about 97 times its bytes at the peak, imported and built: 135 times as the
/// peak resident memory of `feature-deck.pptx`, the corpus deck with the most XML, over a deck
/// of little XML measured it while the build's memo copied the evaluated tree four times,
/// scaled by the fall of its allocation peak from 181.8 MB to 130.0 MB once the memo's trees
/// share their subtrees. 12 MiB of XML in all costs about 1.2 GiB, eight times the most XML a
/// corpus deck holds;
/// one XML part may hold 8 MiB of it, twelve times the largest XML part of the corpus. With a
/// package of at most 128 MiB and the files loaded, they stay near 1.7 GiB and leave the rest
/// to the app font set, the slides drawn and the UI. The end record, entry and relationship
/// limits are the defaults.
pub const BROWSER_READ_LIMITS: ReadLimits = ReadLimits {
    input_bytes: 128 << 20,
    part_bytes: 256 << 20,
    xml_part_bytes: 8 << 20,
    total_bytes: 256 << 20,
    loaded_part_bytes: 64 << 20,
    loaded_bytes: 256 << 20,
    total_xml_bytes: 12 << 20,
    directory_bytes: 16 << 20,
    end_records: END_RECORDS,
    entries: ENTRIES,
    relationships: RELATIONSHIPS,
};

/// What a PPTX opened in the desktop viewer may inflate, within the desktop process's peak
/// of 900 MB. The desktop opens a package from its file (`PackageOrigin::File`) and holds
/// none of its bytes: each binary part is inflated once to hash it and then from the file only
/// when it is loaded. A part played from the package rather than loaded whole (a video) is
/// never held, so a part may inflate to 2 GiB and the package to 4 GiB, its own bytes 4 GiB,
/// room for full-length videos; opening hashes each part once (one SHA-256 pass over it). A
/// part loaded whole (a picture, an embedded font, a preview) may hold 64 MiB, refused past it before it is inflated, and the deck's
/// files 224 MiB together once one is loaded, the least recently loaded released to make room.
/// XML costs about 97 times its bytes once built (as [`BROWSER_READ_LIMITS`] states): 5 MiB
/// in all costs about 509 MB, with about 70 MB for the process, 235 MB of loaded files and
/// 80 MB for a central directory at the 16 MiB directory limit about 894 MB. 5 MiB is 3.6
/// times the most XML a corpus deck holds, and one XML part may hold all of it, eight times
/// the largest XML part of the corpus.
pub const DESKTOP_READ_LIMITS: ReadLimits = ReadLimits {
    input_bytes: INPUT_BYTES,
    part_bytes: 2 << 30,
    xml_part_bytes: 5 << 20,
    total_bytes: 4 << 30,
    loaded_part_bytes: 64 << 20,
    loaded_bytes: 224 << 20,
    total_xml_bytes: 5 << 20,
    directory_bytes: 16 << 20,
    end_records: END_RECORDS,
    entries: ENTRIES,
    relationships: RELATIONSHIPS,
};

/// The read limits of the platform the viewer runs on: [`BROWSER_READ_LIMITS`] in wasm32,
/// [`DESKTOP_READ_LIMITS`] elsewhere. What an app passes to [`Viewer::open_pptx`].
#[cfg(target_arch = "wasm32")]
pub const READ_LIMITS: ReadLimits = BROWSER_READ_LIMITS;
/// The read limits of the platform the viewer runs on: [`BROWSER_READ_LIMITS`] in wasm32,
/// [`DESKTOP_READ_LIMITS`] elsewhere. What an app passes to [`Viewer::open_pptx`].
#[cfg(not(target_arch = "wasm32"))]
pub const READ_LIMITS: ReadLimits = DESKTOP_READ_LIMITS;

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

/// What a thread calls to ask for a frame of the window `ctx` draws this frame. A thread
/// outside the frame cannot name the window itself (egui answers the app's first window then),
/// so the window's viewport is taken while the frame runs; with several windows open, only the
/// window whose session or job woke is drawn again.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn wake_window(ctx: &Context) -> impl Fn() + Send + Sync + 'static {
    let viewport = ctx.viewport_id();
    let ctx = ctx.clone();
    move || ctx.request_repaint_of(viewport)
}

/// The screen text the viewer shows: `slideglance-l10n`'s (units), `slideglance-look`'s (the
/// start page, the recent list and the widgets) and its own.
#[must_use]
pub fn resources() -> [&'static Resources; 3] {
    [
        &slideglance_l10n::RESOURCES,
        &slideglance_look::RESOURCES,
        &RESOURCES,
    ]
}

/// The most slide and cause pairs [`Viewer::skipped_causes`] keeps.
const SKIPPED_KEPT: usize = 256;

/// How wide the slide list draws a slide, in screen points: the list's width (viewer.md 「창
/// 구성」 슬라이드 목록: 너비 252) less the number column and the margin right of the previews.
pub const THUMBNAIL_WIDTH: f32 = SLIDE_LIST_WIDTH - NUMBER_COLUMN - LIST_MARGIN;

/// The space the slide list keeps right of its previews.
const LIST_MARGIN: f32 = 39.0;

/// How the viewer shows the deck.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// The slide shown, with the slide list beside it.
    Normal,
    /// Every slide as a picture in a grid.
    Sorter,
    /// The slides one by one, fitted to the window, with a bar to step through them.
    Reading,
    /// The slides one by one on the whole screen.
    Show,
    /// The slide shown, the next one, its notes and the time the show has run.
    Presenter,
}

impl View {
    /// Whether the view steps through the slides as a show does.
    #[must_use]
    pub fn is_show(self) -> bool {
        matches!(self, View::Reading | View::Show | View::Presenter)
    }
}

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
    fonts: Option<Result<DeckFonts, LayoutFailure>>,
    canvas: CanvasState,
    /// Whether a text field had the keyboard in the last frame: its own ⌘C copies then, so the
    /// menu's 「복사」 is off and leaves the key to it.
    typing: bool,
    /// The text the platform's paste brought, while 「붙여 넣은 위치로 이동」 runs with it.
    pasted: Option<String>,
    /// What the last pasted locator found, on the message bar until it is closed or the next
    /// one is pasted.
    locator_bar: Option<(MessageKind, Message)>,
    /// What opening the presentation shown tells: that it was repaired as it opened.
    open_notice: Option<(MessageKind, Message)>,
    /// The slides picked in the slide list or in 「여러 슬라이드」 ([`Viewer::pick_slide`]).
    picked: BTreeSet<usize>,
    /// What came of the last 「슬라이드 숨기기」 or 「숨기기 취소」, on the message bar until it
    /// is closed or the next one answers.
    hide_bar: Option<(MessageKind, Message)>,
    /// The bar that says a show left an element out of a slide, once for each slide and cause,
    /// until it is closed or the presentation is built again.
    skipped_bar: Option<(MessageKind, Message)>,
    /// What came of the last PDF the web page handed to the browser's downloads, on the
    /// message bar until it is closed or the next export answers ([`Viewer::tell_download`]).
    download_bar: Option<(MessageKind, Message)>,
    /// Whether the bar said once that hidden slides of this presentation live in memory only.
    memory_told: bool,
    /// The ink picked, the window's ink edits and their undo and redo
    /// ([`crate::ink_edit::InkEditor`]).
    ink: ink_edit::InkEditor,
    /// The normal view's drawing tools and the strokes drawn in it ([`crate::draw`]).
    drawing: draw::Drawing,
    /// The grip of a normal view bar being dragged, and where its bar would stand.
    draw_drag: Option<show_bars::BarDrag>,
    /// What came of the last ink edit, on the message bar until it is closed or the next one
    /// answers.
    ink_bar: Option<(MessageKind, Message)>,
    /// The replay of a slide's ink under way (viewer.md 「잉크 재생」).
    replay: Option<ink_replay::Replay>,
    /// Whether the bar said once that this presentation's ink lives in memory only.
    ink_memory_told: bool,
    /// Where the strokes drawn go: into the presentation, or to the host of a frameless viewer.
    ink_target: frameless::InkTarget,
    /// The pressure of the pen touching the page, where the page tells it ([`Viewer::set_pen`]).
    pen_pressure: Option<f32>,
    /// The press of the drawing tool in use, as the frames' events tell it.
    pointer: pointer_path::PointerPath,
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
    /// The families a font change touched (installed fonts, or on a page the faces its host
    /// serves), `Some(None)` for every family, until the build after it is shown
    /// ([`Viewer::installed_fonts_changed`], [`Viewer::hosted_fonts_changed`]).
    installed_changed: Option<Option<BTreeSet<String>>>,
    /// The font files under the deck folder's `fonts/` the build shown was measured with, which
    /// the next build's are compared with ([`Viewer::rebuilt`]).
    folder_seen: Vec<FolderFace>,
    /// The font files and the app font set, with its generation, the deck's faces in `fonts`
    /// were made from: they are made again only when one of these changes or a build changes
    /// every slide.
    fonts_made_of: Option<FontsMadeOf>,
    view: View,
    slide: usize,
    /// The index and key of the slide shown when the last drain began, so a build that drops
    /// that slide can show the one before it.
    slide_seen: Option<(usize, String)>,
    query: String,
    hits: Vec<Hit>,
    /// Whether the last search found nothing, until the query changes.
    found_none: bool,
    hit: Option<usize>,
    show: Option<show::Show>,
    /// How much a still frame of the show draws ahead.
    ahead: AheadLimits,
    /// The sorter's columns in its last frame, which its up and down keys step by.
    sorter_columns: usize,
    /// The names of the deck's sections folded under their headers in the slide list and the
    /// sorter alike, until another presentation opens.
    folded: Vec<String>,
    /// How the slide list and the sorter's rows moved, which decides what is drawn ahead.
    list_motion: normal::ListMotion,
    /// The slide the slide list was last scrolled to follow: a slide that is another one in the
    /// next frame scrolls the list to it.
    list_followed: Option<usize>,
    sorter_motion: normal::ListMotion,
    /// When a list last scrolled, a press or a finger last moved, in egui's input time.
    moved_at: f64,
    /// The finger a swipe on the normal view's slide is read from.
    slide_swipes: SwipeReader,
    /// The double presses on the slide area (「창에 맞춤」).
    double_presses: DoublePressReader,
    /// The scrolling over the normal view's slide that turns it.
    slide_wheel: WheelPager,
    pdf: Option<Result<PdfOutput, PdfExportError>>,
    /// The package the last 「Export as PPTX」 made, until the app takes it.
    pptx: Option<Result<Written, PptxExportError>>,
    /// The file name typed in the download dialog, which the app saves the PDF under.
    download_name: Option<String>,
    /// The PDF export a desktop window runs: its dialog, its thread and its bar.
    #[cfg(not(target_arch = "wasm32"))]
    export: export::Export,
    /// What hands the presentation shown to the editor app ([`Viewer::set_editor_host`]).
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
    /// The slide that could not be drawn and why, until it is drawn or the deck is built again.
    slide_problem: Option<(usize, Message)>,
    /// What a played position left out, by slide and cause, once each: the record behind the
    /// status line's note of a slide drawn without an element ([`Viewer::skipped_causes`]).
    skipped_seen: BTreeSet<(String, String)>,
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
    /// Whether faces arrived while the rest of the presentation was being built: the deck is
    /// built again once it is.
    faces_late: bool,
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
    /// Where the viewer last put the window: in its place, on the whole screen or on a display.
    screen: presenter::WindowScreen,
    /// How the system's displays are read ([`Viewer::set_display_host`]).
    display_host: Option<Arc<dyn presenter::DisplayHost>>,
    /// The displays read as a show starts, kept until that show's screens are decided.
    start_displays: Option<Vec<presenter::DisplayInfo>>,
    /// What plays the show's video and sound ([`Viewer::set_media_host`]).
    media_host: Option<Arc<dyn media::MediaHost>>,
    /// How the time of day is read when a show starts ([`Viewer::set_time_of_day`]).
    time_of_day: fn() -> Option<u32>,
    /// Whether the window last reported that it takes the whole screen.
    fullscreen_seen: Option<bool>,
    /// The page drawn over the view.
    page: Option<Page>,
    /// Whether the find field takes the keyboard when it is next drawn.
    find_focus: bool,
    /// Where the last frame drew a field that takes text, in points.
    // The slide boxes take `Rect` (slideglance-draw) in this file; the screen's is egui's.
    text_field: Option<Rect>,
    /// What 「열기」 asked the app's open dialog for since the app last looked.
    open_requested: Option<dispatch::OpenRequest>,
    /// Whether the app answers that request ([`Viewer::answer_open`]).
    open_answered: bool,
    /// Whether the app's way to choose a presentation takes folders ([`Viewer::offer_folders`]).
    folders: bool,
    /// The scale the normal view's last frame drew a fitted slide at, which a zoom step
    /// starts from.
    fitted: Option<f32>,
    /// The look the widgets draw in: its style, UI fonts and icon textures.
    look: Look,
    /// The room the system's window buttons take at the left of the title bar, when the app
    /// draws the title bar itself ([`Viewer::draw_title_bar`]).
    title_bar: Option<f32>,
    /// The window's one dialog host and one message bar host.
    hosts: hosts::Hosts,
    /// What 「글꼴 대체 n」 and its popover show, folded again when a build or a drawing moves it.
    font_report: FontReport,
    /// The links of the slide a show shows, and the link pressed this frame.
    links: links::Links,
    /// Where the documents the apps keep are read and written.
    app_data: Option<app_data::AppData>,
    /// The settings in force.
    settings: settings::Settings,
    /// The display language the user chose.
    language_choice: settings::DisplayLanguage,
    /// Whether the bar says that the system's dialogs take a language chosen while the app
    /// runs at the next launch (macOS reads the app's languages once).
    #[cfg(target_os = "macos")]
    restart_notice: bool,
    /// The system's languages, most wanted first.
    system_languages: Vec<String>,
    /// Whether the main input is touch (viewer.md 「너비 등급과 터치 배치」 입력 종류).
    touch_input: bool,
    /// Whether the device has a pointer (a mouse, a trackpad or a pen) next to touch
    /// ([`Viewer::set_pointer_device`]); the settings that only a pointer uses show only then.
    pointer_device: bool,
    /// The size the orientation and the phone class are read from, where it is not the
    /// window's ([`Viewer::set_layout_size`]).
    layout_size: Option<Vec2>,
    /// The window's height this frame, which the keyboard shortens.
    window_height: f32,
    /// The window's form this frame ([`Viewer::form`]), read once it was read
    /// (`form_read`), and the click duration egui had for a pointer.
    form: Form,
    form_read: bool,
    pointer_click_duration: f64,
    /// Whether the phone's slide list drawer and notes sheet are open.
    drawer_open: bool,
    notes_sheet_open: bool,
    /// Whether the phone's find bar stands in the toolbar's place, and where the find field's
    /// popup stood this frame (the touch tablet's), for the results list under it.
    find_bar: bool,
    find_popup: Option<Rect>,
    /// Whether the narrow layout's settings show their menu page rather than a section's.
    settings_menu_page: bool,
    /// The shape a press in the show landed on while 「트리거 재생」 runs for it.
    trigger_press: Option<NodeKey>,
    /// Whether the system asks for reduced motion; `None` until the app tells.
    system_motion: Option<bool>,
    /// What the app gave the about page.
    about: Option<about::AboutInfo>,
    /// What the license list keeps while its page is open.
    licenses: settings_ui::Licenses,
    /// Whether the about page copied the version text since it was opened.
    version_copied: bool,
    /// What the window tells of the app data.
    data_notices: app_data::DataNotices,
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
    /// The decoded pictures this window shares with the app's other windows, kept for the
    /// canvas each presentation opened starts again with.
    images: Option<Arc<ImageCache>>,
    /// The speaker notes pane of the normal view.
    notes_pane: notes_pane::NotesPane,
    /// The comments pane and the threads it shows.
    comments: comments::CommentsPane,
    animations: animations::AnimationDisplay,
    /// The slides that just changed from outside.
    changed: changed::ChangedMarks,
    /// What the viewer keeps when it runs without its frame ([`frameless`]).
    frame: frameless::Frame,
    /// The theme the last frame drew in, whose selection colour the find's marks take.
    theme: Theme,
}

impl Default for Viewer {
    fn default() -> Self {
        Viewer {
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
            fonts: None,
            canvas: CanvasState::default(),
            typing: false,
            pasted: None,
            locator_bar: None,
            open_notice: None,
            picked: BTreeSet::new(),
            hide_bar: None,
            skipped_bar: None,
            ink: ink_edit::InkEditor::default(),
            drawing: draw::Drawing::default(),
            draw_drag: None,
            ink_bar: None,
            replay: None,
            ink_memory_told: false,
            ink_target: frameless::InkTarget::default(),
            pen_pressure: None,
            pointer: pointer_path::PointerPath::default(),
            download_bar: None,
            memory_told: false,
            #[cfg(not(target_arch = "wasm32"))]
            own_build: false,
            #[cfg(not(target_arch = "wasm32"))]
            gone_closed: false,
            #[cfg(not(target_arch = "wasm32"))]
            installed_seen: InstalledSeen::default(),
            installed_changed: None,
            folder_seen: Vec::new(),
            fonts_made_of: None,
            view: View::Normal,
            slide: 0,
            slide_seen: None,
            query: String::new(),
            hits: Vec::new(),
            found_none: false,
            hit: None,
            show: None,
            ahead: show::AHEAD,
            sorter_columns: 1,
            folded: Vec::new(),
            list_motion: normal::ListMotion::default(),
            list_followed: None,
            sorter_motion: normal::ListMotion::default(),
            moved_at: f64::NEG_INFINITY,
            slide_swipes: SwipeReader::default(),
            double_presses: DoublePressReader::default(),
            slide_wheel: WheelPager::default(),
            pdf: None,
            pptx: None,
            download_name: None,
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
            slide_problem: None,
            skipped_seen: BTreeSet::new(),
            notice: None,
            fonts_problem: None,
            font_downloads: FontDownloads::default(),
            stepped: None,
            completing: None,
            faces_late: false,
            completion_waiting_since: None,
            fonts_asked: false,
            fonts_retry: false,
            slow_origin: false,
            l10n: Localizer::new(FALLBACK, &resources()),
            screen: presenter::WindowScreen::Window,
            display_host: None,
            start_displays: None,
            media_host: None,
            time_of_day: presenter::system_time_of_day,
            fullscreen_seen: None,
            page: None,
            find_focus: false,
            text_field: None,
            open_requested: None,
            open_answered: false,
            folders: true,
            fitted: None,
            look: Look::new(),
            title_bar: None,
            hosts: hosts::Hosts::default(),
            font_report: FontReport::default(),
            links: links::Links::default(),
            app_data: None,
            settings: settings::Settings::default(),
            language_choice: settings::DisplayLanguage::default(),
            #[cfg(target_os = "macos")]
            restart_notice: false,
            system_languages: Vec::new(),
            system_motion: None,
            trigger_press: None,
            touch_input: false,
            pointer_device: true,
            layout_size: None,
            window_height: 0.0,
            form: Form::default(),
            form_read: false,
            pointer_click_duration: InputOptions::default().max_click_duration,
            drawer_open: false,
            notes_sheet_open: false,
            find_bar: false,
            find_popup: None,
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
            images: None,
            notes_pane: notes_pane::NotesPane::default(),
            comments: comments::CommentsPane::default(),
            animations: animations::AnimationDisplay::default(),
            changed: changed::ChangedMarks::default(),
            frame: frameless::Frame::default(),
            theme: Theme::Light,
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

    /// Decodes the slides' pictures into `images`, shared with the app's other windows, in
    /// place of a cache of this window's own: the canvas of every presentation this window
    /// opens draws through it.
    pub fn share_images(&mut self, images: Arc<ImageCache>) {
        self.canvas.share_images(Arc::clone(&images));
        self.images = Some(images);
    }

    /// Shows `session` from its first slide in the normal view, in place of what was shown.
    pub fn open(&mut self, mut session: Session) {
        self.completing = None;
        self.completion_waiting_since = None;
        self.refusal = None;
        self.shown = Some(Shown::of(&mut session));
        self.session = Some(session);
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.thread = None;
        }
        self.show_opened();
    }

    /// Shows the presentation just opened ([`Viewer::open`], or a session's thread that
    /// opened it) from its first slide in the normal view, in place of what was shown.
    fn show_opened(&mut self) {
        self.locator_bar = None;
        self.open_notice = None;
        self.font_downloads.later = false;
        self.picked.clear();
        self.hide_bar = None;
        self.skipped_bar = None;
        self.memory_told = false;
        self.ink.reset();
        self.draw_off();
        self.drawing = draw::Drawing::default();
        self.ink_bar = None;
        self.ink_memory_told = false;
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.waking = false;
            self.refresh = Refresh::default();
        }
        // A window opened by 「새 창」 shows its slide in the normal view whatever view the
        // setting opens a presentation in.
        #[cfg(not(target_arch = "wasm32"))]
        let started = self.windows.take_start_slide();
        #[cfg(target_arch = "wasm32")]
        let started: Option<usize> = None;
        #[cfg_attr(target_arch = "wasm32", allow(clippy::unnecessary_literal_unwrap))]
        {
            self.slide = started.unwrap_or(0);
        }
        self.folded.clear();
        self.list_motion.start_from_top();
        self.sorter_motion.start_from_top();
        self.view = match (started, self.settings.open_view) {
            (Some(_), _) => View::Normal,
            (None, OpenView::Sorter) => View::Sorter,
            (None, OpenView::Last) if self.settings.last_view == OpenView::Sorter => View::Sorter,
            (None, OpenView::Normal | OpenView::Last) => View::Normal,
        };
        self.show = None;
        self.hits.clear();
        self.hit = None;
        self.changed.clear();
        self.notes_pane.open = self.settings.show_notes;
        self.comments = comments::CommentsPane::default();
        self.message = None;
        // A refusal still up came after this presentation was chosen (opening it closed the
        // ones before, [`Viewer::open_path`]): a path that is none named after it on the
        // command line, which stays told over it.
        self.reading = None;
        self.named = None;
        self.slide_problem = None;
        self.notice = None;
        self.fitted = None;
        self.canvas = CanvasState::default();
        if let (OpenZoom::Last, Some(scale)) = (self.settings.open_zoom, self.settings.last_zoom) {
            self.canvas.zoom = Zoom::Scale(scale);
        }
        if let Some(images) = &self.images {
            self.canvas.share_images(Arc::clone(images));
        }
        // A session handed over comes from no path; [`Viewer::open_path`] names its own after.
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.forget_opened();
            self.reset_export();
        }
        self.rebuilt(false);
        self.comments.open = self.settings.open_comments && !self.comments.threads.is_empty();
        // A host of a frameless viewer decides the tags itself and keeps its choice across
        // presentations.
        if !self.frame.on {
            self.animations.open = self.settings.open_animations;
        }
        self.frame.opened += 1;
        self.frame.forget_effects();
        self.frame.drawn = None;
        self.frame.shown_scale = None;
        self.frame.preparing.clear();
        self.supersede_thumbnails();
        self.frame.password_tries = 0;
    }

    /// Builds the deck again after faces the app font set was waiting for arrived
    /// ([`Session::faces_arrived`]), keeping the slide and the view shown.
    pub fn faces_arrived(&mut self) {
        if self.completing.is_some() {
            self.faces_late = true;
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(thread) = &self.thread {
            // The thread builds and sends the build, which is shown when it lands: the
            // window's own build, no change from outside.
            thread.rebuild();
            self.own_build = true;
            return;
        }
        if let Some(session) = &mut self.session {
            session.faces_arrived();
            self.shown = Some(Shown::of(session));
        }
        // A slide that waited for these faces is drawn again, whether or not the build
        // changed it.
        self.canvas.cache_mut().retry_failed();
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
            .opening
            .fonts
            .as_ref()
            .map(|fonts| fonts.installed_seen())
            .unwrap_or_default();
        self.installed_changed = Some(self.installed_seen.changed_families(&now));
        self.installed_seen = now;
        self.faces_arrived();
    }

    /// The faces the page's host serves changed (`families`: the families they answer otherwise,
    /// `None` for every family): the presentation is built again, which lays out again only the
    /// slides that measured such a family, and once that build is shown the slides drawn with
    /// one are drawn again.
    #[cfg(target_arch = "wasm32")]
    pub fn hosted_fonts_changed(&mut self, families: Option<BTreeSet<String>>) {
        self.installed_changed = Some(families);
        self.faces_arrived();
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

    /// Shows every text in `language` from the next frame: the text the next frame lays out
    /// is read from the other language's bundle (parsed the first time it is used). The
    /// session is not called and nothing is built. When the language the renderer draws its
    /// own text in changes (a chart's display-unit name), the canvas drops the slides it
    /// keeps, since it keys them by deck and slide, and draws the ones shown again.
    pub fn set_language(&mut self, language: Language) {
        self.l10n.set_language(language);
        let drawn = render_language(language);
        if let Some(Ok(fonts)) = &mut self.fonts
            && fonts.ui_language() != drawn
        {
            fonts.set_ui_language(drawn);
            self.canvas.invalidate(true, &BTreeSet::new());
            self.forget_ahead();
            #[cfg(not(target_arch = "wasm32"))]
            self.share_build();
        }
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

    /// The deck shown: the last build of the presentation open that succeeded.
    #[must_use]
    pub fn presentation(&self) -> Option<&Deck> {
        self.deck()
    }

    /// Whether a presentation chosen is being read, before it shows.
    #[must_use]
    pub fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    /// The view.
    #[must_use]
    pub fn view(&self) -> View {
        self.view
    }

    /// The slide shown, from 0. In a show, the slide the show stands on, or the last one it
    /// showed while it shows its end.
    #[must_use]
    pub fn slide(&self) -> usize {
        self.slide
    }

    /// The canvas's state.
    #[must_use]
    pub fn canvas(&self) -> &CanvasState {
        &self.canvas
    }

    /// The hits of the last search and the one shown.
    #[must_use]
    pub fn hits(&self) -> (&[Hit], Option<usize>) {
        (&self.hits, self.hit)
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

    /// Why the slide the status line names could not be drawn, until it is drawn or the deck
    /// is built again.
    #[must_use]
    pub fn slide_problem(&self) -> Option<&Message> {
        self.slide_problem.as_ref().map(|(_, m)| m)
    }

    /// Notes how drawing the slide `index` went: a failure is told in the status line, and a
    /// slide drawn takes back what was told of it.
    pub fn drew(&mut self, index: usize, error: Option<&CanvasError>) {
        match error {
            Some(e) => self.slide_problem = Some((index, show::slide_failed(index, e))),
            None => {
                if self
                    .slide_problem
                    .as_ref()
                    .is_some_and(|(i, _)| *i == index)
                {
                    self.slide_problem = None;
                }
            }
        }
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
        for one in skipped {
            let cause = one.error.to_string();
            if self.skipped_seen.len() < SKIPPED_KEPT
                && self.skipped_seen.insert((slide.clone(), cause.clone()))
            {
                self.skipped_bar = Some((
                    MessageKind::Info,
                    Message::new(
                        keys::VIEWER_SLIDE_PARTIAL,
                        Args::new().number("number", index as f64 + 1.0),
                    ),
                ));
                #[cfg(not(target_arch = "wasm32"))]
                log::warn!("slide {slide}: an element is left out of the show: {cause}");
                #[cfg(target_arch = "wasm32")]
                web_sys::console::warn_1(
                    &format!("slide {slide}: an element is left out of the show: {cause}").into(),
                );
            }
        }
        if !skipped.is_empty() {
            self.slide_problem = Some((
                index,
                Message::new(
                    keys::VIEWER_SLIDE_PARTIAL,
                    Args::new().number("number", index as f64 + 1.0),
                ),
            ));
        }
    }

    /// The slides and causes a played position left an element out for, each once, in order.
    #[must_use]
    pub fn skipped_causes(&self) -> Vec<(String, String)> {
        self.skipped_seen.iter().cloned().collect()
    }

    fn deck(&self) -> Option<&Deck> {
        self.shown.as_ref()?.built().map(|b| b.deck.as_ref())
    }

    /// The deck shown, shared.
    fn deck_arc(&self) -> Option<Arc<Deck>> {
        self.shown.as_ref()?.built().map(|b| Arc::clone(&b.deck))
    }

    fn slide_count(&self) -> usize {
        self.deck().map_or(0, |d| d.slides.len())
    }

    /// Whether the rest of the presentation is still being built after the slide a host asked
    /// for was shown ([`Viewer::open_bytes_from`]): no command runs until it is.
    #[must_use]
    pub fn is_building(&self) -> bool {
        self.completing.is_some()
    }

    /// Notes which slide is shown before a build replaces the deck, so a build that takes it out
    /// of the deck can show the slide before it.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn remember_slide(&mut self) {
        self.slide_seen = self
            .deck()
            .and_then(|deck| deck.slides.get(self.slide))
            .map(|slide| (self.slide, slide.key.clone()));
    }

    /// Shows the slide `index`, kept within the deck.
    pub fn go_to(&mut self, index: usize) {
        self.slide = index.min(self.slide_count().saturating_sub(1));
        self.mark_hits();
    }

    /// Opens what was dropped on the window ([`Viewer::open_path`]) and takes what the writer
    /// changed: drains the watch when it holds a change and [`DRAIN_INTERVAL`] has passed since
    /// the last drain, and asks `ctx` for a frame when the next drain is due. The watch asks
    /// `ctx` for a frame itself when it takes a change, so a viewer whose deck nothing changes
    /// asks for none.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn logic(&mut self, ctx: &Context) {
        self.logic_at(ctx, Instant::now());
    }

    /// [`Viewer::logic`] at the time `now`.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn logic_at(&mut self, ctx: &Context, now: Instant) {
        self.step_completion(ctx);
        self.step_open(ctx);
        self.poll_fonts(ctx);
        self.take_dropped(ctx);
        self.follow_threads(ctx, now);
        if self.session.as_ref().is_some_and(Session::needs_drain) {
            self.remember_slide();
        }
        let Some(session) = &mut self.session else {
            return;
        };
        if session.watch_pending().is_none() {
            return;
        }
        if !self.waking {
            session.set_waker(Arc::new(wake_window(ctx)));
            self.waking = true;
        }
        if !session.needs_drain() {
            return;
        }
        let since = self.drained.map(|at| now.duration_since(at));
        if since.is_some_and(|since| since < DRAIN_INTERVAL) {
            ctx.request_repaint_after(DRAIN_INTERVAL - since.unwrap_or_default());
            return;
        }
        self.drained = Some(now);
        match session.poll() {
            Ok(true) => {
                self.shown = Some(Shown::of(session));
                self.rebuilt(false);
            }
            Ok(false) => {}
            Err(e) => {
                self.message = Some(Message::new(
                    keys::VIEWER_WATCH_FAILED,
                    Args::new().message("reason", reason::session_error(&e)),
                ));
            }
        }
        // What came in during the drain, or a deck gone and looked for again, is drained next.
        if self.session.as_ref().is_some_and(Session::needs_drain) {
            ctx.request_repaint_after(DRAIN_INTERVAL);
        }
    }

    /// A deck in memory changes only when another is opened; the font groups the page
    /// fetched are taken.
    #[cfg(target_arch = "wasm32")]
    pub fn logic(&mut self, ctx: &Context) {
        self.step_completion(ctx);
        self.step_open(ctx);
        self.poll_fonts(ctx);
    }

    /// After a build: drops the slides it redrew from the canvas, makes the deck's faces
    /// again, drops the hits, which may stand elsewhere now, and keeps a show on a slide the
    /// deck still has.
    fn rebuilt(&mut self, own: bool) {
        let Some(session) = &mut self.shown else {
            return;
        };
        let changes = session.take_drawn_changes();
        let count = session.built().map_or(0, |b| b.deck.slides.len());
        self.picked.retain(|&i| i < count);
        let changed: Vec<usize> = session.built().map_or(Vec::new(), |b| {
            b.deck
                .slides
                .iter()
                .enumerate()
                .filter(|(_, s)| changes.slides.contains(&s.key))
                .map(|(i, _)| i)
                .collect()
        });
        self.frame.changed.note(changes.all, &changed);
        self.ink.forget_changed(changes.all, &changed);
        // The slides the show skips are read again for the slides the build changed.
        if let Some(built) = session.built() {
            let skipped = |i: usize| !shown_in_show(&built.deck, i);
            match changes.all {
                true => self
                    .frame
                    .skipped
                    .rebuilt(count, (0..count).map(|i| (i, skipped(i)))),
                false => self
                    .frame
                    .skipped
                    .rebuilt(count, changed.iter().map(|&i| (i, skipped(i)))),
            }
        }
        // The slides are drawn again from this build, and say again what they cannot draw.
        self.slide_problem = None;
        self.skipped_seen.clear();
        if self.animations.rebuilt() && self.frame.on {
            self.frame.push(frameless::FrameEvent::EffectsEnded(
                frameless::EffectsEnd::Rebuilt,
            ));
        }
        self.skipped_bar = None;
        let changed = !changes.is_empty();
        if changed {
            self.canvas.invalidate(changes.all, &changes.slides);
        }
        let drawn = render_language(self.l10n.language());
        let made_of = FontsMadeOf {
            files: Arc::clone(session.font_files()),
            app: session.fonts().cloned(),
            generation: session.fonts().map_or(0, |f| f.generation()),
        };
        match session.built() {
            None => {
                self.fonts = None;
                self.fonts_made_of = None;
            }
            Some(built) => {
                let kept = !changes.all
                    && self.fonts.is_some()
                    && self
                        .fonts_made_of
                        .as_ref()
                        .is_some_and(|m| m.same(&made_of));
                if !kept {
                    self.fonts = Some(DeckFonts::new(
                        &built.deck,
                        &**session.font_files(),
                        session.fonts(),
                    ));
                    self.fonts_made_of = Some(made_of);
                }
                if let Some(Ok(fonts)) = &mut self.fonts {
                    fonts.set_ui_language(drawn);
                    fonts.set_linked(session.linked().cloned());
                }
            }
        }
        // A font file that arrived under the deck folder's `fonts/` since the build before, or
        // left it, is a font change like an installed one: the slides whose text named one of
        // its families are drawn again, in the faces read now.
        if session.built().is_some() {
            let faces = session.folder_faces().to_vec();
            let changed = folder_faces_changed(&self.folder_seen, &faces);
            self.folder_seen = faces;
            if !changed.is_empty() {
                match &mut self.installed_changed {
                    Some(None) => {}
                    Some(Some(families)) => families.extend(changed),
                    none => *none = Some(Some(changed)),
                }
            }
        }
        // The font change is dropped whatever the build changed.
        #[cfg(not(target_arch = "wasm32"))]
        if self.drop_installed_change() | changed || self.canvas.cache().source().is_none() {
            self.share_build();
        }
        #[cfg(target_arch = "wasm32")]
        self.drop_installed_change();
        let deck = self.deck_arc();
        self.comments
            .rebuilt(deck.as_deref(), changes.all, &changes.slides);
        if changed {
            self.search_again(changes.all, &changes.slides);
        }
        // The slide shown taken out of the deck: the slide before it is shown.
        if let (Some((index, key)), Some(deck)) = (self.slide_seen.take(), &deck)
            && self.slide == index
            && !deck.slides.iter().any(|slide| slide.key == key)
        {
            self.slide = index.saturating_sub(1);
        }
        self.go_to(self.slide);
        if changed {
            // What this window did itself (ink, slides hidden, a variant, faces that arrived) is
            // no change from outside: it is neither marked 「방금 바뀜」 nor followed.
            if !own {
                self.note_changes(changes.all, &changes.slides);
            }
            self.show_edited(changes.all, &changes.slides);
        }
    }

    /// Drops what the canvas keeps of the slides drawn in a family the font change before this
    /// build touched, so they are drawn again through faces read now; whether there was such a
    /// change.
    fn drop_installed_change(&mut self) -> bool {
        let Some(families) = self.installed_changed.take() else {
            return false;
        };
        match families {
            Some(families) => self.canvas.cache_mut().invalidate_installed(&families),
            None => self.canvas.cache_mut().invalidate(true, &BTreeSet::new()),
        }
        true
    }

    /// Gives the canvas's drawing threads the build shown: its deck and the faces its words
    /// are drawn in, both shared with this window, so nothing is copied. A build that failed
    /// leaves the threads the deck before it, which the screens still show.
    #[cfg(not(target_arch = "wasm32"))]
    fn share_build(&mut self) {
        let Some(session) = &self.shown else {
            self.canvas.cache_mut().set_source(None);
            return;
        };
        let (Some(built), Some(Ok(fonts))) = (session.built(), &self.fonts) else {
            return;
        };
        let source = DrawSource::new(Arc::clone(&built.deck), fonts.clone());
        self.canvas.cache_mut().set_source(Some(source));
    }

    /// Draws the viewer in `ui`, in its view or the page open over it and in its look, which
    /// the first frame applies to the context unless the app did ([`Look::apply_once`]) and in the
    /// theme the settings choose, after
    /// running the commands this frame's keys give. The window takes the whole screen while a
    /// slide show runs and gives it back when the show ends, however it ended. The window's
    /// keys are the command table's alone: egui's own zoom keys are turned off.
    pub fn show(&mut self, ui: &mut Ui) {
        if self.frame.on {
            self.show_frameless(ui);
            return;
        }
        self.begin_frame(ui);
        // The license list's rows are kept only while its page is open, however it was closed.
        if self.page != Some(Page::Licenses) && self.licenses.revision.is_some() {
            self.licenses = settings_ui::Licenses::default();
        }
        match (self.page, self.view) {
            (Some(Page::Shortcuts), _) => self.shortcuts_page(ui),
            (Some(Page::Settings(section)), _) => self.settings_page(ui, section),
            (Some(Page::Licenses), _) => self.licenses_page(ui),
            (None, View::Normal) => self.normal(ui),
            (None, View::Sorter) => self.sorter(ui),
            (None, View::Reading | View::Show | View::Presenter) => self.show_view(ui),
        }
        self.draw_ahead(ui.ctx());
        self.show_dialogs(ui.ctx());
        self.show_download_dialog(ui.ctx());
        focus_ring(ui.ctx(), self.settings.focus_always);
        self.place_window(ui);
        // The system shows the window's frames composed into its move to or from the whole
        // screen, and may show a frame drawn during it unfinished; once the window reports
        // the move done, it is drawn again so the screen holds a whole frame.
        let seen = ui.input(|i| i.viewport().fullscreen);
        if seen != self.fullscreen_seen {
            self.fullscreen_seen = seen;
            ui.ctx().request_repaint();
        }
    }

    /// What every frame does before it draws: applies the look and the theme, reads the form,
    /// moves a show to this frame's time, and runs the frame's keys.
    pub(crate) fn begin_frame(&mut self, ui: &mut Ui) {
        self.look.apply_once(ui.ctx());
        self.read_form(ui.ctx());
        // The theme the settings choose; the system's is followed by egui frame by frame. A
        // switch repaints the chrome in the other palette and rebuilds nothing.
        let theme = self.settings.appearance.preference();
        if ui.ctx().options(|o| o.theme_preference) != theme {
            ui.ctx().set_theme(theme);
        }
        self.text_field = None;
        if ui.ctx().options(|o| o.zoom_with_keyboard) {
            ui.ctx().options_mut(|o| o.zoom_with_keyboard = false);
        }
        self.font_report
            .refresh(self.shown.as_ref(), self.canvas.cache());
        // A show moves to this frame's time before the frame's keys move it on.
        self.show_tick(ui.ctx());
        self.pump_ink();
        self.keyboard(ui);
        #[cfg(not(target_arch = "wasm32"))]
        self.poll_export(ui.ctx());
    }

    /// Hands the pictures this frame asked for to the canvas's drawing threads and takes what
    /// they drew ([`slideglance_canvas::SlideCache::pump`]); where no thread draws, draws one
    /// in this frame only when nothing has moved for [`STILL_AFTER`]: no scroll, no press, no
    /// finger, and the list shown kept its rows. A slide can take a few hundred milliseconds
    /// to draw in a browser, so a scroll in progress is never held up by one.
    fn draw_ahead(&mut self, ctx: &Context) {
        let (Some(session), Some(Ok(fonts))) = (&self.shown, &self.fonts) else {
            return;
        };
        let Some(built) = session.built() else {
            return;
        };
        let moved = match (self.page, self.view) {
            (None, View::Normal) => self.list_motion.moved,
            (None, View::Sorter) => self.sorter_motion.moved,
            _ => false,
        };
        let (now, moving) = ctx.input(|i| {
            let moving =
                i.smooth_scroll_delta != Vec2::ZERO || i.pointer.any_down() || i.any_touches();
            (i.time, moving)
        });
        if moved || moving {
            self.moved_at = now;
        }
        let still = now - self.moved_at >= STILL_AFTER;
        self.canvas.cache_mut().pump(
            ctx,
            &built.deck,
            &fonts.options(),
            still || !self.frame.preparing.is_empty(),
        );
        self.collect_thumbnails();
    }

    /// What the status line says: why the deck is not shown or not drawn, else what was
    /// done last.
    fn status(&self) -> Option<ScreenText> {
        if let Some(m) = self.reading_status() {
            return Some(self.l10n.message(&m));
        }
        if let Some(m) = &self.message {
            return Some(self.l10n.message(m));
        }
        // A slide that could not be drawn says why on its card and marks its preview.
        if let Some(session) = &self.shown {
            // Files that never built have the slide area's list of errors and 「오류 n」.
            if let Some(problem) = session.problem().filter(|_| session.built().is_some()) {
                return Some(self.l10n.text_with(
                    keys::VIEWER_DECK_PROBLEM,
                    &Args::new().message("reason", problem.clone()),
                ));
            }
            if let Some(Err(_)) = &self.fonts {
                return Some(self.l10n.text(keys::VIEWER_DECK_FACES));
            }
        }
        self.notice.as_ref().map(|n| self.l10n.message(n))
    }

    /// The scale the normal view shows its slide at, as a percentage; `None` before a fitted
    /// slide was first drawn.
    fn zoom_label(&self) -> Option<ScreenText> {
        let scale = match self.canvas.zoom {
            Zoom::Fit => self.fitted?,
            Zoom::Scale(s) => s,
        };
        Some(self.l10n.text_with(
            keys::VIEWER_ZOOM_PERCENT,
            &Args::new().number("percent", (f64::from(scale) * 100.0).round()),
        ))
    }
}

/// How long nothing on the screen moves before a page without drawing threads draws a slide
/// in a frame (the web): longer than the gap between two events of a scroll in progress.
const STILL_AFTER: f64 = 0.25;

/// The language the renderer draws its own text in (a chart's display-unit name) for the UI
/// language: the pseudo language draws English, whose text it stretches.
fn render_language(language: Language) -> UiLanguage {
    match language {
        Language::Korean => UiLanguage::Korean,
        Language::English | Language::Pseudo => UiLanguage::English,
    }
}

/// Whether the slide at `index` of `deck` takes part in a show: every slide but those the
/// deck hides (`p:sld` `show="0"`).
fn shown_in_show(deck: &Deck, index: usize) -> bool {
    deck.slides
        .get(index)
        .is_some_and(|s| s.slide.show != Some(false))
}

/// What the deck's faces ([`DeckFonts`]) were made from.
struct FontsMadeOf {
    files: Arc<FontFiles>,
    app: Option<Arc<AppFonts>>,
    generation: u64,
}

impl FontsMadeOf {
    fn same(&self, other: &FontsMadeOf) -> bool {
        let same_app = match (&self.app, &other.app) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        Arc::ptr_eq(&self.files, &other.files) && same_app && self.generation == other.generation
    }
}
