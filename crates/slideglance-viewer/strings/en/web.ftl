# The web page around the viewer.

# The page bar's Open and the menu it opens: the browser picks a folder or a file, not both.
viewer-web-open = Open Presentation…
viewer-web-open-folder = Open Folder…
viewer-web-open-file = Open File…
viewer-web-no-deck-title = No presentation is open
    .hint = Choosing a presentation folder or PPTX file, or dropping one on this page, reads it in this browser only. The files are not uploaded anywhere.
# What the empty page says on a browser that picks no folders (iPadOS).
viewer-web-file-only-hint = Choosing a PPTX file, or dropping one on this page, reads it in this browser only. The file is not uploaded anywhere.
# What the empty page says on a phone, which takes no drop from another app.
viewer-web-phone-hint = Choosing a PPTX file reads it in this browser only. The file is not uploaded anywhere.
viewer-web-fonts-progress = Downloading the app fonts from { $place } · { $number }/{ $count }
viewer-web-fonts-failed-message = The app fonts could not be downloaded from { $place }. { $reason }
viewer-web-retry = Try Again
viewer-web-slow-origin = At this address the browser runs the viewer slowly, so opening a presentation can take minutes. Open it at an HTTPS address.

## The page while it loads the viewer, before the viewer runs (index.html; scripts/build-web.sh
## writes these into the page for every language).
viewer-web-loading-download = Downloading the viewer
viewer-web-loading-prepare = Getting the viewer ready
viewer-web-loading-start = Almost ready.
viewer-web-loading-amount = { $received }/{ $total } MB · { $percent }%
viewer-web-loading-received = { $received } MB downloaded
viewer-web-loading-bar = Viewer download
viewer-web-startup-failed-title = This browser could not start SlideGlance Viewer
    .hint = Open it in Safari on iPadOS 16.4 or later, or in a current Chrome, Edge or Firefox.
viewer-web-startup-failed-reason = Reason
viewer-web-fonts-failed-title = The presentation cannot be drawn without fonts
    .hint = Check the network connection and try again.
