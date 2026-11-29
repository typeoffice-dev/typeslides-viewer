//! What the shared panels read from the device they run on (viewer.md 「화면 원칙」, the crate's
//! one platform module): today's date a repair writes.

/// Today on the system's clock in the system's time zone: the year, the month (1 to 12) and the
/// day (1 to 31).
#[cfg(not(target_arch = "wasm32"))]
#[must_use]
pub fn system_date() -> Option<(i32, u8, u8)> {
    let today = jiff::Zoned::now().date();
    Some((
        i32::from(today.year()),
        u8::try_from(today.month()).ok()?,
        u8::try_from(today.day()).ok()?,
    ))
}

/// A browser build reads no system clock for a date.
#[cfg(target_arch = "wasm32")]
#[must_use]
pub fn system_date() -> Option<(i32, u8, u8)> {
    None
}
