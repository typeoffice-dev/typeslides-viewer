// The mockup's frames as the scenarios compare with them: one frame of the generated mockup
// page drawn at its own size (its window is 1600 x 1000 CSS px, the viewer.md window of
// 1600 x 1000 pt), unscaled, at the capture's pixel density, and written as a PNG.

import { readPng } from "./png.mjs";

/// How long the mockup page may take to load, draw and be captured: it is large, and a page that loads in a few seconds
/// took more than Playwright's 30 s once on a loaded machine.
const MOCKUP_LOAD_MS = 120000;

/// The mockup frames of `pages` (in order, a later page only adding frames the earlier ones
/// lack) drawn in `browser`.
export class Mockup {
  constructor(browser, pages) {
    this.browser = browser;
    this.pages = pages;
    this.where = new Map();
  }

  /// The page that holds `name`.
  async pageOf(name) {
    if (this.where.size === 0) {
      const page = await this.browser.newPage();
      try {
        for (const file of this.pages) {
          await page.goto(`file://${file}`, { timeout: MOCKUP_LOAD_MS });
          // eslint-disable-next-line no-undef
          const names = await page.evaluate(() => SCREEN_ORDER);
          for (const n of names) if (!this.where.has(n)) this.where.set(n, file);
        }
      } finally {
        await page.close();
      }
    }
    const file = this.where.get(name);
    if (!file) throw new Error(`the mockup has no frame ${name}`);
    return file;
  }

  /// The texts frame `name` draws, each with its rectangle in window points: every element
  /// with text of its own (its label, not its children's), as the screen shows it. Text under an
  /// element marked `aria-hidden="true"` is drawing the app does not publish to accessibility (a
  /// ruler's numbers), so it is not read. `prepare`, when given, runs on the page once the frame
  /// is shown and before it is read.
  async texts(name, prepare) {
    const file = await this.pageOf(name);
    const page = await this.browser.newPage({ viewport: { width: 1900, height: 1300 } });
    // Drawing a large page takes long on a machine other runs share.
    page.setDefaultTimeout(MOCKUP_LOAD_MS);
    try {
      await page.goto(`file://${file}#s=${encodeURIComponent(name)}`, { timeout: MOCKUP_LOAD_MS });
      await page.addStyleTag({ content: ".stage .scaler { transform: none !important; }" });
      await page.locator(".stage .scaler > *").first().waitFor();
      if (prepare) await prepare(page);
      return await page.evaluate(() => {
        const win = document.querySelector(".stage .scaler > *");
        const origin = win.getBoundingClientRect();
        const out = [];
        for (const el of win.querySelectorAll("*")) {
          if (el.closest('[aria-hidden="true"]')) continue;
          const own = [...el.childNodes]
            .filter((n) => n.nodeType === Node.TEXT_NODE)
            .map((n) => n.textContent)
            .join("")
            .replace(/\s+/g, " ")
            .trim();
          if (!own) continue;
          const style = getComputedStyle(el);
          if (style.visibility === "hidden" || style.display === "none") continue;
          const r = el.getBoundingClientRect();
          if (r.width === 0 || r.height === 0) continue;
          out.push({ text: own, rect: [r.left - origin.left, r.top - origin.top, r.width, r.height] });
        }
        return out;
      });
    } finally {
      await page.close();
    }
  }

  /// Draws the window of frame `name` at `scale` pixels per point into `out`; returns the image.
  /// `prepare`, when given, runs on the page once the frame is shown and before it is drawn.
  async draw(name, scale, out, part, prepare) {
    const file = await this.pageOf(name);
    const page = await this.browser.newPage({
      viewport: { width: 1900, height: 1300 },
      deviceScaleFactor: scale,
    });
    // Drawing a large page takes long on a machine other runs share.
    page.setDefaultTimeout(MOCKUP_LOAD_MS);
    try {
      await page.goto(`file://${file}#s=${encodeURIComponent(name)}`, { timeout: MOCKUP_LOAD_MS });
      await page.addStyleTag({ content: ".stage .scaler { transform: none !important; }" });
      // A touch frame stands its page in a device beside a legend: `part` names the page.
      const win = page.locator(part ? `.stage .scaler ${part}` : ".stage .scaler > *").first();
      await win.waitFor();
      if (prepare) await prepare(page);
      // A frame wider or taller than the page's view (a 1900 wide window) is drawn whole: the
      // view grows to hold it, since what stands past the view's edge is not drawn.
      const edge = await win.evaluate((el) => {
        const r = el.getBoundingClientRect();
        return { right: Math.ceil(r.right + window.scrollX), bottom: Math.ceil(r.bottom + window.scrollY) };
      });
      const view = page.viewportSize();
      if (edge.right > view.width || edge.bottom > view.height) {
        await page.setViewportSize({ width: Math.max(view.width, edge.right + 20), height: Math.max(view.height, edge.bottom + 20) });
        await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => r())));
      }
      // The mockup's icons and fonts are inline; one frame settles the layout.
      await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => r())));
      await win.screenshot({ path: out, animations: "disabled" });
    } finally {
      await page.close();
    }
    return readPng(out);
  }
}
