// The web scenarios, in the order the lane reports them. A scenario that cannot run beside
// another one says so in its own file: `alone: "<why>"`.

import { buildScenarios } from "./builds.mjs";
import { drawWebScenarios } from "./draw.mjs";
import { failedSlideScenarios } from "./failed-slide.mjs";
import { fontsKeptScenarios } from "./fonts-kept.mjs";
import { hidingScenarios } from "./hiding.mjs";
import { imeHangulScenarios } from "./ime-hangul.mjs";
import { inkWebScenarios } from "./ink.mjs";
import { lineWipeScenarios } from "./line-wipe.mjs";
import { slowFadeScenarios } from "./slow-fade.mjs";
import { logConsoleScenarios } from "./log-console.mjs";
import { normalViewScenarios } from "./normal-view.mjs";
import { pptxExportScenarios } from "./pptx-export.mjs";
import { printWebScenarios } from "./print.mjs";
import { webScenarios } from "./scenarios.mjs";
import { selectScenarios } from "./select.mjs";
import { showFrameScenarios } from "./show-frames.mjs";
import { skippedElementScenarios } from "./skipped-element.mjs";
import { touchDrawScenarios } from "./touch-draw.mjs";
import { touchScenarios } from "./touch.mjs";
import { waitingShowScenarios } from "./waiting-show.mjs";
import { waitingSlideScenarios } from "./waiting-slide.mjs";

export function webList() {
  return [...webScenarios(), ...normalViewScenarios(), ...selectScenarios, ...hidingScenarios, ...imeHangulScenarios, ...failedSlideScenarios, ...waitingShowScenarios, ...waitingSlideScenarios, ...lineWipeScenarios, ...slowFadeScenarios, ...buildScenarios, ...skippedElementScenarios, ...fontsKeptScenarios, ...logConsoleScenarios, ...inkWebScenarios, ...drawWebScenarios, ...pptxExportScenarios, ...printWebScenarios, ...touchScenarios, ...touchDrawScenarios, ...showFrameScenarios];
}
