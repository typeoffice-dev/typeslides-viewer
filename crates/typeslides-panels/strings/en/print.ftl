# The print dialog: what the pages of a print show. The system's print window follows it.

viewer-print-dialog = Print
viewer-print-shape = Print layout
viewer-print-shape-slides = Slides
# A page of a handout with this many slides on it.
viewer-print-shape-handouts = Handouts ({ $count } slides per page)
viewer-print-shape-notes = Notes
viewer-print-shape-outline = Outline
viewer-print-slides = Slides
viewer-print-slides-all = All slides
viewer-print-slides-current = Current slide
viewer-print-slides-numbers = Custom range
# A custom show of the presentation, by the name its author gave it.
viewer-print-slides-custom = Custom show “{ $name }”
viewer-print-numbers = Slide numbers
    .hint = Such as 1, 3, 5-12
viewer-print-numbers-none = Enter the numbers of slides in the presentation.
viewer-print-paper = Paper size
viewer-print-paper-a3 = A3 (297 × 420 mm)
viewer-print-paper-a4 = A4 (210 × 297 mm)
viewer-print-paper-a5 = A5 (148 × 210 mm)
viewer-print-paper-b5 = B5 (176 × 250 mm)
viewer-print-paper-jis-b5 = JIS B5 (182 × 257 mm)
viewer-print-paper-letter = Letter (8.5 × 11 in)
viewer-print-paper-legal = Legal (8.5 × 14 in)
viewer-print-paper-tabloid = Tabloid (11 × 17 in)
viewer-print-turn = Orientation
viewer-print-turn-upright = Portrait
viewer-print-turn-wide = Landscape
viewer-print-colour = Color
viewer-print-colour-colour = Color
viewer-print-colour-grey = Grayscale
viewer-print-colour-black = Black and white
viewer-print-fit = Scale to fit paper
viewer-print-frame = Frame slides
viewer-print-slide-numbers = Print slide numbers on handouts
viewer-print-hidden = Print hidden slides ({ $count ->
        [one] 1 slide
       *[other] { $count } slides
    })
viewer-print-note = { $count ->
        [one] Prints 1 slide.
       *[other] Prints { $count } slides.
    } The system's print window, which opens next, has the printer and the copies.
viewer-print-cancel = Cancel
viewer-print-run = Print
