# Fonts: the lists behind the status bar, the downloads of font sets, and the names of the sets.

## A list of slides, in the popovers and the confirmations
viewer-fonts-slides = { $count ->
        [one] Slide { $slides }
       *[other] Slides { $slides }
    }

## Fonts neither the presentation nor the app holds
viewer-fonts-substituted-title = Fonts missing from the presentation and the app
viewer-fonts-substituted-hint = If the author puts the font files in the presentation's fonts folder, the slides are drawn again. Line breaks and character widths may differ from the original font.

## Fonts the presentation holds that were not read, and why
viewer-fonts-unread-title = Fonts in the presentation that could not be read
viewer-fonts-unread-missing = The font file is missing from the presentation.
viewer-fonts-unread-not-enabled = Not used, because the presentation was saved with font embedding off.

## Fonts installed on this computer

# `$set` is the font set's id; Korean chooses a particle by it, English names the set the same way for all.

## Where a font set is downloaded from: a domain only, never the path or the file

## Font sets the presentation needs and the app has not downloaded
viewer-fonts-download-message = { $count ->
        [one] This presentation's slide { $slides } needs the { $set ->
   *[other] { $name }
} set ({ $size } MB). Downloaded from { $place }.
       *[other] This presentation's slides { $slides } need the { $set ->
   *[other] { $name }
} set ({ $size } MB). Downloaded from { $place }.
    }

## Before a show or a PDF starts with sets still missing
viewer-fonts-confirm-message = { $count ->
        [one] Slide { $slides } needs the { $set ->
   *[other] { $name }
} set ({ $size } MB). Downloaded from { $place }.
       *[other] Slides { $slides } need the { $set ->
   *[other] { $name }
} set ({ $size } MB). Downloaded from { $place }.
    }

## The list of font sets in Settings
viewer-fonts-installed-row = { $name } · { $slides }
viewer-fonts-missing-title = Slide { $number } was not drawn because its font is missing
    .hint = Slide { $number } is drawn once you download the { $set ->
   *[other] { $name }
} set ({ $size } MB) from { $place }.
viewer-fonts-downloading-title = The font is being downloaded
    .hint = Slide { $number } is drawn when it arrives.
viewer-fonts-confirm-hint = { $count ->
        [one] If you start without downloading, that slide shows a notice that its font is missing instead of the slide.
       *[other] If you start without downloading, those { $count } slides show a notice that their font is missing instead of the slide.
    }
