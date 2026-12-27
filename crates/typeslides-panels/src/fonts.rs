//! The presentation's sentences about the font groups an app fetches on confirmation, which the
//! viewer and the editor hand to the shared font screens.

use typecore_panels::FontTexts;

use crate::keys;

/// The presentation's keys of the font groups' sentences.
pub static FONT_TEXTS: FontTexts = FontTexts {
    download_message: keys::VIEWER_FONTS_DOWNLOAD_MESSAGE,
    confirm_message: keys::VIEWER_FONTS_CONFIRM_MESSAGE,
    confirm_hint: keys::VIEWER_FONTS_CONFIRM_HINT,
    missing_title: keys::VIEWER_FONTS_MISSING_TITLE,
    missing_title_hint: keys::VIEWER_FONTS_MISSING_TITLE__HINT,
    downloading_title: keys::VIEWER_FONTS_DOWNLOADING_TITLE,
    downloading_title_hint: keys::VIEWER_FONTS_DOWNLOADING_TITLE__HINT,
    fetch_all: keys::VIEWER_SETTINGS_FETCH_ALL,
    fetch_all_description: keys::VIEWER_SETTINGS_FETCH_ALL__DESCRIPTION,
    installed_fonts: keys::VIEWER_SETTINGS_INSTALLED_FONTS,
    installed_fonts_description: keys::VIEWER_SETTINGS_INSTALLED_FONTS__DESCRIPTION,
    unread_missing: keys::VIEWER_FONTS_UNREAD_MISSING,
    unread_not_enabled: keys::VIEWER_FONTS_UNREAD_NOT_ENABLED,
};
