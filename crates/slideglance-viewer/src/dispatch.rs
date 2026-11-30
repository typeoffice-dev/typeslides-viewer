//! The commands run: whether each is enabled in the viewer's state ([`Viewer::enabled`]),
//! the one place that runs them ([`Viewer::run`]), the keyboard read against the command
//! table, and the command buttons the bars place.
//!
//! Enablement reads the view, whether a page is open, the deck's slide count and whether the
//! last search hit: values the viewer holds, read in constant time, so the bars and the menu
//! bar can ask for every command each frame and a writer's edit adds nothing per slide.

use egui::{Context, Event, Key, Modifiers, Popup, Ui, ViewportCommand};
use typecore_canvas::{ZOOM_STEPS, Zoom};
use typecore_l10n::Key as TextKey;

use crate::App;
use crate::commands::{Command, Need, Notation, shortcut_text};
use crate::commands::{ViewerCommand, ViewerCommands};
use crate::components::{CommandButton, Place};
use crate::fonts_ui::FontsUiCore;
use crate::hooks::AppHooks;
use crate::normal::{ListPlace, Placement};
#[cfg(not(target_arch = "wasm32"))]
use crate::opening::OpeningCore;
use crate::refusal::OpenAgain;
use crate::settings::{OpenView, Section};
use crate::{View, Viewer};
use slideglance_panels::show::Bar;
use slideglance_panels::show::strokes::Tool;
use typecore_commands::Command as SharedCommand;
use typecore_commands::CoreCommand;
use typecore_commands::{Chord, Input};

/// The drawing commands whose keys only a show reads: in the normal view ⌘A is the find field's
/// and a plain E is one key press from clearing a slide's ink (viewer.md 「기본 보기에서 그리기」).
pub(crate) const SHOW_ONLY_KEYS: [Command; 3] = [
    Command::Product(ViewerCommand::Pen),
    Command::Product(ViewerCommand::PenOff),
    Command::Product(ViewerCommand::ClearInk),
];

/// An information page drawn over the whole window in place of the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    /// The keyboard shortcuts.
    Shortcuts,
    /// The settings page at a section.
    Settings(Section),
    /// The open-source license list, below the about section.
    Licenses,
}

/// What 「열기」 asked the app to let its user choose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenRequest {
    /// A presentation folder or a PPTX file: 「열기」 from the bars, ⌘O, the menu bar or the
    /// start page.
    Any,
    /// What the button of a refusal's error bar names: 「다른 폴더 열기…」 or 「다른 파일
    /// 열기…」. An app whose dialog chooses folders and files alike shows it as for
    /// [`OpenRequest::Any`].
    Again(OpenAgain),
}

impl Viewer {
    /// The keys the presentation reads before the command table: a show's digits, blank
    /// screens and Escape over a tool, or the normal view's drawing keys.
    pub(crate) fn presentation_keys(
        &mut self,
        ctx: &Context,
        events: &[Event],
        typing: bool,
    ) -> Vec<usize> {
        match self.slides.view.is_show() {
            true => self.show_keys(ctx, events),
            false if !typing => self.draw_keys(events),
            false => Vec::new(),
        }
    }

