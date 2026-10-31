# Changelog

The embedding API of `slideglance-session` (the crate documentation's 「Embedding API」) and every
breaking change to it. Versions follow the workspace's.

## Unreleased

### Added

- The embedding API declared: `Session`, `SessionThread`, `Event`, `Snapshot`, `SourcePatch`,
  `Saved` and `Waker`.
- Packages encrypted with a password: `Session::view_pptx_unlocked` and
  `Session::view_pptx_stepping_unlocked` take a `slideglance_pptx::Unlocking`, and
  `Opening::PptxUnlocked` opens such a package on a `SessionThread`. The password is kept with
  the watched file and used again when the file changes on disk.
