//! What the app's code asks of the product it runs: the app's part ([`App`]) and the values of
//! the product's settings. The product's app implements [`AppHooks`]; the app's code that needs
//! the product is written on `dyn AppHooks`, so it is compiled once and reaches the product
//! only through these calls.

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

    /// The product's app as the app's code sees it.
    fn core(&mut self) -> &mut dyn AppHooks
    where
        Self: Sized,
    {
        self
    }

    /// The product's app as the app's code reads it.
    fn core_ref(&self) -> &dyn AppHooks
    where
        Self: Sized,
    {
        self
    }
}
