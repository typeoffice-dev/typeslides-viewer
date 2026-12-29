// One web page under test: the page folder and the app font set served as they are hosted
// (lib/serve.mjs), opened in a fresh headless Chrome context through Playwright, with the font
// files it fetched and the moments it marked. eframe's web runner publishes no accessibility
// tree, so the page is read through what it does publish: its performance marks, the files it
// fetches and hands over (downloads), its local storage, its fullscreen state and its pixels.

import { join } from "node:path";
import { serve } from "../lib/serve.mjs";
import { readPng } from "../lib/png.mjs";
import { MENU_PROBE, MENU_ROWS, OPEN_BUTTON, SETTLED, menuOpen } from "../../web-first-paint/page.mjs";

/// The pickers' menu at the touch sizes: its 44 point rows under the primary button, and a
/// point inside it that is the menu's white while it is open.
const TOUCH_MENU_ROWS = { folder: { x: 70, y: 77 }, file: { x: 70, y: 121 } };
const TOUCH_MENU_PROBE = { x: 170, y: 60, width: 1, height: 1 };

/// The CSS size the page is opened at: the viewer.md window.
export const VIEWPORT = { width: 1600, height: 1000 };

export class WebPage {
  /// Serves `dist` and `fonts` and opens the page in `browser` at `viewport`, one device pixel
  /// per CSS pixel: under DevTools' pixel-ratio emulation eframe's canvas keeps its CSS size
  /// (the observer it sizes from reports CSS pixels), so the page would lay out half as many
  /// points as it has and draw them scaled up, which a person's display does not show.
  /// `refuse` makes the server answer 503 for the paths it picks; `slow` holds back the
  /// responses for the paths it picks by `delay` milliseconds; `device` adds Playwright
  /// context options (a user agent, touch, a pixel ratio) for a scenario that is another
  /// browser; `storage` is written to the page's local storage before it loads; `prepare`, a
  /// function and its argument, runs in the page before its own scripts.
  static async open(ctx, { viewport = VIEWPORT, refuse, slow, delay = 8000, locale = "ko-KR", device = {}, storage, prepare } = {}) {
    const server = await serve(ctx.dist, ctx.fonts, { refuse });
    const origin = `http://127.0.0.1:${server.address().port}`;
    const context = await ctx.browser.newContext({
      viewport,
      deviceScaleFactor: 1,
      locale,
      acceptDownloads: true,
      ...device,
    });
    if (storage) {
      await context.addInitScript((entries) => {
        for (const [key, value] of Object.entries(entries)) localStorage.setItem(key, value);
      }, storage);
    }
    if (prepare) await context.addInitScript(...prepare);
    const page = await context.newPage();
    if (slow) {
      await page.route(
        (url) => slow(url.pathname),
        async (route) => {
          await new Promise((done) => setTimeout(done, delay));
          await route.continue();
        },
      );
    }
    const web = new WebPage(server, context, page, origin);
    web.evidence = ctx.evidence;
    // A touch screen (`pointer: coarse`) draws the page bar's 「프레젠테이션 열기…」 as the
    // primary button and its menu at the touch sizes.
    web.touch = Boolean(device.hasTouch);
    page.on("request", (r) => {
      const path = new URL(r.url()).pathname;
      if (path.startsWith("/fonts/")) web.fontRequests.push({ path, at: Date.now() });
    });
    page.on("pageerror", (e) => web.errors.push(String(e)));
    // A resource that failed is named by its response; the console's line for it says less.
    page.on("console", (m) => {
      if (m.type() === "error" && !m.text().startsWith("Failed to load resource")) web.errors.push(m.text());
    });
    page.on("response", (r) => {
      const path = new URL(r.url()).pathname;
      // The browser asks for a page icon the viewer's page does not have.
      if (r.status() >= 400 && path !== "/favicon.ico") web.failed.push(`${r.status()} ${path}`);
    });
    await page.goto(`${origin}/index.html`);
    // The page has started when the module drew its canvas; a page whose module did not load
    // (an unresolved import, a missing feature) shows its startup failure instead, and the
    // lane stops there with the reason rather than timing out on a blank page.
    const started = await Promise.race([
      page.locator("canvas").waitFor({ timeout: 60000 }).then(() => true),
      page.locator("#startup-failure:not([hidden])").waitFor({ timeout: 60000 }).then(() => false),
    ]).catch(() => null);
    if (started !== true) {
      const reason = await page.locator("#startup-reason").textContent().catch(() => "");
      await context.close();
      server.close();
      throw new Error(`the page did not start: ${reason || web.errors.join("; ") || "no canvas in 60 s"}`);
    }
    return web;
  }

