# End-to-end lane

The viewer apps driven from outside their process, as a person uses them: the release desktop
binary through the macOS accessibility tree that AccessKit publishes, and the web page in
headless Chrome through Playwright. Every scenario acts through the app's own controls, checks
what the window publishes (names, roles, values, enabled states) and compares what it draws
with the editor mockup's frame for that state, and records its timing.

```sh
TYPECORE_FONTS=<app font set> testing/e2e/run.sh \
  --mockup <editor>/docs/design/ui-mockup.html [--mockup <another ui-mockup.html> ...] \
  --plan <builder>/.plans/04-viewer/plan.md
```

`run.sh` builds the release desktop binary and the web page (wasm32, `wasm-bindgen --target
web`, the page and `env.js` beside it), installs `playwright-core` from `package-lock.json`
(once: a later run with the same lockfile needs no network) and runs `run.mjs`, which writes `target/e2e/results.json` (each scenario's result, time, the load
when it started and its notes) and `target/e2e/evidence/` (every capture, the mockup frame it
was compared with and the map of the blocks that differ). Options of `run.mjs`:

| Option | |
| --- | --- |
| `--mockup <page>` | a generated `ui-mockup.html`; several pages are read in order, a later one adding only the frames the earlier ones lack |
| `--plan <plan.md>` | the plan whose tasks the waiting items name |
| `--take-focus` | runs the desktop scenarios, which bring the viewer to the front (below); without it the desktop part refuses |
| `--only features\|desktop\|web` | one part of the lane |
| `--workers <n>` | the web scenarios run side by side in this many worker processes; by default one per four cores and no more than the free memory holds (`lib/pool.mjs`) |
| `--scenario <prefix>[,<prefix>...]` | the scenarios whose id starts with one of them |
| `--write-frames` | writes `mockup-frames.json` from the mockup pages |
| `--builder <checkout>` | the builder checkout the decks come from; by default the one `cargo metadata` resolves |
| `--chrome <binary>` | the Chrome the web scenarios and the mockup frames use |

Tools: macOS with `swiftc` (the driver and the launcher are compiled at the start) and `clang` (the virtual display, below), Node 20 or
later, Google Chrome, the `wasm-bindgen` CLI of the version `Cargo.lock` pins, and the
terminal granted Accessibility and Screen Recording. Playwright is `playwright-core` 1.64.1, which
drives the installed Chrome and downloads no browser.

The desktop scenarios sign their scratch app bundle (`TypeSlides Viewer E2E.app`) on every run with the
code-signing identity "TypeSlides E2E" of the login keychain, a fixed identifier and a designated
requirement that names the certificate, not the code's hash; macOS therefore sees the same client
across builds and keeps what the person allowed it once (the Automation prompt for QuickTime
Player). `desktop/signing-identity.sh` makes the identity once per Mac. A Mac that made it under
its earlier name, "SlideGlance E2E", signs with that one until the identity is made again (read
for one release); the run log names the identity used (「ℹ signed … with the identity "…"」). A
run with neither fails naming that script, and never falls back to an ad-hoc signature.

