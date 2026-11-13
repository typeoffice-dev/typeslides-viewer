//! What an app hands its panels every frame besides the build and the view state (viewer.md
//! 「공용 패널」 `PanelEnv`): the look its widgets draw in, the UI language's text, the window's
//! form, and which font groups a slide waiting for them waits for the user to confirm.

use slideglance_l10n::Localizer;
use slideglance_look::Look;
use slideglance_look::form::Form;

/// The rest of what the panels draw with in one frame.
#[derive(Clone, Copy)]
pub struct PanelEnv<'a> {
    /// The look: its tokens, UI fonts and icons.
    pub look: &'a Look,
    /// The UI language's text.
    pub l10n: &'a Localizer,
    /// The window's form: desktop, tablet or phone, its width class and orientation.
    pub form: Form,
    /// Which font groups wait for the user to confirm their fetch.
    pub waits: &'a dyn FontWaits,
}

/// What the app knows of the font groups a slide waits for.
pub trait FontWaits {
    /// Whether one of `groups` waits for the user to confirm its fetch, so a slide waiting for
    /// them is marked with the fonts icon rather than hatched as one whose faces are on their way.
    fn waits_for_user(&self, groups: &[String]) -> bool;
}
