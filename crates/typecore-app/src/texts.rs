//! The text keys of the app's own sentences, which the product supplies in its words
//! ([`AppTexts`]): the app's code names no product's key.

use typecore_l10n::Key;

/// The keys of every sentence the app's code shows, each the product's own.
#[derive(Debug)]
pub struct AppTexts {
    /// The key of the app's about license text.
    pub about_license: Key,
    /// The key of the app's editor open failed text.
    pub editor_open_failed: Key,
    /// The key of the app's external folder missing message text.
    pub external_folder_missing_message: Key,
    /// The key of the app's external file missing message text.
    pub external_file_missing_message: Key,
    /// The key of the app's fonts download message text.
    pub fonts_download_message: Key,
    /// The key of the app's making laying out text.
    pub making_laying_out: Key,
    /// The key of the app's making running text.
    pub making_running: Key,
    /// The key of the app's making pages text.
    pub making_pages: Key,
    /// The key of the app's making title text.
    pub making_title: Key,
    /// The key of the app's opening file text.
    pub opening_file: Key,
    /// The key of the app's opening folder text.
    pub opening_folder: Key,
    /// The key of the app's opening title text.
    pub opening_title: Key,
    /// The key of the app's settings a11y announce text.
    pub settings_a11y_announce: Key,
    /// The key of the app's settings a11y announce description text.
    pub settings_a11y_announce_description: Key,
    /// The key of the app's settings a11y motion description text.
    pub settings_a11y_motion_description: Key,
    /// The key of the app's settings installed fonts description text.
    pub settings_installed_fonts_description: Key,
    /// The key of the app's settings language description text.
    pub settings_language_description: Key,
    /// The key of the app's settings pdf folder beside text.
    pub settings_pdf_folder_beside: Key,
    /// The key of the app's settings recent count text.
    pub settings_recent_count: Key,
    /// The key of the app's settings recent count description text.
    pub settings_recent_count_description: Key,
    /// The key of the app's settings startup last text.
    pub settings_startup_last: Key,
    /// The key of the app's no document title text.
    pub no_document_title: Key,
    /// The key of the app's rebuild broken message text.
    pub rebuild_broken_message: Key,
    /// The key of the app's status building text.
    pub status_building: Key,
    /// The key of the app's status importing text.
    pub status_importing: Key,
    /// The key of the app's status laying out text.
    pub status_laying_out: Key,
    /// The key of the app's status running text.
    pub status_running: Key,
    /// The key of the app's watch failed text.
    pub watch_failed: Key,
    /// The key of the app's web file only hint text.
    pub web_file_only_hint: Key,
    /// The key of the app's web fonts failed title text.
    pub web_fonts_failed_title: Key,
    /// The key of the app's web no document title text.
    pub web_no_document_title: Key,
    /// The key of the app's web no document title hint text.
    pub web_no_document_title_hint: Key,
    /// The key of the app's web phone hint text.
    pub web_phone_hint: Key,
    /// The key of the app's web slow origin text.
    pub web_slow_origin: Key,
    /// The key of the app's settings fetch all description text.
    pub settings_fetch_all_description: Key,
    /// The key of the app's window title text.
    pub window_title: Key,
    /// The key of the app's open not found text.
    pub open_not_found: Key,
    /// The key of the app's open not found listed text.
    pub open_not_found_listed: Key,
    /// The key of the app's recent unread text.
    pub recent_unread: Key,
    /// The key of the app's recent unsaved text.
    pub recent_unsaved: Key,
    /// The key of the app's pdf cause no pages text.
    pub pdf_cause_no_pages: Key,
    /// The key of the app's pdf cause not built text.
    pub pdf_cause_not_built: Key,
    /// The key of the app's pdf cause fonts text.
    pub pdf_cause_fonts: Key,
    /// The key of the app's pdf cause page text.
    pub pdf_cause_page: Key,
    /// The key of the app's pdf cause picture text.
    pub pdf_cause_picture: Key,
    /// The key of the app's pdf cause effect text.
    pub pdf_cause_effect: Key,
    /// The key of the app's pdf cause link text.
    pub pdf_cause_link: Key,
    /// The key of the app's pdf cause face text.
    pub pdf_cause_face: Key,
    /// The key of the app's pdf installed text.
    pub pdf_installed: Key,
    /// The key of the app's fonts confirm message text.
    pub fonts_confirm_message: Key,
    /// The key of the app's fonts downloading title hint text.
    pub fonts_downloading_title_hint: Key,
    /// The key of the app's fonts missing title text.
    pub fonts_missing_title: Key,
    /// The key of the app's fonts pages text.
    pub fonts_pages: Key,
    /// The key of the app's fonts substituted hint text.
    pub fonts_substituted_hint: Key,
    /// The key of the app's fonts substituted title text.
    pub fonts_substituted_title: Key,
    /// The key of the app's fonts unread missing text.
    pub fonts_unread_missing: Key,
    /// The key of the app's fonts unread not enabled text.
    pub fonts_unread_not_enabled: Key,
    /// The key of the app's fonts unread title text.
    pub fonts_unread_title: Key,
    /// The key of the app's fonts installed row text.
    pub fonts_installed_row: Key,
    /// The key of the app's fonts confirm hint text.
    pub fonts_confirm_hint: Key,
    /// The key of the app's fonts downloading title text.
    pub fonts_downloading_title: Key,
    /// The key of the app's fonts missing title hint text.
    pub fonts_missing_title_hint: Key,
    /// The key of the app's web fonts failed title hint text.
    pub web_fonts_failed_title_hint: Key,
    /// The key of the app's settings fetch all text.
    pub settings_fetch_all: Key,
    /// The key of the app's settings installed fonts text.
    pub settings_installed_fonts: Key,
    /// The key of the app's settings a11y motion text.
    pub settings_a11y_motion: Key,
    /// The key of the app's settings language text.
    pub settings_language: Key,
    /// The key of the name the open dialog gives the files it opens.
    pub open_dialog_filter: Key,
    /// The key of the description of 「어둡게 모드 끄기」: what the setting leaves as it is.
    pub dark_mode_off_description: Key,
}
