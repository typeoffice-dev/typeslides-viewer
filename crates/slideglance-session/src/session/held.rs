//! The PPTX package a session views from memory, kept so the changes the session holds in
//! memory only (a slide's ink, the slides hidden from the show) can be written into it on
//! request ([`Session::export_package`]).
//!
//! A deck read from a file writes each such change into the file as it is made. A deck read
//! from bytes has no file, so the package is kept as it was opened, shared and not copied
//! ([`PackageBytes`]), together with what the changes need of it:
//!
//! - per slide, the package edits of its ink ([`InkPartEdit`]), composed per ink part so the
//!   list holds at most one edit per part the slide has had, however many strokes were drawn,
//!   undone and drawn again;
//! - per slide, whether it is hidden from the show now.
//!
//! An export applies them to the opened bytes with the functions a file is written with
//! ([`set_slide_ink`], [`set_slides_hidden`]), so the parts written, every other entry copied as
//! stored, and the digital signature rule are the file's.
//!
//! A package protected with a password is kept as it was opened, with the [`Unlocking`] that
//! opened it. The changes are written into the package decrypted with that password, and the
//! export encrypts the result again with the same password as PowerPoint saves a protected
//! package (agile encryption, AES-256, SHA-512), the salts and keys filled from the random bytes
//! the caller gives, since the session reads no source of randomness itself. A binary
//! presentation (`.ppt`) opened from memory is exported as the PPTX it is read as, and a damaged
//! package opened with its repair is exported repaired ([`slideglance_pptx::repair_zip`]).
//!
//! Bound: the opened package, plus per slide one edit per ink part the slide has had.

use crate::product::SlidesOf;
use std::collections::{BTreeMap, BTreeSet};

use std::borrow::Cow;

use slideglance_pptx::{
    InkPartEdit, PptxError, Written, encrypt, is_encrypted, part_names, repair_zip, set_slide_ink,
    set_slides_hidden, unlock,
};
use typecore_package::ReadLimits;
use typecore_package::Unlocking;
use typecore_package::deferred::PackageBytes;

use super::Session;
use crate::SlidesError;
use typecore_session::SessionError;

/// The package a session views from memory and the changes it holds for it.
pub(crate) struct Held {
    bytes: PackageBytes,
    limits: ReadLimits,
    /// What opened the package: its password, when it is protected. Its `open_unverified` is
    /// always off, as the file path's is: the answer to a failed integrity check is `waived`.
    unlocking: Unlocking,
    /// Whether the package was opened though its integrity check failed (the person answered
    /// 「예」 to 「신뢰할 수 없는 파일」). What could not be verified is never sealed again.
    waived: bool,
    /// The package's ZIP bytes when `bytes` is not them (a protected package decrypted, a binary
    /// presentation converted), made at the first use.
    plain: Option<Vec<u8>>,
    /// The part names the package holds once the ink edits recorded are written, read at the
    /// first ink edit.
    names: Option<BTreeSet<String>>,
    /// The composed edits of each slide's ink, by slide index.
    ink: BTreeMap<usize, Vec<InkPartEdit>>,
    /// The hidden state each slide was last given.
    hidden: BTreeMap<usize, bool>,
    /// The hidden state each slide had when it was first given one: what the opened package
    /// says.
    opened_hidden: BTreeMap<usize, bool>,
    /// What the last export wrote (nothing, before the first): the composed ink edits and the
    /// hidden states that differ from the opened package's.
    saved: Saved,
    /// The slides whose composed ink edits differ from `saved`.
    ink_differs: BTreeSet<usize>,
    /// The slides whose hidden state differs from `saved`.
    hidden_differs: BTreeSet<usize>,
}

/// The changes an export wrote into the package.
#[derive(Default)]
struct Saved {
    ink: BTreeMap<usize, Vec<InkPartEdit>>,
    hidden: BTreeMap<usize, bool>,
}

impl Held {
    pub(super) fn new(bytes: PackageBytes, limits: ReadLimits, unlocking: Unlocking) -> Self {
        Held {
            bytes,
            limits,
            waived: unlocking.open_unverified,
            unlocking: Unlocking {
                open_unverified: false,
                ..unlocking
            },
            plain: None,
            names: None,
            ink: BTreeMap::new(),
            hidden: BTreeMap::new(),
            opened_hidden: BTreeMap::new(),
            saved: Saved::default(),
            ink_differs: BTreeSet::new(),
            hidden_differs: BTreeSet::new(),
        }
    }

