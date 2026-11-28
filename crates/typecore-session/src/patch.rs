//! Source patches: the byte range of one source an edit replaces, and the change history keeps.
//!
//! A patch changes only the range an edit touches, so the formatting and comments people and
//! agents wrote around it are kept. Applying a patch returns the patch that undoes it.

use std::fmt;
use std::ops::Range;

use typecore_doc::Sources;
use typecore_model::assets::AssetError;

/// The text that replaces a byte range of one source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourcePatch {
    /// The source, by document-relative path.
    pub file: String,
    /// The byte range replaced, on character boundaries.
    pub range: Range<usize>,
    pub text: String,
}

/// Why a patch could not be applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatchError {
    /// The document has no file at this path.
    NoFile(String),
    /// The file is not UTF-8 text.
    NotText(String),
    /// The range is reversed, past the end, or splits a character.
    BadRange { file: String, range: Range<usize> },
    /// The file was released and could not be read again.
    Unreadable(AssetError),
}

impl fmt::Display for PatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PatchError::NoFile(file) => write!(f, "the document has no file {file}"),
            PatchError::NotText(file) => write!(f, "{file} is not UTF-8 text"),
            PatchError::BadRange { file, range } => write!(
                f,
                "{}..{} is not a range of whole characters in {file}",
                range.start, range.end
            ),
            PatchError::Unreadable(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for PatchError {}

impl SourcePatch {
    /// Applies the patch to `files` and returns the patch that undoes it.
    pub fn apply(&self, files: &mut Sources) -> Result<SourcePatch, PatchError> {
        let mut bytes = files
            .read(&self.file)
            .map_err(|e| match e {
                AssetError::Unknown(_) => PatchError::NoFile(self.file.clone()),
                other => PatchError::Unreadable(other),
            })?
            .to_vec();
        let text =
            std::str::from_utf8(&bytes).map_err(|_| PatchError::NotText(self.file.clone()))?;
        let Range { start, end } = self.range;
        if start > end || !text.is_char_boundary(start) || !text.is_char_boundary(end) {
            return Err(PatchError::BadRange {
                file: self.file.clone(),
                range: self.range.clone(),
            });
        }
        let removed = text[start..end].to_string();
        bytes.splice(start..end, self.text.bytes());
        files.replace(&self.file, bytes);
        Ok(SourcePatch {
            file: self.file.clone(),
            range: start..start + self.text.len(),
            text: removed,
        })
    }

    /// The smallest patch that turns `old` into `new`: the common prefix and suffix are left
    /// out, both ending on character boundaries. `None` when the two are equal.
    pub fn between(file: &str, old: &str, new: &str) -> Option<SourcePatch> {
        if old == new {
            return None;
        }
        let mut prefix = old
            .bytes()
            .zip(new.bytes())
            .take_while(|(a, b)| a == b)
            .count();
        while !old.is_char_boundary(prefix) || !new.is_char_boundary(prefix) {
            prefix -= 1;
        }
        let room = old.len().min(new.len()) - prefix;
        let mut suffix = old
            .bytes()
            .rev()
            .zip(new.bytes().rev())
            .take(room)
            .take_while(|(a, b)| a == b)
            .count();
        while !old.is_char_boundary(old.len() - suffix) || !new.is_char_boundary(new.len() - suffix)
        {
            suffix -= 1;
        }
        Some(SourcePatch {
            file: file.to_string(),
            range: prefix..old.len() - suffix,
            text: new[prefix..new.len() - suffix].to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(text: &str) -> Sources {
        Sources::from_files([("a.tsx".to_string(), text.as_bytes().to_vec())].into())
    }

    #[test]
    fn a_patch_and_its_inverse_give_back_the_bytes() {
        let mut f = files("<P>매출 증가</P>");
        let patch = SourcePatch {
            file: "a.tsx".into(),
            range: 3..9,
            text: "Revenue".into(),
        };
        let undo = patch.apply(&mut f).unwrap();
        assert_eq!(&*f.read("a.tsx").unwrap(), "<P>Revenue 증가</P>".as_bytes());
        undo.apply(&mut f).unwrap();
        assert_eq!(&*f.read("a.tsx").unwrap(), "<P>매출 증가</P>".as_bytes());
    }

    #[test]
    fn a_range_inside_a_character_is_refused() {
        let mut f = files("매출");
        let patch = SourcePatch {
            file: "a.tsx".into(),
            range: 1..3,
            text: String::new(),
        };
        assert!(matches!(
            patch.apply(&mut f),
            Err(PatchError::BadRange { .. })
        ));
        assert_eq!(
            &*f.read("a.tsx").unwrap(),
            "매출".as_bytes(),
            "nothing changed"
        );
    }

    #[test]
    fn the_patch_between_two_texts_covers_only_what_differs() {
        let p = SourcePatch::between("a.tsx", "<P>abc</P>", "<P>aXc</P>").unwrap();
        assert_eq!((p.range, p.text.as_str()), (4..5, "X"));
        // Hangul syllables share their lead byte: the range widens to whole characters.
        let p = SourcePatch::between("a.tsx", "가나", "각나").unwrap();
        assert_eq!((p.range, p.text.as_str()), (0..3, "각"));
        // A repeated letter: prefix and suffix never overlap.
        let p = SourcePatch::between("a.tsx", "aa", "aaa").unwrap();
        assert_eq!((p.range, p.text.as_str()), (2..2, "a"));
        assert_eq!(SourcePatch::between("a.tsx", "x", "x"), None);
    }

    #[test]
    fn the_patch_between_applies_to_the_new_text() {
        let cases = [
            ("", "abc"),
            ("abc", ""),
            ("한국어 문장", "한국 문장입니다"),
            ("abcabc", "abc"),
        ];
        for (old, new) in cases {
            let mut f = files(old);
            SourcePatch::between("a.tsx", old, new)
                .unwrap()
                .apply(&mut f)
                .unwrap();
            assert_eq!(
                &*f.read("a.tsx").unwrap(),
                new.as_bytes(),
                "{old:?} -> {new:?}"
            );
        }
    }
}
