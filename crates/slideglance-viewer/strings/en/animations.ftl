# The animation display: the order tags on the slide and the animation pane (viewer.md 「보기」
# 애니메이션 표시).

viewer-animations-pane-name = Animations
viewer-animations-play-all = Play All
viewer-animations-play-from = Play From
viewer-animations-stop = Stop
viewer-animations-left-out = This effect cannot be drawn and is left out.
viewer-animations-row-left-out = { $name } · cannot be drawn, left out.
viewer-animations-close = Close the animation pane
# The name of a shape that carries none: its number in the slide.
viewer-animations-shape = Shape { $number }
viewer-animations-empty = This slide has no animations.
# The name of an order tag: the click step its effect belongs to and the shape's name.
viewer-animations-tag = Animation step { $number } · { $name }
viewer-animations-tag-auto = Animation starts automatically · { $name }
# A row of the pane: its place in the order, how it starts, its class and the shape's name.
viewer-animations-row = Effect { $number } · { $code ->
        [click] On click
        [with] With previous
       *[after] After previous
    } · { $area ->
        [entrance] Entrance
        [emphasis] Emphasis
        [exit] Exit
        [path] Motion path
        [media] Media
       *[other] Effect
    } · { $name }
