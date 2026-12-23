//! The deck panels the viewer and the editor both place (viewer.md 「공용 패널」). Each app holds
//! its own session; what the two share is here: the build a window shows ([`typecore_panels::shown::Shown`]), the view
//! state its panels read together ([`DeckView`]), what the app hands them besides
//! ([`typecore_panels::PanelEnv`]), and the panels, which draw from those three and return answers the app applies
//! to its own session. A panel changes on its own only the view state no app reacts to (scroll,
//! a folded section, a pane's size); everything else is an answer.
//!
//! **Boundary.** The crate reads the session's value types (`Snapshot`, `BuildState`,
//! `PartChanges`, `SessionError`) and never names the session or its thread, nor an app's
//! command type: a menu row or a status cell is a value the app gives, and the answer hands its
//! identifier back. A test reads every source of the crate for the names it must not use.
//!
//! **Live editing.** One edit reaches the panels as one snapshot: [`typecore_panels::shown::Shown::update`] makes the
//! deck's faces through the faces kept by content, makes the section runs again only when the
//! slides' keys or the sections changed, and counts one generation; [`DeckView::rebuilt`] has
//! the canvas drop the slides the build changed. Nothing a frame draws is made from the whole
//! deck again.
//!
//! **Screen text.** Every text the panels show is a key of their `strings/<language>/*.ftl`
//! ([`RESOURCES`]), which each app's localizer loads beside its own.

// The show's ink replay shares a copy of the deck, and the deck model nests deep enough that the
// compiler checks the copy is `Send` past its default depth.
#![recursion_limit = "256"]

mod ahead;
mod animations;
mod build_errors;
mod comments;
mod effect_names;
mod effects_play;
mod find;
mod fonts;
mod list;
mod notes;
pub mod print;
pub mod reason;
mod sections;
pub mod show;
mod shown;
mod sorter;
mod start;
mod status;
#[cfg(test)]
mod test_decks;
pub mod tokens;
mod triggers;
pub mod unlocking;
mod view;
pub mod widgets;

mod l10n {
    include!(concat!(env!("OUT_DIR"), "/l10n.rs"));
}

pub use ahead::{STILL_AFTER, shown_source};
pub use animations::{
    EffectTarget, PlacedTag, SlideEffect, animation_tags, effect_codes, effect_edit_names,
    effect_items, effect_presets_named, effect_target, repeat_value, shape_selected, slide_effects,
    written_repeat, written_rewind,
};
pub use build_errors::{SlidePlaces, build_errors, diagnostic_sentence};
pub use comments::{
    DeckComments, PlacedMarker, ShownZone, comment_markers, comments_body, comments_pane,
    element_found, element_key, has_comments,
};
pub use effect_names::{EffectPropText, effect_prop_text, effect_value_text};
pub use effects_play::EffectsPlay;
pub use find::{
    Find, FindPage, Hit, HitPlace, SearchFailure, TemplateFind, find_results, template_part,
    template_text,
};
pub use fonts::FONT_TEXTS;
pub use l10n::{RESOURCES, keys};
pub use list::{
    Dragging, LIST_GAP, ListEditing, ListMotion, ListState, MenuRow, OverPreview, SectionRename,
    SlideListAnswer, SlideListOptions, SlideMenu, SlidePlace, SlideTitles, SorterState,
    THUMBNAIL_WIDTH, TileMenu, TileParts, list_leading, list_sections, shown_in_show, slide_list,
    targets_of, tile_menu, tile_parts, toggle_fold,
};
pub use notes::{NotesAnswer, NotesPane, POINTS_PER_PX, notes_body, notes_pane};
pub use sections::{SlideRun, slide_runs};
pub use shown::{ShownBuilt, SlidesShown, SlidesShownOf};
pub use sorter::{SorterAnswer, SorterKey, SorterOptions, slide_sorter, sorter_key, sorter_step};
pub use start::{recent_texts, start_texts};
pub use status::{error_count, status_bar};
pub use triggers::{OfferedTrigger, SlideTriggers, media_bookmark, written_trigger};
pub use view::{DeckView, Panel, Rebuilt};
