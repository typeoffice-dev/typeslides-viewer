//! What the tests over the canvas's test deck share.

use std::path::PathBuf;
use std::sync::Arc;

use slideglance_font::{AppFonts, DirectorySource};

/// The app font set under `$SLIDEGLANCE_FONTS` (`scripts/fetch-fonts.py` in
/// `slideglance-builder` fetches it). A layout refuses a set that reads no face, so a missing
/// variable or folder stops the test here with the reason.
pub fn app_fonts() -> Arc<AppFonts> {
    let dir = std::env::var_os("SLIDEGLANCE_FONTS").map(PathBuf::from).expect(
        "SLIDEGLANCE_FONTS names the app font set; run slideglance-builder's scripts/fetch-fonts.py",
    );
    let fonts = AppFonts::new(DirectorySource::new(dir)).expect("the app font set's lock reads");
    assert!(
        fonts.reads_a_face(),
        "the app font set reads no face; run slideglance-builder's scripts/fetch-fonts.py: {}",
        fonts.failures().first().cloned().unwrap_or_default()
    );
    Arc::new(fonts)
}
