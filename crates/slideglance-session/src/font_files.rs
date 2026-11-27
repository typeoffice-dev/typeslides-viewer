//! The deck's own font files, held apart from its other files so a window draws the deck's
//! text through them without holding the deck's files.
//!
//! Bound: one copy of each font file under the deck's `fonts/` folder
//! ([`slideglance_doc::is_font_path`]), made again only by a build told that one of them
//! changed, and shared by every snapshot until then.

use std::collections::BTreeMap;
use std::sync::Arc;

use slideglance_doc::{AssetError, is_font_path};
use typecore_doc::Sources;
use typecore_model::assets::{AssetId, DeckFiles, FileBytes};

/// The font files of a deck's `fonts/` folder, as one build read them: what its text is drawn
/// through beside its embedded faces and the app font set
/// (`slideglance_doc::text_resolver`).
pub struct FontFiles {
    files: Sources,
    /// The identity of each file's content, by path.
    ids: Vec<(String, AssetId)>,
}

impl FontFiles {
    /// No font file.
    pub(crate) fn none() -> Arc<FontFiles> {
        Arc::new(FontFiles {
            files: Sources::from_files(BTreeMap::new()),
            ids: Vec::new(),
        })
    }

    /// The font files of `files`, or `before` itself where they are the files it holds.
    /// Lists the paths of `files` and reads the bytes of the font files only when one differs.
    pub(crate) fn read(files: &Sources, before: &Arc<FontFiles>) -> Arc<FontFiles> {
        let ids: Vec<(String, AssetId)> = files
            .paths()
            .into_iter()
            .filter(|p| is_font_path(p))
            .filter_map(|p| files.id(p).map(|id| (p.to_owned(), id)))
            .collect();
        if before.ids == ids {
            return Arc::clone(before);
        }
        let mut read = BTreeMap::new();
        for (path, _) in &ids {
            // A font that cannot be read again is left out, as the layout leaves it out of the
            // faces it measures with.
            if let Ok(bytes) = files.read(path) {
                read.insert(path.clone(), bytes.to_vec());
            }
        }
        Arc::new(FontFiles {
            files: Sources::from_files(read),
            ids,
        })
    }

    /// The number of font files held.
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }
}

impl DeckFiles for FontFiles {
    fn paths(&self) -> Box<dyn Iterator<Item = &str> + '_> {
        DeckFiles::paths(&self.files)
    }

    fn contains(&self, path: &str) -> bool {
        DeckFiles::contains(&self.files, path)
    }

    fn read(&self, path: &str) -> Result<FileBytes<'_>, AssetError> {
        DeckFiles::read(&self.files, path)
    }
}