    /// Whether the presentation lets `command` run now, a press on a trigger shape under way
    /// (`trigger`) or not: its views and the state it needs.
    pub(crate) fn presentation_enabled(&self, command: Command, trigger: bool) -> bool {
        let spec = command.spec();
        let when = spec.product.when;
        if !when.views.contains(&self.slides.view) {
            return false;
        }
        let needed = match when.needs {
            Need::Nothing => true,
            Need::Slides => self.slide_count() > 0,
            Need::Hits => !self.slides.deck_view.find.hits().is_empty(),
            Need::Opener => self.app.open_answered,
            Need::Recent => self.has_recent(),
            Need::NewWindow | Need::OtherWindow | Need::RecentWindow => {
                self.window_need(when.needs)
            }
            Need::About => self.app.about.is_some(),
            Need::Package => self.holds_package(),
            Need::Trigger => trigger,
            // A text field with the keyboard copies its own selection.
            Need::Selection => {
                (self.has_selection()
                    || (command == Command::Core(CoreCommand::Copy)
                        && !self.slides.ink.picks.picked.is_empty()))
                    && !(command == Command::Core(CoreCommand::Copy) && self.app.typing)
            }
            Need::ShownSlide => self.targets_hold(false),
            Need::HiddenSlide => self.targets_hold(true),
            Need::Comments => !self.slides.deck_view.comments.threads.is_empty(),
            Need::Drawer => {
                self.slide_count() > 0 && Placement::of(self.form()).list == ListPlace::Drawer
            }
            Need::Presenter => self.presenter_need(command),
            Need::Drawable => {
                self.slide_count() > 0 && !(self.slides.view == View::Normal && self.form().phone)
            }
            Need::Draw => {
                self.slide_count() > 0
                    && (self.slides.view != View::Normal
                        || (self.bar_open(Bar::Ink) && !self.form().phone))
            }
            Need::Ink => self.has_ink(),
            Need::Media => self.has_media(),
            Need::InkPicked => !self.slides.ink.picks.picked.is_empty(),
            Need::InkUndo => {
                self.slides.ink.can_undo() || self.holds_strokes().is_some_and(|t| t.ink.can_undo())
            }
            Need::InkClip => !self.slides.ink.clipboard.is_empty(),
            Need::Ruler => self.show_ink().is_some_and(|t| t.ruler.is_some()),
            Need::InkReplay => self.can_replay_ink(),
            Need::InkRedo => {
                self.slides.ink.can_redo() || self.holds_strokes().is_some_and(|t| t.ink.can_redo())
            }
            Need::Absent => false,
        };
        // One PDF export runs at a time.
        #[cfg(not(target_arch = "wasm32"))]
        if command == Command::Core(CoreCommand::ExportPdf) {
            return needed && self.pdf_export_available();
        }
        needed
    }

    /// Whether the presentation's `command` is on: the view shown for a view's command; every
    /// other command is off.
    pub(crate) fn presentation_checked(&self, command: Command) -> bool {
        match command {
            Command::Product(ViewerCommand::Normal) => self.slides.view == View::Normal,
            Command::Product(ViewerCommand::Sorter) => self.slides.view == View::Sorter,
            Command::Product(ViewerCommand::Reading) => self.slides.view == View::Reading,
            Command::Product(ViewerCommand::ShowHidden) => self.slides.settings.show_hidden,
            Command::Product(ViewerCommand::Notes) => {
                self.slides.view == View::Normal && self.notes_open_here()
            }
            Command::Product(ViewerCommand::SlideList) => self.slides.drawer_open,
            Command::Product(ViewerCommand::Comments) => {
                self.slides.deck_view.comments.open
                    && !self.slides.deck_view.comments.threads.is_empty()
            }
            Command::Product(ViewerCommand::Animations) => {
                self.slides.view == View::Normal && self.slides.animations.open
            }
            Command::Product(ViewerCommand::Pen)
            | Command::Product(ViewerCommand::Highlighter)
            | Command::Product(ViewerCommand::Eraser)
            | Command::Product(ViewerCommand::Laser)
            | Command::Product(ViewerCommand::SlideZoom)
            | Command::Product(ViewerCommand::AllSlides)
            | Command::Product(ViewerCommand::BlackScreen)
            | Command::Product(ViewerCommand::WhiteScreen)
            | Command::Product(ViewerCommand::InkSelect)
            | Command::Product(ViewerCommand::ShapeRecognition)
            | Command::Product(ViewerCommand::Pencil)
            | Command::Product(ViewerCommand::Ruler)
            | Command::Product(ViewerCommand::SegmentEraser)
            | Command::Product(ViewerCommand::StraightLine) => self.tool_on(command),
            Command::Product(ViewerCommand::InkBar) => {
                matches!(
                    self.slides.view,
                    View::Normal | View::Show | View::Presenter
                ) && self.bar_open(Bar::Ink)
            }
            Command::Product(ViewerCommand::ToolsBar) => {
                self.slides.view.is_show() && self.bar_open(Bar::Controls)
            }
            Command::Product(ViewerCommand::ViewBar) => {
                self.slides.view == View::Normal && self.bar_open(Bar::View)
            }
            Command::Product(ViewerCommand::Draw) => {
                self.slides.view == View::Normal
                    && self.slides.drawing.ink.tools.tool != Tool::Arrow
            }
            Command::Product(ViewerCommand::PartEraser) => match self.slides.view {
                View::Normal if !self.bar_open(Bar::Ink) => self.slides.ink.erasing,
                _ => self.tool_on(command),
            },
            _ => false,
        }
    }

