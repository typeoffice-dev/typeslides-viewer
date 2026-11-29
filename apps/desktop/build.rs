//! Generates the about data of the app: its version, its commit and its open-source list.

fn main() {
    if let Err(e) = typecore_about_build::generate("typecore_look::about") {
        panic!("about data: {e}");
    }
}
