// Which app a desktop lane wraps and drives: the scratch bundle's name, identifier and
// executable, the app data folder under the scratch HOME, the folder its launched pids are
// recorded in, and the shipped bundle a scenario of that lane may make. The viewer's lane uses
// `VIEWER`; another app's lane passes its own identity to `desktopLane` (driver.mjs).

/// The viewer's identity.
export const VIEWER = Object.freeze({
  /// The scratch bundle is `<bundleName>.app`; never the shipped app's name.
  bundleName: "TypeSlides Viewer E2E",
  /// The scratch bundle's identifier; never the shipped app's.
  bundleId: "dev.typeoffice.typeslides.viewer.e2e",
  /// The executable inside `Contents/MacOS`.
  executable: "typeslides-viewer",
  /// The folder under `~/Library/Application Support` the app keeps its data in.
  appData: "TypeSlides",
  /// The folder under the lane's cache the launched pids are recorded in.
  records: "viewers",
  /// The shipped bundle the `desktop/bundle` scenario makes in a folder of the lane's scratch
  /// (`<scratch>/001-bundle/TypeSlides Viewer.app`); an app installed anywhere else is never
  /// the lane's. Null for a lane that makes none.
  shipped: /\/scratch\/\d+-bundle\/TypeSlides Viewer\.app\/Contents\/MacOS\/typeslides-viewer(\s|$)/,
});

/// What every command line of the lane's app holds: the scratch bundle's executable.
export function laneExecutable(identity) {
  return `${identity.bundleName}.app/Contents/MacOS/${identity.executable}`;
}
