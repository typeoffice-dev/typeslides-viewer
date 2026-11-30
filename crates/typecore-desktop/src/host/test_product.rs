//! A product made for the host's own tests: every sentence of the product is one key, it runs
//! two commands of the app's own (「열기」 and the recent entries), and its documents only ever
//! open. A document is a file named `*.doc`; its opening lasts while the window's app is alive,
//! so the app holds it as the document the window shows (`App::document_path`,
//! `App::shows_document`), which is all the host reads of a window's document.

use std::any::Any;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::sleep;
use std::time::Duration;

use eframe::egui::{Context, Event, Ui};
use slideglance_font::AppFonts;
use typecore_app::app_data::AppData;
use typecore_app::export_ui::ExportBarAction;
use typecore_app::hooks::AppHooks;
use typecore_app::hosts::{BarCommand, Source};
use typecore_app::keys::VIEWER_SETTINGS_BACK;
use typecore_app::refusal::{DocumentBuild, OpenRefusal};
use typecore_app::settings::{AppSettings, Motion, PdfFolder, Section, Startup};
use typecore_app::settings_ui::Intent;
use typecore_app::shell::TitleView;
use typecore_app::texts::AppTexts;
use typecore_app::{App, AppProduct};
use typecore_apphost::appearance::Appearance;
use typecore_apphost::identity::AppIdentity;
use typecore_apphost::recent::RecentKind;
use typecore_canvas::Zoom;
use typecore_commands::{Command, CommandSpec, CoreCommand, Platforms};
use typecore_doc::{DocError, Files};
use typecore_l10n::{FALLBACK, Localizer, Message};
use typecore_look::form::StatusBarSize;
use typecore_look::widgets::Bar;
use typecore_package::deferred::PackageOrigin;
use typecore_package::{ReadLimits, Unlocking};
use typecore_panels::shown::Shown;
use typecore_panels::unlocking::UnlockingTexts;
use typecore_registry::BuildProgress;
use typecore_render::UiLanguage;
use typecore_session::{OpenError, Opener, Session, SessionError, Snapshot};

use super::DesktopProduct;

/// The kind of the tests' documents: files named `*.doc`.
pub(super) const DOC_KIND: RecentKind = RecentKind {
    name: "test-document",
    folder: false,
};

/// The kind of a folder of the tests' product, which it never opens.
const FOLDER_KIND: RecentKind = RecentKind {
    name: "test-folder",
    folder: true,
};

/// The identity of the tests' product.
const IDENTITY: AppIdentity = AppIdentity {
    name: "Test App",
    bundle_id: "dev.typecore.test",
    data_folder: "TypecoreTest",
    document_dir: ".typecore-test",
    default_stem: "document",
    open_extensions: &["doc"],
    recent_kinds: &[DOC_KIND, FOLDER_KIND],
    earlier: &[],
    log_stem: "test",
    window_document: "test-window.json",
};