    /// Runs the presentation's part of `command`: every command but those the app runs
    /// itself.
    pub(crate) fn run_presentation(&mut self, ctx: &Context, command: Command) -> bool {
        match command {
            // The app runs these itself.
            Command::Core(
                CoreCommand::Find
                | CoreCommand::Options
                | CoreCommand::About
                | CoreCommand::Close
                | CoreCommand::Open
                | CoreCommand::OpenRecent,
            ) => return false,
            // The viewer gives these shared commands no row: no input or menu issues them.
            Command::Core(
                CoreCommand::Undo
                | CoreCommand::Redo
                | CoreCommand::Cut
                | CoreCommand::Paste
                | CoreCommand::CommandSearch
                | CoreCommand::New
                | CoreCommand::Save
                | CoreCommand::SaveAs,
            ) => {}
            #[cfg(not(target_arch = "wasm32"))]
            Command::Core(CoreCommand::ExportPdf) => self.begin_pdf_export(),
            #[cfg(target_arch = "wasm32")]
            Command::Core(CoreCommand::ExportPdf) => self.begin_download(),
            Command::Product(ViewerCommand::ExportPptx) => self.begin_pptx_export(),
            Command::Core(CoreCommand::NextResult) => self.next_hit(true),
            Command::Core(CoreCommand::PreviousResult) => self.next_hit(false),
            Command::Product(ViewerCommand::Shortcuts) => self.open_page(Page::Shortcuts),
            Command::Product(ViewerCommand::Normal) => self.set_view(View::Normal),
            Command::Product(ViewerCommand::Sorter) => self.set_view(View::Sorter),
            Command::Product(ViewerCommand::Reading) => self.set_view(View::Reading),
            Command::Core(CoreCommand::ZoomIn) | Command::Core(CoreCommand::ZoomOut) => {
                let zoom = Zoom::step(
                    self.shown_scale(),
                    command == Command::Core(CoreCommand::ZoomIn),
                );
                self.zoom_presentation(zoom);
            }
            Command::Core(CoreCommand::ZoomFit) => self.zoom_presentation(Zoom::Fit),
            Command::Product(ViewerCommand::NextSlide) => {
                self.go_to(self.slides.deck_view.slide + 1)
            }
            Command::Product(ViewerCommand::PreviousSlide) => {
                self.go_to(self.slides.deck_view.slide.saturating_sub(1))
            }
            Command::Product(ViewerCommand::FirstSlide)
            | Command::Product(ViewerCommand::LastSlide) => {
                let last = command == Command::Product(ViewerCommand::LastSlide);
                match self.slides.view.is_show() {
                    true => self.step_to_end(last),
                    false => self.go_to(if last { usize::MAX } else { 0 }),
                }
            }
            Command::Product(ViewerCommand::FromStart) => {
                self.go_to(0);
                self.start_show();
            }
            Command::Product(ViewerCommand::FromCurrent) => self.start_show(),
            Command::Product(ViewerCommand::Presenter) => self.set_view(View::Presenter),
            Command::Product(ViewerCommand::Next) => self.advance(true),
            Command::Product(ViewerCommand::PlayTrigger) => return self.play_trigger(),
            Command::Product(ViewerCommand::MediaPlayPause)
            | Command::Product(ViewerCommand::MediaStop)
            | Command::Product(ViewerCommand::MediaSeekForward)
            | Command::Product(ViewerCommand::MediaSeekBack)
            | Command::Product(ViewerCommand::MediaNextBookmark)
            | Command::Product(ViewerCommand::MediaPreviousBookmark)
            | Command::Product(ViewerCommand::MediaVolumeUp)
            | Command::Product(ViewerCommand::MediaVolumeDown)
            | Command::Product(ViewerCommand::MediaMute) => return self.media_command(command),
            Command::Product(ViewerCommand::Previous) => self.advance(false),
            Command::Product(ViewerCommand::EndShow) => self.end_show(),
            Command::Product(ViewerCommand::HideSlide) => self.set_slides_hidden(true),
            Command::Product(ViewerCommand::UnhideSlide) => self.set_slides_hidden(false),
            Command::Product(ViewerCommand::ShowHidden) => {
                let shown = !self.slides.settings.show_hidden;
                self.change_settings(|s| s.show_hidden = shown);
            }
            Command::Core(CoreCommand::Copy)
            | Command::Product(ViewerCommand::CopyText)
            | Command::Product(ViewerCommand::CopyLocation)
            | Command::Product(ViewerCommand::CopySlideLocation) => {
                return self.copy(ctx, command);
            }
            Command::Product(ViewerCommand::PasteLocation) => {
                let Some(text) = self.app.pasted.clone() else {
                    return false;
                };
                return self.paste_location(&text);
            }
            #[cfg(not(target_arch = "wasm32"))]
            Command::Product(ViewerCommand::OpenInNewWindow) => self.open_recent_in_new_window(0),
            #[cfg(not(target_arch = "wasm32"))]
            Command::Core(CoreCommand::NewWindow) => self.request_new_window(),
            #[cfg(not(target_arch = "wasm32"))]
            Command::Core(CoreCommand::NextWindow) => self.request_next_window(),
            // Desktop only: never enabled in the browser.
            #[cfg(target_arch = "wasm32")]
            Command::Product(ViewerCommand::OpenInNewWindow)
            | Command::Core(CoreCommand::NewWindow)
            | Command::Core(CoreCommand::NextWindow) => return false,
            Command::Product(ViewerCommand::Notes) => self.toggle_notes(),
            Command::Product(ViewerCommand::SlideList) => {
                self.slides.drawer_open = !self.slides.drawer_open
            }
            Command::Product(ViewerCommand::Comments) => {
                self.slides.deck_view.comments.open = !self.slides.deck_view.comments.open
            }
            Command::Product(ViewerCommand::Animations) => {
                self.slides.animations.open = !self.slides.animations.open
            }
            Command::Product(ViewerCommand::GoToNumber)
            | Command::Product(ViewerCommand::AllSlides)
            | Command::Product(ViewerCommand::BlackScreen)
            | Command::Product(ViewerCommand::WhiteScreen)
            | Command::Product(ViewerCommand::Pen)
            | Command::Product(ViewerCommand::PenOff)
            | Command::Product(ViewerCommand::Highlighter)
            | Command::Product(ViewerCommand::Eraser)
            | Command::Product(ViewerCommand::ClearInk)
            | Command::Product(ViewerCommand::Laser)
            | Command::Product(ViewerCommand::SlideZoom)
            | Command::Product(ViewerCommand::MoreOptions)
            | Command::Product(ViewerCommand::InkSelect)
            | Command::Product(ViewerCommand::ShapeRecognition)
            | Command::Product(ViewerCommand::Pencil)
            | Command::Product(ViewerCommand::Ruler)
            | Command::Product(ViewerCommand::SegmentEraser)
            | Command::Product(ViewerCommand::StraightLine) => {
                return match self.slides.view {
                    View::Normal => self.run_draw_tool(command),
                    _ => self.run_show_tool(command),
                };
            }
            Command::Product(ViewerCommand::RulerTurnLeft)
            | Command::Product(ViewerCommand::RulerTurnRight) => {
                return self.turn_ruler(
                    ctx,
                    command == Command::Product(ViewerCommand::RulerTurnRight),
                );
            }
            Command::Product(ViewerCommand::InkBar) => self.toggle_bar(Bar::Ink),
            Command::Product(ViewerCommand::ViewBar) => self.toggle_bar(Bar::View),
            Command::Product(ViewerCommand::Draw) => return self.run_draw(),
            Command::Product(ViewerCommand::InkReplay) => return self.replay_ink(ctx),
            Command::Product(ViewerCommand::CopyInk) => return self.copy_picked_ink(ctx),
            Command::Product(ViewerCommand::PasteInk) => return self.paste_ink(),
            Command::Product(ViewerCommand::ToolsBar) => self.toggle_bar(Bar::Controls),
            Command::Product(ViewerCommand::PartEraser) => match self.slides.view {
                View::Normal if self.bar_open(Bar::Ink) => return self.run_draw_tool(command),
                View::Normal => self.slides.ink.erasing = !self.slides.ink.erasing,
                _ => return self.run_show_tool(command),
            },
            Command::Product(ViewerCommand::DeleteInk) => return self.delete_picked_ink(),
            Command::Product(ViewerCommand::UndoInk) => return self.undo_ink(),
            Command::Product(ViewerCommand::RedoInk) => return self.redo_ink(),
            Command::Product(ViewerCommand::HidePresenter)
            | Command::Product(ViewerCommand::ShowPresenter)
            | Command::Product(ViewerCommand::SwapDisplays)
            | Command::Product(ViewerCommand::UseSlideShow)
            | Command::Product(ViewerCommand::PauseTimer)
            | Command::Product(ViewerCommand::ResumeTimer)
            | Command::Product(ViewerCommand::RestartTimer)
            | Command::Product(ViewerCommand::NotesLarger)
            | Command::Product(ViewerCommand::NotesSmaller) => {
                let now = ctx.input(|i| i.time);
                self.presenter_command(command, now);
            }
        }
        true
    }

