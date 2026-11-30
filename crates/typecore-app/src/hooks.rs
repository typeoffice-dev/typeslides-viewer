//! What the app's code asks of the product it runs: the app's part ([`App`]) and the values of
//! the product's settings. The product's app implements [`AppHooks`]; the app's code that needs
//! the product is written as traits over it, one per module, implemented for every
//! [`AppHooks`], so the product's app calls it as its own and it reaches the product only
//! through these calls.

#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};

#[cfg(not(target_arch = "wasm32"))]
use std::any::Any;

#[cfg(target_arch = "wasm32")]
use std::collections::BTreeSet;
use std::sync::Arc;

use egui::{Context, Event, Ui};
use slideglance_font::AppFonts;
use typecore_apphost::recent::RecentKind;
use typecore_commands::{Command, CommandSpec};
use typecore_doc::DocError;
use typecore_doc::Files;
use typecore_package::deferred::PackageOrigin;
use typecore_package::{ReadLimits, Unlocking};
use typecore_registry::BuildProgress;
#[cfg(not(target_arch = "wasm32"))]
use typecore_session::Opener;
use typecore_session::Session;

use crate::App;
#[cfg(not(target_arch = "wasm32"))]
use crate::export_ui::ExportBarAction;
use crate::hosts::{BarCommand, Source};
use crate::refusal::{DocumentBuild, OpenRefusal};
use crate::settings::AppSettings;
use crate::settings::Section;
use crate::settings_ui::Intent;
use crate::shell::TitleView;
use typecore_canvas::Zoom;
use typecore_look::widgets::Bar;
use typecore_panels::unlocking::UnlockingTexts;
use typecore_render::UiLanguage;

/// The product's side of the app.
pub trait AppHooks {
    /// The product's own commands, beside the shared ones.
    type Command: Copy + Eq + 'static;

    /// What the product adds to each row of its command table.
    type Row: 'static;

    /// The app's part.
    fn app(&self) -> &App;

    /// The app's part to change.
    fn app_mut(&mut self) -> &mut App;

    /// The values of the product's settings the app reads.
    fn app_settings(&self) -> &dyn AppSettings;

    /// The rows of the product's command table, in its order.
    fn command_rows(&self) -> &'static [CommandSpec<Command<Self::Command>, Self::Row>];

    /// The row of `command`.
    fn command_spec(
        &self,
        command: Command<Self::Command>,
    ) -> &'static CommandSpec<Command<Self::Command>, Self::Row>;

    /// Whether the product lets `command` run now: the views it runs in and the state it needs;
    /// `trigger` says whether a press on a trigger is under way.
    fn command_enabled(&self, command: Command<Self::Command>, trigger: bool) -> bool;

    /// Whether `command` runs while a page covers the document.
    fn runs_over_pages(&self, command: Command<Self::Command>) -> bool;

    /// Whether the app is drawn without its frame, for a page embedding it.
    fn shows_without_frame(&self) -> bool;

    /// Whether an export that waited for the fonts is the page's to make: it is told it may.
    fn export_waits_for_host(&mut self) -> bool;

    /// Follows a password question asked anew.
    fn password_asked(&mut self);

    /// Whether the page embedding the app without its frame runs `command` itself.
    fn frame_runs(&self, command: Command<Self::Command>) -> bool;

    /// Whether `command` is on.
    fn command_checked(&self, command: Command<Self::Command>) -> bool;

    /// Whether a press on a trigger is under way.
    fn trigger_pressed(&self) -> bool;

    /// Ends what the product has under way when `command` comes, and says whether ending it is
    /// all the command does.
    fn interrupt(&mut self, ctx: &Context, command: Command<Self::Command>) -> bool;

    /// Whether `command` asks first while the fonts the document needs were not fetched.
    fn waits_for_fonts(&self, command: Command<Self::Command>) -> bool;

    /// Calls `each` with every page drawn so far and the font groups it waits for.
    fn fonts_waited_for(&self, each: &mut dyn FnMut(usize, &[String]));

    /// Builds again after font groups arrived.
    fn fonts_arrived(&mut self);

    /// Builds again after the faces the page's host serves changed: `families` are the families
    /// they answer otherwise, `None` for every family.
    #[cfg(target_arch = "wasm32")]
    fn hosted_faces_changed(&mut self, families: Option<BTreeSet<String>>);