/// The tests' product's sentences: one key for every one.
static TEXTS: AppTexts = AppTexts {
    dark_mode_off_description: VIEWER_SETTINGS_BACK,
    open_dialog_filter: VIEWER_SETTINGS_BACK,
    about_license: VIEWER_SETTINGS_BACK,
    editor_open_failed: VIEWER_SETTINGS_BACK,
    external_folder_missing_message: VIEWER_SETTINGS_BACK,
    external_file_missing_message: VIEWER_SETTINGS_BACK,
    fonts_download_message: VIEWER_SETTINGS_BACK,
    making_laying_out: VIEWER_SETTINGS_BACK,
    making_running: VIEWER_SETTINGS_BACK,
    making_pages: VIEWER_SETTINGS_BACK,
    making_title: VIEWER_SETTINGS_BACK,
    opening_file: VIEWER_SETTINGS_BACK,
    opening_folder: VIEWER_SETTINGS_BACK,
    opening_title: VIEWER_SETTINGS_BACK,
    settings_a11y_announce: VIEWER_SETTINGS_BACK,
    settings_a11y_announce_description: VIEWER_SETTINGS_BACK,
    settings_a11y_motion_description: VIEWER_SETTINGS_BACK,
    settings_installed_fonts_description: VIEWER_SETTINGS_BACK,
    settings_language_description: VIEWER_SETTINGS_BACK,
    settings_pdf_folder_beside: VIEWER_SETTINGS_BACK,
    settings_recent_count: VIEWER_SETTINGS_BACK,
    settings_recent_count_description: VIEWER_SETTINGS_BACK,
    settings_startup_last: VIEWER_SETTINGS_BACK,
    no_document_title: VIEWER_SETTINGS_BACK,
    rebuild_broken_message: VIEWER_SETTINGS_BACK,
    status_building: VIEWER_SETTINGS_BACK,
    status_importing: VIEWER_SETTINGS_BACK,
    status_laying_out: VIEWER_SETTINGS_BACK,
    status_running: VIEWER_SETTINGS_BACK,
    watch_failed: VIEWER_SETTINGS_BACK,
    web_file_only_hint: VIEWER_SETTINGS_BACK,
    web_fonts_failed_title: VIEWER_SETTINGS_BACK,
    web_no_document_title: VIEWER_SETTINGS_BACK,
    web_no_document_title_hint: VIEWER_SETTINGS_BACK,
    web_phone_hint: VIEWER_SETTINGS_BACK,
    web_slow_origin: VIEWER_SETTINGS_BACK,
    settings_fetch_all_description: VIEWER_SETTINGS_BACK,
    window_title: VIEWER_SETTINGS_BACK,
    open_not_found: VIEWER_SETTINGS_BACK,
    open_not_found_listed: VIEWER_SETTINGS_BACK,
    recent_unread: VIEWER_SETTINGS_BACK,
    recent_unsaved: VIEWER_SETTINGS_BACK,
    pdf_cause_no_pages: VIEWER_SETTINGS_BACK,
    pdf_cause_not_built: VIEWER_SETTINGS_BACK,
    pdf_cause_fonts: VIEWER_SETTINGS_BACK,
    pdf_cause_page: VIEWER_SETTINGS_BACK,
    pdf_cause_picture: VIEWER_SETTINGS_BACK,
    pdf_cause_effect: VIEWER_SETTINGS_BACK,
    pdf_cause_link: VIEWER_SETTINGS_BACK,
    pdf_cause_face: VIEWER_SETTINGS_BACK,
    pdf_installed: VIEWER_SETTINGS_BACK,
    fonts_confirm_message: VIEWER_SETTINGS_BACK,
    fonts_downloading_title_hint: VIEWER_SETTINGS_BACK,
    fonts_missing_title: VIEWER_SETTINGS_BACK,
    fonts_pages: VIEWER_SETTINGS_BACK,
    fonts_substituted_hint: VIEWER_SETTINGS_BACK,
    fonts_substituted_title: VIEWER_SETTINGS_BACK,
    fonts_unread_missing: VIEWER_SETTINGS_BACK,
    fonts_unread_not_enabled: VIEWER_SETTINGS_BACK,
    fonts_unread_title: VIEWER_SETTINGS_BACK,
    fonts_installed_row: VIEWER_SETTINGS_BACK,
    fonts_confirm_hint: VIEWER_SETTINGS_BACK,
    fonts_downloading_title: VIEWER_SETTINGS_BACK,
    fonts_missing_title_hint: VIEWER_SETTINGS_BACK,
    web_fonts_failed_title_hint: VIEWER_SETTINGS_BACK,
    settings_fetch_all: VIEWER_SETTINGS_BACK,
    settings_installed_fonts: VIEWER_SETTINGS_BACK,
    settings_a11y_motion: VIEWER_SETTINGS_BACK,
    settings_language: VIEWER_SETTINGS_BACK,
};

