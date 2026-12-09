# Where a comment stands.

viewer-comments-slide = Slide { $number }

# A comment marker on the slide: its name to a screen reader, the stack of the comments with no
# place, and the hint its pointer shows.

viewer-comments-marker = Comment · { $author }
viewer-comments-marker-stack = { $count ->
    [one] One comment without a place
   *[other] { $count } comments without a place
}
viewer-comments-marker-hint = Click to show the Comments pane.
