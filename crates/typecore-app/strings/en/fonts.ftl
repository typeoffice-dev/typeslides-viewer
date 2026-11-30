viewer-fonts-replacement-row = { $name } → { $replacement }

viewer-fonts-not-drawn = Not drawn

viewer-fonts-unread-row = { $name } · { $reason }

viewer-fonts-unread-hint = Text set in these fonts is drawn with the app's fonts.

viewer-fonts-unread-compressed = The font is compressed in a way the app cannot read.

viewer-fonts-unread-malformed = The font file is damaged.

viewer-fonts-unread-not-a-font = The file is not a font file.

viewer-fonts-unread-bare = Not used, because the font is not saved in the embedded font format.

viewer-fonts-installed-title = Drawn with fonts installed on this computer

viewer-fonts-installed-hint = On a computer without these fonts, other fonts are used and the layout may look different.

viewer-fonts-installed-turn-off = Turn off in Settings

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

viewer-fonts-download = Download

viewer-fonts-later = Later

viewer-fonts-cancel = Cancel

viewer-fonts-retry = Try Again

viewer-fonts-downloading-message = Downloading the { $set ->
   *[other] { $name }
} set · { NUMBER($received, minimumFractionDigits: 1, maximumFractionDigits: 1) }/{ NUMBER($total, minimumFractionDigits: 1, maximumFractionDigits: 1) } MB · from { $place }

viewer-fonts-failed-message = The { $set ->
   *[other] { $name }
} set ({ $size } MB) could not be downloaded from { $place }. { $reason }

viewer-fonts-confirm-title = Some fonts have not been downloaded

viewer-fonts-confirm-addresses = { $addresses }

viewer-fonts-confirm-start = Start Anyway

viewer-fonts-confirm-download-start = Download and Start

viewer-fonts-confirm-export = Export Anyway

viewer-fonts-confirm-download-export = Download and Export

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
