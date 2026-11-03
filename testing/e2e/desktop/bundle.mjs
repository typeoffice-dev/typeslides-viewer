// The shipped app bundle (plan V24): scripts/bundle-macos.sh wraps the lane's release binary,
// and the bundle is read and run as a person meets it: its Info.plist, its icon, the essential
// fonts inside it (the app is started with no $SLIDEGLANCE_FONTS), its signature as the script
// reports it, the Finder's list of apps for a folder and a PPTX file, the app menu named for the
// bundle with 「정보」 and 「설정…」 opening their pages, and one running app that every
// presentation from the Finder reaches.

import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { App, alive } from "./app.mjs";
import { DECK_NAME, check, menu, settle, title, waitPosition } from "./helpers.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const VIEWER = join(HERE, "..", "..", "..");
const BUNDLE_NAME = "SlideGlance Viewer";

/// The script's output, which the scenarios read the signing state from.
function bundleScript(ctx, out) {
  mkdirSync(out, { recursive: true });
  return execFileSync(
    join(VIEWER, "scripts", "bundle-macos.sh"),
    ["--out", out, "--binary", ctx.lane.binary, "--fonts", ctx.lane.fonts],
    { encoding: "utf8", env: process.env, timeout: 180000 },
  );
}

/// `path` read as JSON by plutil.
function plist(path) {
  return JSON.parse(execFileSync("plutil", ["-convert", "json", "-o", "-", path], { encoding: "utf8" }));
}

/// The lane's viewer started from the bundle at `app` with no app font set named in its
/// environment.
function startBundle(ctx, app, home, args = []) {
  const lane = Object.create(ctx.lane, { app: { value: app } });
  return App.start({ lane, home, args, env: { SLIDEGLANCE_FONTS: "" } });
}

/// The apps Launch Services offers for `file`.
function handlersOf(ctx, file) {
  return execFileSync(ctx.lane.handlers, [file], { encoding: "utf8" }).split("\n").filter(Boolean);
}

