//! The presentation's part of `dispatch`.

use crate::commands::{Command, Need, Notation, shortcut_text};
use crate::commands::{ViewerCommand, ViewerCommands};
use crate::components::CommandButton;
use crate::components::Place;
use crate::settings::OpenView;
use crate::{View, Viewer};
use egui::{Context, Event, Ui};
use typecore_app::dispatch::DispatchCore;
use typecore_app::dispatch::Page;
use typecore_app::normal::ListPlace;
use typecore_app::normal::Placement;
use typecore_canvas::Zoom;
use typecore_commands::CoreCommand;
use typecore_l10n::Key as TextKey;
use typeslides_panels::show::Bar;
use typeslides_panels::show::strokes::Tool;
use typeslides_panels::tokens::slides::FIT_MARGIN;

/// The drawing commands whose keys only a show reads: in the normal view ⌘A is the find field's
/// and a plain E is one key press from clearing a slide's ink (viewer.md 「기본 보기에서 그리기」).
pub(crate) const SHOW_ONLY_KEYS: [Command; 3] = [
    Command::Product(ViewerCommand::Pen),
    Command::Product(ViewerCommand::PenOff),
    Command::Product(ViewerCommand::ClearInk),
];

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
            Need::Slides => self.slide_count() > 0 || self.show_can_wait(command),
            Need::Hits => !self.slides.deck_view.find.hits().is_empty(),
            Need::Opener => self.app.open_answered(),
            Need::Recent => self.has_recent(),
            Need::NewWindow | Need::OtherWindow | Need::RecentWindow => {
                self.window_need(when.needs)
            }
            Need::About => self.app.about().is_some(),
            Need::Package => self.holds_package(),
            Need::Trigger => trigger,
            // A text field with the keyboard copies its own selection.
            Need::Selection => {
                (self.has_selection()
                    || (command == Command::Core(CoreCommand::Copy)
                        && !self.slides.ink.picks.picked.is_empty()))
                    && !(command == Command::Core(CoreCommand::Copy) && self.app.typing())
            }
            Need::ShownSlide => self.targets_hold(false),
            Need::HiddenSlide => self.targets_hold(true),
            Need::Comments => !self.slides.deck_view.comments.threads.is_empty(),
            Need::Drawer => {
                self.slide_count() > 0
                    && Placement::of(self.form(), FIT_MARGIN).list == ListPlace::Drawer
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
            Need::InkClip => self.slides.ink.saved.has_clip(),
            Need::Ruler => self.show_ink().is_some_and(|t| t.ruler.is_some()),
            Need::InkReplay => self.can_replay_ink(),
            Need::InkRedo => {
                self.slides.ink.can_redo() || self.holds_strokes().is_some_and(|t| t.ink.can_redo())
            }
            Need::Absent => false,
        };
        // One print is made or shown at a time.
        if command == Command::Core(CoreCommand::Print) {
            return needed && self.print_available();
        }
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
            Command::Core(CoreCommand::Print) => self.begin_print(),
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
            Command::Product(
                ViewerCommand::FromStart | ViewerCommand::FromCurrent | ViewerCommand::Presenter,
            ) if self.wait_with_show(ctx, command) => {}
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
                let Some(text) = self.app.pasted().map(str::to_owned) else {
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
                | Command::Core(CoreCommand::ExportPdf | CoreCommand::Print)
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
        let text = self.app.l10n().text(label.unwrap_or(spec.label));
        let button = CommandButton::new(self.app.look(), place, command.icon(), text)
            .on(self.checked(command))
            .enabled(self.enabled(command))
            .dark(dark)
            .keys(shortcut_text(
                self.app.l10n(),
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

impl Viewer {
    /// Opens the find bar with the keyboard in its field (「찾기」).
    pub(crate) fn open_find(&mut self) {
        self.slides.find_focus = true;
        // The phone opens its find bar in the toolbar's place (read where the form is).
        self.slides.find_bar = true;
    }

    /// Whether a need of the window commands is met; the web viewer opens no windows.
    pub(crate) fn window_need(&self, need: Need) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return match need {
            Need::NewWindow => self.app.can_open_new_window(),
            Need::OtherWindow => self.app.has_other_window(),
            Need::RecentWindow => self.app.can_open_recent_in_new_window(),
            _ => false,
        };
        #[cfg(target_arch = "wasm32")]
        {
            let _ = need;
            false
        }
    }
}