    /// A replay under way ends with the next thing asked of the window, which is not done.
    pub(crate) fn end_replay_for(&mut self, ctx: &Context, command: Command) -> bool {
        if self.slides.replay.is_some() && command != Command::Product(ViewerCommand::InkReplay) {
            self.slides.replay = None;
            ctx.request_repaint();
            return true;
        }
        false
    }

    /// Whether `command` waits for the font groups the presentation needs: a show and a PDF
    /// export ask first while they were not fetched (viewer.md 「글꼴」 쇼나 PDF 앞의 확인).
    pub(crate) fn waits_for_fonts_here(command: Command) -> bool {
        matches!(
            command,
            Command::Product(ViewerCommand::FromStart)
                | Command::Product(ViewerCommand::FromCurrent)
                | Command::Product(ViewerCommand::Presenter)
                | Command::Core(CoreCommand::ExportPdf)
        )
    }

    /// Draws the button of `command` at `place` (on the dark tools when `dark`), under `label`
    /// or its own name, on when the command is on and disabled when it does not run, its keys
    /// shown on hover, and says whether it was pressed; the bar runs the command pressed
    /// through [`Viewer::run`].
    pub(crate) fn draw_command(
        &self,
        ui: &mut Ui,
        place: Place,
        command: Command,
        label: Option<TextKey>,
        dark: bool,
    ) -> bool {
        let spec = command.spec();
        let text = self.app.l10n.text(label.unwrap_or(spec.label));
        let button = CommandButton::new(&self.app.look, place, command.icon(), text)
            .on(self.checked(command))
            .enabled(self.enabled(command))
            .dark(dark)
            .keys(shortcut_text(
                &self.app.l10n,
                command,
                Notation::of(ui.ctx()),
            ));
        ui.add(button).clicked()
    }

