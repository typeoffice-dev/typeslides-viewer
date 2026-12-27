# The font sets a presentation needs and the app has not downloaded: the bar that asks before a set
# is downloaded, the card in the place of a slide that waits, the question before a show or an
# export, and the rows of the settings.

# `$set` is the font set's id; Korean chooses a particle by it, English names the set the same way for all.

## The bar that asks before a set is downloaded
viewer-fonts-download-message = { $count ->
        [one] This presentation's slide { $pages } needs the { $set ->
   *[other] { $name }
} set ({ $size } MB). Downloaded from { $place }.
       *[other] This presentation's slides { $pages } need the { $set ->
   *[other] { $name }
} set ({ $size } MB). Downloaded from { $place }.
    }

## The question before a show or an export starts with sets still missing
viewer-fonts-confirm-message = { $count ->
        [one] Slide { $pages } needs the { $set ->
   *[other] { $name }
} set ({ $size } MB). Downloaded from { $place }.
       *[other] Slides { $pages } need the { $set ->
   *[other] { $name }
} set ({ $size } MB). Downloaded from { $place }.
    }
viewer-fonts-confirm-hint = { $count ->
        [one] If you start without downloading, that slide shows a notice that its font is missing instead of the slide.
       *[other] If you start without downloading, those { $count } slides show a notice that their font is missing instead of the slide.
    }

## The card in the place of a slide
viewer-fonts-missing-title = Slide { $number } was not drawn because its font is missing
    .hint = Slide { $number } is drawn once you download the { $set ->
   *[other] { $name }
} set ({ $size } MB) from { $place }.
viewer-fonts-downloading-title = The font is being downloaded
    .hint = Slide { $number } is drawn when it arrives.

## The rows of the settings
viewer-settings-fetch-all = Download all
    .description = Downloads every font the app does not include. Download them before presenting somewhere without an internet connection.
viewer-settings-installed-fonts = Use fonts installed on this computer
    .description = After the embedded fonts and the presentation's fonts folder, and before the app's fonts, the fonts installed on this computer are used. On another computer the same presentation may be laid out differently.

## Why a font the presentation supplies was not read
viewer-fonts-unread-missing = The font file is missing from the presentation.
viewer-fonts-unread-not-enabled = Not used, because the presentation was saved with font embedding off.

## When the app fonts cannot be read
viewer-fonts-installed-only = The app fonts cannot be read, so slides are drawn with the fonts installed on this computer.
