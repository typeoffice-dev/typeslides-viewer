# Settings: the sections, and each row's name with its description. A change applies at once.

viewer-settings-title = Settings
viewer-settings-back = Back
viewer-settings-sections = Settings sections
viewer-settings-section-general = General
viewer-settings-section-view = View
viewer-settings-section-show = Slide Show
viewer-settings-section-fonts = Fonts
viewer-settings-section-pdf = PDF Export
viewer-settings-section-accessibility = Accessibility
viewer-settings-section-about = About

## General
viewer-settings-group-language = Language
viewer-settings-group-appearance = Appearance
viewer-settings-appearance = Theme
    .description = The colours of the app's screens. Slides and slide shows keep their own colours.
viewer-settings-appearance-system = Follow the system setting
viewer-settings-appearance-light = Light
viewer-settings-appearance-dark = Dark
viewer-settings-group-start = Start
viewer-settings-language = Display language
    .description = The language of menus, buttons and messages. Slide content and exported PDFs do not change.
viewer-settings-language-restart = The open and save dialogs use the new language after the app restarts.
viewer-settings-language-system = Use system language ({ $name })
viewer-settings-startup = On startup
viewer-settings-startup-start-page = Show the start page
viewer-settings-startup-last = Open the last presentation
viewer-settings-recent-count = Recent presentations
    .description = The number of recent presentations the start page shows.
viewer-settings-recent-clear = Clear List
viewer-settings-auto-apply = Reload automatically when the file changes
    .description = Shows the file again as soon as it changes. When off, click Reload.

## View
viewer-settings-group-on-open = When opening a presentation
viewer-settings-group-changes = Changes from outside
viewer-settings-on-open-view = View
viewer-settings-on-open-last-view = Last used view
viewer-settings-on-open-zoom = Zoom
viewer-settings-on-open-last-zoom = Last zoom
viewer-settings-show-notes = Show the speaker notes pane
    .description = Opens the speaker notes pane under the slide in the normal view.
viewer-settings-open-comments = Open the comments pane when there are comments
    .description = Opens the comments pane on the right when a presentation with comments opens.
viewer-settings-open-animations = Open with the animation display on
    .description = Marks the slide with the animation order tags and opens the animation pane on the right when a presentation opens.
viewer-settings-mark-changed = Mark changed slides
    .description = Marks a slide an editor or an agent changed “Just changed” in the slide list.
viewer-settings-follow-changes = Go to changed slides
    .description = Opens a slide that changes while you look at another. Never during a slide show.
viewer-settings-group-draw = Draw
viewer-settings-touch-draw = Draw with touch
    .description = Draws with a finger in the normal view. When off, only a pen draws, and a finger turns the slide and moves it. A slide show always draws with a finger.
viewer-settings-group-window = Window
viewer-settings-status-bar = Status bar height
    .description = The height of the status bar at the bottom of the window. The buttons keep their size.
viewer-settings-status-bar-compact = Compact
viewer-settings-status-bar-standard = Standard
viewer-settings-status-bar-large = Large

## Slide show
viewer-settings-group-show-screens = Screens
viewer-settings-group-pointer-pen = Pointer and Pen
viewer-settings-group-presenter = Presenter View
viewer-settings-show-display = Display for the slide show
    .description = With one display, the show uses this screen.
viewer-settings-show-display-auto = Automatic (a display other than the main one)
# A connected display, by the name the system gives it.
viewer-settings-show-display-named = { $name }
viewer-settings-presenter-view = Use presenter view
    .description = With two displays or more, shows the slide show on the audience's screen and the presenter view on this one.
viewer-settings-black-end = End with a black screen
    .description = Shows the end screen after the last slide. When off, the show ends on the last slide.
viewer-settings-show-tools = Show tools
viewer-settings-show-tools-on-move = When the pointer moves
viewer-settings-show-tools-never = Never
viewer-settings-bar-size = Toolbar size
    .description = The size of the show tools bar, the ink tools bar and the view tools bar.
viewer-settings-bar-size-small = Small
viewer-settings-bar-size-medium = Medium
viewer-settings-bar-size-large = Large
viewer-settings-laser-color = Laser pointer color
viewer-settings-pen-color = Pen color
    .description = When the show ends, you are asked whether to keep the ink drawn in it.
viewer-settings-start-timer = Start the timer when the show starts
viewer-settings-show-hidden = Show hidden slides
    .description = A slide show plays hidden slides too, in their places. It can also be changed from the menu during a show.

## Fonts
viewer-settings-installed-fonts = Use fonts installed on this computer
    .description = After the embedded fonts and the presentation's fonts folder, and before the app's fonts, the fonts installed on this computer are used. On another computer the same presentation may be laid out differently.
viewer-settings-font-source = Download source
    .lock = Font sets that are not included in the app are downloaded from { $place }.
    .mirror = Font sets that are not included in the app are downloaded from { $place }, the mirror your organization named in the app data.
    .page = The app fonts and the font sets that are not included in the app are downloaded from { $place }.
viewer-settings-font-addresses = Download addresses
    .description = { $addresses }
viewer-settings-downloaded-fonts = Downloaded fonts
viewer-settings-downloaded-fonts-size = { $size } MB
viewer-settings-downloaded-fonts-where = { $size } MB · { $folder }
viewer-settings-fetch-all = Download all
    .description = Downloads every font the app does not include. Download them before presenting somewhere without an internet connection.
viewer-settings-reveal = Show in Finder
viewer-settings-delete-fonts = Delete Downloaded Fonts
viewer-settings-download-all = Download All ({ $size } MB)

## PDF export
viewer-settings-pdf-folder = Save location
    .description = The folder the Export to PDF dialog opens first.
viewer-settings-pdf-folder-last = Last used folder
viewer-settings-pdf-folder-documents = Documents folder
viewer-settings-pdf-folder-beside = Beside the presentation folder
viewer-settings-pdf-hidden = Include hidden slides
    .description = The starting value of the Export to PDF dialog.
viewer-settings-pdf-open = Open the file after exporting

## Accessibility
viewer-settings-a11y-announce = Tell screen readers the slide content
    .description = Tells each slide's words and alternative text in reading order.
viewer-settings-a11y-motion = Animations and transitions
    .description = When reduced, animations end in their last state and the next slide appears without a transition.
viewer-settings-a11y-motion-play = Play
viewer-settings-a11y-motion-reduce = Reduce
viewer-settings-a11y-motion-system = Follow the system setting
viewer-settings-a11y-focus = Always show keyboard focus
    .description = Draws the focus ring on the chosen button or field after a mouse press too.

## When the saved settings cannot be used
viewer-settings-reset-message = The saved settings could not be read, so the default settings are used.
viewer-settings-reset-version-message = The saved settings are from another version, so the default settings are used.
viewer-settings-unsaved-message = The settings could not be saved. Changes are lost when you close this window.
