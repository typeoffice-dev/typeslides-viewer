//! The recent presentations and the names the viewer shows: the list, its rows and the names
//! are `typecore-apphost`'s, which the editor uses too, and the names an export takes are
//! the product's (`slideglance-session`); the sentences that tell a list read as empty or not
//! saved are the viewer's.

use typecore_l10n::Message;

pub use typecore_apphost::names::{file_stem, shown, shown_name};
pub use typecore_apphost::recent::*;

use crate::app_data::Notified;
use crate::keys;
use crate::texts::AppTexts;
use typecore_apphost::app_data::Fallback;

impl Notified for RecentList {
    fn fallback_message(fallback: &Fallback, texts: &AppTexts) -> Message {
        match fallback {
            // 「뷰어 · 새 버전의 최근 목록」: kept as it is.
            Fallback::Newer { .. } => Message::from(keys::VIEWER_RECENT_NEWER),
            // 「뷰어 · 최근 목록을 읽을 수 없음」: written again on the next open.
            Fallback::Damaged(_) | Fallback::Older { .. } | Fallback::Unreadable(_) => {
                Message::from(texts.recent_unread)
            }
        }
    }

    fn unsaved_message(texts: &AppTexts) -> Message {
        Message::from(texts.recent_unsaved)
    }
}
