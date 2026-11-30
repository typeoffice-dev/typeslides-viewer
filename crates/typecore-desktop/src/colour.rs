//! The window's pixels are sRGB: the slides' colours and the look's tokens are sRGB values, so
//! the windows are tagged sRGB and the system converts what they show to the display, as it
//! converts PowerPoint's window.
//!
//! - macOS: each window's colour space (`NSWindow.colorSpace`) is sRGB. Untagged, the values
//!   eframe's wgpu surface draws reach the display unconverted (sRGB 3080D0 read through the
//!   display profile as 0081D8); tagged, they read 3080D0 again. A window the app opens later is
//!   tagged on the next frame.
//! - Elsewhere: the swapchain wgpu configures is sRGB, and neither Windows nor Linux converts an
//!   application's surface to the display without a profile of its own; nothing is tagged.

/// Tags every window of the app sRGB that is not tagged so yet.
#[cfg(target_os = "macos")]
pub fn tag_srgb() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSColorSpace};

    // The windows are the main thread's; a call from elsewhere tags nothing.
    let Some(main) = MainThreadMarker::new() else {
        return;
    };
    let srgb = NSColorSpace::sRGBColorSpace();
    for window in NSApplication::sharedApplication(main).windows() {
        if window.colorSpace().as_deref() != Some(&*srgb) {
            window.setColorSpace(Some(&srgb));
        }
    }
}

/// Nothing to tag on this system (see the module's text).
#[cfg(not(target_os = "macos"))]
pub fn tag_srgb() {}
