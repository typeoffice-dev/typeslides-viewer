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

# Edit mode's controls of the pane: the buttons at the header and the folded sections of the
# selected effect.
viewer-animations-delete = Remove
viewer-animations-earlier = Move Earlier
viewer-animations-later = Move Later
viewer-animations-add = Add Animation
viewer-animations-options = Effect Options
viewer-animations-timing = Timing
viewer-animations-start = Start
viewer-animations-start-click = On Click
viewer-animations-start-with = With Previous
viewer-animations-start-after = After Previous
viewer-animations-delay = Delay (s)
viewer-animations-duration = Duration (s)
viewer-animations-from = Direction
viewer-animations-side-top = From Top
viewer-animations-side-right = From Right
viewer-animations-side-bottom = From Bottom
viewer-animations-side-left = From Left
# The effect components the pane adds, by their names in a deck's source.
viewer-animations-effect-appear = Appear
viewer-animations-effect-fade = Fade
viewer-animations-effect-flyin = Fly In
viewer-animations-effect-wipe = Wipe
viewer-animations-effect-zoom = Zoom
viewer-animations-effect-split = Split
viewer-animations-effect-floatin = Float In
viewer-animations-effect-fadeout = Fade Out
