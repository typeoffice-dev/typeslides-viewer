//! Embeds the crate's own screen text (units) and generates its key constants.

fn main() {
    if let Err(e) = slideglance_l10n_build::generate() {
        panic!("slideglance-l10n strings: {e}");
    }
}
