//! A product made for the app's own tests: every sentence of the product is one key, it has no
//! commands of its own, and it opens no document.

#[cfg(not(target_arch = "wasm32"))]
use std::any::Any;
#[cfg(target_arch = "wasm32")]
use std::collections::BTreeSet;
#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::{Context, Event, Ui};
use slideglance_font::AppFonts;
use typecore_apphost::appearance::Appearance;
use typecore_apphost::identity::AppIdentity;
use typecore_apphost::recent::RecentKind;
use typecore_canvas::Zoom;
use typecore_commands::{Command, CommandSpec};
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
#[cfg(not(target_arch = "wasm32"))]
use typecore_session::{Opener, SessionError};
use typecore_session::{Session, Snapshot};

#[cfg(not(target_arch = "wasm32"))]
use crate::export_ui::ExportBarAction;
use crate::hooks::AppHooks;
use crate::hosts::{BarCommand, Source};
use crate::keys::VIEWER_SETTINGS_BACK;
use crate::refusal::{DocumentBuild, OpenRefusal};
use crate::settings::{AppSettings, Motion, PdfFolder, Section, Startup};
use crate::settings_ui::Intent;
use crate::shell::TitleView;
use crate::texts::AppTexts;
use crate::{App, AppProduct};

/// The identity of the tests' product.
const IDENTITY: AppIdentity = AppIdentity {
    name: "Test App",
    bundle_id: "dev.typecore.test",
    data_folder: "TypecoreTest",
    document_dir: ".typecore-test",
    default_stem: "document",
    open_extensions: &[],
    recent_kinds: &[],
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

fn no_document(_: Snapshot<Message>, _: UiLanguage) -> Shown {
    unreachable!("the app's tests open no document")
}

fn doc_error(_: &DocError) -> Message {
    Message::from(VIEWER_SETTINGS_BACK)
}

#[cfg(not(target_arch = "wasm32"))]
fn session_error(_: &SessionError) -> Message {
    Message::from(VIEWER_SETTINGS_BACK)
}

/// An app over the tests' product, its texts in the fallback language.
pub(crate) fn test_app() -> App {
    App::new(AppProduct {
        identity: &IDENTITY,
        repository: "https://example.invalid/test",
        texts: &TEXTS,
        new_shown: no_document,
        doc_error,
        #[cfg(not(target_arch = "wasm32"))]
        session_error,
        #[cfg(not(target_arch = "wasm32"))]
        document_entry: "index.tsx",
        l10n: Localizer::new(
            FALLBACK,
            &[
                &typecore_l10n::RESOURCES,
                &typecore_look::RESOURCES,
                &crate::RESOURCES,
            ],
        ),
    })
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
        0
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

/// The tests' product as the app's code sees it: it has no commands, no document and no view
/// of its own, so the app's own code runs alone. What only a document reaches is unreachable.
pub(crate) struct TestProduct {
    app: App,
}

/// The tests' product over [`test_app`].
pub(crate) fn test_product() -> TestProduct {
    TestProduct { app: test_app() }
}

/// What the tests' product never reaches: it opens no document and runs no command of its own.
const NO_DOCUMENT: &str = "the tests' product opens no document";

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
        &[]
    }
    fn command_spec(&self, _: Command<()>) -> &'static CommandSpec<Command<()>, ()> {
        unreachable!("the tests' product has no command rows")
    }
    fn command_enabled(&self, _: Command<()>, _: bool) -> bool {
        false
    }
    fn runs_over_pages(&self, _: Command<()>) -> bool {
        false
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
    #[cfg(target_arch = "wasm32")]
    fn hosted_faces_changed(&mut self, _: Option<BTreeSet<String>>) {}
    #[cfg(not(target_arch = "wasm32"))]
    fn path_target(&self, _: &Path) -> Result<(PathBuf, RecentKind), OpenRefusal> {
        unreachable!("{NO_DOCUMENT}")
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn path_opener(
        &self,
        _: PathBuf,
        _: RecentKind,
        _: Option<Unlocking>,
        _: Option<Arc<AppFonts>>,
    ) -> Opener {
        unreachable!("{NO_DOCUMENT}")
    }
    fn unlocking_texts(&self) -> &'static UnlockingTexts {
        unreachable!("{NO_DOCUMENT}")
    }
    fn opens_file(&self, _: &str) -> bool {
        false
    }
    fn is_document_files(&self, _: &Files) -> bool {
        false
    }
    fn file_kind(&self) -> RecentKind {
        unreachable!("{NO_DOCUMENT}")
    }
    fn folder_kind(&self) -> RecentKind {
        unreachable!("{NO_DOCUMENT}")
    }
    fn not_a_document(&self, _: String, _: bool) -> OpenRefusal {
        unreachable!("{NO_DOCUMENT}")
    }
    fn package_session(
        &self,
        _: PackageOrigin,
        _: ReadLimits,
        _: &Unlocking,
        _: Option<Arc<AppFonts>>,
        _: Option<&str>,
    ) -> Result<Session, DocError> {
        unreachable!("{NO_DOCUMENT}")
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
        unreachable!("{NO_DOCUMENT}")
    }
    fn files_session(&self, _: Files, _: Option<Arc<AppFonts>>) -> Session {
        unreachable!("{NO_DOCUMENT}")
    }
    fn files_build(
        &self,
        _: Files,
        _: Option<Arc<AppFonts>>,
        _: Option<Arc<BuildProgress>>,
        _: Option<usize>,
    ) -> DocumentBuild {
        unreachable!("{NO_DOCUMENT}")
    }
    fn document_opened(&mut self) {}
    fn set_drawn_language(&mut self, _: UiLanguage) {}
    fn load_settings(&mut self) {}
    fn motion_changed(&mut self) {}
    #[cfg(not(target_arch = "wasm32"))]
    fn before_rebuild(&mut self) {}
    #[cfg(not(target_arch = "wasm32"))]
    fn document_rebuilt(&mut self, _: bool) {}
    #[cfg(not(target_arch = "wasm32"))]
    fn product_event(&mut self, _: Box<dyn Any + Send>) {}
    #[cfg(not(target_arch = "wasm32"))]
    fn holds_outside_changes(&self) -> bool {
        false
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn linked_refused(&mut self, _: String, _: &DocError) {}
    #[cfg(not(target_arch = "wasm32"))]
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
    #[cfg(not(target_arch = "wasm32"))]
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
        unreachable!("{NO_DOCUMENT}")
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
