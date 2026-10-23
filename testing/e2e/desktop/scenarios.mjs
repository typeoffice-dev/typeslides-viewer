// Every desktop scenario, in the order the lane runs them.

import { commandScenarios } from "./commands.mjs";
import { findScenarios } from "./find.mjs";
import { openingScenarios } from "./opening.mjs";
import { pdfScenarios } from "./pdf.mjs";
import { playbackScenarios } from "./playback.mjs";
import { settingsScenarios } from "./settings.mjs";
import { windowScenarios } from "./window.mjs";

export function desktopScenarios() {
  return [
    ...openingScenarios,
    ...commandScenarios,
    ...findScenarios,
    ...pdfScenarios,
    ...playbackScenarios,
    ...settingsScenarios,
    ...windowScenarios,
  ];
}