    /// Whether the package an export would write differs from the one the last export wrote
    /// (the opened one before the first): a change taken back, an ink edit undone or a slide
    /// hidden and shown again, is no change.
    pub(super) fn changed(&self) -> bool {
        !self.ink_differs.is_empty() || !self.hidden_differs.is_empty()
    }

    /// The hidden states that differ from the opened package's.
    fn net_hidden(&self) -> BTreeMap<usize, bool> {
        self.hidden
            .iter()
            .filter(|(slide, now)| self.opened_hidden.get(slide) != Some(now))
            .map(|(slide, now)| (*slide, *now))
            .collect()
    }

    /// The part names the package holds once the ink recorded is written; an ink part added
    /// must not take one.
    pub(super) fn names(&mut self) -> &BTreeSet<String> {
        if self.names.is_none() {
            let limits = self.limits;
            let names = match self.zip() {
                Ok(zip) => part_names(zip, &limits)
                    .map(|names| names.into_iter().collect())
                    .unwrap_or_default(),
                Err(_) => BTreeSet::new(),
            };
            self.names = Some(names);
        }
        self.names.get_or_insert_with(BTreeSet::new)
    }

    /// The package's ZIP bytes: the opened bytes, or those decrypted or converted.
    fn zip(&mut self) -> Result<&[u8], PptxError> {
        if self.plain.is_none() {
            let mut zip = unlock(self.bytes.as_ref(), &self.unlocking)?.zip;
            // A package opened repaired is written repaired.
            if self.unlocking.repair {
                let repaired = match repair_zip(
                    &zip,
                    &self.limits,
                    self.unlocking.language,
                    self.unlocking.today,
                )?
                .zip
                {
                    Cow::Owned(repaired) => Some(repaired),
                    Cow::Borrowed(_) => None,
                };
                if let Some(repaired) = repaired {
                    zip = Cow::Owned(repaired);
                }
            }
            if let Cow::Owned(zip) = zip {
                self.plain = Some(zip);
            }
        }
        Ok(self.zip_ref())
    }

    /// The package's ZIP bytes made by [`Held::zip`] already.
    fn zip_ref(&self) -> &[u8] {
        self.plain.as_deref().unwrap_or(self.bytes.as_ref())
    }

    /// Records the package edits of one ink edit of the slide at `slide`, and the part names
    /// they leave.
    pub(super) fn record_ink(&mut self, slide: usize, edits: &[InkPartEdit]) {
        if edits.is_empty() {
            return;
        }
        let list = self.ink.entry(slide).or_default();
        for edit in edits {
            compose(list, edit.clone());
        }
        if list.is_empty() {
            self.ink.remove(&slide);
        }
        let mut names = self.names().clone();
        note_names(&mut names, edits);
        self.names = Some(names);
        let differs = self.ink.get(&slide) != self.saved.ink.get(&slide);
        match differs {
            true => self.ink_differs.insert(slide),
            false => self.ink_differs.remove(&slide),
        };
    }

    /// Records that the slides in `before`, each with the state it had, are hidden from the show
    /// (`hidden`) or shown in it.
    pub(super) fn record_hidden(&mut self, before: &[(usize, bool)], hidden: bool) {
        for (slide, was) in before {
            self.opened_hidden.entry(*slide).or_insert(*was);
            self.hidden.insert(*slide, hidden);
            let net = self.net_hidden().get(slide).copied();
            match net != self.saved.hidden.get(slide).copied() {
                true => self.hidden_differs.insert(*slide),
                false => self.hidden_differs.remove(slide),
            };
        }
    }

