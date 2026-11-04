# Frame parity (V26)

Every frame of the editor's UI mockup (`docs/design/mockup`, the groups 「뷰어」, 「뷰어 웹」,
「뷰어 태블릿」 and 「뷰어 휴대폰」) is held to the viewer by a kittest, or is named as an exception
with the reason and the end-to-end scenario that covers it.

| File | Holds |
| --- | --- |
| `board.json` | Per frame the size of its screen in points and the texts it draws with their rectangles, written by `testing/e2e/frames-board.mjs` from the generated mockup page. Texts inside a slide are left out: they are the example deck's. |
| `known.json` | The differences between the app and a frame that a decision has not settled: per frame the texts the screen lacks (`missing`) and puts elsewhere (`moved`), each with the decision it waits for. A test fails on a difference that is not listed and on a listed one that is gone. |
| `exceptions.json` | The frames no kittest draws, each with its `kind` (`page`: HTML before the app starts, `system`: the macOS menu bar, `design`: an illustration of several states, `e2e`: the end-to-end lane holds the app's own capture to the frame), why, and a scenario of `testing/e2e/coverage.json` that covers it. |

## The kittests

A frame's test draws the state in a window of the frame's own size (`support::board::window`) and
calls `support::board::hold(&mut h, "<frame>", &Options)`: every text the frame draws is published
by the screen on the same line and over the same stretch of it, within 24 points
(`testing/e2e/lib/layout.mjs` holds the app captures to the same rule). The shortcuts a menu row
paints, the example deck's position, zoom and notes, and what a frame says as an example (a typed
query) stay out. The frames' presentation is `support::frame_deck` (five slides in the section
「실적」, the fourth hidden, the third with notes and a comment).

`every_frame_is_held_by_a_kittest_or_named_as_an_exception` in `crates/slideglance-viewer/tests/
e2e_features.rs` fails on a frame that is neither held nor an exception.

## Review pictures

```bash
# write the board again after the mockup changed (`--check` reads only)
node testing/e2e/frames-board.mjs --mockup <editor>/docs/design/ui-mockup.html

# every frame test draws its screen into a folder and lists its differences in report.jsonl
SLIDEGLANCE_FRAMES_OUT=<shots> cargo nextest run -p slideglance-viewer --no-fail-fast

# the frame on the left, the app on the right, one PNG per frame
node testing/e2e/frames-pair.mjs --mockup <editor>/docs/design/ui-mockup.html --shots <shots> --out <pairs>
```

With `SLIDEGLANCE_FRAMES_OUT` set `hold` records instead of failing, so a run lists every
difference at once.
