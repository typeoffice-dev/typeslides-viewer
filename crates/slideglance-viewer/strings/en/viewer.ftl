# The viewer's screen text: its window, views, status line and the apps around it.

viewer-window-title = SlideGlance Viewer

## Views (PowerPoint's names)
viewer-view-normal = Normal
viewer-view-sorter = Slide Sorter
viewer-view-reading = Reading View
viewer-view-show = Slide Show
viewer-view-presenter = Presenter View
viewer-export-pdf = Export PDF

## Navigation and zoom
viewer-slide-position = { $number } / { $count }
viewer-slide-hidden = { $number } (hidden)
viewer-previous-slide = Previous Slide
viewer-next-slide = Next Slide
viewer-zoom-fit = Fit
viewer-zoom-percent = { $percent }%
viewer-find = Find
viewer-find-hit = { $index } of { $count }
viewer-find-count = { $count } found
viewer-find-none = No match

## Slide show, reading and presenter views
viewer-reading-exit = Exit
viewer-show-end = End Show
viewer-show-next = Next
viewer-show-previous = Previous
viewer-show-notes = Notes
viewer-show-at-end = End
viewer-show-ended = End of slide show, click to exit.

## What the slide area and status line say
viewer-no-deck = No deck is open.
viewer-not-built = The deck has not built.
viewer-no-slides = The deck has no slides.
viewer-deck-problem = The deck does not build: { $problem }
viewer-deck-faces = The deck's faces: { $error }
viewer-slide-failed = Slide { $number }: { $error }
viewer-watch-failed = The deck folder: { $error }
viewer-fonts-unread = The app font set: { $error }
viewer-fonts-no-face = The app font set reads no face: { $file }

## The apps: opening a deck and saving its PDF
viewer-usage = Give the deck folder: slideglance-viewer <deck folder>
viewer-open-failed = { $path }: { $error }
viewer-open-folder = Open deck folder
viewer-fetching-fonts = Fetching the app font set
viewer-fetching-faces = Fetching the fonts the deck asks for ({ $count })
viewer-fonts-unfetched = App fonts not fetched: { $files }
viewer-pdf-saved = Saved { $path }
viewer-pdf-saved-partly = Saved { $path }; { $kinds ->
        [one] one kind of content
       *[other] { $kinds } kinds of content
    } left out of some pages
viewer-pdf-no-folder = No deck folder to save the PDF beside
viewer-pdf-failed = The PDF: { $error }
viewer-pdf-write-failed = { $path }: { $error }
viewer-pdf-downloaded = Downloaded { $file }
viewer-pdf-download-failed = The PDF download: { $error }
