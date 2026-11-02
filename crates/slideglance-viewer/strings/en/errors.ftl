# Why something failed, one sentence for each kind of failure. A message that reports a
# failure holds one of these as its $reason; the apps never show an error's own text.

## The presentation's source
viewer-reason-source = { $count ->
        [one] The source has one problem.
       *[other] The source has { $count } problems.
    }
viewer-reason-script = The script of the presentation did not run.
viewer-reason-structure = The slides, slide layouts and masters of the presentation do not fit together.
viewer-reason-layout = The slides could not be laid out.

## A PPTX file
viewer-reason-encrypted = The file is protected with a password.
viewer-reason-wrong-password = The password is incorrect.
viewer-reason-integrity = The file may have been changed without permission or damaged.
viewer-reason-encryption-unsupported = The file is encrypted in a way the viewer does not support.
viewer-reason-encryption-damaged = The encrypted file is damaged.
viewer-reason-old-format = The file is in a presentation format too old for the viewer to open. Open it in a current presentation app and save it in a newer format.
viewer-reason-needs-repair = The file needs repair before it can be opened.
viewer-reason-not-package = The file is not a PPTX file or it is damaged.
viewer-reason-read-failed = The file could not be read.
viewer-reason-no-presentation = The file holds no presentation.
viewer-reason-too-large = The file is larger than the { $size } MB the viewer opens.
viewer-reason-too-much-content = The file holds more content than the viewer reads ({ $size } MB).
viewer-reason-too-much-structure = The slide data of the file is larger than the viewer reads ({ $size } MB).
viewer-reason-part-too-large = A picture or other file of the presentation is larger than the viewer loads at once ({ $size } MB).
viewer-reason-too-many-parts = The file is made of more parts than the viewer reads.
viewer-reason-asset = A picture or other file of the presentation could not be loaded.

## A presentation folder
viewer-reason-folder-unreadable = Check that the folder exists and can be read.
viewer-reason-folder-watch = Changes made later are not shown.
viewer-reason-locked = Another program is writing the presentation.

## Hiding a slide
viewer-reason-hide-unbuilt = The presentation's source has problems, so its slides cannot be found.
viewer-reason-hide-shared = Slide { $number } is made by the same code as other slides and cannot be changed on its own.
viewer-reason-hide-written = Whether slide { $number } is hidden is computed by its code and cannot be changed here.
viewer-reason-hide-package = The PPTX file could not be written.

## Keeping or changing ink
viewer-reason-ink-written = The ink of slide { $number } is not written in its source where it can be changed.
viewer-reason-ink-package = The ink could not be written into the PPTX file.
viewer-reason-unverified = The file failed its integrity check when it was opened, so the changes are not written into it under a new seal.
viewer-reason-no-random = The browser gave no random numbers to protect the file with its password.
viewer-reason-ink-authored = Slide { $number } was written by hand, not imported from a PPTX file, so it cannot hold ink.

## A slide
viewer-reason-slide = The picture of this slide cannot be read. Fixing the picture draws it again.
viewer-reason-slide-waiting = It was not drawn because its font is missing.
viewer-reason-slide-unsupported = This slide holds something the viewer cannot draw yet.

## Fonts
viewer-reason-deck-font = A font of the presentation cannot be read.
viewer-reason-download = The font file could not be downloaded. Check the network connection.
viewer-reason-download-missing = The server has no such font file.
viewer-reason-download-corrupt = The downloaded font file is damaged.

## The PDF
viewer-reason-pdf-no-slides = There is no slide to export.
viewer-reason-pdf-slide = Slide { $number } could not be drawn. { $reason }
viewer-reason-pdf-page = Page { $number } holds a drawing, picture or link the PDF cannot hold.
viewer-reason-write = The file could not be written. Check that the folder exists and can be written to.
viewer-reason-write-denied = The folder cannot be written to. Choose another folder.

## Anything else
viewer-reason-unknown = An unexpected problem occurred.
viewer-reason-merge-parts = The edit could not be written into the presentation's file: its parts or relationships do not fit the change.
viewer-reason-merge-strict = The file is saved as Strict Open XML, into which an edit cannot be written in place. Save it in the usual presentation format and open that.
