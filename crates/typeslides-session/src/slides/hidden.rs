//! Hiding slides from the slide show: the one change a session that views its deck makes.
//!
//! The slide's state is written where the deck lives. In a deck folder, the slide element's
//! `hidden` prop is written into its source under the folder's write lock, taken for the write
//! alone, so a session writing the deck refuses it with its holder named. In a PPTX file, the
//! slide part's `show` attribute is written into the package, every other entry copied as
//! stored ([`set_slides_hidden`]), the part being the one of the slide's identifier in the
//! package's slide list ([`PackageSlides`]), and the imported sources take the same change; a package
//! encrypted with a password is refused ([`SlidesError::Package`]), since writing it would need
//! it encrypted again. A deck read
//! from memory takes it in memory only ([`Saved::Memory`]). In every case the sources change by
//! patches and the deck is built again through the fast path, which builds again the slides
//! whose sources changed.
//!
//! A session that views its deck keeps no history, so the change is not undone; hiding a slide
//! and showing it again writes its sources back as they were. A session that writes its deck
//! records the change as a step of its history like any other edit.
//!
//! The session's own write reaches its watch like a change from outside: a PPTX file written is
//! known by its length and time ([`Stamp`]) and not imported again.

#[cfg(not(target_arch = "wasm32"))]
use super::ink::InkOps;
use crate::product::SlidesOf;
use crate::slides::PackageSlides;
use std::collections::BTreeSet;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

#[cfg(not(target_arch = "wasm32"))]
use typecore_doc::write_by_rename;
#[cfg(not(target_arch = "wasm32"))]
use typecore_package::ReadLimits;
use typeslides_doc::{DeckModel, slides_hidden_patches};
#[cfg(not(target_arch = "wasm32"))]
use typeslides_pptx::{SavedAt, SlideId, set_slides_hidden};

#[cfg(not(target_arch = "wasm32"))]
use crate::PRESENTATION_FOLDER;
use crate::SlidesError;
#[cfg(not(target_arch = "wasm32"))]
use typecore_session::FollowedPlace;
use typecore_session::Saved;
use typecore_session::Session;
use typecore_session::SessionError;
use typecore_session::SourcePatch;
#[cfg(not(target_arch = "wasm32"))]
use typecore_session::Stamp;
#[cfg(not(target_arch = "wasm32"))]
use typecore_session::WriteLock;
use typecore_session::{Change, Entry, Origin};

/// The presentation's operations of this module on a session.
pub(crate) trait HiddenOps: Sized {
    fn set_slides_hidden(
        &mut self,
        slides: &BTreeSet<usize>,
        hidden: bool,
    ) -> Result<Saved, SessionError>;
    #[cfg(not(target_arch = "wasm32"))]
    fn write_hidden(
        &mut self,
        slides: &[SlideId],
        hidden: bool,
    ) -> Result<(Option<WriteLock>, bool), SessionError>;
}

impl HiddenOps for Session {
    fn set_slides_hidden(
        &mut self,
        slides: &BTreeSet<usize>,
        hidden: bool,
    ) -> Result<Saved, SessionError> {
        // The package is written whole from the file on disk: the ink written later goes first.
        #[cfg(not(target_arch = "wasm32"))]
        self.wait_for_ink_writes();
        let built = match (self.built(), self.problem()) {
            (Some(built), None) => built,
            _ => return Err(SessionError::Unbuilt),
        };
        let changes: Vec<Change> = slides_hidden_patches(built, self.files(), slides, hidden)
            .map_err(SlidesError::Hidden)?
            .into_iter()
            .map(|p| {
                Change::Patch(SourcePatch {
                    file: p.file,
                    range: p.range,
                    text: p.text,
                })
            })
            .collect();
        // What each slide's state is now, for the package's record of what differs from the one
        // opened.
        let deck_model = DeckModel::of(built);
        let before: Vec<(usize, bool)> = slides
            .iter()
            .map(|slide| {
                let hidden_now = deck_model
                    .deck
                    .slides
                    .get(*slide)
                    .is_some_and(|s| s.slide.show == Some(false));
                (*slide, hidden_now)
            })
            .collect();
        let saved = self.saved_to();
        if changes.is_empty() {
            return Ok(saved);
        }
        if !self.is_viewing() {
            self.edit_changes(&changes)?;
            return Ok(saved);
        }
        let of_package = self.package_slides(slides.iter().copied())?;
        #[cfg(not(target_arch = "wasm32"))]
        let (_lock, signature_dropped) = self.write_hidden(&of_package, hidden)?;
        let entry = Entry {
            origin: Origin::Edit,
            changes,
            parts: Vec::new(),
            mark: None,
        };
        let back = self.apply_unrecorded(&entry)?;
        let touched = entry.files();
        if let Err(e) = self.write_files(&touched) {
            self.apply_unrecorded(&back)?;
            return Err(e);
        }
        if let Some(held) = &mut self.slides_mut().held {
            let states = before.iter().map(|(_, was)| *was);
            held.record_hidden(of_package.into_iter().zip(states), hidden);
        }
        self.rebuild(touched);
        #[cfg(not(target_arch = "wasm32"))]
        if signature_dropped {
            return Ok(Saved::FileSignatureDropped);
        }
        Ok(saved)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn write_hidden(
        &mut self,
        slides: &[SlideId],
        hidden: bool,
    ) -> Result<(Option<WriteLock>, bool), SessionError> {
        let at = self.slides().saved_at();
        match self.followed_place() {
            Some(FollowedPlace::Folder { root }) => {
                Ok((Some(WriteLock::acquire(root, &PRESENTATION_FOLDER)?), false))
            }
            Some(FollowedPlace::Package { .. }) if slides.is_empty() => {
                Err(SlidesError::NoPackage.into())
            }
            Some(FollowedPlace::Package { file, limits, own }) => {
                let (stamp, signature_dropped) = write_package(file, limits, (slides, hidden), at)?;
                own.set(stamp);
                Ok((None, signature_dropped))
            }
            None => Ok((None, false)),
        }
    }
}

/// Writes the slides' hidden state into the PPTX file `file`, read within `limits`, by a file
/// renamed into its place, saved at `at`; returns the file as written and whether writing dropped
/// a digital signature.
#[cfg(not(target_arch = "wasm32"))]
fn write_package(
    file: &Path,
    limits: &ReadLimits,
    (slides, hidden): (&[SlideId], bool),
    at: Option<SavedAt>,
) -> Result<(Stamp, bool), SessionError> {
    let io = |error| SessionError::Io {
        path: file.to_path_buf(),
        error,
    };
    let bytes = std::fs::read(file).map_err(io)?;
    let slides = slides.iter().copied().collect();
    let written =
        set_slides_hidden(&bytes, &slides, hidden, limits, at).map_err(SlidesError::Package)?;
    if written.bytes != bytes {
        write_by_rename(file, &written.bytes).map_err(io)?;
    }
    Ok((Stamp::of(file).map_err(io)?, !written.warnings.is_empty()))
}