export const bundleScenarios = [
  {
    id: "desktop/bundle",
    async run(ctx) {
      const out = ctx.folder("bundle");
      const said = bundleScript(ctx, out);
      const app = join(out, `${BUNDLE_NAME}.app`);
      const contents = join(app, "Contents");
      ctx.rec.notes.push(said.trim().split("\n").filter((l) => !l.startsWith("fonts:")).join(" | "));

      // The Info.plist: the name the app menu and the Dock read, the identifier, the version of
      // the workspace, the document types, one running app.
      const info = plist(join(contents, "Info.plist"));
      const workspace = readFileSync(join(VIEWER, "Cargo.toml"), "utf8").match(/^version = "([^"]+)"/m)?.[1];
      check(info.CFBundleName === BUNDLE_NAME, `CFBundleName is ${info.CFBundleName}`);
      check(info.CFBundleDisplayName === BUNDLE_NAME, `CFBundleDisplayName is ${info.CFBundleDisplayName}`);
      check(info.CFBundleIdentifier === "dev.slideglance.viewer", `CFBundleIdentifier is ${info.CFBundleIdentifier}`);
      check(info.CFBundleShortVersionString === workspace, `the bundle says ${info.CFBundleShortVersionString}, the workspace ${workspace}`);
      check(info.CFBundleExecutable === "slideglance-viewer" && info.CFBundleIconFile === "AppIcon", "the executable or icon name is not the shipped one");
      check(info.LSMultipleInstancesProhibited === true, "the bundle allows a second instance of the app");
      const types = info.CFBundleDocumentTypes.flatMap((t) => t.LSItemContentTypes ?? []);
      for (const want of ["public.folder", "org.openxmlformats.presentationml.presentation"]) {
        check(types.includes(want), `no document type ${want}`);
      }
      const extensions = info.CFBundleDocumentTypes.flatMap((t) => t.CFBundleTypeExtensions ?? []);
      for (const want of ["pptx", "ppt"]) check(extensions.includes(want), `no document extension ${want}`);

      // The icon, made from the logo.
      const icon = join(contents, "Resources", "AppIcon.icns");
      const size = execFileSync("sips", ["-g", "pixelWidth", icon], { encoding: "utf8" }).match(/pixelWidth: (\d+)/)?.[1];
      check(size === "1024", `the icon is ${size} pixels wide`);

      // The fonts inside: the essential files and the license texts, and nothing else.
      const shipped = readdirSync(join(contents, "Resources", "fonts"));
      check(shipped.length > 0 && shipped.some((f) => f.startsWith("LICENSE-")), "the bundle holds no fonts or no license texts");
      check(shipped.includes("Carlito-Regular.ttf"), "the bundle lacks an essential face");
      check(!shipped.includes("NotoSansCJKjp-Regular.otf"), "the bundle holds a group fetched on confirmation");
      ctx.rec.notes.push(`${shipped.length} files in Resources/fonts`);

      // The signature as the script says it: one signature that verifies, and the words of what
      // is missing for a notarized app when it is not one.
      execFileSync("codesign", ["--verify", "--deep", "--strict", app]);
      const signature = execFileSync("codesign", ["-dv", app], { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
      const detail = execFileSync("sh", ["-c", `codesign -dv "$0" 2>&1`, app], { encoding: "utf8" });
      const adHoc = /Signature=adhoc/.test(detail);
      check(adHoc === said.includes("signing: signed ad hoc"), `the script says ${said.match(/signing: .*/)?.[0]}, codesign reads ${detail.match(/Signature=.*/)?.[0] ?? signature}`);
      if (adHoc) {
        check(said.includes("not notarized; missing:") && said.includes("Developer ID Application") && said.includes("notarytool"), "an ad-hoc bundle does not say what is missing for notarization");
      }

      // The Finder's list of apps for a folder and for a PPTX file holds the bundle (the system
      // registers a bundle when it first runs).
      const deck = ctx.copy(ctx.decks.frame, DECK_NAME);
      const pptx = join(ctx.folder("bundle-pptx"), "표본.pptx");
      execFileSync("cp", [ctx.decks.featurePptx, pptx]);
      const home = ctx.folder("home-bundle");
      const instances = () => {
        try {
          return execFileSync("pgrep", ["-f", join(app, "Contents", "MacOS")], { encoding: "utf8" }).trim().split("\n").filter(Boolean);
        } catch {
          return [];
        }
      };
      const running = await startBundle(ctx, app, home);
      try {
        await running.waitFor({ role: "AXStaticText", value: ctx.t("look-start-title") });
        for (const [what, file] of [["a folder", deck], ["a PPTX file", pptx]]) {
          const offered = handlersOf(ctx, file);
          check(offered.some((p) => p.replace(/\/$/, "") === app), `the Finder offers ${offered.length} apps for ${what}, not the bundle`);
        }

        // The app menu: the bundle's name, then 「정보」 and 「설정…」.
        const bar = await running.all({ role: "AXMenuBarItem" });
        const names = bar.map((n) => n.title);
        ctx.rec.notes.push(`menu bar: ${JSON.stringify(names)}`);
        check(names.includes(BUNDLE_NAME), `the menu bar reads ${JSON.stringify(names)}, no 「${BUNDLE_NAME}」`);
        await menu(running, ctx.t("viewer-command-settings.menu"));
        await running.waitFor({ role: "AXRadioButton", name: ctx.t("viewer-settings-section-about") }, "the settings page opened by 「설정…」");
        await menu(running, ctx.t("viewer-command-about"));
        const version = await running.waitFor({ role: "AXStaticText", contains: ctx.t("viewer-about-version").split("{")[0] }, "the about page opened by 「정보」");
        check(version.value.includes(workspace), `the about page shows ${version.value}, the workspace is ${workspace}`);

        // One running app for every presentation from the Finder: a folder and a PPTX file each
        // get their window, a presentation open already gets its window forward.
        const first = instances();
        execFileSync("open", ["-a", app, deck]);
        await running.until("the Finder's folder", async () => (await running.windows()).length >= 1 && (await title(running)).includes(DECK_NAME));
        execFileSync("open", ["-a", app, pptx]);
        await running.until("the Finder's PPTX file in a window of its own", async () => (await running.windows()).length >= 2);
        const windows = (await running.windows()).length;
        execFileSync("open", ["-a", app, deck]);
        await settle(1500);
        check((await running.windows()).length === windows, "a presentation open already got a second window");
        check(instances().length === 1 && instances().length === first.length, `the Finder started ${instances().length} instances of the app`);
        check(alive(running.pid), "the app ended");
      } finally {
        await running.stop();
      }
      check(existsSync(app), "the bundle is gone");
    },
  },
];
