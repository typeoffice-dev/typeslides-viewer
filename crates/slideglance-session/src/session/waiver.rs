//! The answer to an integrity question, bound to the bytes it was given for.
//!
//! A person who answers 「신뢰할 수 없는 파일」 with 「예」 waives the integrity check for the
//! file they were asked about. The session keeps the SHA-256 of that file's bytes with the
//! watched package: an import after a change on disk waives the check only while the file
//! still has those bytes, and otherwise runs it, so a package that fails it again is refused
//! as the first open was and the person is asked again.

use slideglance_doc::DeckError;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use sha2::{Digest, Sha256};
use slideglance_pptx::PptxError;
use typecore_doc::DocError;
use typecore_doc::Sources;
use typecore_package::Unlocking;
use typecore_package::deferred::PackageOrigin;
use typecore_package::{CryptoError, ReadLimits};

use super::import_pptx;

/// The SHA-256 of a file's bytes.
pub(super) type FileDigest = [u8; 32];

/// A PPTX file imported: its files, each slide's identifier in the package's slide list by its
/// key, and the digest the integrity check was waived for; `None` when it ran.
pub(super) struct Imported {
    pub(super) files: Sources,
    pub(super) slide_ids: BTreeMap<String, u32>,
    pub(super) waived: Option<FileDigest>,
}

/// What the waiver of a package's integrity check holds for.
#[derive(Clone, Copy)]
pub(super) enum Waiver {
    /// The check runs.
    Off,
    /// The check is waived for the bytes the file has now.
    Now,
    /// The check is waived while the file has these bytes.
    Bytes(FileDigest),
}

/// The SHA-256 of the bytes of `file`, read in blocks.
fn digest_of(file: &Path) -> io::Result<FileDigest> {
    let mut input = File::open(file)?;
    let mut hash = Sha256::new();
    let mut block = vec![0u8; 64 * 1024];
    loop {
        let n = input.read(&mut block)?;
        if n == 0 {
            return Ok(hash.finalize().into());
        }
        hash.update(&block[..n]);
    }
}

/// Imports the PPTX file `file` with the password of `unlocking`, the integrity check waived
/// as `waiver` says.
///
/// A file whose bytes changed while it was read is refused as [`CryptoError::Integrity`]: the
/// waiver does not cover what was read.
pub(super) fn import_file(
    file: &Path,
    limits: &ReadLimits,
    unlocking: &Unlocking,
    waiver: Waiver,
) -> Result<Imported, DocError> {
    let waived = match waiver {
        Waiver::Off => None,
        Waiver::Now => digest_of(file).ok(),
        Waiver::Bytes(digest) => digest_of(file).ok().filter(|now| *now == digest),
    };
    let waiving = Unlocking {
        password: unlocking.password.clone(),
        open_unverified: waived.is_some(),
        repair: unlocking.repair,
        language: unlocking.language,
        today: unlocking.today,
    };
    let (files, slide_ids) =
        import_pptx(PackageOrigin::File(file.to_path_buf()), limits, &waiving)?;
    if let Some(digest) = waived
        && digest_of(file).ok() != Some(digest)
    {
        return Err(DocError::from(DeckError::Read(PptxError::Encryption(
            CryptoError::Integrity,
        ))));
    }
    Ok(Imported {
        files,
        slide_ids,
        waived,
    })
}
