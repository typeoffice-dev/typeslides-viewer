//! Whether the system asks for reduced motion, which the viewer's 「애니메이션과 화면 전환」
//! follows while it is set to 「시스템 설정을 따름」. Each system keeps the answer elsewhere:
//!
//! - macOS: System Settings › Accessibility › Display › Reduce motion, read from AppKit
//!   (`NSWorkspace.accessibilityDisplayShouldReduceMotion`) every frame, so a change made while
//!   a show plays is followed at once.
//! - Linux: GNOME's `org.gnome.desktop.interface enable-animations`, read once through
//!   `gsettings` when the window opens; a desktop without it answers nothing.
//! - Windows: not read. The setting (`SPI_GETCLIENTAREAANIMATION`) is reached only through
//!   calls the workspace's code does not make (`unsafe` is forbidden), so the show plays.

/// What the system answers, `None` when it answers nothing the app can read.
pub struct SystemMotion {
    #[cfg(target_os = "linux")]
    read: Option<bool>,
}

impl SystemMotion {
    /// Reads what is read once.
    pub fn new() -> Self {
        SystemMotion {
            #[cfg(target_os = "linux")]
            read: gnome(),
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

    /// Whether the system asks for reduced motion now.
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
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
