# Fonts: the lists behind the status bar.

## A list of slides, in the popovers and the confirmations
viewer-fonts-slides = { $count ->
        [one] Slide { $pages }
       *[other] Slides { $pages }
    }

## Fonts neither the presentation nor the app holds
viewer-fonts-substituted-title = Fonts missing from the presentation and the app
viewer-fonts-substituted-hint = If the author puts the font files in the presentation's fonts folder, the slides are drawn again. Line breaks and character widths may differ from the original font.

## Fonts the presentation holds that were not read, and why
viewer-fonts-unread-title = Fonts in the presentation that could not be read

## Fonts installed on this computer, in the popover
viewer-fonts-installed-row = { $name } · { $pages }
