# Changelog

The embedding API of `typeslides-session` (the crate documentation's 「Embedding API」) and every
breaking change to it. Versions follow the workspace's.

## Unreleased

### Changed

- `Session`, `SessionThread`, `Event`, `Job`, `OpenError`, `QUIET`, `RequestId`, `ForeignProduct`,
  `Snapshot`, `Saved`, `Completion`, `Completed`, `BAKE_THREADS` and `ValueSourceError` are
  `typecore_session`'s, and `Work` is `typecore_doc`'s; this crate no longer names them. The
  presentation's constructors (`from_files`, `view_files`, `open`, `view`, `view_pptx*`,
  `open_browser`), its package, slide keys and change work, hiding slides, the slides' ink and the
  package held from memory are the methods of `SlidesSession`, implemented on the shared session.
  `SessionThread::start`, `set_slides_hidden` and `set_slide_ink` are the methods of `SlidesThread`
  (with `Opening`), the presentation's changes run as product jobs (`SessionThread::run_product`)
  and answered as `SlidesEvent` in `Event::Product`. `Snapshot::deck`, `slide_keys` and `slides`
  are the methods of `SlidesSnapshotOf`.

- `Snapshot::deck` and `Snapshot::slide_keys` are methods that read the presentation's part of the
  snapshot (`SlidesSnapshot`, which holds them as fields); `slide_keys()` is empty for a snapshot
  another product made.
- `Session::bakes` is `Option<&Bakes>`: `None` for a product that corrects no picture.
- The session is built for its product (`typecore_session::SessionProduct`), and keeps what the
  product keeps of it as `Box<dyn Any + Send>`, read with `Session::product_state` and
  `product_state_mut`.
- `SlideKeys` and `ChangeWork` are `typeslides_doc`'s, and the slides two builds differ in are found
  beside the build that made them (`typeslides_doc::changes_between`, `drawn_changes_between`).
  The session holds and reports them as before.
- `Event::Hidden`, `Event::Unverified`, `Event::Ink`, `Event::InkUnsaved` and
  `Event::InkSignatureDropped` are the variants of `SlidesEvent`, carried by `Event::Product` and
  read with `SlidesEvent::of`. `Snapshot::package`, `Snapshot::holds_package` and
  `Snapshot::package_changed` are the fields of `SlidesSnapshot`, carried by `Snapshot::product`
  and read with `Snapshot::slides`. Both readers refuse another product's value with
  `ForeignProduct`.
- `PartChanges` is `typeslides_registry::part`'s and names build units by `PartId` (a kind and a
  key) in `parts`, in place of slide keys in `slides`. A slide is the kind
  `typeslides_registry::kinds::SLIDE`: `contains(SLIDE, key)` and `keys(SLIDE)` read what `slides`
  held.
- A session that writes its deck (`Session::open`, `Session::open_browser`, `Session::from_files`)
  puts off computing its corrected pictures (`typeslides_registry::Bakes::set_deferred`): its
  builds show a provisional picture, the session computes the picture apart and builds again to
  take it. A session that views its deck computes them in its builds, as before.
- A computation of a corrected picture whose original cannot be read is reported by the build
  that takes it, as a failed one is, and not run again until a file changes.
- `Holder` gains `tab_opened`, the time a browser tab took the lock (`None` for a process).
- `Snapshot::files` (every file of the deck) is replaced by `Snapshot::font_files`, an
  `Arc<FontFiles>` of the deck's own font files under `fonts/`, which the session reads again only
  when a build was told a font file changed (`Session::font_files`) and every snapshot shares until
  then. A snapshot no longer copies the module sources.
- `SlidesSnapshot::model` is a `typecore_doc::SharedModel`, whose object asks for `Send` and `Sync`;
  `DocumentModel` no longer does.

### Added

- `Session::date_saves(clock)` gives the session the app's clock (`SaveClock`), by which every PPTX
  package it writes says when it was saved: the file followed, as its ink and the slides hidden are
  written, and the package `Session::export_package` gives. Without one a package keeps the time it
  states, as before.
- `Session::poll_bakes` reads the computations of corrected pictures that ended and builds once
  to take them; `Session::set_bake_waker` (desktop) gives the call each one makes when it ends;
  `Session::baking(original, corrections)` and `Session::bakes_idle` say what waits;
  `Session::bakes` gives the bakes a writer completes its copy of the deck with
  (`typeslides_registry::complete_bakes`); `BAKE_THREADS`. A `SessionThread` opened to write
  sends the snapshot of the build that takes a landed picture.
- `Session::value_source(element, path)` answers where a value of the evaluated tree was written
  and its chip (`typeslides_lang::ValueSource`), read through a `typeslides_lang::SourceIndex`
  the session brings to each tree it installs, in the same step; `Session::source_index_work` and
  `Session::source_index_held` give what the index did and holds. `ValueSourceError` says why
  there is no answer: no evaluated tree (`Unevaluated`), a document variant other than the default
  (`Variant`, refused), or the query's own refusal (`Query`).
