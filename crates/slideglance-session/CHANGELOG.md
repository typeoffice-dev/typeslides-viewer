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
- A slide's ink kept, changed and taken out: `Session::set_slide_ink`,
  `SessionThread::set_slide_ink`, `Event::Ink` and `InkSaved`; `SessionError::Ink` and
  `SessionError::InkPackage` say why an ink edit was refused.
