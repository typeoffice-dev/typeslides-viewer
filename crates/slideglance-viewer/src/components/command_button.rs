//! A command's button where a bar places it: a toolbar button of the look (on the dark tools of
//! the presenter view when `dark`) or a status bar segment, with the command's icon and name or
//! its icon alone, on while the command's state is (the view shown), disabled while the command
//! does not run, its keys shown on hover; or, in the reading view's bar, the look's secondary
//! button. The window's toolbar is the look's own row (`Toolbar`), fed from the command table.

use egui::{Response, Ui, Widget};
use slideglance_l10n::ScreenText;
use slideglance_look::Icon;
use slideglance_look::Look;
use slideglance_look::widgets::{Button, StatusSegment, StatusState, ToolbarButton};

/// Where a command's button stands, which decides the widget it is drawn with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    /// The toolbar, its icon and name.
    Toolbar,
    /// The toolbar, its icon alone.
    ToolbarIcon,
    /// The status bar, its icon (if it has one) and name.
    Status,
    /// The status bar, its icon alone.
    StatusIcon,
    /// A secondary button with its icon (if it has one) and name, as the reading view's and
    /// the presenter view's bars place it.
    Button,
}

/// The button of one command, drawn from the values the command table and the viewer give.
pub(crate) struct CommandButton<'a> {
    look: &'a Look,
    place: Place,
    icon: Option<Icon>,
    text: ScreenText,
    on: bool,
    enabled: bool,
    dark: bool,
    keys: Option<ScreenText>,
}

impl<'a> CommandButton<'a> {
    /// The button named `text` with `icon`, placed at `place`.
    pub(crate) fn new(look: &'a Look, place: Place, icon: Option<Icon>, text: ScreenText) -> Self {
        CommandButton {
            look,
            place,
            icon,
            text,
            on: false,
            enabled: true,
            dark: false,
            keys: None,
        }
    }

    /// Whether the command is on.
    pub(crate) fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    /// Whether the command runs now; a disabled button is drawn faint and takes no press.
    pub(crate) fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Draws a toolbar button on the dark surface of the presenter view and the show.
    pub(crate) fn dark(mut self, dark: bool) -> Self {
        self.dark = dark;
        self
    }

    /// The command's keys, shown when the pointer rests on the button.
    pub(crate) fn keys(mut self, keys: Option<ScreenText>) -> Self {
        self.keys = keys;
        self
    }
}

impl Widget for CommandButton<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let state = match self.on {
            true => StatusState::On,
            false => StatusState::Plain,
        };
        let response = match (self.place, self.icon) {
            (Place::Toolbar | Place::ToolbarIcon, Some(icon)) => {
                let button = match self.place {
                    Place::Toolbar => ToolbarButton::new(self.look, icon, self.text),
                    _ => ToolbarButton::icon_only(self.look, icon, self.text),
                };
                let button = button.on(self.on).enabled(self.enabled);
                ui.add(if self.dark { button.dark() } else { button })
            }
            (Place::Status, Some(icon)) => ui.add(
                StatusSegment::indicator(self.look, icon, self.text)
                    .clickable(true)
                    .state(state)
                    .enabled(self.enabled),
            ),
            (Place::StatusIcon, Some(icon)) => ui.add(
                StatusSegment::icon_button(self.look, icon, self.text)
                    .state(state)
                    .enabled(self.enabled),
            ),
            (Place::Status | Place::StatusIcon, None) => ui.add(
                StatusSegment::new(self.look, self.text)
                    .clickable(true)
                    .state(state)
                    .enabled(self.enabled),
            ),
            (Place::Button | Place::Toolbar | Place::ToolbarIcon, icon) => {
                let button = Button::secondary(self.look, self.text).enabled(self.enabled);
                ui.add(match icon {
                    Some(icon) => button.icon(icon),
                    None => button,
                })
            }
        };
        match self.keys {
            Some(keys) => response.on_hover_text(keys),
            None => response,
        }
    }
}
