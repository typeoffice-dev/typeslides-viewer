//! What an app built on the shared library holds besides its document: its long jobs and the
//! window they wake ([`jobs`]), the app font set it reads ([`font_store`]) and fetches on the
//! user's confirmation ([`font_fetch`]), the window's form ([`form`]), the end of a scroll
//! gesture held to the next frame ([`wheel`]), which online videos a page lets play
//! ([`online_video`]), where a document chosen in a window opens ([`windows`]), the places of
//! its windows ([`window_place`]) and its log ([`app_log`]).

use crate::dispatch::DispatchCore;
#[cfg(not(target_arch = "wasm32"))]
use crate::export::ExportCore;
#[cfg(not(target_arch = "wasm32"))]
use crate::following::FollowingCore;
#[cfg(not(target_arch = "wasm32"))]
use crate::following::{PendingOpen, Refresh};
use crate::fonts_ui::FontsUiCore;
use crate::form::FormCore;
use crate::form::FormState;
use crate::hooks::AppHooks;
use crate::hosts::HostsCore;
#[cfg(not(target_arch = "wasm32"))]
use crate::jobs::wake_window;
#[cfg(not(target_arch = "wasm32"))]
use crate::opening::OpeningCore;
use crate::settings::Section;
use crate::settings_ui::SettingsUiCore;
use crate::shortcuts::ShortcutsCore;
use crate::texts::AppTexts;
use egui::{Context, Rect, Ui};
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
use typecore_apphost::identity::AppIdentity;
use typecore_doc::DocError;
#[cfg(not(target_arch = "wasm32"))]
use typecore_l10n::Args;
use typecore_l10n::{Language, Localizer, Message, ScreenText};
use typecore_look::Look;
use typecore_look::style::apply_theme;
use typecore_look::widgets::{MessageKind, focus_ring};
#[cfg(not(target_arch = "wasm32"))]
use typecore_package::Unlocking;
use typecore_panels::shown::Shown;
use typecore_render::UiLanguage;
#[cfg(not(target_arch = "wasm32"))]
use typecore_session::DRAIN_INTERVAL;
use typecore_session::Holder;
#[cfg(not(target_arch = "wasm32"))]
use typecore_session::SessionError;
#[cfg(not(target_arch = "wasm32"))]
use typecore_session::SessionThread;
use typecore_session::{Session, Snapshot};

use crate::dispatch::Page;
use crate::font_fetch::FontDownloads;
use crate::font_report::FontReport;
use crate::hosts::StatusPopover;
#[cfg(not(target_arch = "wasm32"))]
use slideglance_font::InstalledSeen;

pub mod about;
pub mod app_data;
#[cfg(not(target_arch = "wasm32"))]
pub mod app_log;
pub mod components;
pub mod dispatch;
pub mod download;
#[cfg(not(target_arch = "wasm32"))]
pub mod editor;
#[cfg(not(target_arch = "wasm32"))]
pub mod export;
#[cfg(not(target_arch = "wasm32"))]
pub mod export_ui;
#[cfg(not(target_arch = "wasm32"))]
pub mod following;
pub mod font_fetch;
pub mod font_report;
pub mod font_store;
pub mod fonts_ui;
pub mod form;
pub mod gestures;
pub mod hooks;
pub mod hosts;
#[cfg(not(target_arch = "wasm32"))]
pub mod jobs;
pub mod normal;
pub mod online_video;
#[cfg(not(target_arch = "wasm32"))]
pub mod opening;
pub mod recent;
pub mod refusal;
pub mod settings;
pub mod settings_fonts;
pub mod settings_ui;
pub mod shell;
pub mod shortcuts;
pub mod stepped;
#[cfg(any(test, feature = "test-support"))]
pub mod test_app;
pub mod texts;
pub mod unlocking;
pub mod variants;
#[cfg(target_arch = "wasm32")]
pub mod web_page;
pub mod wheel;
#[cfg(not(target_arch = "wasm32"))]
pub mod window_place;
pub mod windows;

mod l10n {
    include!(concat!(env!("OUT_DIR"), "/l10n.rs"));
}

