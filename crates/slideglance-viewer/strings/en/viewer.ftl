# The viewer's window, views, navigation and the messages the apps around it show.

viewer-window-title = SlideGlance Viewer

## Views
viewer-view-normal = Normal
viewer-view-sorter = Slide Sorter
viewer-view-reading = Reading View
viewer-view-show = Slide Show
viewer-view-presenter = Presenter View
viewer-export-pdf = Export to PDF

## Navigation and zoom
viewer-slide-position = Slide { $number } of { $count }
viewer-slide-hidden = { $number } (hidden)
viewer-previous-slide = Previous Slide
viewer-next-slide = Next Slide
viewer-zoom-fit = Fit to Window
viewer-zoom-percent = { $percent }%
viewer-find = Find
viewer-find-hit = { $index }/{ $count }
viewer-find-count = { $count } found
viewer-find-none = No results

## Slide show, reading and presenter views
viewer-reading-exit = Exit
viewer-show-end = End Show
viewer-show-next = Next
viewer-show-previous = Previous
viewer-show-notes = Speaker Notes
viewer-show-at-end = End of Show
viewer-show-ended = End of slide show. Click to exit.

## What the status line says
viewer-deck-problem = The presentation could not be built. { $reason }
viewer-deck-faces = The fonts of the presentation cannot be read.
viewer-slide-failed = Slide { $number } could not be drawn. { $reason }
viewer-watch-failed = The presentation folder cannot be watched. { $reason }
viewer-fonts-unread = The app fonts cannot be read.
viewer-fonts-no-face = The app fonts hold no usable font.

## The apps: opening a presentation and saving its PDF
viewer-usage = Give the presentation folder: slideglance-viewer <presentation folder>
viewer-open-failed = The presentation cannot be opened.
viewer-open-failed-folder = The “{ $name }” folder cannot be opened. { $reason }
viewer-open-failed-file = The “{ $name }” file cannot be opened. { $reason }
viewer-open-folder = Open Presentation Folder…
viewer-fetching-fonts = Downloading the app fonts
viewer-fetching-faces = Downloading the fonts the presentation asks for ({ $count })
viewer-fonts-unfetched = Some app fonts could not be downloaded.
viewer-pdf-saved = “{ $file }” was saved in the “{ $folder }” folder.
viewer-pdf-saved-partly = “{ $file }” was saved in the “{ $folder }” folder. Some pages leave out { $kinds ->
        [one] one kind of content
       *[other] { $kinds } kinds of content
    }.
viewer-pdf-no-folder = There is no presentation folder to save the PDF in.
viewer-pdf-failed = The PDF could not be created.
viewer-pdf-failed-reason = The PDF could not be created. { $reason }
viewer-pdf-write-failed = “{ $file }” could not be saved. { $reason }
viewer-pdf-downloaded = “{ $file }” was downloaded.
viewer-pdf-download-failed = The PDF could not be downloaded.
