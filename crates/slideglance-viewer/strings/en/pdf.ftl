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

## The bar after it ended
viewer-pdf-close = Close

## Why an export failed
viewer-pdf-cause-no-slides = There is no slide to export.
viewer-pdf-cause-not-built = The presentation has not built yet.
viewer-pdf-cause-fonts = The presentation's fonts cannot be read.
viewer-pdf-cause-slide = The content of slide { $number } could not be drawn.
viewer-pdf-cause-picture = A picture on slide { $number } cannot be read.
viewer-pdf-cause-effect = An effect on slide { $number } could not be drawn.
viewer-pdf-cause-link = A link on slide { $number } cannot be put in a document.
viewer-pdf-cause-face = A font on slide { $number } cannot be read.

## The web page: the PDF goes to the browser's downloads
viewer-pdf-downloaded = “{ $file }” was downloaded.
viewer-pdf-download-failed = The PDF could not be downloaded.
