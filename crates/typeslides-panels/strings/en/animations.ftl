# The animation pane's shared texts (viewer.md 「애니메이션 창」): the rows, the order tags,
# the edit controls and the effect components the add list offers.

viewer-animations-row-left-out = { $name } · cannot be drawn, left out.

# The name of a shape that carries none: its number in the slide.
viewer-animations-shape = Shape { $number }

# The name of an order tag: the click step its effect belongs to and the shape's name.
viewer-animations-tag = Animation step { $number } · { $name }
viewer-animations-tag-auto = Animation starts automatically · { $name }
viewer-animations-tag-trigger = Animation started by a trigger · { $name }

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

# The heading above the effects a click on a shape starts, with the shape's name.
viewer-animations-triggered = Trigger: { $name }
# The heading above the effects a bookmark of a media starts: the media and the bookmark.
viewer-animations-triggered-bookmark = Trigger: { $name } - { $bookmark }

# The edit controls: the buttons at the header and the folded sections of the selected effect.
viewer-animations-delete = Remove
viewer-animations-earlier = Move Earlier
viewer-animations-later = Move Later
viewer-animations-add = Add Animation
viewer-animations-options = Effect Options
viewer-animations-timing = Timing
viewer-animations-start = Start
    .description = When the effect starts.
viewer-animations-start-click = On Click
viewer-animations-start-with = With Previous
viewer-animations-start-after = After Previous
viewer-animations-delay = Delay (s)
    .description = How long the effect waits after it starts.
viewer-animations-duration = Duration (s)
    .description = How long the effect plays once.
viewer-animations-from = Direction
    .description = The side the effect starts from.
viewer-animations-side-top = From Top
viewer-animations-side-right = From Right
viewer-animations-side-bottom = From Bottom
viewer-animations-side-left = From Left

# The other options of an effect, each with what it does, and the values of a closed list.
viewer-animations-target = Target
    .description = The shape the effect plays on.
viewer-animations-trigger = Trigger
    .description = The shape whose click starts the effect, or the bookmark of a sound or a video that starts it.
# What starts the effects selected: their turn in the slide's order, a click on a shape, or a
# media reaching a bookmark, each with the list of the slide's own.
viewer-animations-trigger-starts = Start Effect
viewer-animations-trigger-own = On Mouse Click
viewer-animations-trigger-click = On Click of
viewer-animations-trigger-play = On Play of
viewer-animations-trigger-shape = { $name }
viewer-animations-trigger-bookmark = { $name } - { $bookmark }
viewer-animations-repeat = Repeat
    .description = How many times the effect plays, or when it stops repeating.
viewer-animations-repeat-none = (None)
viewer-animations-repeat-times = { $times }
viewer-animations-repeat-next-click = Until Next Click
viewer-animations-repeat-slide-end = Until End of Slide
viewer-animations-auto-reverse = Auto-Reverse
    .description = Plays backwards after each time it plays.
viewer-animations-rewind = Rewind When Done
    .description = Puts the shape back to how it looked before the effect.
viewer-animations-accel = Speed Up
    .description = The share of one play over which the effect gathers speed.
viewer-animations-decel = Slow Down
    .description = The share of one play over which the effect loses speed.
viewer-animations-speed = Speed
    .description = How fast the effect plays, with 100% for its own speed.
viewer-animations-build = Play As
    .description = Plays the target as one object, or its text by paragraph, word or letter.
viewer-animations-build-object = One Object
viewer-animations-build-paragraph = By Paragraph
viewer-animations-build-word = By Word
viewer-animations-build-letter = By Letter
viewer-animations-gap = Time Between Parts
    .description = The time from the start of one part of the text to the start of the next.
viewer-animations-by = Angle
    .description = The angle the shape turns by. A negative angle turns it counterclockwise.
viewer-animations-size = Size
    .description = The size, with the original at 100%. It can also be set for each moment of the effect.
viewer-animations-amount = Transparency
    .description = How transparent the shape becomes.
viewer-animations-color = Color
    .description = The color the effect applies.
viewer-animations-path = Motion Path
    .description = The path the shape moves along.
viewer-animations-preset = Path Type
    .description = The number of the motion path's type, as imported from the file.
viewer-animations-marks = Path Editing Data
    .description = The editing data of the motion path, kept as imported from the file.
viewer-animations-kept = Imported Effect
    .description = The effect kept as the file wrote it.

# The effect components the add list offers, by their names in a deck's source.
viewer-animations-effect-appear = Appear
viewer-animations-effect-fade = Fade
viewer-animations-effect-flyin = Fly In
viewer-animations-effect-wipe = Wipe
viewer-animations-effect-zoom = Zoom
viewer-animations-effect-split = Split
viewer-animations-effect-floatin = Float In
viewer-animations-effect-fillcolor = Fill Color
viewer-animations-effect-fontcolor = Font Color
viewer-animations-effect-growshrink = Grow/Shrink
viewer-animations-effect-linecolor = Line Color
viewer-animations-effect-spin = Spin
viewer-animations-effect-transparency = Transparency
viewer-animations-effect-fadeout = Fade Out
viewer-animations-effect-motionpath = Motion Path

# The mark on the row of an effect kept as the file wrote it, which no command changes.
viewer-animations-preserved = Preserved
