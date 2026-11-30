//! The viewer's menu bar built as the app builds it, on the main thread the system's menus are
//! made on (hence a test without the harness, whose tests run on threads of their own): every
//! shortcut a row shows is a key equivalent, so the bar is built and made the app's.

#[cfg(target_os = "macos")]
fn main() {
    use eframe::egui::Context;
    use slideglance_viewer::Viewer;
    use slideglance_viewer::commands::{MENU_BAR, system_label};
    use typecore_desktop::menu::{MenuBar, MenuTable};

    let table = MenuTable {
        bar: MENU_BAR,
        system_label,
    };
    if let Err(error) = MenuBar::new(&Context::default(), &Viewer::default(), table) {
        panic!("the viewer's menu bar is not built: {error:?}");
    }
    println!("the viewer's menu bar is built");
}

#[cfg(not(target_os = "macos"))]
fn main() {}
