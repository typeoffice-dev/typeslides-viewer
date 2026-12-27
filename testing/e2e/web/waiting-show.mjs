// A show asked for while its presentation is still read (viewer.md 「상태와 문구」 빌드하는 중, 웹
// 쇼). The browser gives a page its full screen, and Safari a sound, within seconds of a person's
// press only, and the show begins later than that: the page takes both at the press. A browser
// that refuses them all the same runs the show in the page, and the sound starts with the next
// press. The file is held back in the page, longer than any browser's press lasts, and what the
// page asks for is told by the console: a script evaluated in the page would count as a press.

import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { webkit } from "playwright-core";
import { mediaDecks } from "../desktop/media.mjs";
import { check } from "../desktop/helpers.mjs";
import { decodePngBytes } from "../lib/png.mjs";
import { VIEWPORT, WebPage, usingPage } from "./page.mjs";
import { chord } from "./scenarios.mjs";

/// How long the page's file is held back, in ms: Chrome lets a press last five seconds.
const HELD = 10000;
/// The words the page's console is read for.
const FULL = "e2e: full screen taken";
const REFUSED = "e2e: full screen refused";
const SOUND = "e2e: sound began";
const SILENT = "e2e: sound refused";

/// Holds the chosen file back and tells what comes of each full screen and each sound asked for.
/// `strict` makes the page's browser one that has no full screen and plays only inside a press.
function prepare({ held, strict, words }) {
  const stream = File.prototype.stream;
  File.prototype.stream = function () {
    const late = new TransformStream({ start: () => new Promise((done) => setTimeout(done, held)) });
    return stream.call(this).pipeThrough(late);
  };
  let pressing = false;
  window.addEventListener("keydown", () => {
    pressing = true;
    setTimeout(() => (pressing = false), 0);
  }, true);
  const ask = Element.prototype.requestFullscreen;
  Element.prototype.requestFullscreen = function (...options) {
    const asked = strict ? Promise.reject(new TypeError("full screen refused")) : ask.apply(this, options);
    asked.then(() => console.log(words.FULL), () => console.log(words.REFUSED));
    return asked;
  };
  const play = HTMLMediaElement.prototype.play;
  HTMLMediaElement.prototype.play = function () {
    const refused = strict && !pressing;
    const played = refused ? Promise.reject(new DOMException("no press", "NotAllowedError")) : play.call(this);
    // The silence the page plays to be let to play is a moment long; the slide's sound is 3 s.
    played.then(
      () => this.duration > 1 && console.log(words.SOUND),
      (e) => e.name === "NotAllowedError" && console.log(words.SILENT),
    );
    return played;
  };
}

/// Opens the page in `browser`, chooses the deck whose first slide plays a sound as it appears (first in
/// its slide list and in its section list alike, so the show begins with it whichever of the two orders
/// the slides) and asks for its show while the file is held back; hands `body` the page, what it told and how to
/// wait for a word of it.
async function waiting(ctx, browser, strict, body) {
  const web = await WebPage.open({ ...ctx, browser }, {
    prepare: [prepare, { held: HELD, strict, words: { FULL, REFUSED, SOUND, SILENT } }],
  });
  await usingPage(web, async (web) => {
    const told = [];
    web.page.on("console", (m) => m.text().startsWith("e2e: ") && told.push(m.text()));
    const word = async (what, ms) => {
      const end = Date.now() + ms;
      while (!told.includes(what)) {
        if (Date.now() > end) throw new Error(`waited ${ms} ms for 「${what}」: ${JSON.stringify(told)}`);
        await sleep(50);
      }
    };
    await web.page.setInputFiles("[data-open=file]", join(mediaDecks(ctx), "first-sound.pptx"));
    await sleep(1500);
    await web.press(chord(ctx, "from-start"));
    await body(web, told, word);
    if (web.errors.length) throw new Error(web.errors.join("; "));
  });
}

/// Whether the page's bottom row is the show's black.
async function inShow(web) {
  const clip = { x: 4, y: VIEWPORT.height - 6, width: 2, height: 2 };
  const shot = decodePngBytes(await web.page.screenshot({ clip }));
  return Math.max(shot.data[0], shot.data[1], shot.data[2]) < 40;
}

const full = (web) => web.page.evaluate(() => document.fullscreenElement !== null);

export const waitingShowScenarios = [
  {
    id: "web/show-waits",
    async run(ctx) {
      const safari = await webkit.launch();
      try {
        for (const [name, browser] of [["Chrome", ctx.browser], ["WebKit", safari]]) {
          await waiting(ctx, browser, false, async (web, told, word) => {
            await word(FULL, 2000);
            await web.shot(join(ctx.evidence, `web-show-waits-${name}.png`));
            check(!(await inShow(web)), `${name}: the show did not wait for its slides`);
            await word(SOUND, 60000);
            await sleep(500);
            check(await inShow(web), `${name}: the sound plays outside the show`);
            check(!told.includes(SILENT) && !told.includes(REFUSED), `${name}: ${JSON.stringify(told)}`);
            check(await full(web), `${name}: the show that waited is not in full screen`);
            ctx.rec.notes.push(`${name}: ${JSON.stringify(told)}`);
          });
        }
      } finally {
        await safari.close();
      }
    },
  },
  {
    id: "web/show-waits-refused",
    async run(ctx) {
      await waiting(ctx, ctx.browser, true, async (web, told, word) => {
        await word(REFUSED, 2000);
        told.length = 0;
        await word(SILENT, 60000);
        await sleep(500);
        check(await inShow(web), "the show did not begin where full screen and sound are refused");
        check(!told.includes(SOUND), "the browser that refuses played the sound");
        // A key that moves nothing in the show.
        await web.press("Shift");
        await word(SOUND, 2000);
        await web.shot(join(ctx.evidence, "web-show-waits-refused.png"));
      });
    },
  },
  {
    id: "web/show-waits-left",
    async run(ctx) {
      await waiting(ctx, ctx.browser, false, async (web, told, word) => {
        await word(FULL, 2000);
        await web.page.evaluate(() => document.exitFullscreen());
        await web.waitMark("typeslides-deck-drawn");
        await sleep(1500);
        await web.shot(join(ctx.evidence, "web-show-waits-left.png"));
        check(!(await inShow(web)), "the show began after the person left its full screen");
        check(!(await full(web)), "the page took full screen again");
      });
    },
  },
];