    /// Shows the normal view's slide at `zoom` and keeps it as the one a presentation opens at
    /// under 「마지막 배율」.
    pub(crate) fn zoom_presentation(&mut self, zoom: Zoom) {
        self.slides.deck_view.canvas.zoom = zoom;
        self.remember_zoom();
    }

    fn remember_zoom(&mut self) {
        let last = match self.slides.deck_view.canvas.zoom {
            Zoom::Scale(scale) => Some(scale),
            Zoom::Fit => None,
        };
        if self.slides.settings.last_zoom != last {
            self.change_settings(|s| s.last_zoom = last);
        }
    }

    /// Keeps the normal view or the sorter as the view a presentation opens in under
    /// 「마지막으로 쓴 보기」.
    pub(crate) fn remember_view(&mut self) {
        let last = match self.slides.view {
            View::Normal => OpenView::Normal,
            View::Sorter => OpenView::Sorter,
            View::Reading | View::Show | View::Presenter => return,
        };
        if self.slides.settings.last_view != last {
            self.change_settings(|s| s.last_view = last);
        }
    }
}

/// The app's command entry points: whether a command runs, whether it is on, the keys the page
/// claims, and the one place that runs a command.
pub trait DispatchCore: AppHooks {
    /// Whether `command` runs now: the app built for this platform has it, no page covers the
    /// document unless it runs over pages, and the product lets it run. A command whose
    /// behaviour the app does not carry is never enabled.
    #[must_use]
    fn enabled(&self, command: SharedCommand<Self::Command>) -> bool {
        self.enabled_with(command, self.trigger_pressed())
    }