/// The commands the tests run: 「열기」 and the recent entries, the app's own.
static ROWS: [CommandSpec<Command<()>, ()>; 2] = [
    CommandSpec {
        command: Command::Core(CoreCommand::Open),
        id: "open",
        label: VIEWER_SETTINGS_BACK,
        icon: None,
        inputs: &[],
        platforms: Platforms::ALL,
        product: (),
    },
    CommandSpec {
        command: Command::Core(CoreCommand::OpenRecent),
        id: "open-recent",
        label: VIEWER_SETTINGS_BACK,
        icon: None,
        inputs: &[],
        platforms: Platforms::ALL,
        product: (),
    },
];

/// What the tests' documents never reach: they never finish opening.
const NEVER_OPENED: &str = "the tests' documents never finish opening";

fn no_document(_: Snapshot<Message>, _: UiLanguage) -> Shown {
    unreachable!("{NEVER_OPENED}")
}

fn doc_error(_: &DocError) -> Message {
    Message::from(VIEWER_SETTINGS_BACK)
}

fn session_error(_: &SessionError) -> Message {
    Message::from(VIEWER_SETTINGS_BACK)
}

/// The settings of the tests' product: every value its default.
struct TestSettings;

impl AppSettings for TestSettings {
    fn appearance(&self) -> Appearance {
        Appearance::default()
    }
    fn startup(&self) -> Startup {
        Startup::default()
    }
    fn recent_count(&self) -> usize {
        10
    }
    fn pdf_folder(&self) -> PdfFolder {
        PdfFolder::default()
    }
    fn pdf_open(&self) -> bool {
        false
    }
    fn motion(&self) -> Motion {
        Motion::default()
    }
    fn installed_fonts(&self) -> bool {
        false
    }
    fn auto_apply(&self) -> bool {
        false
    }
    fn status_bar(&self) -> StatusBarSize {
        StatusBarSize::default()
    }
    fn announce(&self) -> bool {
        false
    }
    fn focus_always(&self) -> bool {
        false
    }
}

/// The pictures the windows of the tests' product share: nothing but the sharing.
pub(super) struct Images;

/// A window's app of the tests' product.
pub(super) struct TestProduct {
    app: App,
    /// What the documents this app opens wait on: their opening ends once the app is let go.
    alive: Arc<()>,
    /// The pictures every window shares, once the host shared them.
    images: Option<Arc<Images>>,
}

impl Default for TestProduct {
    fn default() -> Self {
        let mut app = App::new(AppProduct {
            identity: &IDENTITY,
            repository: "https://example.invalid/test",
            texts: &TEXTS,
            new_shown: no_document,
            doc_error,
            session_error,
            document_entry: "index.doc",
            l10n: Localizer::new(
                FALLBACK,
                &[
                    &typecore_l10n::RESOURCES,
                    &typecore_look::RESOURCES,
                    &typecore_app::RESOURCES,
                ],
            ),
        });
        app.answer_open();
        TestProduct {
            app,
            alive: Arc::new(()),
            images: None,
        }
    }
}

impl TestProduct {
    /// Reads the recent list from the app data folder `data` and keeps it there.
    pub(super) fn read_data(&mut self, data: &Path) {
        *self.app.app_data_mut() = Some(AppData::new(IDENTITY, data.to_path_buf()));
        self.app.recent_loaded();
    }
}

/// The tests' product as the host takes it.
pub(super) struct TestDesktop;

impl DesktopProduct for TestDesktop {
    type App = TestProduct;
    type Settings = ();

    fn settings(_: &TestProduct) -> &() {
        &()
    }

    fn installed_fonts_wanted(_: &TestProduct) -> bool {
        false
    }

    type Images = Images;

    fn images() -> Images {
        Images
    }

    fn share_images(app: &mut TestProduct, images: Arc<Images>) {
        app.images = Some(images);
    }

