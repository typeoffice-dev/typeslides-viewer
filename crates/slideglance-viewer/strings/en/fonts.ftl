# Fonts: the lists behind the status bar, the downloads of font sets, and the names of the sets.

## A list of slides, in the popovers and the confirmations
viewer-fonts-slides = { $count ->
        [one] Slide { $slides }
       *[other] Slides { $slides }
    }

## Fonts neither the presentation nor the app holds
viewer-fonts-substituted-title = Fonts missing from the presentation and the app
viewer-fonts-replacement-row = { $name } → { $replacement }
viewer-fonts-substituted-hint = If the author puts the font files in the presentation's fonts folder, the slides are drawn again. Line breaks and character widths may differ from the original font.
viewer-fonts-not-drawn = Not drawn

## Fonts the presentation holds that were not read, and why
viewer-fonts-unread-title = Fonts in the presentation that could not be read
viewer-fonts-unread-row = { $name } · { $reason }
viewer-fonts-unread-hint = Text set in these fonts is drawn with the app's fonts.
viewer-fonts-unread-missing = The font file is missing from the presentation.
viewer-fonts-unread-compressed = The font is compressed in a way the app cannot read.
viewer-fonts-unread-malformed = The font file is damaged.
viewer-fonts-unread-not-a-font = The file is not a font file.
viewer-fonts-unread-not-enabled = Not used, because the presentation was saved with font embedding off.
viewer-fonts-unread-bare = Not used, because the font is not saved in the embedded font format.

## Fonts installed on this computer
viewer-fonts-installed-title = Drawn with fonts installed on this computer
viewer-fonts-installed-hint = On a computer without these fonts, other fonts are used and the layout may look different.
viewer-fonts-installed-row = { $name } · { $slides }
viewer-fonts-installed-turn-off = Turn off in Settings

# `$set` is the font set's id; Korean chooses a particle by it, English names the set the same way for all.

## Where a font set is downloaded from: a domain only, never the path or the file
viewer-fonts-place-address = { $address }
viewer-fonts-place-github = the { $repo } repository on GitHub ({ $address })
viewer-fonts-place-repo = the { $repo } repository on GitHub
viewer-fonts-place-more = { $more ->
        [0] { $first }
       *[other] { $first } and { $more } more
    }
viewer-fonts-place-unknown = an unknown place
viewer-fonts-place-mirror = the mirror { $address }
viewer-fonts-place-page = this page's server ({ $address })
viewer-fonts-place-page-bare = this page's server

## Font sets the presentation needs and the app has not downloaded
viewer-fonts-download-message = { $count ->
        [one] This presentation's slide { $slides } needs the { $set ->
   *[other] { $name }
} set ({ $size } MB). Downloaded from { $place }.
       *[other] This presentation's slides { $slides } need the { $set ->
   *[other] { $name }
} set ({ $size } MB). Downloaded from { $place }.
    }
viewer-fonts-download = Download
viewer-fonts-later = Later
viewer-fonts-cancel = Cancel
viewer-fonts-retry = Try Again
viewer-fonts-missing-title = Slide { $number } was not drawn because its font is missing
    .hint = Slide { $number } is drawn once you download the { $set ->
   *[other] { $name }
} set ({ $size } MB) from { $place }.
viewer-fonts-downloading-message = Downloading the { $set ->
   *[other] { $name }
} set · { NUMBER($received, minimumFractionDigits: 1, maximumFractionDigits: 1) }/{ NUMBER($total, minimumFractionDigits: 1, maximumFractionDigits: 1) } MB · from { $place }
viewer-fonts-downloading-title = The font is being downloaded
    .hint = Slide { $number } is drawn when it arrives.
viewer-fonts-failed-message = The { $set ->
   *[other] { $name }
} set ({ $size } MB) could not be downloaded from { $place }. { $reason }

## Before a show or a PDF starts with sets still missing
viewer-fonts-confirm-title = Some fonts have not been downloaded
viewer-fonts-confirm-message = { $count ->
        [one] Slide { $slides } needs the { $set ->
   *[other] { $name }
} set ({ $size } MB). Downloaded from { $place }.
       *[other] Slides { $slides } need the { $set ->
   *[other] { $name }
} set ({ $size } MB). Downloaded from { $place }.
    }
viewer-fonts-confirm-addresses = { $addresses }
viewer-fonts-confirm-hint = { $count ->
        [one] If you start without downloading, that slide shows a notice that its font is missing instead of the slide.
       *[other] If you start without downloading, those { $count } slides show a notice that their font is missing instead of the slide.
    }
viewer-fonts-confirm-start = Start Anyway
viewer-fonts-confirm-download-start = Download and Start
viewer-fonts-confirm-export = Export Anyway
viewer-fonts-confirm-download-export = Download and Export

## The list of font sets in Settings
viewer-fonts-column-name = Font
viewer-fonts-column-size = Size
viewer-fonts-column-state = State
viewer-fonts-state-included = Included in the app
viewer-fonts-state-downloaded = Downloaded
viewer-fonts-state-not-downloaded = Not downloaded
viewer-fonts-state-downloading = Downloading
viewer-fonts-delete = Delete
viewer-fonts-set-row = { $name } ({ $family })
viewer-fonts-set-base = Base fonts (Latin, Arabic, Hebrew, Devanagari, Thai, math)
viewer-fonts-set-sans-kr = Korean Gothic
viewer-fonts-set-sans-jp = Japanese Gothic
viewer-fonts-set-sans-sc = Simplified Chinese Gothic
viewer-fonts-set-sans-tc = Traditional Chinese Gothic
viewer-fonts-set-serif-kr = Korean Serif
viewer-fonts-set-serif-jp = Japanese Serif
viewer-fonts-set-serif-sc = Simplified Chinese Serif
viewer-fonts-set-serif-tc = Traditional Chinese Serif