    /// Whether `command` runs now, a press on a trigger under way (`trigger`) or not.
    fn enabled_with(&self, command: SharedCommand<Self::Command>, trigger: bool) -> bool {
        let app = self.app();
        if app.completing.is_some()
            || (app.frame.on && self.frame_runs(command))
            || !self.command_spec(command).on_this_platform()
            || (app.page.is_some() && !self.runs_over_pages(command))
        {
            return false;
        }
        self.command_enabled(command, trigger)
    }

    /// Whether `command` is on while a document is open; every command is off before.
    #[must_use]
    fn checked(&self, command: SharedCommand<Self::Command>) -> bool {
        self.app().shown.is_some() && self.command_checked(command)
    }

    /// Whether `key` pressed with `modifiers` gives a command that runs now through a chord
    /// with ⌘ (Ctrl) or ⌥ (Alt). A page claims such a key from the browser, whose own action
    /// for it (find in page, switch tab, zoom the page, focus the address bar) would otherwise
    /// run beside the command; a key no running command takes is left to the browser, and so
    /// are the keys without those modifiers, which type text into a field.
    #[must_use]
    fn claims_key(&self, key: Key, modifiers: Modifiers) -> bool {
        self.claimed_chords()
            .iter()
            .any(|c| c.matches(key, modifiers))
    }

    /// The chords [`DispatchCore::claims_key`] claims now: the ⌘ (Ctrl) and ⌥ (Alt) chords of the
    /// commands that run. A page reads them once a frame and answers the browser's key events
    /// from them between frames.
    #[must_use]
    fn claimed_chords(&self) -> Vec<Chord> {
        self.command_rows()
            .iter()
            .filter(|spec| spec.on_this_platform() && self.enabled(spec.command))
            .flat_map(|spec| spec.chords().filter(|c| c.command || c.alt).copied())
            .collect()
    }

    /// The enabled command a press `input` gives, the first in table order.
    fn for_input(&self, input: Input) -> Option<SharedCommand<Self::Command>> {
        self.command_rows()
            .iter()
            .filter(|s| s.on_this_platform() && s.inputs.contains(&input))
            .map(|s| s.command)
            .find(|c| self.enabled(*c))
    }

    /// Runs 「최근 사용한 파일 열기」 on the recent entry `index` (the menu bar's submenu rows;
    /// the command itself opens the most recent, `0`) if the command is enabled, and says
    /// whether it ran.
    fn run_recent(&mut self, index: usize) -> bool {
        if !self.enabled(SharedCommand::Core(CoreCommand::OpenRecent)) {
            return false;
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.open_recent(index);
        #[cfg(target_arch = "wasm32")]
        let _ = index;
        true
    }

    /// The command whose identifier is `id`.
    fn command_of(&self, id: &str) -> Option<SharedCommand<Self::Command>> {
        self.command_rows()
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.command)
    }

    /// Runs `command` if it is enabled, and says whether it ran. Every entry point (the bars,
    /// the keyboard, the pointer in a show and the menu bar) runs a command only through this.
    fn run(&mut self, ctx: &Context, command: SharedCommand<Self::Command>) -> bool {
        if !self.enabled(command) {
            return false;
        }
        if self.interrupt(ctx, command)
            || (self.waits_for_fonts(command) && self.ask_fonts_before(command))
        {
            return true;
        }
        match command {
            SharedCommand::Core(CoreCommand::Find) => {
                self.app_mut().find_focus = true;
                // The phone opens its find bar in the toolbar's place (read where the form is).
                self.app_mut().find_bar = true;
            }
            SharedCommand::Core(CoreCommand::Options) => {
                // Opened in the narrow layout, the settings show their menu first; a wider
                // window shows the menu beside the page whatever this says.
                self.app_mut().settings_menu_page = true;
                self.app_mut().open_page(Page::Settings(Section::General));
            }
            SharedCommand::Core(CoreCommand::About) => {
                self.app_mut().open_page(Page::Settings(Section::About))
            }
            SharedCommand::Core(CoreCommand::Close) => {
                ctx.send_viewport_cmd(ViewportCommand::Close)
            }
            SharedCommand::Core(CoreCommand::Open) => {
                self.app_mut().request_open();
                // The app shows its dialog outside the frame: the next one takes the request.
                ctx.request_repaint();
            }
            SharedCommand::Core(CoreCommand::OpenRecent) => return self.run_recent(0),
            _ => return self.run_command(ctx, command),
        }
        true
    }

