// The end-to-end driver as a library, for this lane and for another app's lane that imports it
// from this checkout: the desktop lane (the release binary wrapped in a signed scratch bundle,
// launched in the background, driven through the macOS accessibility tree, its pids recorded
// and ended by command line) under an app identity, the comparisons with the mockup (words in
// place, pixels by blocks, the mockup's frames drawn in headless Chrome, the frame list and the
// plan's tasks), the apps' shipped text read from their Fluent files and the system's text
// recogniser over a screenshot of a page that publishes no tree. Nothing here imports
// Playwright: the caller hands in its browser.
//
//   import { desktopLane, App, VIEWER } from "<typeslides-viewer>/testing/e2e/driver.mjs";
//   const lane = desktopLane({ binary, scratch, fonts, identity: { ...VIEWER, bundleName: "…", … } });
//   const app = await App.start({ lane, home });

export { VIEWER, laneExecutable } from "./desktop/identity.mjs";
export {
  App,
  SIGNING_IDENTITIES,
  SIGNING_IDENTITY,
  StepError,
  alive,
  bundle,
  designatedRequirement,
  fits,
  identityHash,
  mainNumber,
  signingIdentity,
} from "./desktop/app.mjs";
export { desktopLane } from "./desktop/lane.mjs";
export { commandLine, forget, isLaneViewer, leftRunning, reap, record } from "./desktop/registry.mjs";
export { compareBlocks } from "./lib/compare.mjs";
export { compareTexts } from "./lib/layout.mjs";
export { Mockup } from "./lib/mockup.mjs";
export { VIEWER_FRAMES, VIEWER_TASKS, mockupFrames, planTasks } from "./lib/features.mjs";
export { shippedFonts } from "./lib/fonts.mjs";
export { holds, readLines } from "./lib/ocr.mjs";
export { decodePngBytes, readPng, writePng } from "./lib/png.mjs";
export { serve } from "./lib/serve.mjs";
export { prefix, readStrings, text } from "./lib/strings.mjs";