    /// The document folder or file at `path`, with its recent kind, or why it is neither.
    #[cfg(not(target_arch = "wasm32"))]
    fn path_target(&self, path: &Path) -> Result<(PathBuf, RecentKind), OpenRefusal>;

    /// What opens the document at `path` of `kind` on the session's thread, answered with
    /// `unlocking` when a question was.
    #[cfg(not(target_arch = "wasm32"))]
    fn path_opener(
        &self,
        path: PathBuf,
        kind: RecentKind,
        unlocking: Option<Unlocking>,
        fonts: Option<Arc<AppFonts>>,
    ) -> Opener;

    /// The product's words in the password, integrity and repair questions.
    fn unlocking_texts(&self) -> &'static UnlockingTexts;

    /// Whether a file named `name` is a document the product opens.
    fn opens_file(&self, name: &str) -> bool;

    /// Whether `files` make a document of the product's (a document folder).
    fn is_document_files(&self, files: &Files) -> bool;

    /// The recent kind of a document opened from a file.
    fn file_kind(&self) -> RecentKind;

    /// The recent kind of a document opened from a folder.
    fn folder_kind(&self) -> RecentKind;

    /// The refusal of `name`, which is no document of the product's (a folder when `folder`).
    fn not_a_document(&self, name: String, folder: bool) -> OpenRefusal;

    /// The session of the package `origin`, named `name` when it has one.
    fn package_session(
        &self,
        origin: PackageOrigin,
        limits: ReadLimits,
        unlocking: &Unlocking,
        fonts: Option<Arc<AppFonts>>,
        name: Option<&str>,
    ) -> Result<Session, DocError>;

    /// The build of the package `origin` a step at a time, from the page `start` first when one
    /// is given.
    fn package_build(
        &self,
        origin: PackageOrigin,
        limits: ReadLimits,
        unlocking: Unlocking,
        fonts: Option<Arc<AppFonts>>,
        first: Option<Arc<BuildProgress>>,
        start: Option<usize>,
    ) -> DocumentBuild;

    /// The session of the document folder `files`.
    fn files_session(&self, files: Files, fonts: Option<Arc<AppFonts>>) -> Session;

    /// The build of the document folder `files` a step at a time, from the page `start` first
    /// when one is given.
    fn files_build(
        &self,
        files: Files,
        fonts: Option<Arc<AppFonts>>,
        first: Option<Arc<BuildProgress>>,
        start: Option<usize>,
    ) -> DocumentBuild;

    /// Shows the document just opened in place of what was shown.
    fn document_opened(&mut self);

    /// Sets the language the renderer draws the document's own text in, and draws the document
    /// again when it changed.
    fn set_drawn_language(&mut self, drawn: UiLanguage);

    /// Reads the product's settings from the app data.
    fn load_settings(&mut self);

    /// Follows a change of whether motion plays.
    fn motion_changed(&mut self);

    /// Keeps what the product needs of the build shown before a new one replaces it.
    #[cfg(not(target_arch = "wasm32"))]
    fn before_rebuild(&mut self);

    /// Follows a new build of the document; `own` says this window's own change made it.
    #[cfg(not(target_arch = "wasm32"))]
    fn document_rebuilt(&mut self, own: bool);

    /// Takes an event of the product's own jobs.
    #[cfg(not(target_arch = "wasm32"))]
    fn product_event(&mut self, event: Box<dyn Any + Send>);

    /// Whether changes made to the document from outside wait while the product shows it as
    /// it is now, in a view of its own.
    #[cfg(not(target_arch = "wasm32"))]
    fn holds_outside_changes(&self) -> bool;

    /// Tells that a document the product opened from its own (a linked document) cannot be
    /// read, over what is shown, which stays.
    #[cfg(not(target_arch = "wasm32"))]
    fn linked_refused(&mut self, name: String, error: &DocError);

    /// Opens the product's linked document at `path`, at its page `page` (from 1), once its
    /// question was answered.
    #[cfg(not(target_arch = "wasm32"))]
    fn open_linked(&mut self, path: PathBuf, page: Option<u32>, unlocking: Unlocking);

    /// Runs `command`, which the app does not run itself, and says whether it ran.
    fn run_command(&mut self, ctx: &Context, command: Command<Self::Command>) -> bool;

