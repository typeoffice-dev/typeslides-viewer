//! An app over a product made for the app's own tests: every sentence of the product is one key,
//! and the product opens no document.

use typecore_apphost::identity::AppIdentity;
use typecore_doc::DocError;
use typecore_l10n::{FALLBACK, Localizer, Message};
use typecore_panels::shown::Shown;
use typecore_render::UiLanguage;
#[cfg(not(target_arch = "wasm32"))]
use typecore_session::SessionError;
use typecore_session::Snapshot;

use crate::keys::VIEWER_SETTINGS_BACK;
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
    pdf_cause_no_slides: VIEWER_SETTINGS_BACK,
    pdf_cause_not_built: VIEWER_SETTINGS_BACK,
    pdf_cause_fonts: VIEWER_SETTINGS_BACK,
    pdf_cause_slide: VIEWER_SETTINGS_BACK,
    pdf_cause_picture: VIEWER_SETTINGS_BACK,
    pdf_cause_effect: VIEWER_SETTINGS_BACK,
    pdf_cause_link: VIEWER_SETTINGS_BACK,
    pdf_cause_face: VIEWER_SETTINGS_BACK,
    pdf_installed: VIEWER_SETTINGS_BACK,
    fonts_confirm_message: VIEWER_SETTINGS_BACK,
    fonts_downloading_title_hint: VIEWER_SETTINGS_BACK,
    fonts_missing_title: VIEWER_SETTINGS_BACK,
    fonts_slides: VIEWER_SETTINGS_BACK,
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
