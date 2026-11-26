//! The read limits of a PPTX an app opens: what one package may inflate, sized so one
//! presentation stays within the app's memory budget on each platform. Both apps read a
//! presentation they open, and one a link plays in a show, within them.

use typecore_package::{END_RECORDS, ENTRIES, INPUT_BYTES, RELATIONSHIPS, ReadLimits};

/// What a PPTX opened in the browser may inflate. A wasm32 page addresses at most 4 GiB.
/// The browser holds the package's bytes it was given, once: its pictures, media and other
/// binary parts are inflated from them only when they are loaded, a video never before
/// playback. A part loaded whole (a picture, an embedded font, a preview) may hold 64 MiB, and
/// the deck's files 256 MiB together once one is loaded, the least recently loaded released to
/// make room. A central directory costs at most twice the directory limit and 48 MB more while
/// it is parsed (eight end records over 65,534 entries), about 80 MB at 16 MiB. Opened in the
/// viewer, XML costs about 97 times its bytes at the peak, imported and built: 135 times as the
/// peak resident memory of `feature-deck.pptx`, the corpus deck with the most XML, over a deck
/// of little XML measured it while the build's memo copied the evaluated tree four times,
/// scaled by the fall of its allocation peak from 181.8 MB to 130.0 MB once the memo's trees
/// share their subtrees. 12 MiB of XML in all costs about 1.2 GiB, eight times the most XML a
/// corpus deck holds;
/// one XML part may hold 8 MiB of it, twelve times the largest XML part of the corpus. With a
/// package of at most 128 MiB and the files loaded, they stay near 1.7 GiB and leave the rest
/// to the app font set, the slides drawn and the UI. The end record, entry and relationship
/// limits are the defaults.
pub const BROWSER_READ_LIMITS: ReadLimits = ReadLimits {
    input_bytes: 128 << 20,
    part_bytes: 256 << 20,
    xml_part_bytes: 8 << 20,
    total_bytes: 256 << 20,
    loaded_part_bytes: 64 << 20,
    loaded_bytes: 256 << 20,
    total_xml_bytes: 12 << 20,
    directory_bytes: 16 << 20,
    end_records: END_RECORDS,
    entries: ENTRIES,
    relationships: RELATIONSHIPS,
};

/// What a PPTX opened in the desktop viewer may inflate, within the desktop process's peak
/// of 900 MB. The desktop opens a package from its file (`PackageOrigin::File`) and holds
/// none of its bytes: each binary part is inflated once to hash it and then from the file only
/// when it is loaded. A part played from the package rather than loaded whole (a video) is
/// never held, so a part may inflate to 2 GiB and the package to 4 GiB, its own bytes 4 GiB,
/// room for full-length videos; opening hashes each part once (one SHA-256 pass over it). A
/// part loaded whole (a picture, an embedded font, a preview) may hold 64 MiB, refused past it before it is inflated, and the deck's
/// files 224 MiB together once one is loaded, the least recently loaded released to make room.
/// XML costs about 97 times its bytes once built (as [`BROWSER_READ_LIMITS`] states): 5 MiB
/// in all costs about 509 MB, with about 70 MB for the process, 235 MB of loaded files and
/// 80 MB for a central directory at the 16 MiB directory limit about 894 MB. 5 MiB is 3.6
/// times the most XML a corpus deck holds, and one XML part may hold all of it, eight times
/// the largest XML part of the corpus.
pub const DESKTOP_READ_LIMITS: ReadLimits = ReadLimits {
    input_bytes: INPUT_BYTES,
    part_bytes: 2 << 30,
    xml_part_bytes: 5 << 20,
    total_bytes: 4 << 30,
    loaded_part_bytes: 64 << 20,
    loaded_bytes: 224 << 20,
    total_xml_bytes: 5 << 20,
    directory_bytes: 16 << 20,
    end_records: END_RECORDS,
    entries: ENTRIES,
    relationships: RELATIONSHIPS,
};

/// The read limits of the platform the viewer runs on: [`BROWSER_READ_LIMITS`] in wasm32,
/// [`DESKTOP_READ_LIMITS`] elsewhere: what an app opens a PPTX with, and what it reads a
/// presentation a link plays with ([`crate::LinkedReader::start`]).
#[cfg(target_arch = "wasm32")]
pub const READ_LIMITS: ReadLimits = BROWSER_READ_LIMITS;
/// The read limits of the platform the viewer runs on: [`BROWSER_READ_LIMITS`] in wasm32,
/// [`DESKTOP_READ_LIMITS`] elsewhere: what an app opens a PPTX with, and what it reads a
/// presentation a link plays with ([`crate::LinkedReader::start`]).
#[cfg(not(target_arch = "wasm32"))]
pub const READ_LIMITS: ReadLimits = DESKTOP_READ_LIMITS;
