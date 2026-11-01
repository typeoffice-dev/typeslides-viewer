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
- Ink written into a PPTX file in the background: a thread, `SessionThread`, answers an ink edit
  once the sources take it and the slide is built, and a thread of its own writes the file,
  the edits that wait as one write. `InkSaved::ticket` numbers the edits answered;
  `Event::InkUnsaved { from, reason }` says that a write failed and every edit from that ticket
  on is taken back from the deck and the build; `Event::InkSignatureDropped` says that a write
  dropped the digital signature of the file. `Session::write_ink_in_background`,
  `Session::settle_ink_writes`, `Session::finish_ink_writes`, `Session::take_ink_lost`,
  `Session::take_ink_signature_dropped`, `Session::unwritten_ink` and `InkLost` are the
  session's side of it. Dropping a
  `SessionThread` waits for the ink edits answered and not yet written.