    fn press_counts(_: &mut TestProduct, _: Vec<u32>) {}

    fn follows_pointer_path(_: &TestProduct) -> bool {
        false
    }

    fn reread_app_data(app: &mut TestProduct) {
        app.app.recent_loaded();
    }

    fn installed_fonts_changed(_: &mut TestProduct) {}
}

impl AppHooks for TestProduct {
    type Command = ();
    type Row = ();

    fn app(&self) -> &App {
        &self.app
    }
    fn app_mut(&mut self) -> &mut App {
        &mut self.app
    }
    fn app_settings(&self) -> &dyn AppSettings {
        &TestSettings
    }
    fn command_rows(&self) -> &'static [CommandSpec<Command<()>, ()>] {
        &ROWS
    }
    fn command_spec(&self, command: Command<()>) -> &'static CommandSpec<Command<()>, ()> {
        match ROWS.iter().find(|spec| spec.command == command) {
            Some(spec) => spec,
            None => unreachable!("the tests' product runs no {command:?}"),
        }
    }
    fn command_enabled(&self, command: Command<()>, _: bool) -> bool {
        match command {
            Command::Core(CoreCommand::Open) => true,
            Command::Core(CoreCommand::OpenRecent) => !self.app.recent().entries().is_empty(),
            _ => false,
        }
    }
    fn runs_over_pages(&self, _: Command<()>) -> bool {
        true
    }
    fn shows_without_frame(&self) -> bool {
        false
    }
    fn export_waits_for_host(&mut self) -> bool {
        false
    }
    fn password_asked(&mut self) {}
    fn frame_runs(&self, _: Command<()>) -> bool {
        false
    }
    fn command_checked(&self, _: Command<()>) -> bool {
        false
    }
    fn trigger_pressed(&self) -> bool {
        false
    }
    fn interrupt(&mut self, _: &Context, _: Command<()>) -> bool {
        false
    }
    fn waits_for_fonts(&self, _: Command<()>) -> bool {
        false
    }
    fn fonts_waited_for(&self, _: &mut dyn FnMut(usize, &[String])) {}
    fn fonts_arrived(&mut self) {}
    fn path_target(&self, path: &Path) -> Result<(PathBuf, RecentKind), OpenRefusal> {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        if path.is_file() && self.opens_file(&name) {
            Ok((path.to_path_buf(), DOC_KIND))
        } else {
            Err(self.not_a_document(name, path.is_dir()))
        }
    }
    /// The document opens while the app is alive and is let go with it.
    fn path_opener(
        &self,
        _: PathBuf,
        _: RecentKind,
        _: Option<Unlocking>,
        _: Option<Arc<AppFonts>>,
    ) -> Opener {
        let alive = Arc::downgrade(&self.alive);
        Box::new(move |_| {
            while alive.upgrade().is_some() {
                sleep(Duration::from_millis(5));
            }
            Err(OpenError::Doc(DocError::Model(Vec::new())))
        })
    }
    fn unlocking_texts(&self) -> &'static UnlockingTexts {
        unreachable!("the tests' documents ask for no password")
    }
    fn opens_file(&self, name: &str) -> bool {
        name.ends_with(".doc")
    }
    fn is_document_files(&self, _: &Files) -> bool {
        false
    }
    fn file_kind(&self) -> RecentKind {
        DOC_KIND
    }
    fn folder_kind(&self) -> RecentKind {
        FOLDER_KIND
    }
    fn not_a_document(&self, name: String, _: bool) -> OpenRefusal {
        OpenRefusal::UnreadableFolder { name }
    }
    fn package_session(
        &self,
        _: PackageOrigin,
        _: ReadLimits,
        _: &Unlocking,
        _: Option<Arc<AppFonts>>,
        _: Option<&str>,
    ) -> Result<Session, DocError> {
        unreachable!("{NEVER_OPENED}")
    }
    fn package_build(
        &self,
        _: PackageOrigin,
        _: ReadLimits,
        _: Unlocking,
        _: Option<Arc<AppFonts>>,
        _: Option<Arc<BuildProgress>>,
        _: Option<usize>,
    ) -> DocumentBuild {
        unreachable!("{NEVER_OPENED}")
    }
    fn files_session(&self, _: Files, _: Option<Arc<AppFonts>>) -> Session {
        unreachable!("{NEVER_OPENED}")
    }
    fn files_build(
        &self,
        _: Files,
        _: Option<Arc<AppFonts>>,
        _: Option<Arc<BuildProgress>>,
        _: Option<usize>,
    ) -> DocumentBuild {
        unreachable!("{NEVER_OPENED}")
    }
    fn document_opened(&mut self) {}
    fn set_drawn_language(&mut self, _: UiLanguage) {}
    fn load_settings(&mut self) {}
    fn motion_changed(&mut self) {}
    fn before_rebuild(&mut self) {}
    fn document_rebuilt(&mut self, _: bool) {}
    fn product_event(&mut self, _: Box<dyn Any + Send>) {}
    fn holds_outside_changes(&self) -> bool {
        false
    }
    fn linked_refused(&mut self, _: String, _: &DocError) {}
    fn open_linked(&mut self, _: PathBuf, _: Option<u32>, _: Unlocking) {}
    fn run_command(&mut self, _: &Context, _: Command<()>) -> bool {
        false
    }
    fn full_screen(&self) -> bool {
        false
    }
    fn escape_closes_popups(&self) -> bool {
        false
    }
    fn keys_first(&mut self, _: &Context, _: &[Event], _: bool) -> Vec<usize> {
        Vec::new()
    }
    fn settings_sections(&self) -> &'static [Section] {
        &[Section::General, Section::About]
    }
    fn product_settings_rows(&self, _: &mut Ui, _: Section, _: &mut Vec<Intent>) {}
    fn apply_settings_intent(&mut self, _: Intent) {}
    fn export_bar_action(&mut self, _: ExportBarAction, _: &Context) {}
    fn product_bars(&self, _: &mut Vec<(Source, Bar<BarCommand>)>) {}
    fn product_bar_closed(&mut self, _: Source) {}
    fn show_product_dialogs(&mut self, _: &Context) {}
    fn show_document(&mut self, _: &mut Ui) {}
    fn show_without_frame(&mut self, _: &mut Ui) {}
    fn end_document_frame(&mut self, _: &Context) {}
    fn show_product_download(&mut self, _: &Context) {}
    fn place_product_windows(&mut self, _: &Ui) {}
    fn refresh_font_report(&mut self) {}
    fn frame_tick(&mut self, _: &Context) {}
    fn name_built_package(&mut self, _: &mut Session, _: &str) {}
    fn show_page(&mut self, _: usize) {}
    fn page_count(&self) -> usize {
        0
    }
    fn unreadable_document(&self, _: &DocError) -> OpenRefusal {
        OpenRefusal::UnreadableFolder {
            name: String::new(),
        }
    }
    fn page_still_drawing(&self) -> bool {
        false
    }
    fn pages_jumped(&mut self, _: bool) {}
    fn build_completed(&mut self) {}
    fn find_asked(&mut self) {}
    fn fitted_scale(&self) -> Option<f32> {
        None
    }
    fn show_shortcuts(&mut self, _: &mut Ui) -> bool {
        false
    }
    fn step_document(&mut self, _: &Context) {}
    fn follow_product(&mut self, _: &Context) {}
    fn document_zoom(&self) -> Zoom {
        Zoom::Fit
    }
    fn zoom_document(&mut self, _: Zoom) {}
    fn title_view(&self) -> TitleView {
        TitleView::Document
    }
    fn name_on_top(&self) -> Option<String> {
        None
    }
    fn key_gives(&self, _: Command<()>) -> bool {
        false
    }
}
