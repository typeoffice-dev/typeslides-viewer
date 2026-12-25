# The slide list's previews: the states a preview names for screen readers and its badges.

viewer-slides-state-hidden = Hidden slide
viewer-slides-state-motion = Has a transition or animations
# How long the slide is shown before the show moves on by itself, such as 00:03.
viewer-slides-state-advances = Advances after { $time }
viewer-slides-state-failed = Could not be drawn
viewer-slides-state-pending = Being drawn
viewer-slides-state-changed = Just changed
viewer-slides-state-hits = { $count ->
        [one] 1 result
       *[other] { $count } results
    }
# A hidden slide's number under its picture in the sorter.
viewer-slide-hidden = { $number } (hidden)
