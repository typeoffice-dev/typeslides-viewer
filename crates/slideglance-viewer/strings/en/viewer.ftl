# The viewer's window, views, navigation and the messages the apps around it show.

viewer-window-title = SlideGlance Viewer

## Navigation and zoom
viewer-slide-position = Slide { $number } of { $count }
viewer-slide-hidden = { $number } (hidden)
viewer-hide-failed = The slides could not be hidden or shown. { $reason }
viewer-signature-dropped = This file was digitally signed, and this change altered a part the signature covers, so the signature was removed.
viewer-hide-memory = This presentation is not saved to a file, so hidden slides go back as they were when this window closes.
viewer-ink-failed = The ink could not be saved. { $reason }
viewer-ink-memory = This presentation is not saved to a file, so the ink is gone when this window closes.
viewer-ink-full = No more ink can be drawn on this slide.
viewer-zoom-percent = { $percent }%
viewer-zoom-slider = Zoom
viewer-find-hit = { $index }/{ $count }
viewer-find-count = { $count } found
viewer-find-none = No results

## Slide show, reading and presenter views
viewer-show-notes = Speaker Notes
viewer-show-at-end = End of Show
viewer-show-ended = End of slide show. Click to exit.
    .touch = End of slide show. Tap to exit.

## What the status line says
viewer-deck-problem = The presentation could not be built. { $reason }
viewer-deck-faces = The fonts of the presentation cannot be read.
viewer-slide-failed = Slide { $number } could not be drawn. { $reason }
viewer-slide-partial = Slide { $number } is drawn without an element its effect cannot draw.
viewer-watch-failed = The presentation folder cannot be watched. { $reason }
viewer-fonts-unread = The app fonts cannot be read.
viewer-fonts-no-face = The app fonts hold no usable font.
viewer-fonts-installed-only = The app fonts cannot be read, so slides are drawn with the fonts installed on this computer.

## The apps: opening a presentation and fetching the fonts
viewer-open-failed = The presentation cannot be opened.
viewer-fetching-fonts = Downloading the app fonts from { $place }
viewer-fetching-faces = Downloading the fonts the presentation asks for ({ $count }) from { $place }
viewer-fonts-unfetched = Some app fonts could not be downloaded from { $place }. Not downloaded: { $files }

## Changes made to the open presentation from outside
viewer-refresh-changed = The file changed.
viewer-refresh-reload = Reload
viewer-refresh-updated = The file changed. Showing the latest version.
viewer-refresh-failed = Couldn't open the changed file. Showing the previous version.
viewer-refresh-details = Details
viewer-refresh-details-ok = OK
viewer-locator-invalid = The pasted text isn't a slide or element location.
viewer-locator-not-found = Nothing in this presentation matches the pasted location.
viewer-locator-changed = Slide { $number } has changed since its location was copied.
viewer-draw-more = More
viewer-draw-touch = Draw with Touch
viewer-draw-area-pen = Slide { $number }, Pen, { $count ->
    [one] { $count } ink stroke
   *[other] { $count } ink strokes
}
viewer-draw-area-pencil = Slide { $number }, Pencil, { $count ->
    [one] { $count } ink stroke
   *[other] { $count } ink strokes
}
viewer-draw-area-highlighter = Slide { $number }, Highlighter, { $count ->
    [one] { $count } ink stroke
   *[other] { $count } ink strokes
}
viewer-draw-area-eraser = Slide { $number }, Eraser, { $count ->
    [one] { $count } ink stroke
   *[other] { $count } ink strokes
}
viewer-draw-area-part-eraser = Slide { $number }, Part Eraser, { $count ->
    [one] { $count } ink stroke
   *[other] { $count } ink strokes
}
viewer-draw-area-select = Slide { $number }, Select Ink, { $count ->
    [one] { $count } ink stroke
   *[other] { $count } ink strokes
}
viewer-draw-area-segment-eraser = Slide { $number }, Segment Eraser, { $count ->
    [one] { $count } ink stroke
   *[other] { $count } ink strokes
}
