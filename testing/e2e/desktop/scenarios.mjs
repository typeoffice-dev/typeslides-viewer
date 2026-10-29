// Every desktop scenario, in the order the lane runs them.

import { buildScenarios } from "./build.mjs";
import { commandScenarios } from "./commands.mjs";
import { findScenarios } from "./find.mjs";
import { fontsScenarios } from "./fonts.mjs";
import { hidingScenarios } from "./hiding.mjs";
import { normalScenarios } from "./normal.mjs";
import { openingScenarios } from "./opening.mjs";
import { pdfScenarios } from "./pdf.mjs";
import { playbackScenarios } from "./playback.mjs";
import { selectScenarios } from "./select.mjs";
import { settingsScenarios } from "./settings.mjs";
import { windowScenarios } from "./window.mjs";

export function desktopScenarios() {
  return [
    ...openingScenarios,
    ...buildScenarios,
    ...commandScenarios,
    ...findScenarios,
    ...selectScenarios,
    ...hidingScenarios,
    ...normalScenarios,
    ...fontsScenarios,
    ...pdfScenarios,
    ...playbackScenarios,
    ...settingsScenarios,
    ...windowScenarios,
  ];
}
