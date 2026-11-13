//! Embeds the shared panels' screen text and generates its key constants.

fn main() {
    if let Err(e) = slideglance_l10n_build::generate() {
        panic!("slideglance-panels strings: {e}");
    }
}