    /// The enabled command `key` with `modifiers` gives, the first in table order.
    fn for_key(&self, key: Key, modifiers: Modifiers) -> Option<SharedCommand<Self::Command>> {
        self.command_rows()
            .iter()
            .filter(|s| s.on_this_platform() && s.chords().any(|c| c.matches(key, modifiers)))
            .map(|s| s.command)
            .filter(|c| self.key_gives(*c))
            .find(|c| self.enabled(*c))
    }

    /// The keyboard of this frame, read against the command table before anything else
    /// reads it: each key that gives an enabled command runs it and is taken from the input,
    /// so no widget handles it again; the others are left to the views (the sorter's arrows)
    /// and the widgets. While a text field has the keyboard, only keys held with ⌘ (Ctrl) or
    /// ⌥ (Alt) give commands. Escape closes an open page first. A dialog open takes the
    /// keyboard: no key gives a command behind it, so Escape closes it rather than the show.
    fn keyboard(&mut self, ui: &Ui) {
        if self.app().hosts.dialogs.current().is_some() {
            return;
        }
        let ctx = ui.ctx().clone();
        // A list a dropdown of the page has open takes the key first: it closes the list.
        if self.app().page.is_some()
            && !Popup::is_any_open(&ctx)
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.app_mut().close_page();
            return;
        }
        // A text field with the keyboard types every plain key. Any other control the keyboard
        // or a press focused (a button, a list row) takes only the keys that press it, Space
        // and Return, outside a show, whose screen holds no such control.
        let typing = ctx.text_edit_focused();
        let control = !typing && !self.full_screen() && ctx.memory(|m| m.focused().is_some());
        self.app_mut().typing = typing;
        // A menu of the show tools open takes Escape: it closes the menu, not the show; the
        // normal view's bar menus close the same way, not turning the drawing tool off.
        if self.escape_closes_popups()
            && Popup::is_any_open(&ctx)
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            Popup::close_all(&ctx);
            return;
        }
        let events = ui.input(|i| i.events.clone());
        // The product reads its own keys first.
        let mut taken = self.keys_first(&ctx, &events, typing);
        for (index, event) in events.iter().enumerate() {
            if taken.contains(&index) {
                continue;
            }
            // ⌘C comes as the platform's copy event, inside the browser's own copy event on
            // the web, where only then may the page write the clipboard; a text field with the
            // keyboard copies its own selection.
            if *event == Event::Copy {
                if !typing
                    && let Some(command) = self.for_input(Input::Copy)
                    && self.run(&ctx, command)
                {
                    taken.push(index);
                }
                continue;
            }
            // ⌘V comes as the platform's paste event with the clipboard's text, inside the
            // browser's own paste event on the web; a text field with the keyboard pastes it.
            if let Event::Paste(text) = event {
                if !typing && let Some(command) = self.for_input(Input::Paste) {
                    self.app_mut().pasted = Some(text.clone());
                    self.run(&ctx, command);
                    self.app_mut().pasted = None;
                    taken.push(index);
                }
                continue;
            }
            let Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            else {
                continue;
            };
            if typing && !modifiers.command && !modifiers.alt {
                continue;
            }
            if control && modifiers.is_none() && matches!(key, Key::Space | Key::Enter) {
                continue;
            }
            if let Some(command) = self.for_key(*key, *modifiers) {
                self.run(&ctx, command);
                taken.push(index);
            }
        }
        if !taken.is_empty() {
            ui.input_mut(|i| {
                let mut index = 0;
                i.events.retain(|_| {
                    let keep = !taken.contains(&index);
                    index += 1;
                    keep
                });
            });
        }
    }

    /// The scale the slide is shown at in the normal view: the zoom's, or the fitted scale of
    /// the last frame; 100 % before the slide was first drawn fitted.
    fn shown_scale(&self) -> f32 {
        match self.document_zoom() {
            Zoom::Scale(scale) => scale,
            Zoom::Fit => self.app().fitted.unwrap_or(1.0),
        }
    }

    /// Shows the slide at the zoom step `scale` the status bar's slider was dragged to, when
    /// 「확대」 runs: the slider is that command's control.
    fn zoom_to(&mut self, scale: f32) -> bool {
        if !self.enabled(SharedCommand::Core(CoreCommand::ZoomIn)) {
            return false;
        }
        self.zoom_document(Zoom::Scale(scale));
        true
    }

    /// Keeps the normal view's zoom as the one a presentation opens at under 「마지막 배율」.
    /// Shows the slide of the normal view at `scale` (screen points per slide pixel, kept within
    /// the zoom steps' ends), or fitted to the area for `None`; what the zoom commands set.
    fn set_zoom(&mut self, scale: Option<f32>) {
        let zoom = match scale {
            Some(scale) if scale.is_finite() => {
                let (first, last) = (ZOOM_STEPS[0], ZOOM_STEPS[ZOOM_STEPS.len() - 1]);
                Zoom::Scale(scale.clamp(first, last))
            }
            _ => Zoom::Fit,
        };
        self.zoom_document(zoom);
    }
}

