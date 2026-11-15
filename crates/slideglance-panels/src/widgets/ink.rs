//! The colours the settings' ink and laser choices draw with (viewer.md 「보기」 펜, 「설정」
//! 슬라이드 쇼): the pen menu's six and the laser pointer's three.

use egui::Color32;
use slideglance_look::tokens::show::{INK_COLORS, LASER_COLORS};

use crate::show::prefs::{InkColour, LaserColour};

impl InkColour {
    /// The colour as the pen inks it.
    #[must_use]
    pub fn color(self) -> Color32 {
        let at = InkColour::ALL.iter().position(|c| *c == self).unwrap_or(0);
        INK_COLORS[at]
    }
}

impl LaserColour {
    /// The colour as the laser pointer shows it.
    #[must_use]
    pub fn color(self) -> Color32 {
        let at = LaserColour::ALL
            .iter()
            .position(|c| *c == self)
            .unwrap_or(0);
        LASER_COLORS[at]
    }
}