  constructor(server, context, page, origin) {
    this.server = server;
    this.context = context;
    this.page = page;
    this.origin = origin;
    this.fontRequests = [];
    this.errors = [];
    this.failed = [];
    this.touch = false;
    this.evidence = null;
  }

  /// The performance marks, name → ms since navigation.
  marks() {
    return this.page.evaluate(() =>
      Object.fromEntries(performance.getEntriesByType("mark").map((m) => [m.name, m.startTime])),
    );
  }

  async waitMark(name, ms = 120000) {
    await this.page.waitForFunction(
      (n) => performance.getEntriesByType("mark").some((m) => m.name === n),
      name,
      { timeout: ms, polling: 100 },
    );
    return (await this.marks())[name];
  }

  /// Clicks at (x, y) CSS pixels, as the pointer does.
  click(x, y) {
    return this.page.mouse.click(x, y);
  }

  /// Presses `keys` (Playwright notation, `Meta+O`) on the page.
  async press(keys) {
    await this.page.keyboard.press(keys);
  }

  /// Opens the 「열기」 menu (the page bar's button, or `give` when it names another way, as
  /// ⌘O) until it shows, then its folder row, and hands the folder chooser `folder`.
  pickFolder(folder, give) {
    return this.pick("folder", folder, give);
  }

  /// The same through the menu's file row, handing the file chooser the PPTX file `file`.
  pickFile(file, give) {
    return this.pick("file", file, give);
  }

  /// Opens the 「열기」 menu until it shows (the first frames are drawn before the button is),
  /// clicks its `kind` row and hands the chooser it opens `path`.
  async pick(kind, path, give) {
    for (let attempt = 0; attempt < 120; attempt++) {
      // A menu opened from the keyboard shows its first row focused, which the probe does not
      // read as the menu's white, so the row is clicked once the frames after `give` settle.
      if (give) {
        await give();
        await this.page.evaluate(SETTLED);
      } else if (!menuOpen(await this.page.screenshot({ clip: this.touch ? TOUCH_MENU_PROBE : MENU_PROBE }))) {
        await this.click(OPEN_BUTTON.x, OPEN_BUTTON.y);
        await this.page.evaluate(SETTLED);
        continue;
      }
      const chooser = this.page.waitForEvent("filechooser", { timeout: 1000 }).catch(() => null);
      const row = (this.touch ? TOUCH_MENU_ROWS : MENU_ROWS)[kind];
      await this.click(row.x, row.y);
      const picked = await chooser;
      if (picked) {
        await picked.setFiles(path);
        return;
      }
    }
    // What the page showed at the last attempt goes into the error and the evidence folder, so
    // a failure names whether the menu was up and whether the page had drawn at all.
    const menu = menuOpen(await this.page.screenshot({ clip: this.touch ? TOUCH_MENU_PROBE : MENU_PROBE }));
    const seen = this.evidence ? join(this.evidence, `pick-${kind}-failed.png`) : null;
    if (seen) await this.shot(seen);
    throw new Error(
      `the page never opened its ${kind} chooser (menu ${menu ? "up" : "down"}, touch ${this.touch}, ${this.errors.length} page errors${seen ? `, picture ${seen}` : ""})`,
    );
  }

  /// The page's pixels as { image, scale }.
  async shot(file) {
    await this.page.screenshot({ path: file });
    const image = readPng(file);
    return { image, scale: image.width / this.page.viewportSize().width, file };
  }

  async close() {
    await this.context.close().catch(() => undefined);
    await new Promise((done) => this.server.close(done));
  }
}

/// Runs `body` with the page and closes it however `body` ends.
export async function usingPage(web, body) {
  try {
    return await body(web);
  } finally {
    await web.close();
  }
}