    /// The opened package with every change recorded written into it, encrypted again when it
    /// was protected.
    fn write(&mut self, random: &mut dyn FnMut(&mut [u8])) -> Result<Written, SessionError> {
        let protected = is_encrypted(self.bytes.as_ref());
        let hidden_slides = self.net_hidden();
        let unchanged = self.ink.is_empty() && hidden_slides.is_empty();
        if protected && self.waived {
            // Writing would seal the content under a keyed hash that verifies, which launders
            // what failed to verify: a package nothing changed in is given back as it was.
            return match unchanged {
                true => Ok(Written {
                    bytes: self.bytes.as_ref().to_vec(),
                    warnings: Vec::new(),
                }),
                false => Err(SlidesError::Unverified.into()),
            };
        }
        let package = |e| SlidesError::InkPackage(slideglance_pptx::InkError::Package(e));
        let limits = self.limits;
        self.zip().map_err(package)?;
        if unchanged && (protected || self.plain.is_none()) {
            return Ok(Written {
                bytes: self.bytes.as_ref().to_vec(),
                warnings: Vec::new(),
            });
        }
        let mut bytes = self.zip_ref().to_vec();
        let mut warnings: Vec<String> = Vec::new();
        for (slide, edits) in &self.ink {
            let written =
                set_slide_ink(&bytes, *slide, edits, &limits).map_err(SlidesError::InkPackage)?;
            bytes = written.bytes;
            warnings.extend(written.warnings);
        }
        for hidden in [true, false] {
            let slides: BTreeSet<usize> = hidden_slides
                .iter()
                .filter(|(_, h)| **h == hidden)
                .map(|(s, _)| *s)
                .collect();
            if slides.is_empty() {
                continue;
            }
            let written = set_slides_hidden(&bytes, &slides, hidden, &limits)
                .map_err(SlidesError::Package)?;
            bytes = written.bytes;
            warnings.extend(written.warnings);
        }
        warnings.dedup();
        if let (true, Some(password)) = (protected, self.unlocking.password.as_deref()) {
            bytes = encrypt(&bytes, password, random).map_err(package)?;
        }
        Ok(Written { bytes, warnings })
    }
}

/// Adds `edit` to `list`, the edits of one slide's ink so far, so that applying the list gives
/// what applying the edits one after another gives. Per ink part: an added part changed stays
/// an added part, an added part taken out was never there, a part changed twice is changed
/// once, a part changed and taken out is taken out, and a part taken out and added again is
/// the part with its new strokes.
fn compose(list: &mut Vec<InkPartEdit>, edit: InkPartEdit) {
    let part = match &edit {
        InkPartEdit::Add { part, .. }
        | InkPartEdit::Replace { part, .. }
        | InkPartEdit::Remove { part } => part.clone(),
    };
    let named = |e: &InkPartEdit| match e {
        InkPartEdit::Add { part: p, .. }
        | InkPartEdit::Replace { part: p, .. }
        | InkPartEdit::Remove { part: p } => *p == part,
    };
    let Some(at) = list.iter().position(named) else {
        list.push(edit);
        return;
    };
    match (&list[at], edit) {
        (InkPartEdit::Add { shape, .. }, InkPartEdit::Replace { inkml, frame, .. }) => {
            let shape = *shape;
            list[at] = InkPartEdit::Add {
                part,
                inkml,
                frame,
                shape,
            };
        }
        (InkPartEdit::Add { .. }, InkPartEdit::Remove { .. }) => {
            list.remove(at);
        }
        (InkPartEdit::Replace { .. }, InkPartEdit::Replace { inkml, frame, .. }) => {
            list[at] = InkPartEdit::Replace { part, inkml, frame };
        }
        (InkPartEdit::Replace { .. }, InkPartEdit::Remove { .. }) => {
            list[at] = InkPartEdit::Remove { part };
        }
        (InkPartEdit::Remove { .. }, InkPartEdit::Add { inkml, frame, .. }) => {
            list[at] = InkPartEdit::Replace { part, inkml, frame };
        }
        // An edit the package cannot take after the one before it (a part added twice, a part
        // changed after it was taken out) is kept in order, so applying the list refuses it as
        // applying the edits would.
        (_, other) => list.push(other),
    }
}

/// The part names a package holds once `edits` are written.
fn note_names(names: &mut BTreeSet<String>, edits: &[InkPartEdit]) {
    for edit in edits {
        match edit {
            InkPartEdit::Add { part, .. } => {
                names.insert(part.clone());
            }
            InkPartEdit::Remove { part } => {
                names.remove(part);
            }
            InkPartEdit::Replace { .. } => {}
        }
    }
}

