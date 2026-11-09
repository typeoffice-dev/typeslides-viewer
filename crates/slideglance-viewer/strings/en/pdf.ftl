# The PDF export: its dialog, the question when the file exists, the progress, the bar that
# says where the file went or why there is none.

## The dialog
viewer-pdf-dialog = Export to PDF
viewer-pdf-file-name = File name
viewer-pdf-location = Location
viewer-pdf-location-value = { $folder }
viewer-pdf-location-choose = Choose folder
viewer-pdf-hidden = Include hidden slides ({ $count ->
        [one] 1 slide
       *[other] { $count } slides
    })
viewer-pdf-hint = { $count ->
        [one] Exports 1 slide
       *[other] Exports { $count } slides
    }, one per page. The text can be selected and searched in the PDF.
viewer-pdf-cancel = Cancel
viewer-pdf-variant = Exports the document variant you view ({ $names }).
viewer-pdf-installed = { $count ->
        [one] Slide { $slides } was
       *[other] Slides { $slides } were
    } laid out with a font installed on this computer ({ $name }). Opened on another computer, the layout may differ.
viewer-pdf-run = Export

## The question when the file exists
viewer-pdf-exists-title = A file with this name exists
viewer-pdf-exists = The file “{ $file }” already exists in the { $folder } folder. Replace it?
    .hint = The old file cannot be restored. To keep it, cancel and change the file name.
viewer-pdf-replace = Replace

## The status line while it runs
viewer-pdf-progress = Exporting to PDF · { $done }/{ $total }

## The bar after it ended
viewer-pdf-done = Saved the file “{ $file }” in the { $folder } folder.
viewer-pdf-done-partly = Saved the file “{ $file }” in the { $folder } folder. { $reason }
viewer-pdf-page = page { $number }
viewer-pdf-left-out-text = Some text on { $pages } is drawn as outlines only, so it cannot be selected or searched in the PDF.
viewer-pdf-left-out-svg = Part of an SVG picture on { $pages } could not be drawn.
viewer-pdf-left-out-both = Some text on { $text_pages } is drawn as outlines only, so it cannot be selected or searched in the PDF. Part of an SVG picture on { $svg_pages } could not be drawn.
viewer-pdf-failure = The PDF could not be made. { $reason }
viewer-pdf-reveal = Show in Finder
viewer-pdf-open = Open
viewer-pdf-retry = Try again
viewer-pdf-close = Close
viewer-pdf-open-failed = The file “{ $file }” could not be opened.

## Why an export failed
viewer-pdf-cause-no-slides = There is no slide to export.
viewer-pdf-cause-not-built = The presentation has not built yet.
viewer-pdf-cause-fonts = The presentation's fonts cannot be read.
viewer-pdf-cause-slide = The content of slide { $number } could not be drawn.
viewer-pdf-cause-picture = A picture on slide { $number } cannot be read.
viewer-pdf-cause-effect = An effect on slide { $number } could not be drawn.
viewer-pdf-cause-link = A link on slide { $number } cannot be put in a document.
viewer-pdf-cause-face = A font on slide { $number } cannot be read.
viewer-pdf-cause-document = The PDF document could not be put together.
viewer-pdf-cause-write-denied = The folder does not allow writing.
viewer-pdf-cause-folder-missing = The folder cannot be found.
viewer-pdf-cause-disk-full = There is not enough storage space.
viewer-pdf-cause-write-failed = The file could not be written.
viewer-pdf-cause-appeared = A file with the same name appeared during the export.
viewer-pdf-cause-unstarted = The export could not be started.
viewer-pdf-cause-interrupted = The export was interrupted.

## The web page: the PDF goes to the browser's downloads
viewer-pdf-downloaded = “{ $file }” was downloaded.
viewer-pdf-download-failed = The PDF could not be downloaded.
