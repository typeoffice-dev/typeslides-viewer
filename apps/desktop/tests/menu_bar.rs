//! The viewer's menu bar built as the app builds it, on the main thread the system's menus are
//! made on (hence a test without the harness, whose tests run on threads of their own): every
//! shortcut a row shows is a key equivalent, so the bar is built and made the app's.
//!
//! The binary answers the test list protocol the test runners ask of it: `--list` names its one
//! test (none among the ignored ones), and a name given that is not its own runs nothing.

use std::env;

/// The one test this binary runs.
const NAME: &str = "the_viewers_menu_bar_is_built";

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.iter().any(|a| a == "--list") {
        if !args.iter().any(|a| a == "--ignored") {
            println!("{NAME}: test");
        }
        return;
    }
    let filters: Vec<&String> = args.iter().filter(|a| !a.starts_with('-')).collect();
    if !filters.is_empty() && !filters.iter().any(|f| NAME.contains(f.as_str())) {
        return;
    }
    build_the_menu_bar();
    println!("test {NAME} ... ok");
}

#[cfg(target_os = "macos")]
fn build_the_menu_bar() {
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
}

/// Other systems have no menu bar of the app's own.
#[cfg(not(target_os = "macos"))]
fn build_the_menu_bar() {}
