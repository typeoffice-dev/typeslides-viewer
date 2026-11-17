# Why something failed, one sentence for each kind of failure. A message that reports a
# failure holds one of these as its $reason; the apps never show an error's own text.

## A PPTX file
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
