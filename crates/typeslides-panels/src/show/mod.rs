//! The reading view, the slide show and the presenter view both apps place (viewer.md 「공용
//! 패널」 「쇼와 발표자 보기」), and the drawing tools an app's normal view shares with them.
//!
//! **State.** A show in progress is [`ShowState`], kept in [`crate::DeckView::show`]: where the
//! show stands in the deck's show plan ([`play`]), the presenter view's timer and screens, the
//! tools bar, the show's ink ([`strokes`]) and the media and links of the slide shown. The view
//! the app returns to when the show ends is the app's ([`View`]).
//!
//! **Values in, answers out.** An app draws the show through a [`ShowCx`]: the build shown, the
//! view state, the app's commands for the show's buttons and menus ([`ShowRows`]), the show's
//! settings ([`ShowPrefs`], which the show may change and the app keeps), what the app knows of
//! the window and the device ([`ShowOptions`]) and the few things only the app draws or reads
//! ([`ShowHost`]). What the show does not do itself it answers ([`ShowAnswer`]): a command
//! pressed, which the app runs through its command table; a link out of the presentation; an
//! edit of the presentation's ink; what the status line and an embedding host are told. The
//! app applies the answers once the call returns. Nothing here names the session.
//!
//! **Entry points.** [`ShowCx::set_view`] starts a show on the slide shown in the reading view,
//! the slide show or the presenter view (「처음부터」 is [`crate::DeckView::go_to`] the first
//! slide, then the same), [`ShowCx::start_show`] picks the slide show or the presenter view by
//! the displays, [`ShowCx::advance`], [`ShowCx::step_to_end`] and [`ShowCx::show_input_go`]
//! step it, [`ShowCx::end_show`] ends it (answering [`ShowAnswer::KeepInk`] first when the show
//! drew ink, so the app asks), and [`ShowCx::show_view`] draws a frame of it. The commands of
//! the show's bars run through [`ShowCx::run_show_tool`] and [`ShowCx::presenter_command`].
//!
//! **Linked shows.** A presentation a link opens in a show plays as a show of its own over it
//! ([`LinkedShows`]): the app reads it (`typeslides_session::LinkedReader`), checks its path
//! ([`link_target`]), covers the show under it ([`ShowCx::cover_show`]) and hands the top one's
//! [`ShowParts`] and its media host ([`LinkedMedia`]) to the `ShowCx` it builds until its show
//! ends.
//!
//! **Live editing.** One edit reaches a show as one build: [`crate::DeckView::rebuilt`] has the
//! show read the timing of the slides the build changed again ([`ShowState::edited`]) and stay
//! on the step it stands on; the canvas drops the pictures of those slides only. Nothing of the
//! other slides is read or drawn again.

pub mod ink;
pub mod media;
pub mod platform;
pub mod play;
#[cfg(test)]
mod play_tests;
pub mod prefs;
pub mod strokes;
pub mod tools;

mod answers;
mod bars;
mod cx;
mod hidden_frames;
mod keep;
#[cfg(not(target_arch = "wasm32"))]
pub mod link_dialog;
pub mod link_target;
mod linked;
pub mod linked_folder;
mod links;
mod media_frame;
mod pen;
mod presenter;
mod replay;
mod rows;
mod screens;
mod settings;
mod state;
mod view;

pub use answers::{
    FramelessEvent, KeptInk, SavedInkEdit, ShowAnswer, ShowEndCause, ShowHost, ShowNotice,
};
pub use bars::{Bar, BarDrag, INK_BAR, INK_BAR_FIT, InkBarItem};
pub use cx::{InkPicks, NormalInk, Picked, ShowCx, ShowOptions, ShowPrefs, TitleBarSpec};
pub use hidden_frames::give_hidden_frames;
pub use ink::held::SavedStrokes;
pub use keep::{keep_ink_body, keep_ink_spec};
pub use linked::{LINKED_DEPTH, LinkedMedia, LinkedShow, LinkedShows, ShowParts};
pub use links::{Follow, LinkRequest, Links, follow, open_web};
pub use media_frame::{
    Caption, HostCommand, MediaFile, MediaHost, MediaKey, MediaKind, MediaState, PlayerId,
    shape_rect,
};
pub use pen::{BAR, eraser_reach, starting_ink};
pub use presenter::{
    AUDIENCE, DisplayHost, DisplayInfo, Presenting, Screens, Timer, WindowScreen, screens_for,
};
pub use replay::{Replay, replayed_deck, slide_has_ink};
pub use rows::{Gesture, ShowRow, ShowRows, ShowSlot};
pub use screens::{ShowWindow, SystemDisplays, audience_viewport};
pub use settings::ShowSettings;
pub use state::{AHEAD, ShowState, View, clock};
pub use view::ShowStart;
