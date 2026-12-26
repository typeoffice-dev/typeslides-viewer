// Every desktop scenario, in the order the lane runs them.

import { buildScenarios } from "./build.mjs";
import { bundleScenarios } from "./bundle.mjs";
import { commandScenarios } from "./commands.mjs";
import { damagedScenarios } from "./damaged.mjs";
import { editorScenarios } from "./editor.mjs";
import { findScenarios } from "./find.mjs";
import { fontFetchScenarios } from "./fontfetch.mjs";
import { fontsScenarios } from "./fonts.mjs";
import { hidingScenarios } from "./hiding.mjs";
import { drawRefusedScenarios, drawScenarios } from "./draw.mjs";
import { inkScenarios } from "./ink.mjs";
import { hoverLinkScenarios } from "./hover-links.mjs";
import { linkScenarios } from "./links.mjs";
import { mediaScenarios } from "./media.mjs";
import { normalScenarios } from "./normal.mjs";
import { openingScenarios } from "./opening.mjs";
import { pdfScenarios } from "./pdf.mjs";
import { printScenarios } from "./print.mjs";
import { perfScenarios } from "./perf.mjs";
import { pictureScenarios } from "./pictures.mjs";
import { playbackScenarios } from "./playback.mjs";
import { presenterScenarios } from "./presenter.mjs";
import { presenterPointerScenarios } from "./presenter-pointer.mjs";
import { selectScenarios } from "./select.mjs";
import { settingsScenarios } from "./settings.mjs";
import { showToolsScenarios } from "./showtools.mjs";
import { unlockingScenarios } from "./unlocking.mjs";
import { variantsScenarios } from "./variants.mjs";
import { windowScenarios } from "./window.mjs";
import { skippedScenarios } from "./skipped.mjs";

export function desktopScenarios() {
  return [
    ...openingScenarios,
    ...unlockingScenarios,
    ...damagedScenarios,
    ...buildScenarios,
    ...commandScenarios,
    ...findScenarios,
    ...selectScenarios,
    ...hidingScenarios,
    ...normalScenarios,
    ...fontsScenarios,
    ...fontFetchScenarios,
    ...pdfScenarios,
    ...printScenarios,
    ...variantsScenarios,
    ...playbackScenarios,
    ...perfScenarios,
    ...presenterScenarios,
    ...skippedScenarios,
    ...presenterPointerScenarios,
    ...linkScenarios,
    ...hoverLinkScenarios,
    ...mediaScenarios,
    ...pictureScenarios,
    ...showToolsScenarios,
    ...inkScenarios,
    ...drawScenarios,
    ...drawRefusedScenarios,
    ...settingsScenarios,
    ...windowScenarios,
    ...bundleScenarios,
    ...editorScenarios,
  ];
}