pub use l10n::{RESOURCES, keys};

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
    /// What the screens draw of the document's last build, from `session` or `thread`.
    shown: Option<Shown>,
    /// The session of a document opened from a path, on a thread of its own.
    #[cfg(not(target_arch = "wasm32"))]
    thread: Option<SessionThread<Message>>,
    /// Changes from outside wait to be applied ([`Refresh`]).
    #[cfg(not(target_arch = "wasm32"))]
    refresh: Refresh,
    /// A document chosen and being opened on its thread.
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
    /// What opening the document shown tells: that it was repaired as it opened.
    open_notice: Option<(MessageKind, Message)>,
    /// What came of the last PDF the web page handed to the browser's downloads, on the
    /// message bar until it is closed or the next export answers ([`App::tell_download`]).
    download_bar: Option<(MessageKind, Message)>,
    /// Whether the next build from the session's thread is its answer to pages hidden or
    /// shown, which the header does not call a change from outside.
    #[cfg(not(target_arch = "wasm32"))]
    own_build: bool,
    /// Whether the bar saying the document's folder or file is gone was closed, until it
    /// is back.
    #[cfg(not(target_arch = "wasm32"))]
    gone_closed: bool,
    /// The installed faces the shown pages were drawn with, which an installed font change
    /// is compared with ([`Viewer::installed_fonts_changed`]).
    #[cfg(not(target_arch = "wasm32"))]
    installed_seen: InstalledSeen,
    /// The PDF export a desktop window runs: its dialog, its thread and its bar.
    #[cfg(not(target_arch = "wasm32"))]
    export: export::Export,
    /// What hands the document shown to the editor app ([`App::set_editor_host`]).
    #[cfg(not(target_arch = "wasm32"))]
    editor: Option<Arc<dyn editor::EditorHost>>,
    /// Why the document could not be opened, watched or drawn.
    message: Option<Message>,
    /// Why the last document chosen was not opened.
    refusal: Option<refusal::OpenRefusal>,
    /// The document chosen and being read, until it opens or is refused.
    reading: Option<refusal::Reading>,
    /// An imported package that waits for its password or for the answer to its integrity question
    /// ([`unlocking`]).
    locked: Option<unlocking::Locked>,
    /// The imported file that changed on disk and failed its integrity check again after the
    /// person let its earlier bytes open, with how it is unlocked, until the question is asked
    /// again ([`unlocking`]).
    #[cfg(not(target_arch = "wasm32"))]
    integrity_again: Option<(PathBuf, Unlocking)>,
    /// The name of the document shown when it was opened from memory, by the name of the
    /// file or folder it was read from.
    named: Option<String>,
    /// What the app reports of something done: where an export went.
    notice: Option<Message>,
    /// Why app fonts could not be fetched, until the bar that says so is closed or its
    /// 「다시 시도」 pressed: it outlives an opening, since every document opened meanwhile
    /// lacks those faces.
    fonts_problem: Option<Message>,
    /// The font groups fetched on the user's confirmation ([`font_fetch`]).
    font_downloads: FontDownloads<&'static str>,
    /// The web's first build of the document chosen, running between frames.
    stepped: Option<stepped::SteppedOpen>,
    /// The rest of a document whose chosen page was shown first, built between frames.
    completing: Option<stepped::Completing>,
    /// When the rest of the document began to wait for the page shown first to be drawn.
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
    // The page boxes take `Rect` (slideglance-draw) in this file; the screen's is egui's.
    text_field: Option<Rect>,
    /// What 「열기」 asked the app's open dialog for since the app last looked.
    open_requested: Option<dispatch::OpenRequest>,
    /// Whether the app answers that request ([`App::answer_open`]).
    open_answered: bool,
    /// Whether the app's way to choose a document takes folders ([`App::offer_folders`]).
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
    /// Whether faces arrived while the rest of the document was being built: the document is
    /// built again once it is.
    faces_late: bool,
}