impl<H: AppHooks + ?Sized> DispatchCore for H {}

impl App {
    /// Whether a need of the window commands is met; the web viewer opens no windows.
    fn window_need(&self, need: Need) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return match need {
            Need::NewWindow => self.can_open_new_window(),
            Need::OtherWindow => self.has_other_window(),
            Need::RecentWindow => self.can_open_recent_in_new_window(),
            _ => false,
        };
        #[cfg(target_arch = "wasm32")]
        {
            let _ = need;
            false
        }
    }

    /// Whether the recent list holds an entry; the web viewer keeps none.
    fn has_recent(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return !self.recent().entries().is_empty();
        #[cfg(target_arch = "wasm32")]
        false
    }

    /// Says that the app answers 「열기」 ([`App::take_open_request`]) with a way to choose a
    /// presentation; until it does, 「열기」 is disabled.
    pub fn answer_open(&mut self) {
        self.open_answered = true;
    }

    /// Says whether the app's way to choose a presentation takes presentation folders as well
    /// as PPTX files; a browser that picks no folders (iPadOS) takes files only, and what the
    /// viewer says of choosing names files only.
    pub fn offer_folders(&mut self, offered: bool) {
        self.folders = offered;
    }

    /// Whether the app's way to choose a presentation takes presentation folders: never on a
    /// phone, which opens PPTX files only (viewer.md 「휴대폰의 제약」).
    #[must_use]
    pub fn offers_folders(&self) -> bool {
        self.folders && !self.form().phone
    }

    /// Asks the app to show its open dialog: what 「열기」 does, wherever it is given (⌘O, the
    /// toolbar, the menu bar, the web page's open button). The app answers it with what it
    /// has: the desktop its open dialog, the web page its menu of the browser's folder and
    /// file pickers.
    pub fn request_open(&mut self) {
        self.open_requested = Some(OpenRequest::Any);
    }

    /// Whether the open dialog was asked for since the last call; the app shows it then.
    pub fn take_open_request(&mut self) -> bool {
        self.take_open().is_some()
    }

    /// What the open dialog was asked for with since the last call, if it was.
    pub fn take_open(&mut self) -> Option<OpenRequest> {
        self.open_requested.take()
    }

    /// Draws `page` over the view, in place of the page already over it: what the commands
    /// 「설정」, 「SlideGlance Viewer 정보」 and 「키보드 바로 가기」 do, and what a link to a
    /// section of the settings does (「설정에서 끄기」 opens 글꼴).
    pub fn open_page(&mut self, page: Page) {
        if self.page != Some(page) {
            self.version_copied = false;
        }
        self.page = Some(page);
    }

    /// The page drawn over the view, if one is open.
    #[must_use]
    pub fn page(&self) -> Option<Page> {
        self.page
    }
}