    /// Whether the product shows the document in place of the window's bars and panes, in a
    /// view of its own.
    fn full_screen(&self) -> bool;

    /// Whether Escape closes an open menu before it gives a command.
    fn escape_closes_popups(&self) -> bool;

    /// The keys of `events` the product reads before the command table, by index; `typing`
    /// says a text field has the keyboard.
    fn keys_first(&mut self, ctx: &Context, events: &[Event], typing: bool) -> Vec<usize>;

    /// The sections of the settings page above the menu's separator, in the menu's order.
    fn settings_sections(&self) -> &'static [Section];

    /// Draws the rows of the product's own settings `section`, adding what they changed to
    /// `intents`.
    fn product_settings_rows(&self, ui: &mut Ui, section: Section, intents: &mut Vec<Intent>);

    /// Writes what a settings row changed into the product's settings.
    fn apply_settings_intent(&mut self, intent: Intent);

    /// Does what a button of the export's bar asks: show, open or export the file again.
    #[cfg(not(target_arch = "wasm32"))]
    fn export_bar_action(&mut self, action: ExportBarAction, ctx: &Context);

    /// Adds the product's bars to `bars`, in their order.
    fn product_bars(&self, bars: &mut Vec<(Source, Bar<BarCommand>)>);

    /// Closes the product's bar from `source`.
    fn product_bar_closed(&mut self, source: Source);

    /// Draws the product's dialog open over the window, and acts on what the user did with it.
    fn show_product_dialogs(&mut self, ctx: &Context);

    /// Draws the document in the product's view shown.
    fn show_document(&mut self, ui: &mut Ui);

    /// Draws the document without the window's frame, as a page embedding the app asks.
    fn show_without_frame(&mut self, ui: &mut Ui);

    /// Ends the document's frame: the pictures drawn ahead and those a host asked for.
    fn end_document_frame(&mut self, ctx: &Context);

    /// Draws the product's download dialog while it is open.
    fn show_product_download(&mut self, ctx: &Context);

    /// Places the product's other windows.
    fn place_product_windows(&mut self, ui: &Ui);

    /// Reads which fonts the document shown asked for and which answered it.
    fn refresh_font_report(&mut self);

    /// Moves what the product plays to this frame's time.
    fn frame_tick(&mut self, ctx: &Context);

    /// Names the session a package read from memory opened by the file name `file`.
    fn name_built_package(&mut self, session: &mut Session, file: &str);

    /// Shows the page `index` of the document shown, kept within it.
    fn show_page(&mut self, index: usize);

    /// How many pages the document shown has.
    fn page_count(&self) -> usize;

    /// The refusal of a document whose build failed with `error`.
    fn unreadable_document(&self, error: &DocError) -> OpenRefusal;

    /// Whether the page shown was still being drawn at its last frame.
    fn page_still_drawing(&self) -> bool;

    /// Follows a build of the pages wanted so far that replaced the one shown; `completed` says
    /// the rest of the document is built too.
    fn pages_jumped(&mut self, completed: bool);

    /// Follows the end of the rest of the document's build.
    fn build_completed(&mut self);

    /// Opens the product's find bar with the keyboard in its field (「찾기」).
    fn find_asked(&mut self);

    /// The scale the page is drawn at fitted to its area in the last frame; `None` before it
    /// was first drawn fitted.
    fn fitted_scale(&self) -> Option<f32>;

    /// Draws the product's sheet of keyboard shortcuts in `ui`; answers whether it asked to go
    /// back to the view it covers.
    fn show_shortcuts(&mut self, ui: &mut Ui) -> bool;

    /// Takes the steps of an open that builds the document's pages one at a time.
    fn step_document(&mut self, ctx: &Context);

    /// Takes what the product's own documents (linked documents) reported since the last frame.
    fn follow_product(&mut self, ctx: &Context);

    /// The zoom the document is shown at.
    fn document_zoom(&self) -> Zoom;

    /// Shows the document at `zoom` and keeps it as the product's settings ask.
    fn zoom_document(&mut self, zoom: Zoom);

    /// How the window's title bar stands for the view shown.
    fn title_view(&self) -> TitleView;

    /// The name of a document the product shows over the one opened (a linked document).
    fn name_on_top(&self) -> Option<String>;

    /// Whether a key gives `command` in the view shown.
    fn key_gives(&self, command: Command<Self::Command>) -> bool;
}