impl Session {
    /// Writes the changes this session holds in memory only into the PPTX package it was
    /// opened from and returns the package: the ink edits and the slides hidden from the show,
    /// each written as a file is written ([`slideglance_pptx::set_slide_ink`]), every other
    /// entry as it was stored. `Written::warnings` names what the write lost: a digital
    /// signature over a part it changed is dropped. A package protected with a password comes
    /// back protected with the same password, its salts and keys filled from `random`; the
    /// session reads no randomness itself, so the owner gives bytes from the platform's source
    /// (`random` is not called for a package that is not protected). Afterwards
    /// [`Session::package_changed`] is false until the next change.
    ///
    /// # Errors
    ///
    /// [`SlidesError::NoPackage`] for a session that did not open a PPTX package from memory
    /// (a package read from a file is written as it changes); [`SlidesError::Unverified`] for a
    /// protected package opened though its integrity check failed, which holds changes; the
    /// package refusing a change as
    /// [`SlidesError::InkPackage`] or [`SlidesError::Package`].
    pub fn export_package(
        &mut self,
        random: &mut dyn FnMut(&mut [u8]),
    ) -> Result<Written, SessionError> {
        let held = self
            .slides_mut()
            .held
            .as_mut()
            .ok_or(SlidesError::NoPackage)?;
        let written = held.write(random)?;
        held.saved = Saved {
            ink: held.ink.clone(),
            hidden: held.net_hidden(),
        };
        held.ink_differs.clear();
        held.hidden_differs.clear();
        Ok(written)
    }

    /// Whether the session opened a PPTX package from memory, which [`Session::export_package`]
    /// writes its changes into.
    #[must_use]
    pub fn holds_package(&self) -> bool {
        self.slides().held.is_some()
    }

    /// Whether the package [`Session::export_package`] would write differs from the one its last
    /// export wrote, the opened one before the first: an ink edit undone and a slide hidden and
    /// shown again are no change. False for a session that holds no package from memory.
    #[must_use]
    pub fn package_changed(&self) -> bool {
        self.slides().held.as_ref().is_some_and(Held::changed)
    }
}

#[cfg(test)]
mod tests {
    use slideglance_pptx::InkFrame;

    use super::*;

    const FRAME: InkFrame = InkFrame {
        x: 0,
        y: 0,
        cx: 1,
        cy: 1,
    };

    fn add(part: &str, ink: &str, shape: u64) -> InkPartEdit {
        InkPartEdit::Add {
            part: part.into(),
            inkml: ink.as_bytes().to_vec(),
            frame: FRAME,
            shape,
        }
    }

    fn replace(part: &str, ink: &str) -> InkPartEdit {
        InkPartEdit::Replace {
            part: part.into(),
            inkml: ink.as_bytes().to_vec(),
            frame: FRAME,
        }
    }

    fn remove(part: &str) -> InkPartEdit {
        InkPartEdit::Remove { part: part.into() }
    }

    fn composed(edits: Vec<InkPartEdit>) -> Vec<InkPartEdit> {
        let mut list = Vec::new();
        for e in edits {
            compose(&mut list, e);
        }
        list
    }

    #[test]
    fn a_part_added_and_changed_is_added_with_its_last_strokes_and_keeps_its_shape() {
        assert_eq!(
            composed(vec![add("a", "1", 7), replace("a", "2"), replace("a", "3")]),
            vec![add("a", "3", 7)]
        );
    }

    #[test]
    fn a_part_added_and_taken_out_was_never_there() {
        assert_eq!(
            composed(vec![add("a", "1", 7), add("b", "2", 8), remove("a")]),
            vec![add("b", "2", 8)]
        );
    }

    #[test]
    fn a_part_of_the_file_changed_and_taken_out_is_taken_out() {
        assert_eq!(
            composed(vec![replace("a", "1"), replace("a", "2"), remove("a")]),
            vec![remove("a")]
        );
    }

    #[test]
    fn a_part_taken_out_and_added_again_under_its_name_is_changed() {
        assert_eq!(
            composed(vec![remove("a"), add("a", "9", 3)]),
            vec![replace("a", "9")]
        );
        // And the same again, after it was added anew and taken out.
        assert_eq!(
            composed(vec![
                remove("a"),
                add("a", "9", 3),
                remove("a"),
                add("a", "8", 4)
            ]),
            vec![replace("a", "8")]
        );
    }

    #[test]
    fn edits_the_package_cannot_take_in_order_stay_in_order_to_be_refused() {
        assert_eq!(
            composed(vec![add("a", "1", 1), add("a", "2", 2)]),
            vec![add("a", "1", 1), add("a", "2", 2)]
        );
    }

    #[test]
    fn the_names_follow_the_edits_recorded() {
        let mut held = Held::new(
            PackageBytes::from(Vec::new()),
            ReadLimits::default(),
            Unlocking::default(),
        );
        held.names = Some(BTreeSet::from(["x".to_string()]));
        held.record_ink(0, &[add("a", "1", 1), remove("x")]);
        assert_eq!(held.names(), &BTreeSet::from(["a".to_string()]));
        held.record_ink(0, &[remove("a")]);
        assert!(held.names().is_empty());
    }
}
