# The find's results list.

viewer-find-results-name = Find results
viewer-find-results-title = { $count ->
        [one] “{ $name }” 1 result
       *[other] “{ $name }” { $count } results
    }
viewer-find-result-slide = Slide { $number }
viewer-find-result-notes = Slide { $number } · Notes
