// One web page under test: the page folder and the app font set served as they are hosted
// (lib/serve.mjs), opened in a fresh headless Chrome context through Playwright, with the font
// files it fetched and the moments it marked. eframe's web runner publishes no accessibility
// tree, so the page is read through what it does publish: its performance marks, the files it
// fetches and hands over (downloads), its local storage, its fullscreen state and its pixels.

import { serve } from "../lib/serve.mjs";
import { readPng } from "../lib/png.mjs";

/// The CSS size the page is opened at: the viewer.md window.
export const VIEWPORT = { width: 1600, height: 1000 };

export class WebPage {
  /// Serves `dist` and `fonts` and opens the page in `browser` at `viewport`, one device pixel
  /// per CSS pixel: under DevTools' pixel-ratio emulation eframe's canvas keeps its CSS size
  /// (the observer it sizes from reports CSS pixels), so the page would lay out half as many
  /// points as it has and draw them scaled up, which a person's display does not show.
  /// `refuse` makes the server answer 503 for the paths it picks.
  static async open(ctx, { viewport = VIEWPORT, refuse, locale = "ko-KR" } = {}) {
    const server = await serve(ctx.dist, ctx.fonts, { refuse });
    const origin = `http://127.0.0.1:${server.address().port}`;
    const context = await ctx.browser.newContext({
      viewport,
      deviceScaleFactor: 1,
      locale,
      acceptDownloads: true,
    });
    const page = await context.newPage();
    const web = new WebPage(server, context, page, origin);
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
    await page.locator("canvas").waitFor();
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

  /// Clicks the page bar's 「프레젠테이션 폴더 열기…」 until the folder chooser opens (the first
  /// frames are drawn before the button is), and hands it `folder`.
  async pickFolder(folder, give) {
    for (let attempt = 0; attempt < 120; attempt++) {
      const chooser = this.page.waitForEvent("filechooser", { timeout: 1000 }).catch(() => null);
      if (give) await give();
      else await this.click(50, 14);
      const picked = await chooser;
      if (picked) {
        await picked.setFiles(folder);
        return;
      }
    }
    throw new Error("the page never opened its folder chooser");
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