- `SessionThread::run(id, job)` runs a `Job` (`Box<dyn FnOnce(&mut Session) -> Result<(),
  SessionError> + Send>`) on the session in the order of the thread's other commands and answers
  `Event::Done { id, result }`, followed by `Event::Built` when the job succeeded. `Event`,
  `OpenError`, `Job` and `RequestId` build on every target. `Event::Done` is a new variant: a
  match over `Event` takes it.
- `Opening::Write(path)` opens a deck folder to write it on a `SessionThread`, through the new
  `Session::open_following(root, fonts, progress)` (`Session::open` is the same without progress);
  a folder another session writes is answered `Event::Opened(Err(OpenError::Session(
  SessionError::Locked { holder })))`.
- `Session::set_ink_of_slides(&[(slide, &[InkEdit])])` keeps several slides' ink as one step of
  the history of a session that writes its deck, built once; each slide's change is the one
  `Session::set_slide_ink` makes of the same edits.
- The writing session in the browser (wasm): `Session::open_browser(BrowserFolder, fonts, progress)`
  over a folder the person picked (`BrowserFolder::local`, File System Access) or a folder of the
  origin private file system (`BrowserFolder::private`), under the deck's Web Locks lock: a second
  tab is refused with `SessionError::Locked`, whose `Holder` names the holding tab
  (`Holder::tab_opened`). Each change is noted for the host to write: `Session::take_writes`
  gives `BrowserWrites`, whose `write()` the host awaits behind the frame that made the change; a
  refused write gives `WriteFailure`, and `Session::refuse_writes` takes back what the folder
  holds and drops the history. A local folder's outside changes come from `Session::outside_poll`
  (`BrowserPoll::read`, every `QUIET`) and enter through `Session::take_outside`, which the
  desktop's watch uses too. `SessionError::Locked` builds on every target; `SessionError::Browser`
  is the browser's refusal. `QUIET` builds on every target.
- `BrowserFolder::private_names()` lists the deck folders of the origin private file system, and
  `BrowserFolder::remove_private(name)` removes one with its files (wasm).
- `SlideKeys`, the slides of a build by key and by slide layout, held by the session
  (`Session::slide_keys`) and shared by `Snapshot::slide_keys` until a build changes the slide count
  or the key or slide layout at an index. The session reads a build's changes from the slides the
  builder's memo made fresh (`typeslides_doc::Memo::fresh_slides`) and the slide layouts whose
  inherited parts changed, not from every slide; `Session::change_work` (`ChangeWork`) counts the
  slides read.
- `Snapshot::changes` (the slides whose applied values changed, `Session::take_changes`),
  `Snapshot::holds_package` and `Snapshot::package_changed`. `Snapshot::take` takes both change
  lists once per build; nothing else empties them.
- `Session::edit_changes(&[Change])` applies file creation, deletion, text patches and writes of
  files that are not text as one step of the history, atomically, with one build.
  `Session::evaluated()` lends the tree the last build evaluated from the files held.
- `Session::jump(completion, wanted)`: the rest of a first build opened with a slide first
  (`Completion`) is dropped between two of its steps, a preview of the slides at `wanted` replaces the
  build the session shows, and the rest starts again; answers the new `Completion`. `Completion` gives
  the memo back when it is dropped, and `Completion::has_stand_ins` says whether the preview stood in
  for slide modules.
- The embedding API declared: `Session`, `SessionThread`, `Event`, `Snapshot`, `SourcePatch`,
  `Saved` and `Waker`.
- Packages encrypted with a password: `Session::view_pptx_unlocked` and
  `Session::view_pptx_stepping_unlocked` take a `typeslides_pptx::Unlocking`, and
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
  `Session::take_ink_signature_dropped`, `Session::unwritten_ink`, `UNWRITTEN_LIMIT` (the edits that wait for the writer at most) and `InkLost` are the
  session's side of it. Dropping a
  `SessionThread` waits for the ink edits answered and not yet written.
- The PPTX package of a deck opened from memory written on request: `Session::export_package`
  writes the ink edits and the slides hidden from the show, which such a session holds in memory
  only, into the bytes it was opened from as a file is written (`Written { bytes, warnings }`; a
  digital signature a change breaks is dropped and named); `Session::package_changed` says
  whether the package an export would write differs from the last one written (an ink edit undone
  or a slide hidden and shown again is no change); `Session::holds_package` says whether there is a package to export; `SessionError::NoPackage` is the refusal of a session
  that holds no such package. `export_package` takes the bytes that fill the salts and keys of
  a package protected with a password, which comes back protected with the password that opened
  it; the session reads no source of randomness itself.
  A damaged package opened with its repair (`Unlocking::repair`) is exported repaired. A protected
  package opened though its integrity check failed is not sealed again with changes
  (`SessionError::Unverified`); one nothing changed in is given back as it was.