impl App {
    /// Whether the window shows a document or is opening one, as opposed to the start
    /// page.
    #[must_use]
    pub fn shows_document(&self) -> bool {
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

    /// Shows why a document could not be opened.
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
    /// address, so opening and drawing a document takes many times longer: Safari and other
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

    /// The keys of the product's sentences.
    #[must_use]
    pub fn texts(&self) -> &'static AppTexts {
        self.texts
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
    /// session of a document opened from a path, which lives on a thread of its own.
    #[must_use]
    pub fn session(&self) -> Option<&Session> {
        self.session.as_ref()
    }

    /// Whether a document chosen is being read, before it shows.
    #[must_use]
    pub fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    /// Where the last frame drew a field that takes text (the find field), in points: what a
    /// touch screen's app reads to give its text input the keyboard within the tap that lands
    /// on it, which its system requires before it shows the on-screen keyboard.
    #[must_use]
    // The page boxes take `Rect` (slideglance-draw) in this file; the screen's is egui's.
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

    /// The program holding the write lock of the document folder shown, which the status
    /// bar names (「편집기에서 고치는 중」).
    #[must_use]
    pub fn writer(&self) -> Option<&Holder> {
        self.shown.as_ref()?.writer()
    }

    /// Why the document could not be opened, watched or drawn.
    #[must_use]
    pub fn message(&self) -> Option<&Message> {
        self.message.as_ref()
    }
}

/// The language the renderer draws its own text in (a chart's display-unit name) for the UI
/// language: the pseudo language draws English, whose text it stretches.
pub fn render_language(language: Language) -> UiLanguage {
    match language {
        Language::Korean => UiLanguage::Korean,
        Language::English | Language::Pseudo => UiLanguage::English,
    }
}

/// Takes into `shown` what `session` holds now, its changes taken: the next build of the
/// document shown, or the first when none is shown.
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

/// Takes `snapshot` into `shown`: the next build of the document shown, or the first when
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
    pub fn export(&self) -> &export::Export {
        &self.export
    }

    /// The window's one dialog host and one message bar host.
    #[must_use]
    pub fn hosts(&self) -> &hosts::Hosts {
        &self.hosts
    }

    /// The installed faces the shown pages were drawn with, which an installed font change
    /// is compared with ([`Viewer::installed_fonts_changed`]).
    #[cfg(not(target_arch = "wasm32"))]
    #[must_use]
    pub fn installed_seen(&self) -> &InstalledSeen {
        &self.installed_seen
    }

    /// The name of the document shown when it was opened from memory, by the name of the
    /// file or folder it was read from.
    #[must_use]
    pub fn named(&self) -> &Option<String> {
        &self.named
    }

    /// What is open, the recent list and how opening the last chosen path went.
    #[cfg(not(target_arch = "wasm32"))]
    #[must_use]
    pub fn opening(&self) -> &opening::Opening {
        &self.opening
    }

    /// The document chosen and being read, until it opens or is refused.
    #[must_use]
    pub fn reading(&self) -> &Option<refusal::Reading> {
        &self.reading
    }

    /// Why the last document chosen was not opened.
    #[must_use]
    pub fn refusal(&self) -> &Option<refusal::OpenRefusal> {
        &self.refusal
    }

    /// The session of a document opened from a path, on a thread of its own.
    #[cfg(not(target_arch = "wasm32"))]
    #[must_use]
    pub fn thread(&self) -> &Option<SessionThread<Message>> {
        &self.thread
    }

    /// The room the system's window buttons take at the left of the title bar, when the app
    /// draws the title bar itself ([`App::draw_title_bar`]).
    #[must_use]
    pub fn title_bar(&self) -> Option<f32> {
        self.title_bar
    }

    /// The window's form: the input kind, the sizes it is read from, and the form this frame
    /// ([`App::form`]).
    #[must_use]
    pub fn window_form(&self) -> &FormState {
        &self.window_form
    }

