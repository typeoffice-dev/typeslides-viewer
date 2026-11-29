//! Embeds the crate's own screen text (units) and generates its key constants.

fn main() {
    if let Err(e) = typecore_l10n_build::generate() {
        panic!("typecore-l10n strings: {e}");
    }
}