The playback scenario renders with the builder's CLI: `TYPESLIDES_CLI` when set, else `typeslides` under
the builder checkout's `target/release` or `target/debug` (`cargo build --release -p
typeslides-cli` there); a build older than that checkout's last commit is refused, since its frames
are an earlier builder's. The mockup frames are light and the system's appearance is never
changed: each viewer the desktop part starts draws light by its own setting (`settings.json`
`"appearance": "light"`, written before the launch unless the scenario wrote its own settings). The
rule that 「시스템 설정 따르기」 follows the system is the kittest
`the_theme_follows_the_systems_until_one_is_chosen`, which gives the system's theme as input.

The scenarios that need a second display (the presenter view beside the slide show, the links
pressed in a show held to their whole-screen frames) add one for as long as they run:
`desktop/virtual-display.m`, built once into `~/Library/Caches/dev.typeoffice.typeslides.e2e/` and kept there (the system lets only a binary it has seen make a virtual display make one again), adds a 1600 x 900 point display at scale 1
through CoreGraphics' virtual display classes and removes it when the scenario ends or the lane
stops it. The link scenario writes its decks from the frame deck: the builder's CLI exports it to
PPTX and `desktop/link_decks.py` writes one copy per link, its third slide covered by a clear
shape that runs the link. The hover link scenario opens the copies whose link the pointer
follows, over the right half of a slide, and holds the show at rest where two slides lead to
each other.

## The feature list

The lane answers to a list generated from where each item is defined:

- every row of the command table, on each app that has it (`commands.json`, which
  `crates/typeslides-viewer/tests/e2e_features.rs` writes from the table with
  `TYPESLIDES_E2E_WRITE=1` and otherwise holds equal to it);
- every frame of the mockup's 「뷰어」 and 「뷰어 웹」 groups (`mockup-frames.json`, which the
  lane reads from the mockup pages and fails on when it differs; `--write-frames` writes it);
- every state viewer.md names under 「상태와 문구」, read from the builder checkout.

`coverage.json` maps each item to the scenarios that cover it, or to the plan task that builds
it (`waiting`). The viewer's test fails when an item has neither, when it has both, when a
command the viewer carries (its need is not `Absent`) or a frame a kittest draws has no
scenario, and when an entry names an item that no longer exists; it runs in `cargo nextest` on
every change. The lane also fails when `coverage.json` names a scenario the lane does not carry
(or the reverse) and when a waiting item's task is ticked in the plan: a task that ships an item
adds its scenario in the same change.

## The driver as a library

`driver.mjs` exports what another app's lane needs to drive its own binary the way this lane
drives the viewer, imported from this checkout and never copied: `desktopLane` and `App` (the
signed scratch bundle, the background launch, the accessibility driver, the pid records and the
sweep), the mockup comparisons (`compareTexts`, `compareBlocks`, `Mockup`), the feature list's
readers (`mockupFrames`, `planTasks`), the shipped text (`readStrings`, `text`, `prefix`) and the
text recogniser a page without a tree is read with (`readLines`, `holds`). Nothing in it imports
Playwright: the caller hands in its browser. `node --test testing/e2e/lib/mockup.test.mjs` checks
that the picture of a frame holds the frame's window alone, wherever its page stands it.

A lane names its app by an identity (`desktop/identity.mjs`): the scratch bundle's name,
identifier and executable, the app data folder, the folder its pids are recorded in and the
shipped bundle a scenario may make. `VIEWER` is this lane's and the default everywhere; another
lane passes `desktopLane({ ..., identity })`, and its records, command lines and designated
requirement never name the viewer's. `mockupFrames(browser, pages, keep)` and
`planTasks(plan, pattern)` take that lane's frame filter and task pattern. `node --test
testing/e2e/desktop/identity.test.mjs` checks the two lanes stay apart.

`readStrings(root, lang)` reads the texts of every crate the workspace at `root` builds with, as
`cargo metadata` names them, so a text TypeCORE ships is found like the app's own. `node --test
testing/e2e/lib/strings.test.mjs` checks that every text the scenarios name is shipped in both
languages.

## Desktop

`desktop/ax-driver.swift` acts on one app by pid through the accessibility API only: AXPress,
AXValue, AXFocused, AXSize and AXPosition, keys posted to the app's process, and the window
captured by its window number (`screencapture -l`), never the screen. `E2E_SCREENCAPTURE` names a capture
tool with the same arguments in place of `/usr/sbin/screencapture`. It moves the pointer only to scroll: AppKit gives a scroll
only to the window under the session's pointer, so `scroll` warps the pointer to the point,
posts the scroll events and warps it back. `desktop/launch.swift` starts the binary wrapped in a scratch app bundle
(`dev.typeoffice.typeslides.viewer.e2e`) with `HOME` pointed at a scratch folder, so every scenario's app
data (recent list, settings, language, window places) is its own.
The folder `--out` names stands outside `/tmp`: macOS offers an app that stands there for no file, and
`desktop/bundle` checks which files the bundle it makes is offered for.

eframe runs no UI pass while its window is fully covered (it runs only `App::logic`), and
AccessKit publishes nothing new either: a viewer window behind the person's maximized window
neither draws nor answers. So the desktop part of the lane runs only with `--take-focus`, for a
screen nobody is working at (the wave integration runs it so). Each scenario starts the viewer in
the background, as `open -g` does, brings it to the front for the scenario, and gives the
keyboard back to the app that had it when the scenario ends, however it ends; every step checks
that the viewer is still in front and fails by name if not. A window that goes by itself, the
Dock's over the screen (owner Dock, layer 20) or a notification of macOS (Notification Center's),
is waited out before an event is posted, up to 30 s, posting nothing meanwhile; the run log says
how long (「waited … s for Dock's window」), a wait past 10 s also writes once every window on
screen with its owner and layer and the system's secure input lines (「overlay … s: windows […];
secure input: …」), and one still there after 30 s fails the step as any other window would, with
its owner, layer and place in the reason. After the scenarios the lane checks that every window of the other apps and every display stands where it stood before
(`desktop/screen-unchanged`). `desktop/launch-focus` checks the launch itself: started in the
background the viewer never comes to the front, opened as the Finder and the Dock open it
LaunchServices brings it forward.

Menus are pressed through the tree and never opened on screen. 「Finder에서 보기」, 「열기」 of a
saved PDF and 「내보낸 뒤 파일 열기」 are checked present and not pressed: they hand the file to the
Finder and the system's PDF app.

Every viewer the lane launches is recorded by pid in `~/Library/Caches/dev.typeoffice.typeslides.e2e/viewers`
(`desktop/registry.mjs`) and ended only after `ps` shows its command line to be the scratch bundle's
executable. After each scenario, whatever its result, the viewers it left running are ended and named
in its notes (a scenario also ends at `--scenario-timeout` ms, 600000 by default); a launch that
timed out without printing a pid is found by its command line; at the start the lane reports and ends
the viewers an earlier run left, by pid and command line. A window capture is tried again up to six
times with the window brought forward. A measurement the machine's load can miss (a capture of an
animation's middle, a frame time) runs under `attempts` (`desktop/helpers.mjs`), which notes each
miss and measures again, three times at most; a press, a double click or a drag the window did not
answer is given again the same way, with the miss in the notes.

## Web

`web/page.mjs` serves the page folder and the font set under `fonts/` (`lib/serve.mjs`, which
`testing/web-first-paint/measure.mjs` uses too) and opens a fresh context per scenario; the
folder is handed to the page's folder chooser. eframe's web runner publishes no accessibility
tree, so a web scenario reads what the page does publish: its performance marks
(`typeslides-deck-drawn`, `typeslides-faces-settled`), the font files it fetches, the PDF it
hands over as a download, its local storage, its fullscreen state and its pixels. A command must
change the pixels and the command that undoes it must give back the very pixels it left. A
browser window can be narrower than the desktop's smallest window (800 points), so the
toolbar's narrow-window stages are reached on the web, at the widths the kittests found each
first at.

The page runs at one device pixel per CSS pixel. A larger UI scale is not driven by the lane:
on the desktop it is the display's own setting, and under DevTools' pixel-ratio emulation
eframe's canvas keeps its CSS size (the `ResizeObserver` it sizes from reports CSS pixels
there), so an emulated 2x page lays out half its points and draws them scaled up, which no
person's display shows.

The web scenarios run side by side: each worker process (`web/worker.mjs`) opens a browser of
its own, each scenario a server and context of its own, and what a worker leaves in its evidence
folder is moved to the run's in the scenarios' order, so `results.json`, the captures and the
frames are those of one worker. A scenario that cannot run beside another says why in its own
file (`alone`); it runs after the others, alone. `node --test testing/e2e/lib/pool.test.mjs`
checks the pool.

## Time and memory

`desktop/perf.mjs` holds three scenarios that measure the release binary on the builder's feature
deck (203 slides) and hold it to the plan's targets (04-viewer C5):

| Scenario | What it does |
| --- | --- |
| `desktop/perf-first-paint` | Opens the deck three times; reports the time to the window, to the deck built and to the first slide drawn, the CPU seconds and the footprint. The slide counts as drawn once its area of the window stops changing. |
| `desktop/perf-slides` | Steps through every slide in the normal view and reports the slides that take the most memory to draw. |
| `desktop/perf-memory` | Scrolls the slide list and the sorter, steps through every slide, plays the show (`PERF_STEP_MS`, 150 by default, between two steps) and waits for the memory to come back. Holds idle to 600 MB, the peak to 900 MB and the memory 2 minutes after the show to 600 MB. The notes name what the footprint is made of (`footprint(1)` categories) at each phase and at each new high. |

Memory is the physical footprint `footprint(1)` reports, the figure Activity Monitor shows; the
resident size is noted beside it. The graphics memory (`IOAccelerator`) is part of it. The
machine's load changes the times and the graphics memory's lag, not the CPU seconds: compare
builds by their CPU seconds, or by the same scenario run one after the other.

`crates/typeslides-session/examples/open_cost.rs` times the opening of a PPTX file alone, and
`testing/embed/call-cost.mjs` times the calls a host makes of the embedding (a call settles in
the frame that takes it, so its time is the page's frame time).

## Comparing with the mockup

A capture and its frame come from different renderers (the mockup is HTML that Chrome lays out
with its own text renderer; the app draws Selawik and Noto Sans CJK in egui), so they are held
two ways, neither by glyphs:

- **Words in place** (`lib/layout.mjs`): every text the frame draws is published by the app (a
  control's name, a text's value, description or help) on the same line (vertical centres
  within 12 points) and over the same stretch of it (horizontal extents overlapping or at
  most 24 points apart). A word the frame shows that the app lacks, or puts elsewhere, is named.
  The web page publishes no texts, so its captures are held by their pixels alone.
- **Pixels by blocks** (`lib/compare.mjs`): both pictures cut into blocks of 4 points, each
  reduced to its mean colour, a block differing when a channel moves by more than 24. A line
  of text moves a block a little; a missing bar, pane, page or dialog moves whole rows of
  blocks. A whole window holds 3% (the start page differs from its own frame in 1.7% of its
  blocks, from the nearest other frame in 4.8%), bars and dialogs alone 4% (2.2% measured on
  the start page's bars). `cell` widens the blocks (16 points for a dark bar or menu, whose
  glyph edges differ between the two text renderers).
- **Show frames** are slides on a 2560 by 1440 point screen, which the mockup page draws 1600
  CSS pixels wide (`drawnWidth`). The web page is opened at 2560 by 1440 so its bars stand where
  the frame puts them. The desktop show is as wide as the display: `fit` = [x, y, width] holds
  the frame to the slide the capture shows there, every rectangle staying in the frame's own points.

A frame no scenario of this lane compares is held by a kittest (`testing/frames/README.md`: the board of the mockup's
frames, the known differences and the exceptions). A frame whose `kind` in `testing/frames/exceptions.json` is `e2e` is
left to this lane: a whole run fails when it compared none of them.

Each comparison names what it leaves out and why: the body a later task builds, the frame's
example values (its slide position and zoom), the recent list's cells the app does not
publish yet (V23), the settings sections later tasks add. A frame held is a result of its own in
`results.json` (`frames`), beside the scenario's steps, so a screen that works but does not draw
as its frame is told apart from one that does not work; both fail the lane.

## Decks

Only the builder's `testing/feature-deck` (folder and PPTX) and `testing/decks/quarterly`,
always as copies in the lane's scratch folder, so nothing a scenario writes (PDFs, edits,
permissions) reaches the builder's checkout. The scenarios that open a presentation protected
with a password encrypt their copy of the feature deck's PPTX with the viewer's
`encrypt_pptx` example (`crates/typeslides-viewer/examples`), which `run.sh` builds beside the
release binary.

## In a wave integration

The integration runs `run.sh --take-focus` after its gates, at a screen nobody is working at,
with the merged editor's `ui-mockup.html` and the plan, and reads `results.json`. Without
`--take-focus` the web part and the feature checks run and the desktop part refuses. The builds are the release desktop binary and the release
web page; the scenarios take the time `results.json` totals.

Where someone may come back to the screen, `desktop/watch.sh` runs the lane for them: it waits
until the keyboard and the pointer have been idle for 600 s (polling every 60 s, for at most 6 h
by default), then runs `run.sh --take-focus`. The idle time cannot tell a person from the lane
during the run, since the keys the driver posts count as input, so the watcher then watches
what only a person changes: the pointer, which the lane never moves (a move of more than 2 pt
from where the driver last logged it), and the frontmost application (only the viewer, an app
the driver activated, or the one frontmost when the run began). Either stops the run with
SIGTERM, which closes the apps it launched, and the wait starts again. The driver logs every
key it posts and every app it activates, with the time and the pointer, to the file
`TYPESLIDES_E2E_EVENTS` names; the watcher sets it.

```sh
testing/e2e/desktop/watch.sh <events file> <log> -- --mockup <ui-mockup.html> --plan <plan.md>
```
