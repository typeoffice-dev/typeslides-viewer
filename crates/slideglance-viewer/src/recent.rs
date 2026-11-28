//! The recent presentations and the names the viewer shows: the list, its rows and the names
//! are `slideglance-apphost`'s, which the editor uses too, and the names an export takes are
//! the product's (`slideglance-session`); the sentences that tell a list read as empty or not
//! saved are the viewer's.

use slideglance_l10n::Message;

pub use slideglance_apphost::names::{file_stem, shown, shown_name};
pub use slideglance_apphost::recent::*;

use crate::app_data::{Fallback, Notified};
use crate::keys;

impl Notified for RecentList {
    fn fallback_message(fallback: &Fallback) -> Message {
        match fallback {
            // 「뷰어 · 새 버전의 최근 목록」: kept as it is.
            Fallback::Newer { .. } => Message::from(keys::VIEWER_RECENT_NEWER),
            // 「뷰어 · 최근 목록을 읽을 수 없음」: written again on the next open.
            Fallback::Damaged(_) | Fallback::Older { .. } | Fallback::Unreadable(_) => {
                Message::from(keys::VIEWER_RECENT_UNREAD)
            }
        }
    }

    fn unsaved_message() -> Message {
        Message::from(keys::VIEWER_RECENT_UNSAVED)
    }
}