    /// [`App::export`], to change.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn export_mut(&mut self) -> &mut export::Export {
        &mut self.export
    }

    /// [`App::font_report`], to change.
    pub fn font_report_mut(&mut self) -> &mut FontReport {
        &mut self.font_report
    }

    /// [`App::hosts`], to change.
    pub fn hosts_mut(&mut self) -> &mut hosts::Hosts {
        &mut self.hosts
    }

    /// What the viewer knows of its app's windows and asked of them.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn windows_mut(&mut self) -> &mut windows::Windows {
        &mut self.windows
    }

    /// Where the documents the apps keep are read and written.
    pub fn app_data_mut(&mut self) -> &mut Option<app_data::AppData> {
        &mut self.app_data
    }

    /// [`App::installed_seen`], to change.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn installed_seen_mut(&mut self) -> &mut InstalledSeen {
        &mut self.installed_seen
    }

    /// [`App::message`], to change.
    pub fn message_mut(&mut self) -> &mut Option<Message> {
        &mut self.message
    }

    /// [`App::named`], to change.
    pub fn named_mut(&mut self) -> &mut Option<String> {
        &mut self.named
    }

    /// What the app reports of something done: where an export went.
    pub fn notice_mut(&mut self) -> &mut Option<Message> {
        &mut self.notice
    }

    /// What opening the document shown tells: that it was repaired as it opened.
    pub fn open_notice_mut(&mut self) -> &mut Option<(MessageKind, Message)> {
        &mut self.open_notice
    }

    /// The page drawn over the view.
    pub fn page_mut(&mut self) -> &mut Option<Page> {
        &mut self.page
    }

    /// [`App::reading`], to change.
    pub fn reading_mut(&mut self) -> &mut Option<refusal::Reading> {
        &mut self.reading
    }

    /// Changes from outside wait to be applied ([`Refresh`]).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn refresh_mut(&mut self) -> &mut Refresh {
        &mut self.refresh
    }

    /// [`App::refusal`], to change.
    pub fn refusal_mut(&mut self) -> &mut Option<refusal::OpenRefusal> {
        &mut self.refusal
    }

    /// Whether the session's watch asks the window for a frame when it takes a change.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn waking_mut(&mut self) -> &mut bool {
        &mut self.waking
    }

    /// [`App::session`], to change.
    pub fn session_mut(&mut self) -> Option<&mut Session> {
        self.session.as_mut()
    }

    /// The state the app shows of the document: its snapshot, the build shown and the product's
    /// view of them; `None` before a document is shown.
    #[must_use]
    pub fn shown(&self) -> Option<&Shown> {
        self.shown.as_ref()
    }

    /// [`App::shown`], to change.
    pub fn shown_mut(&mut self) -> Option<&mut Shown> {
        self.shown.as_mut()
    }

    /// Takes the state shown again from the session the app owns, after the product changed
    /// it (pages hidden, ink, a variant, faces arrived).
    pub fn retake_shown(&mut self) {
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
    pub fn l10n(&self) -> &Localizer {
        &self.l10n
    }

    /// The notice the status line says when nothing else is to say.
    #[must_use]
    pub fn notice(&self) -> Option<&Message> {
        self.notice.as_ref()
    }
}

/// What the product hands the app it is built over: its identity, its sentences, the makers of
/// what it shows and the localizer of its texts.
pub struct AppProduct {
    /// The product's identity.
    pub identity: &'static AppIdentity,
    /// The address of the product's source repository.
    pub repository: &'static str,
    /// The keys of the app's sentences in the product's words.
    pub texts: &'static AppTexts,
    /// What makes the shown state of a document's first build.
    pub new_shown: NewShown,
    /// The product's sentence of why its document could not be built or opened.
    pub doc_error: fn(&DocError) -> Message,
    /// The product's sentence of why its document's session failed.
    #[cfg(not(target_arch = "wasm32"))]
    pub session_error: fn(&SessionError) -> Message,
    /// The file that makes a folder the product's document.
    #[cfg(not(target_arch = "wasm32"))]
    pub document_entry: &'static str,
    /// The localizer of the app's and the product's texts.
    pub l10n: Localizer,
}

impl App {
    /// The app over `product`, with nothing open.
    #[must_use]
    pub fn new(product: AppProduct) -> App {
        App {
            identity: product.identity,
            repository: product.repository,
            doc_error: product.doc_error,
            #[cfg(not(target_arch = "wasm32"))]
            session_error: product.session_error,
            faces_late: false,
            texts: product.texts,
            new_shown: product.new_shown,
            #[cfg(not(target_arch = "wasm32"))]
            document_entry: product.document_entry,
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
            l10n: product.l10n,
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
        }
    }
}

/// The app's code of this module, written over what the product hands it ([`AppHooks`]).
pub trait AppCore: AppHooks {
    /// Shows `session` from its first page in the normal view, in place of what was shown.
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
    /// own text in changes (a chart's display-unit name), the canvas drops the pages it
    /// keeps, since it keys them by document and page, and draws the ones shown again.
    fn set_language(&mut self, language: Language) {
        self.app_mut().l10n.set_language(language);
        self.set_drawn_language(render_language(language));
    }

    /// Opens what was dropped on the window ([`App::open_path`]) and takes what the writer
    /// changed: drains the watch when it holds a change and [`DRAIN_INTERVAL`] has passed since
    /// the last drain, and asks `ctx` for a frame when the next drain is due. The watch asks
    /// `ctx` for a frame itself when it takes a change, so a viewer whose document nothing changes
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
        // What came in during the drain, or a document gone and looked for again, is drained next.
        if self
            .app_mut()
            .session
            .as_ref()
            .is_some_and(Session::needs_drain)
        {
            ctx.request_repaint_after(DRAIN_INTERVAL);
        }
    }

    /// A document in memory changes only when another is opened; the font groups the page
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
    /// show runs and gives it back when the show ends, however it ended. The window's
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
