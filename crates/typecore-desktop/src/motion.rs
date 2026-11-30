//! Whether the system asks for reduced motion, which the app's 「애니메이션과 화면 전환」
//! follows while it is set to 「시스템 설정을 따름」. Each system keeps the answer elsewhere:
//!
//! - macOS: System Settings › Accessibility › Display › Reduce motion, read from AppKit
//!   (`NSWorkspace.accessibilityDisplayShouldReduceMotion`) every frame, so a change made while
//!   a show plays is followed at once.
//! - Linux: GNOME's `org.gnome.desktop.interface enable-animations`, read once through
//!   `gsettings` when the window opens; a desktop without it answers nothing.
//! - Windows: Settings › Accessibility › Visual effects › Animation effects, read from the
//!   WinRT `UISettings.AnimationsEnabled` property (the `windows` crate's projection, safe Rust)
//!   every frame.

#[cfg(target_os = "windows")]
use windows::UI::ViewManagement::UISettings;

/// What the system answers, `None` when it answers nothing the app can read.
pub struct SystemMotion {
    #[cfg(target_os = "linux")]
    read: Option<bool>,
    #[cfg(target_os = "windows")]
    settings: Option<UISettings>,
}

impl Default for SystemMotion {
    fn default() -> Self {
        SystemMotion::new()
    }
}

impl SystemMotion {
    /// Reads what is read once.
    #[must_use]
    pub fn new() -> Self {
        SystemMotion {
            #[cfg(target_os = "linux")]
            read: gnome(),
            #[cfg(target_os = "windows")]
            settings: UISettings::new().ok(),
        }
    }

    /// Whether the system asks for reduced motion now.
    #[cfg(target_os = "macos")]
    pub fn reduce(&self) -> Option<bool> {
        use objc2_app_kit::NSWorkspace;

        Some(NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion())
    }

    /// Whether the system asks for reduced motion now.
    #[cfg(target_os = "linux")]
    pub fn reduce(&self) -> Option<bool> {
        self.read
    }

    /// Whether the system asks for reduced motion now: animations turned off.
    #[cfg(target_os = "windows")]
    pub fn reduce(&self) -> Option<bool> {
        let enabled = self.settings.as_ref()?.AnimationsEnabled().ok()?;
        Some(!enabled)
    }

    /// Whether the system asks for reduced motion now.
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    pub fn reduce(&self) -> Option<bool> {
        None
    }
}

/// GNOME's animations setting: reduced when animations are off.
#[cfg(target_os = "linux")]
fn gnome() -> Option<bool> {
    let out = std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "enable-animations"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    match String::from_utf8_lossy(&out.stdout).trim() {
        "true" => Some(false),
        "false" => Some(true),
        _ => None,
    }
}
