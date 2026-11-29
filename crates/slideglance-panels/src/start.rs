//! The start page's words that name what the apps open, a presentation: the drop hint and the
//! recent list's heading and empty sentence, which the look's start page takes from its app.

use typecore_l10n::Localizer;
use typecore_look::widgets::{RecentTexts, StartTexts};

use crate::keys::{PANELS_RECENT_NONE, PANELS_RECENT_TITLE, PANELS_START_DROP};

/// The start page's words in `l10n`'s language.
#[must_use]
pub fn start_texts(l10n: &Localizer) -> StartTexts {
    StartTexts {
        hint: l10n.text(PANELS_START_DROP),
        recent: recent_texts(l10n),
    }
}

/// The recent list's words in `l10n`'s language.
#[must_use]
pub fn recent_texts(l10n: &Localizer) -> RecentTexts {
    RecentTexts {
        title: l10n.text(PANELS_RECENT_TITLE),
        none: l10n.text(PANELS_RECENT_NONE),
    }
}
