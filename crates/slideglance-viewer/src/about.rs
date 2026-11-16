//! What the about page tells of the app: its version, the commit it was built from and the
//! open-source material in it, each with its license.
//!
//! The viewer library does not know which program it is part of: the app gives its own
//! [`AboutInfo`] ([`Viewer::set_about`]), which the app's build generates from the app's
//! dependency tree (`Cargo.lock`, read through `cargo metadata`) and from the `NOTICE` file of
//! its repository (`slideglance-about-build`). The data types are the look's, which the editor's
//! about page reads too.

pub use slideglance_look::about::{AboutInfo, License, LicenseGroup, Use, UsedBy};

use crate::Viewer;

/// The app's name. It is the product's name and is never translated.
pub const APP_NAME: &str = "SlideGlance Viewer";

/// The app's logo: the SlideGlance mark (`SlideGlance/slideglance` `apps/landing/icon.svg`, MIT,
/// © SimpleCORE Inc.; `NOTICE` names its source).
pub const LOGO_SVG: &str = include_str!("../assets/slideglance-icon.svg");

/// The app's icon: the logo drawn at 1024 px inside the 100 px margin of a macOS app icon,
/// with transparent rounded corners (the 1024 px image of `apps/desktop/packaging/AppIcon.icns`).
pub const APP_ICON_PNG: &[u8] = include_bytes!("../assets/slideglance-icon.png");

/// The address of the app's source repository.
pub const REPOSITORY: &str = "https://github.com/SlideGlance/slideglance-viewer";

impl Viewer {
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
