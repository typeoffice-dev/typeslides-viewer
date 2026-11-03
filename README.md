# SlideGlance Viewer

The deck session (the one owner of an open deck), the canvas that draws a slide on screen in view
mode and in edit mode (no UI around it), and the viewer: the canvas in view mode, wrapped in the
viewer's UI.

It builds on `slideglance-builder`, pinned to one commit in `Cargo.toml`. Checked out beside it
under one folder, that folder's `.cargo/config.toml` patches the pin to the sibling checkout.

## Running the viewer

```bash
SLIDEGLANCE_FONTS=<app font set> cargo run -p slideglance-viewer-desktop -- <deck folder>
```

The desktop viewer shows the deck and follows the changes its writer makes; it takes no write
lock. `apps/web` is the same viewer in the browser: build it for `wasm32-unknown-unknown`, write
its page with `wasm-bindgen --target web` beside `index.html` and `env.js`, serve that folder
with the app font set under `fonts/`, and open a deck folder from the page. The page fetches
each font file when a deck's text first asks for it; `testing/web-first-paint/measure.mjs`
times the first deck in headless Chrome.

## The macOS app

```bash
scripts/bundle-macos.sh --out <folder> --fonts <app font set> [--native] [--zip]
```

writes `<folder>/SlideGlance Viewer.app`: the universal release binary (`--native` builds for this
machine only), the `Info.plist` of `apps/desktop/packaging` (the bundle name the app menu reads,
document types for folders and PowerPoint files so the Finder's 「다음으로 열기」 reaches the app, one
running app for all windows), the icon made from the logo, and the essential font groups with the
license texts, each file checked against the builder's `fonts/fonts.lock`. It signs with the
"Developer ID Application" identity in the keychain and notarizes with a `notarytool` keychain
profile (`--notary-profile <name>`) when they exist; without them it signs ad hoc, prints what is
missing and the app is not notarized (the first launch needs right-click and Open).
`testing/e2e` reads the bundle's contents and runs it (`desktop/bundle`).

## License

MIT
