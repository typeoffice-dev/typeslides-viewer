//! Embeds the shared app's screen text and generates its key constants.

fn main() {
    if let Err(e) = typecore_l10n_build::generate() {
        panic!("typecore-app strings: {e}");
    }
}
