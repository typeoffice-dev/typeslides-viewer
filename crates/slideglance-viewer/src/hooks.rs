//! What the app's code asks of the product it runs: the app's part ([`App`]) and the values of
//! the product's settings. The product's app implements [`AppHooks`]; the app's code that needs
//! the product is written as traits over it, one per module, implemented for every
//! [`AppHooks`], so the product's app calls it as its own and it reaches the product only
//! through these calls.

use crate::App;
use crate::settings::AppSettings;

/// The product's side of the app.
pub trait AppHooks {
    /// The app's part.
    fn app(&self) -> &App;

    /// The app's part to change.
    fn app_mut(&mut self) -> &mut App;

    /// The values of the product's settings the app reads.
    fn app_settings(&self) -> &dyn AppSettings;
}
