// The mockup's frames as the scenarios compare with them: one frame of the generated mockup
// page drawn at its own size (its window is 1600 x 1000 CSS px, the viewer.md window of
// 1600 x 1000 pt), unscaled, at the capture's pixel density, and written as a PNG.
//
// The page is large, so it is loaded once per browser and density and shows one frame after
// another. A picture may be kept in a folder under a key of what draws that frame (its markup
// as built, the page's style sheets with their fonts, the density, the size and how the picture
// is taken), so a change of the mockup redraws only the frames it changes.

import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, renameSync } from "node:fs";
import { join } from "node:path";

import { readPng } from "./png.mjs";

/// How long the mockup page may take to load, draw and be captured: it is large, and a page that loads in a few seconds
/// took more than Playwright's 30 s once on a loaded machine.
const MOCKUP_LOAD_MS = 120000;

const VIEW = { width: 1900, height: 1300 };

/// How a picture is taken, in its key: the window stands at a whole point of the page.
const TAKEN = "at a whole point";

const sha256 = (text) => createHash("sha256").update(text).digest("hex");

/// The mockup frames of `pages` (in order, a later page only adding frames the earlier ones
/// lack) drawn in `browser`. `cache` names the folder pictures are kept in; `drawn` and `read`
/// count the pictures drawn and taken from it.
export class Mockup {
  constructor(browser, pages, { cache } = {}) {
    this.browser = browser;
    this.pages = pages;
    this.where = new Map();
    this.cache = cache ?? null;
    this.drawn = 0;
    this.read = 0;
    this.stands = new Map();
    this.last = Promise.resolve();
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

  /// One answer of a kept page at a time: a page shows one frame.
  inTurn(work) {
    const answer = this.last.then(work);
    this.last = answer.catch(() => {});
    return answer;
  }

  /// Closes the kept pages; the next question opens one again.
  close() {
    return this.inTurn(async () => {
      for (const { page } of this.stands.values()) await page.close();
      this.stands.clear();
    });
  }

  /// The page kept for `scale`, showing frame `name` as `prepare` leaves it.
  async stand(name, scale, prepare) {
    const file = await this.pageOf(name);
    let kept = this.stands.get(scale);
    if (!kept) {
      const page = await this.browser.newPage({ viewport: VIEW, deviceScaleFactor: scale });
      // Drawing a large page takes long on a machine other runs share.
      page.setDefaultTimeout(MOCKUP_LOAD_MS);
      this.stands.set(scale, (kept = { page, file: null, styles: null }));
    }
    const { page } = kept;
    const view = page.viewportSize();
    if (view.width !== VIEW.width || view.height !== VIEW.height) await page.setViewportSize(VIEW);
    if (kept.file !== file) {
      await page.goto(`file://${file}#s=${encodeURIComponent(name)}`, { timeout: MOCKUP_LOAD_MS });
      await page.addStyleTag({ content: ".stage .scaler { transform: none !important; }" });
      kept.file = file;
      kept.styles = null;
    }
    // eslint-disable-next-line no-undef
    await page.evaluate((n) => show(n), name);
    await page.locator(".stage .scaler > *").first().waitFor();
    if (prepare) await prepare(page);
    return kept;
  }

  /// What `fn(arg)` answers on the page showing frame `name`, prepared by `prepare` when given.
  ask(name, prepare, fn, arg) {
    return this.inTurn(async () => {
      // A kept page of any density lays the frame out alike.
      const scale = this.stands.keys().next().value ?? 1;
      const { page } = await this.stand(name, scale, prepare);
      return page.evaluate(fn, arg);
    });
  }

  /// The texts frame `name` draws, each with its rectangle in window points: every element
  /// with text of its own (its label, not its children's), as the screen shows it. Text under an
  /// element marked `aria-hidden="true"` is drawing the app does not publish to accessibility (a
  /// ruler's numbers), so it is not read. `prepare`, when given, runs on the page once the frame
  /// is shown and before it is read.
  async texts(name, prepare) {
    return this.ask(name, prepare, () => {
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
  }

  /// Draws the window of frame `name` at `scale` pixels per point into `out`; returns the image.
  /// `prepare`, when given, runs on the page once the frame is shown and before it is drawn.
  async draw(name, scale, out, part, prepare) {
    await this.inTurn(async () => {
      const kept = await this.stand(name, scale, prepare);
      const { page } = kept;
      // A touch frame stands its page in a device beside a legend: `part` names the page.
      const win = page.locator(part ? `.stage .scaler ${part}` : ".stage .scaler > *").first();
      await win.waitFor();
      // The lines that tell of a frame are no whole number of points high, and the page stands a frame
      // in the middle of its room. Its window would be drawn up to a point lower and further right than
      // it is: it stands at a whole point of the page, down and across.
      await win.evaluate((el) => {
        const { style } = el.closest(".stage");
        style.paddingTop = "0px";
        const { top, left } = el.getBoundingClientRect();
        style.paddingTop = `${Math.ceil(top + window.scrollY) - top - window.scrollY}px`;
        // `show` sets this margin anew for every frame.
        const scaler = el.closest(".scaler");
        scaler.style.marginLeft = "0px";
        const bare = el.getBoundingClientRect().left;
        scaler.style.marginLeft = `${Math.ceil(left + window.scrollX) - bare - window.scrollX}px`;
      });
      const box = await win.evaluate((el) => {
        const r = el.getBoundingClientRect();
        return { width: r.width, height: r.height, right: Math.ceil(r.right + window.scrollX), bottom: Math.ceil(r.bottom + window.scrollY) };
      });
      const file = this.cache ? join(this.cache, `${await this.pictureKey(kept, scale, part, box)}.png`) : null;
      if (file && existsSync(file)) {
        copyFileSync(file, out);
        this.read++;
        return;
      }
      // A frame wider or taller than the page's view (a 1900 wide window) is drawn whole: the
      // view grows to hold it, since what stands past the view's edge is not drawn.
      if (box.right > VIEW.width || box.bottom > VIEW.height) {
        await page.setViewportSize({ width: Math.max(VIEW.width, box.right + 20), height: Math.max(VIEW.height, box.bottom + 20) });
      }
      // The mockup's icons and fonts are inline; one frame settles the layout.
      await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => r())));
      await win.screenshot({ path: out, animations: "disabled" });
      this.drawn++;
      if (file) {
        // Two runs side by side may draw one frame: each writes a file of its own and renames it.
        mkdirSync(this.cache, { recursive: true });
        const own = `${file}.${process.pid}.tmp`;
        copyFileSync(out, own);
        renameSync(own, file);
      }
    });
    return readPng(out);
  }

  /// The key of the picture of the frame `kept` shows.
  async pictureKey(kept, scale, part, box) {
    kept.styles ??= sha256(
      await kept.page.evaluate(() => [...document.querySelectorAll("style")].map((s) => s.textContent).join("\n")),
    );
    const built = await kept.page.evaluate(() => {
      const stage = document.querySelector(".stage .scaler");
      const scrolled = [...stage.querySelectorAll("*")].map((el, i) => [i, el.scrollLeft, el.scrollTop]).filter(([, x, y]) => x || y);
      return [stage.outerHTML, scrolled];
    });
    return sha256(JSON.stringify([this.browser.version(), TAKEN, kept.styles, scale, part ?? null, box.width, box.height, ...built]));
  }
}
