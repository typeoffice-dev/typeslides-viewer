//! What the about page tells of the app: its version, the commit it was built from and the
//! open-source material in it, each with its license.
//!
//! The viewer library does not know which program it is part of: the app gives its own
//! [`AboutInfo`] ([`App::set_about`]), which the app's build generates from the app's
//! dependency tree (`Cargo.lock`, read through `cargo metadata`) and from the `NOTICE` file of
//! its repository (`typecore-about-build`). The data types are the look's, which the editor's
//! about page reads too.

pub use typecore_look::about::{AboutInfo, LOGO_SVG, License, LicenseGroup, Use, UsedBy};

use crate::App;

impl App {
    /// Gives the about page the app's version, commit and open-source list.
    pub fn set_about(&mut self, about: AboutInfo) {
        self.about = Some(about);
    }

    /// What the app gave the about page, if it gave anything.
    #[must_use]
    pub fn about(&self) -> Option<&AboutInfo> {
        self.about.as_ref()
    }
}
